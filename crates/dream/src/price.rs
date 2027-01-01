//! What the models that may dream cost, as data with a date (Claude C8 P5); a model that isn't here has no known price.

/// One model's list price and its usual night.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    /// The model.
    pub model: &'static str,
    /// US cents for a million tokens in.
    pub input: u32,
    /// US cents for a million tokens out.
    pub output: u32,
    /// What a busy night costs in cents, from the provider's golden run, until the user's own nights say it: at least and at most.
    pub usual: [u32; 2],
    /// The day of the price.
    pub as_of: &'static str,
}

/// The prices; the slow tier costs half where a provider sells one.
pub const PRICES: [Price; 3] = [
    Price {
        model: "gemini-helium",
        input: 150,
        output: 750,
        usual: [22, 45],
        as_of: "27 Dec 2026",
    },
    Price {
        model: "claude-sonnet-5-6",
        input: 200,
        output: 1_000,
        usual: [80, 80],
        as_of: "31 Dec 2026",
    },
    Price {
        model: "claude-opus-5-6",
        input: 400,
        output: 2_000,
        usual: [160, 160],
        as_of: "31 Dec 2026",
    },
];

/// What one call used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Tokens in.
    pub input: u64,
    /// Tokens out.
    pub output: u64,
    /// Whether it ran on the slow tier.
    pub is_flex: bool,
}

/// The nights a usual one is worked out from, and the fewest that say anything.
const NIGHTS: usize = 7;
const ENOUGH: usize = 3;

impl Price {
    /// What these calls cost at this price, in cents, rounded up.
    #[must_use]
    pub fn cents(&self, calls: &[Tokens]) -> u32 {
        let halves: u128 = calls
            .iter()
            .map(|call| {
                let input = u128::from(call.input) * u128::from(self.input);
                let output = u128::from(call.output) * u128::from(self.output);
                (input + output) * if call.is_flex { 1 } else { 2 }
            })
            .sum();
        u32::try_from(halves.div_ceil(2_000_000)).unwrap_or(u32::MAX)
    }

    /// The usual night at this price: the dearest of the user's last nights on its provider, oldest first, once there are enough (Claude C8 P6).
    #[must_use]
    pub fn usual_night(&self, nights: &[Vec<Tokens>]) -> [u32; 2] {
        if nights.len() < ENOUGH {
            return self.usual;
        }
        let last = &nights[nights.len().saturating_sub(NIGHTS)..];
        let dearest = last.iter().map(|night| self.cents(night)).max();
        dearest.map_or(self.usual, |cents| [cents, cents])
    }
}
