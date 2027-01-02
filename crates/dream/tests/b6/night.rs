//! T-USE-69, 43, 46 and 41: a night with nothing to read, whose debates get no room.

use svapna_dream::note::NotDoneWhy;

use crate::pc::*;

const SIZE: Size = (8_000, 5_000);

fn debates() -> Vec<Job> {
    (0..3).map(|n| Job::Debate(format!("d{n}"), SIZE)).collect()
}

/// What the night left undone is told, though no question was asked.
#[tokio::test(start_paused = true)]
async fn t69_only_debates_were_left() {
    for provider in BOTH {
        let mut pc = Pc::new("use69s", provider);
        pc.lim(4, None);
        pc.work = debates();
        pc.work_on().await;
        assert_eq!((pc.sent(provider), pc.nights), ((0, 0), 1));
        let size = None;
        assert_eq!(pc.not_done, [NotDoneWhy::LimitTooSmall { provider, size }]);

        let mut pc = Pc::new("use69u", provider);
        pc.start_with(&format!(
            "[daily_limits]\n{}_calls = 0\n",
            provider.as_str()
        ));
        pc.work = debates();
        pc.work_on().await;
        assert_eq!((pc.sent(provider), pc.nights), ((0, 0), 1));
        assert_eq!(pc.not_done, [NotDoneWhy::LimitUnreadable { provider }]);

        let mut pc = Pc::new("use69d", provider);
        pc.lim(500, None);
        pc.others(451, 1);
        pc.work = debates();
        pc.until("22 23:55").await;
        pc.asleep_until("23 00:00").await;
        pc.others(451, 1);
        pc.work_on().await;
        assert_eq!((pc.sent(provider), pc.nights), ((0, 0), 1));
        assert_eq!(pc.not_done, [NotDoneWhy::DailyLimit { provider }]);
    }
}
