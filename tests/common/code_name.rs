//! The characters of a name of code.
//!
//! `tests/common/mod.rs` re-exports this file for the tests of strata. The check `xtask copies`
//! includes it with `#[path]`, and reads a name of Go and a word of a value with it. So the tests
//! and the check read a name in one way.

/// True for a character of a name of code, such as `take_array` or `own_registries`: a letter, a
/// digit, or `_`.
pub fn name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
