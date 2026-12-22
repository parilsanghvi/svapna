//! Same config, same bytes (X4, N4, S17): T-O1-77.

use crate::h::*;

/// T-O1-77 (X4, P1.5 C3): runs, chats, a restart and edits the slot doesn't show leave its bytes, and each chat's prefix, as they were.
#[tokio::test]
async fn t77_identical_bytes() {
    let mut s = S::new("t77", None).await;
    let mut c = s.d.client().await;
    s.acked(&mut c, SMALL).await;
    let chat = s.chat(&mut c).await;
    let mut reqs = vec![s.run(&mut c, &chat).await, s.run(&mut c, &chat).await];
    let other = s.chat(&mut c).await;
    assert_eq!(sys(&s.run(&mut c, &other).await), sys(&reqs[0]));
    s = s.restart(None).await;
    c = s.d.client().await;
    reqs.push(s.run(&mut c, &chat).await);
    let hidden = [
        SMALL.replace("v = 1\n", "# a comment\nv = 1\nfutureKnob = 3\n"),
        format!("\u{feff}{}", SMALL.replace('\n', "\r\n")),
        SMALL.replace("folder = \"web\"\ntimeoutMinutes = 20\n", ""),
        SMALL.replace(
            "gateRetries = 3\n",
            "gateRetries = 9\ndefaultMode = \"acceptEdits\"\nescalation = \"showPlan\"\nreviewMinimum = \"inspect\"\n",
        ),
        SMALL.replace(
            "testFiles = [\"tests/**\", \"spec/**\"]\n",
            "checkConfig = [\"x.*\"]\ninstall = \"pnpm install\"\ncopyIgnored = [\".env\"]\n",
        ),
    ];
    for (i, text) in hidden.iter().enumerate() {
        assert_ne!(text, SMALL, "{i}");
        s.put(text);
        reqs.push(s.run(&mut c, &chat).await);
        s.accept(&mut c).await;
        assert_eq!(s.state(&mut c).await, "ok", "{i}");
        reqs.push(s.run(&mut c, &chat).await);
    }
    assert_eq!(slot(&reqs[0]).as_deref(), Some(SMALL_SLOT));
    for (i, pair) in reqs.windows(2).enumerate() {
        assert_eq!(sys(&pair[0]), sys(&pair[1]), "pair {i}");
        c3_plus(&pair[0].body, &pair[1].body, &format!("pair {i}"));
    }
}
