//! The page's four periods against sums made from the rows alone (T-USE-48, 49).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, SystemTime};

use svapna_store::layout::meter_dir;
use svapna_store::{Clock as _, Provider, RoleTotals, Roles, rfc3339_utc};

use crate::rig::{BOTH, Lab, WAKE, calls_of};
use crate::support::{at, full, write};

/// T-USE-48.
#[test]
fn t48_the_four_periods() {
    for provider in BOTH {
        let lab = Lab::new("use48");
        let ended = [
            ("2026-12-27", 1),
            ("2026-12-28", 2),
            ("2026-12-30", 4),
            ("2026-12-31", 8),
            ("2027-01-01", 16),
        ];
        for (day, calls) in ended {
            lab.at(&format!("{day}T06:00:00Z"));
            lab.use_up(provider, WAKE, calls, 0);
        }
        let rows = [
            ("2027-01-01T06:30:00Z", [16, 8, 30, 31]),
            ("2027-01-03T06:30:00Z", [0, 0, 30, 31]),
            ("2027-01-04T06:30:00Z", [0, 0, 0, 31]),
        ];
        for (now, want) in rows {
            lab.at(now);
            let (day, periods) = lab.store().usage_periods(provider).expect("periods");
            assert_eq!(day, now[..10]);
            assert_eq!(periods.since.as_deref(), Some("2026-12-27"));
            let all = [
                &periods.today,
                &periods.yesterday,
                &periods.week,
                &periods.all_time,
            ];
            assert_eq!(all.map(calls_of), want, "{now}");
        }
    }
}

/// +01:00 with an hour more from 28 Mar to 25 Oct 2026, as in Berlin.
fn offset(moment: SystemTime) -> i32 {
    let summer = at("2026-03-29T01:00:00Z")..at("2026-10-25T01:00:00Z");
    if summer.contains(&moment) { 7200 } else { 3600 }
}

/// The days of the week from Monday, for dates of 2026 and January 2027.
fn days_from_monday(day: &str) -> u64 {
    let noon = at(&format!("{day}T12:00:00Z"));
    let monday = at("2026-01-05T12:00:00Z");
    let days = noon.duration_since(monday).expect("later").as_secs() / 86_400;
    days % 7
}

fn day_before(day: &str, days: u64) -> String {
    let noon = at(&format!("{day}T12:00:00Z")) - Duration::from_hours(24 * days);
    rfc3339_utc(noon)[..10].to_owned()
}

struct Made {
    provider: &'static str,
    role: &'static str,
    day: String,
    counts: [Option<u64>; 4],
    calls: u64,
}

fn sum<'a>(rows: impl Iterator<Item = &'a Made>) -> Roles {
    let mut roles = Roles::new();
    for row in rows {
        let t: &mut RoleTotals = roles.entry(row.role.to_owned()).or_default();
        let [input, output, cached, written] = row.counts;
        t.calls += row.calls;
        t.attempts += row.calls;
        t.input_tokens += input.unwrap_or(0);
        t.output_tokens += output.unwrap_or(0);
        t.cached_input_tokens += cached.unwrap_or(0);
        if let Some(written) = written {
            *t.cache_write_tokens.get_or_insert(0) += written;
        }
        if input.is_none() || output.is_none() {
            t.unknown_token_calls += row.calls;
        }
    }
    roles
}

fn check_periods(lab: &Lab, made: &[Made], provider: Provider, day: &str) {
    let mine = || made.iter().filter(|row| row.provider == provider.as_str());
    let (told, periods) = lab.store().usage_periods(provider).expect("periods");
    assert_eq!(told, day);
    let yesterday = day_before(day, 1);
    let monday = day_before(day, days_from_monday(day));
    let within = |from: &str| {
        let days = from.to_owned()..=day.to_owned();
        sum(mine().filter(|row| days.contains(&row.day)))
    };
    assert_eq!(periods.today, within(day), "{day}");
    assert_eq!(
        periods.yesterday,
        sum(mine().filter(|row| row.day == yesterday)),
        "{day}"
    );
    assert_eq!(periods.week, within(&monday), "{day}");
    assert_eq!(periods.all_time, sum(mine()), "{day}");
    assert_eq!(periods.since, mine().map(|row| row.day.clone()).min());
}

/// T-USE-49.
#[test]
fn t49_a_year_of_made_up_rows() {
    const ROLES: [&str; 7] = [
        "wake",
        "judgeLight",
        "judgeStrong",
        "completionJudge",
        "dream",
        "dreamSkeptic",
        "futureRole",
    ];
    let mut lab = Lab::new("use49");
    let clock = std::sync::Arc::clone(&lab.home.clock);
    clock.set_offset_fn(offset);
    let many: u64 = if full() { 20_000 } else { 2_000 };
    let begin = at("2026-01-31T23:00:00Z");
    let whole = at("2027-01-31T23:00:00Z").duration_since(begin).unwrap();
    let step = whole.as_secs() / many;
    let mut seed = 0x0B6_u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut made = Vec::new();
    for n in 0..many {
        let moment = begin + Duration::from_secs(n * step + next(step));
        let day = clock.local_day(moment);
        if day.ends_with("-13") {
            continue;
        }
        let counts = [1_000_000, 50_000, 900_000, 9_000].map(|most| {
            let count = next(most);
            (next(9) > 0).then_some(count)
        });
        let row = Made {
            provider: ["gemini", "claude", "gemini", "claude", "openai"]
                [usize::try_from(next(5)).unwrap()],
            role: ROLES[usize::try_from(next(7)).unwrap()],
            day,
            counts,
            calls: 1 + next(3) / 2,
        };
        let text = |count: Option<u64>| count.map_or("null".to_owned(), |c| c.to_string());
        let [input, output, cached, written] = counts.map(text);
        let at = rfc3339_utc(moment);
        let Made {
            provider,
            role,
            calls,
            ..
        } = &row;
        let written = if written == "null" {
            String::new()
        } else {
            format!("\"cacheWriteTokens\":{written},")
        };
        let file = files.entry(at[..7].to_owned()).or_default();
        writeln!(
            file,
            "{{\"v\":1,\"id\":\"{n:08x}-0000-7000-8000-000000000000\",\"at\":\"{at}\",\"provider\":\"{provider}\",\"model\":\"m1\",\"calls\":{calls},\"attempts\":{calls},\"inputTokens\":{input},\"outputTokens\":{output},\"cachedInputTokens\":{cached},{written}\"tokensComplete\":true,\"role\":\"{role}\",\"owner\":\"o\",\"tier\":null}}"
        )
        .expect("a line");
        made.push(row);
    }
    for (month, text) in files {
        write(
            &meter_dir(lab.home.root()).join(format!("{month}.jsonl")),
            text,
        );
    }
    let days = [
        "2026-03-28",
        "2026-03-29",
        "2026-03-30",
        "2026-10-25",
        "2026-10-26",
        "2026-12-31",
        "2027-01-01",
        "2027-01-03",
        "2027-01-04",
        "2027-01-31",
    ];
    for is_rebuilt in [false, true] {
        for day in days {
            lab.at(&format!("{day}T15:00:00Z"));
            for provider in BOTH {
                check_periods(&lab, &made, provider, day);
            }
        }
        if !is_rebuilt {
            for provider in BOTH {
                std::fs::remove_file(lab.totals(provider)).expect("the totals");
            }
            lab.start();
        }
    }
    let unknown = lab.totals(Provider::Gemini).with_file_name("openai.json");
    assert!(!unknown.exists());
}
