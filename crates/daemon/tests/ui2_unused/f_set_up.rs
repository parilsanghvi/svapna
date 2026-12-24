//! While a project is being set up its unused chats stay (UC5): U2-71, and U2-66's onboarding rows.

use serde_json::json;

use crate::u::*;

/// The unused chat and the onboarding chat itself both stay.
async fn both_stay(l: &L, c: &mut Client, unused: &str, onboarding: &str, at: &str) {
    for chat in [unused, onboarding] {
        assert_eq!(leave(c, chat).await, stays(), "{at}");
        assert!(l.d.chat_dir(chat).exists(), "{at}");
    }
}

/// U2-71, 66: the unused chat of a project with no settings stays while its onboarding chat is there, whatever became of that run, and so does the onboarding chat; with that chat deleted it goes.
#[tokio::test]
async fn u71_a_project_being_set_up() {
    let l = L::new("u71");
    let mut c = l.d.ready().await;
    let (unused, _) = copied(&l, &mut c).await;
    let elsewhere = repo_beside(&l.w, "beta");

    let hold = Hold::new(&l.w.repo, 30);
    let wait = gate();
    l.d.tt.push_all([held(rf("README.md"), &wait), pr(&pv())]);
    let (set_up, _) = ob(&mut c, &l.w.repo).await;
    both_stay(&l, &mut c, &unused, &set_up, "preparing").await;
    let (beta, _) = new_chat(&mut c, &elsewhere).await;
    settled(&l.d, &beta).await;
    let r = leave(&mut c, &beta).await;
    assert_eq!(r["deleted"], true, "another project is set up: {r}");
    hold.release();
    requested(&l, 1).await;
    both_stay(&l, &mut c, &unused, &set_up, "running").await;
    open(&wait);
    ended(&l.d, &set_up).await;
    idle(&mut c, &set_up).await;
    assert_eq!(of(&l.d.messages(&set_up), "onboardingProposal").len(), 1);
    both_stay(&l, &mut c, &unused, &set_up, "a draft waits").await;
    went_well(&delete(&mut c, &json!({ "chatId": &set_up })).await);

    l.d.tt.push_all(limit_script());
    let (no_draft, _) = accepted(&mut c, &l.w.repo).await;
    ended(&l.d, &no_draft).await;
    idle(&mut c, &no_draft).await;
    both_stay(&l, &mut c, &unused, &no_draft, "it ended with no draft").await;

    went_well(&delete(&mut c, &json!({ "chatId": &no_draft })).await);
    let r = leave(&mut c, &unused).await;
    assert_eq!(r["deleted"], true, "the set-up chat is gone: {r}");
}

/// U2-71, 86: once the project has settings the unused chat goes, though the onboarding chat is still listed; the onboarding run was sent no new field.
#[tokio::test]
async fn u71_settings_saved() {
    let l = L::new("u71s");
    let mut c = l.d.ready().await;
    let (unused, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &unused).await;
    l.d.tt.push_all([rf("README.md"), pr(&pv())]);
    let (set_up, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &set_up).await;
    idle(&mut c, &set_up).await;
    assert_eq!(leave(&mut c, &unused).await, stays());
    let config = config_with(&mut c, &project, &json!({})).await;
    set_config(&mut c, &project, config).await;
    assert!(is_listed(&mut c, &set_up).await);
    let r = leave(&mut c, &unused).await;
    assert_eq!(r["deleted"], true, "{r}");
    assert_eq!(leave(&mut c, &set_up).await, stays(), "never this kind");
    crate::body::body(&l.d.tt.requests(), &l.d.messages(&set_up));
}

/// U2-71: a set-up started at the same moment as the delete: never both a set-up that had started and a chat that then went.
#[tokio::test]
async fn u71_started_at_the_same_moment() {
    let l = L::new("u71m");
    l.d.tt.route(|_| Some(pr(&pv())));
    let mut c = l.d.ready().await;
    let mut one = Raw::new(&l.d).await;
    let mut two = Raw::new(&l.d).await;
    let mut went = 0;
    for round in 0..if full() { 50 } else { 15 } {
        let (unused, _) = copied(&l, &mut c).await;
        went_well(&on_chat(&mut c, "chat.unsubscribe", &unused).await);
        let start = [("onboarding.start", json!({ "folder": folder(&l.w.repo) }))];
        let leaving = [("chat.delete", if_unused(&unused))];
        let first = round % 3 == 0;
        let (made, left) = tokio::join!(one.all(&start), async {
            if first {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            two.all(&leaving).await
        });
        let (set_up, _) = ids(&made[0]);
        let gone = left[0]["result"]["deleted"] == true;
        went += usize::from(gone);
        assert_eq!(is_listed(&mut c, &unused).await, !gone, "round {round}");
        if !gone {
            assert_eq!(left[0]["result"], stays(), "round {round}");
        }
        let r = leave(&mut c, &unused).await;
        assert_eq!(r, stays(), "round {round}: once the set-up had started");
        ended(&l.d, &set_up).await;
        idle(&mut c, &set_up).await;
        for chat in [Some(&set_up), (!gone).then_some(&unused)] {
            let Some(chat) = chat else { continue };
            went_well(&delete(&mut c, &json!({ "chatId": chat })).await);
        }
    }
    println!("{went} deletes came first");
}
