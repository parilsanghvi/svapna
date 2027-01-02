//! What a picture counts, and where its length never counts as text.

use serde_json::json;
use svapna_provider::sizes::{history_tokens, picture_tokens, request_tokens};
use svapna_provider::types::PictureType;
use svapna_provider::{
    CallRequest, Event, Message, Part, Provider, ProviderError, Role, TooLargeLimit,
};

use crate::bodies::picture;
use crate::cl::{COUNT, counted, overloaded, says};
use crate::p13::{self, H, MODEL, last, raw, respond};
use crate::rig::{R, of, request, words};

/// T-PC-36 (CO1): one number for each size.
#[test]
fn t36_each_size() {
    let rows = [
        ((1_920, 1_080), 2_691),
        ((1, 1), 1_120),
        ((100, 100), 1_120),
        ((1_120, 784), 1_120),
        ((1_121, 784), 1_148),
        ((2_560, 1_440), 4_784),
        ((2_576, 1_449), 4_784),
        ((1_932, 1_932), 4_761),
        ((2_212, 1_659), 4_740),
        ((1_080, 1_920), 2_691),
        ((8_192, 8_192), 4_784),
        ((2_576, 1), 1_120),
    ];
    for ((width, height), want) in rows {
        assert_eq!(picture_tokens(width, height), want, "{width}x{height}");
    }
}

/// A message with a line, these pictures of 1920x1080 and a text.
fn message(pictures: usize, bytes: usize) -> Message {
    let tail = "A".repeat(bytes);
    let picture = picture(PictureType::Png, (1_920, 1_080), &tail);
    let mut parts = vec![words("[pictures, added by the user]")];
    parts.extend(std::iter::repeat_n(picture, pictures));
    parts.push(words("What is on them?"));
    of(Role::User, parts)
}

fn text_alone(asking: &CallRequest) -> CallRequest {
    let mut text = asking.clone();
    for message in &mut text.messages {
        let is_text = |part: &Part| !matches!(part, Part::Picture { .. });
        message.parts.retain(is_text);
    }
    text
}

/// T-PC-37 (CO2): in every sum a picture counts its fixed number and its length counts nothing, the same on both providers.
#[test]
fn t37_every_sum() {
    for bytes in [0, 3_000_000] {
        for pictures in [0_u64, 1, 5] {
            let count = usize::try_from(pictures).expect("small");
            let (gemini, claude) = (H::new(Vec::new()), R::new([]));
            for (provider, asking) in [
                (
                    &gemini.provider as &dyn Provider,
                    p13::request(vec![message(count, bytes)]),
                ),
                (&claude.provider, request(vec![message(count, bytes)])),
            ] {
                let text = text_alone(&asking);
                let more = pictures * 2_691;
                let name = &asking.model;
                assert_eq!(
                    provider.estimate(&asking),
                    provider.estimate(&text) + more,
                    "{name}"
                );
                assert_eq!(
                    request_tokens(&asking),
                    request_tokens(&text) + more,
                    "{name}"
                );
                assert_eq!(
                    history_tokens(&asking),
                    history_tokens(&text) + more,
                    "{name}"
                );
            }
        }
    }
}

