//! config.toml changed or broken by others while svapna runs (T-C4-28, 34 and 35).

use serde_json::{Value, json};

use crate::a3::{World, chat_in, never, rs};
use crate::cl::{SONNET, says};
use crate::h::{BOTH, HELIUM, HYDROGEN, How, T, model_of};
use crate::looks::{ALLOW, checked_on_claude, checked_on_gemini};
use crate::pick::*;
use crate::support::{F0, code, say};

/// T-C4-34: a hand edit counts from the next start on, and the menu's writes leave it as it is.
#[tokio::test]
async fn t34_a_hand_edit_waits_for_the_next_start() {
    let f = F0::new("c4t34");
    let how = How::wake(HELIUM).released();
    let t = T::start("c4t34", &BOTH, &how);
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    let before = jobs(&mut c).await;
    let edited = format!(
        "# by hand\n[models]\nwake = \"{HYDROGEN}\" # now\njudgeStrong = \"{HYDROGEN}\"\nsomebody = \"else\"\n"
    );
    std::fs::write(config(&t), &edited).expect("an edit");
    assert_eq!(jobs(&mut c).await, before);
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await.0, HELIUM);

    picks(&mut c, &chat, SONNET).await;
    let edited = edited.replacen(HYDROGEN, SONNET, 1);
    assert_eq!(text(&t), edited, "only the menu's own value");
    sets(&mut c, "endCheck", &json!(SONNET)).await;
    let now = text(&t);
    for line in edited.lines() {
        assert!(now.contains(line), "{line} is gone: {now}");
    }
    let now = jobs(&mut c).await;
    assert_eq!(now["autoChecks"], before["autoChecks"], "not the edit's");
    assert_eq!(now["endCheck"]["picked"], SONNET);
    let new = t.create(&mut c, &f.repo).await;
    assert_eq!(model_of(&mut c, &new).await.0, SONNET);
    drop(c);

    let how = as_it_is(&t, &how);
    let t = t.restart(&how).await;
    let mut c = t.client().await;
    let now = jobs(&mut c).await;
    assert_eq!(now["autoChecks"]["picked"], HYDROGEN, "the file counts now");
    assert_eq!(now["endCheck"]["picked"], SONNET);
    t.done();
}

/// T-C4-35 and T-C4-28's failure: what can't be written changes neither the file nor who checks.
#[tokio::test]
async fn t35_a_broken_file_while_svapna_runs() {
    let started = format!("[models]\nwake = \"{HELIUM}\"\njudgeLight = \"off\"\n");
    for (row, left, works) in [
        ("broken", Some("[models\njudgeLight = "), false),
        ("locked", Some(started.as_str()), false),
        ("empty", Some(""), true),
        ("gone", None, true),
    ] {
        let w = World::new("c4t35");
        let how = How {
            config: Some(started.clone()),
            ..How::default()
        };
        let mut how = how.released().on(&w);
        how.models.measured = Some(SONNET);
        let t = T::start("c4t35", &BOTH, &how);
        let mut c = t.client().await;
        let chat = chat_in(&t, &mut c, &w, "auto").await;
        match left {
            Some(text) => std::fs::write(config(&t), text).expect(row),
            None => std::fs::remove_file(config(&t)).expect(row),
        }
        let held = (row == "locked").then(|| locked(&config(&t)));
        let before = jobs(&mut c).await;
        t.tt.push_all([rs("echo ONE"), say(ALLOW), say("Done.")]);
        crate::a3::run(&t, &mut c, &chat.id, never).await;
        t.wait_idle(&chat.id).await;
        assert_eq!(checked_on_gemini(&t), [HELIUM], "{row}");

        let answer = set_job(&mut c, "autoChecks", &json!(SONNET)).await;
        drop(held);
        if works {
            assert_eq!(answer["result"], json!({}), "{row}: {answer}");
            assert_eq!(named(&t, "judgeLight").as_deref(), Some("off"), "{row}");
            assert_eq!(named(&t, "judgeStrong").as_deref(), Some(SONNET), "{row}");
            assert_eq!(named(&t, "wake"), None, "{row}: only its own names");
            t.push([says(ALLOW)]);
            t.tt.push_all([rs("echo TWO"), say("Done.")]);
        } else {
            assert_eq!(code(&answer), Some(-32603), "{row}: {answer}");
            assert_eq!(Some(text(&t).as_str()), left, "{row}");
            assert_eq!(jobs(&mut c).await, before, "{row}");
            t.tt.push_all([rs("echo TWO"), say(ALLOW), say("Done.")]);
        }
        crate::a3::run(&t, &mut c, &chat.id, never).await;
        t.wait_idle(&chat.id).await;
        let on_claude = usize::from(works);
        assert_eq!(checked_on_claude(&t).len(), on_claude, "{row}");
        assert_eq!(checked_on_gemini(&t).len(), 2 - on_claude, "{row}");
        drop(c);

        let how = as_it_is(&t, &how);
        let t = t.restart(&how).await;
        let mut c = t.client().await;
        let now = jobs(&mut c).await;
        let picked = if works { json!(SONNET) } else { Value::Null };
        assert_eq!(now["autoChecks"]["picked"], picked, "{row}: {now}");
        let on_gemini = if works { SONNET } else { HELIUM };
        assert_eq!(now["autoChecks"]["onGemini"], on_gemini, "{row}: {now}");
        t.done();
    }
}
