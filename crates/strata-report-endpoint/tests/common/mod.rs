//! What the tests of the endpoint share: the files of the repository that they read.

// Each test file is a crate of its own and uses some of these functions, so the others look unused.
#![allow(dead_code)]

use std::path::Path;

// The readers of a TOML file of the tests of strata, so that the tests of the endpoint keep no copy.
#[path = "../../../../tests/common/toml.rs"]
pub mod toml;

// The reads of the headings and of a section of a page. So the tests of the endpoint and of strata
// read them in one way.
#[path = "../../../../tests/common/code_block.rs"]
pub mod code_block;

// The pages of the book that the tests of strata read too. So the packages keep one path of each
// page.
#[path = "../../../../tests/common/pages.rs"]
pub mod pages;

/// The text of the file `path`, which is relative to the directory of the package.
pub fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

/// The text that a line `name=text` of a script assigns, without the quotes. The name starts the
/// line. [`toml::toml_value`] reads an entry of a manifest.
pub fn assigned(file: &str, name: &str) -> String {
    file.lines()
        .find_map(|line| line.strip_prefix(&format!("{name}=")))
        .unwrap_or_else(|| panic!("the file has no line {name}=..."))
        .trim_matches(['"', '\''])
        .to_string()
}

/// The label of the weekly contract run, as its script assigns it.
pub fn contract_label() -> String {
    assigned(&read("../../examples/live/contract-report.sh"), "label")
}
