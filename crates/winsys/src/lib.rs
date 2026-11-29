//! The one Windows crate, and the only crate allowed to hold `unsafe` code.
//! Stub until a later package.
#![allow(
    unsafe_code,
    reason = "winsys is the one crate that may use unsafe code (P1.0 M2)"
)]
