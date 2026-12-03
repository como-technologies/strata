//! The pages of the book that the tests of strata and the checks of `xtask` read. A const names a
//! page from `docs/src/`. `xtask` includes this file with `#[path]`, so the tests and the checks
//! read one path of each page.

/// The page of the checks of each live script and of their results.
pub const LIVE_RUNS_PAGE: &str = "development/live-runs.md";
