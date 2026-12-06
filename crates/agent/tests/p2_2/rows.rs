//! The `rows!` macro the P2.2 and P2.8 table tests share.

/// One `#[test]` per table row, so the harness runs the rows in parallel: `rows! { runner: test_name(args); ... }`.
macro_rules! rows {
    ($run:ident: $($test:ident($($arg:expr),* $(,)?);)+) => {
        $(
            #[test]
            fn $test() {
                $run($($arg),*);
            }
        )+
    };
}
