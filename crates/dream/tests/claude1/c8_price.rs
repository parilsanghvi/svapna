//! What dreams cost: the list, a night's price, and the usual night out of the user's own (T-C8-29, 30).

use svapna_dream::price::{PRICES, Price, Tokens};

use crate::cl::{OPUS, SONNET};

const fn standard(input: u64, output: u64) -> Tokens {
    Tokens {
        input,
        output,
        is_flex: false,
    }
}

const fn flex(input: u64, output: u64) -> Tokens {
    Tokens {
        is_flex: true,
        ..standard(input, output)
    }
}

fn price(model: &str) -> Price {
    let own = PRICES.into_iter().find(|price| price.model == model);
    own.expect("a model with a price")
}

/// A night that costs so many cents on Sonnet.
fn night(cents: u64) -> Vec<Tokens> {
    vec![standard(0, cents * 1_000)]
}

#[test]
fn c8_t29_the_list_of_prices() {
    let own: Vec<(&str, u32, u32, &str)> = PRICES
        .iter()
        .map(|price| (price.model, price.input, price.output, price.as_of))
        .collect();
    let wanted = [
        ("gemini-helium", 150, 750, "27 Dec 2026"),
        (SONNET, 200, 1_000, "31 Dec 2026"),
        (OPUS, 400, 2_000, "31 Dec 2026"),
    ];
    assert_eq!(
        own, wanted,
        "cents for a million tokens, as docs/versions.md"
    );
}

#[test]
fn c8_t29_the_most_a_night_can_cost() {
    for (model, tokens, cents) in [
        (SONNET, 150_000, 150),
        (OPUS, 150_000, 300),
        (SONNET, 5_000_000, 5_000),
        (OPUS, 1, 1),
        (SONNET, 0, 0),
    ] {
        let one = price(model).cents(&[standard(0, tokens)]);
        assert_eq!(one, cents, "{model}, {tokens}");
    }
}

#[test]
fn c8_t30_what_calls_cost() {
    let sonnet = price(SONNET);
    let helium = price("gemini-helium");
    for (what, own, calls, cents) in [
        ("nothing", sonnet, vec![], 0),
        ("in and out", sonnet, vec![standard(100_000, 50_000)], 70),
        ("flex is half", helium, vec![flex(200_000, 200_000)], 90),
        (
            "the same at the full price",
            helium,
            vec![standard(200_000, 200_000)],
            180,
        ),
        (
            "both tiers",
            helium,
            vec![standard(200_000, 0), flex(200_000, 0)],
            45,
        ),
        ("rounded up", sonnet, vec![standard(1, 0)], 1),
        ("rounded up once", sonnet, vec![standard(0, 1); 3], 1),
        (
            "too much for a number",
            sonnet,
            vec![standard(u64::MAX, u64::MAX)],
            u32::MAX,
        ),
    ] {
        assert_eq!(own.cents(&calls), cents, "{what}");
    }
}

#[test]
fn c8_t30_a_usual_night_out_of_the_users_own() {
    let sonnet = price(SONNET);
    let known = [80, 80];
    let rows: [(&str, &[u64], [u32; 2]); 8] = [
        ("none", &[], known),
        ("one", &[30], known),
        ("two", &[30, 40], known),
        ("three", &[30, 50, 40], [50, 50]),
        ("the dearest is the first", &[90, 10, 10], [90, 90]),
        (
            "ten: the last seven",
            &[99, 98, 97, 10, 20, 60, 30, 20, 10, 5],
            [60, 60],
        ),
        (
            "the seventh from the end",
            &[99, 70, 1, 1, 1, 1, 1, 1],
            [70, 70],
        ),
        ("at the limit", &[150, 150, 150], [150, 150]),
    ];
    for (what, nights, wanted) in rows {
        let nights: Vec<Vec<Tokens>> = nights.iter().map(|cents| night(*cents)).collect();
        assert_eq!(sonnet.usual_night(&nights), wanted, "{what}");
    }
}

/// The same nights are twice as dear on Opus, and before there are three each model has its own number.
#[test]
fn c8_t30_each_model_at_its_own_price() {
    let nights = vec![night(30); 3];
    assert_eq!(price(SONNET).usual_night(&nights), [30, 30]);
    assert_eq!(price(OPUS).usual_night(&nights), [60, 60]);
    assert_eq!(price(OPUS).usual_night(&[]), [160, 160]);
    assert_eq!(price("gemini-helium").usual_night(&[]), [22, 45]);
}
