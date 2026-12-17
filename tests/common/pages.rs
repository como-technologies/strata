//! The pages of the book that two packages read. Such a package is the tests or the unit tests of
//! strata, `xtask`, `strata-fuzz`, or `strata-report-endpoint`. A const names a page from
//! [`BOOK_FOLDER`]. Each package includes this file with `#[path]`, so the packages read one path
//! of each page. The file also gives the path of each output of the book, with [`output_file`].

/// The folder of the book, from the root of the repository. A const of a page, such as
/// [`LIVE_RUNS_PAGE`], names the page from this folder.
pub const BOOK_FOLDER: &str = "docs/src";

/// The path from the root of the repository of `page`, a page that a const names from
/// [`BOOK_FOLDER`]. `repo_file` and `page_section` of the tests read this form, and a list of the
/// files of the repository holds it.
pub fn book_file(page: &str) -> String {
    format!("{BOOK_FOLDER}/{page}")
}

/// The folder of the outputs that the pages of the book include, from the root of the repository.
/// `just docs-examples` writes each output in it.
pub const OUTPUT_FOLDER: &str = "docs/src/output";

/// The path from the root of the repository of the output `name` of the book, in
/// [`OUTPUT_FOLDER`]. The output `list` is the file `list.txt`, which a page includes.
pub fn output_file(name: &str) -> String {
    format!("{OUTPUT_FOLDER}/{name}.txt")
}

/// The page of the checks of each live script and of their results.
pub const LIVE_RUNS_PAGE: &str = "development/live-runs.md";

/// The page of the live example: what it builds, what it needs, and what to do when a check fails.
pub const LIVE_EXAMPLE_PAGE: &str = "development/live-example.md";

/// The page of the build, of the tests, and of the place of each module.
pub const BUILD_TEST_PAGE: &str = "development/build-test.md";

/// The page of the endpoint of the report.
pub const REPORT_ENDPOINT_PAGE: &str = "development/report-endpoint.md";

/// The page of the facts of Palette and of their checks.
pub const FACTS_PAGE: &str = "development/facts.md";

/// The page of the kinds of error of strata.
pub const ERRORS_PAGE: &str = "reference/errors.md";

/// The page of the requests that strata sends to Palette.
pub const PALETTE_API_PAGE: &str = "reference/palette-api.md";

/// The page of what strata can report.
pub const REPORT_REFERENCE_PAGE: &str = "reference/report.md";

/// The page "Questions for a record": one `jq` line for each question.
pub const RECORD_QUESTIONS_PAGE: &str = "reference/record-questions.md";