/// T-PC-37 (CO3): a count asks about the text alone and adds the fixed number; one that fails falls back to the estimate with it.
#[tokio::test(start_paused = true)]
async fn t37_counts() {
    let asking = request(vec![message(2, 500)]);
    let r = R::new([counted(70)]);
    assert_eq!(r.count(asking.clone()).await, Ok(70 + 2 * 2_691));
    let seen = r.cl.seen();
    assert_eq!(seen[0].path, COUNT);
    assert!(!seen[0].text().contains("image") && !seen[0].text().contains("AAAA"));
    assert!(seen[0].text().contains("What is on them?"));
    let r = R::new([overloaded()]);
    let estimate = r.provider.estimate(&asking);
    assert_eq!(r.count(asking).await, Ok(estimate));

    let asking = p13::request(vec![message(2, 500)]);
    let answer = json!({ "totalTokens": 70 }).to_string();
    let h = H::new(vec![raw(200, &[&answer])]);
    let count = h.provider.count(asking.clone()).await;
    assert_eq!(count, Ok(70 + 2 * 2_691));
    let sent = String::from_utf8(h.count_requests()[0].body.clone()).expect("text");
    assert!(
        !sent.contains("inlineData") && !sent.contains("AAAA"),
        "{sent}"
    );
    assert!(sent.contains("What is on them?"), "{sent}");
    let h = H::new(vec![raw(500, &["{}"])]);
    let estimate = h.provider.estimate(&asking);
    assert_eq!(h.provider.count(asking).await, Ok(estimate));
}

/// T-PC-37 (CO2, CO3): Gemini's tokens-a-minute check trips on the pictures' fixed numbers, and never on their length.
#[tokio::test(start_paused = true)]
async fn t37_tokens_a_minute() {
    let answer = json!({ "totalTokens": 100 }).to_string();
    let most = 100 + 3 * 2_691;
    for (limit, is_sent) in [(most, true), (most - 1, false)] {
        let script = vec![raw(200, &[&answer]), respond("synthetic-text-answer")];
        let h = H::with_tpm(script, &[(MODEL, limit)]);
        let (events, _) = h.run(p13::request(vec![message(3, 1_000)])).await;
        assert_eq!(h.count_requests().len(), 1);
        assert_eq!(h.stream_requests().len(), usize::from(is_sent), "{limit}");
        if !is_sent {
            let over = ProviderError::RequestTooLarge {
                limit: TooLargeLimit::AccountTokensPerMinute,
                input_tokens: most,
                max: limit,
            };
            assert_eq!(last(&events), &Event::Error(over));
        }
    }
    let h = H::with_tpm(vec![respond("synthetic-text-answer")], &[(MODEL, 30_000)]);
    h.run(p13::request(vec![message(3, 1_000_000)])).await;
    assert_eq!(h.count_requests().len(), 0);
    assert_eq!(h.stream_requests().len(), 1);
}

/// T-PC-31 (MG6): a request with pictures goes to Gemini up to 20,000,000 bytes and not one more; without pictures, and on Claude, that limit isn't there.
#[tokio::test(start_paused = true)]
async fn t31_gemini_takes_20_mb() {
    let length = async |asking: CallRequest| {
        let h = H::new(vec![respond("synthetic-text-answer")]);
        let (events, _) = h.run(asking).await;
        let sent = h.requests().first().map(|request| request.body.len());
        (sent, last(&events).clone())
    };
    let (small, _) = length(p13::request(vec![message(1, 0)])).await;
    let room = 20_000_000 - small.expect("sent");
    let (sent, _) = length(p13::request(vec![message(1, room)])).await;
    assert_eq!(sent, Some(20_000_000));
    let (sent, end) = length(p13::request(vec![message(1, room + 1)])).await;
    assert_eq!(sent, None);
    assert_eq!(end, Event::Error(ProviderError::ChatTooLong));

    let long = "x".repeat(20_000_001);
    let (sent, _) = length(p13::request(vec![p13::user(&long)])).await;
    assert!(sent.is_some_and(|sent| sent > 20_000_000));
    let r = R::new([says("fine")]);
    r.run(request(vec![message(1, 20_000_001)])).await;
    assert!(r.cl.seen()[0].body.len() > 20_000_000);
}

/// T-PC-33 (MG8, MG10): a model the tables don't name can't read pictures.
#[test]
fn t33_an_unknown_model() {
    let (gemini, claude) = (H::new(Vec::new()), R::new([]));
    for model in ["gemini-nobody-knows", "x"] {
        assert!(!gemini.provider.capabilities(model).images, "{model}");
    }
    assert!(!claude.provider.capabilities("claude-nobody-knows").images);
}
