//! Two pairs of numbers that a float does not hold. The two numbers of a pair differ only after the
//! 17th significant digit, so the two have one float.
//!
//! The tests include this file from `tests/common/mod.rs`. The crate loads it once, in
//! `src/content/number.rs`, and its unit tests read it as `content::number::numbers`.

/// Two numbers of 42 digits that differ only in the last digit. An `f64` holds about 17
/// significant digits, so the two have one float.
pub const NUMBERS_OF_42_DIGITS: [&str; 2] = [
    "333333333333333333333333333333333333333333",
    "333333333333333333333333333333333333333334",
];

/// Two integers of 27 digits that differ only in the last digit. 128 bits hold each one and 64
/// bits do not, and the two have one float.
pub const INTEGERS_OF_27_DIGITS: [&str; 2] =
    ["123456789012345678901234567", "123456789012345678901234568"];
