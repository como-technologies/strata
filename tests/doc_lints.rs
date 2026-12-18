//! The four clippy lints that keep the rules of "Comments" in `docs/src/development/code.md`.
//!
//! `just lint` runs clippy with `-D warnings`, so a lint that is on fails the run on a comment
//! that breaks it. These tests make sure that the lints stay active for each package, and that no
//! file disables one.

use std::path::Path;

use crate::common::{repo_file, toml_table, walk};

/// The lints, by their names in the table `[lints.clippy]`.
const DOC_LINTS: [&str; 4] = [
    "missing_errors_doc",
    "missing_panics_doc",
    "too_long_first_doc_paragraph",
    "doc_markdown",
];

/// The manifest of each package that has public documentation.
const MANIFESTS: [&str; 4] = [
    "Cargo.toml",
    "crates/strata-preflight/Cargo.toml",
    "crates/strata-tui/Cargo.toml",
    "crates/strata-report-endpoint/Cargo.toml",
];

/// The lines of the table `[lints.clippy]` of the manifest `manifest`, in the root of the repository.
fn clippy_lints(manifest: &str) -> Vec<String> {
    toml_table(&repo_file(manifest), "[lints.clippy]")
        .into_iter()
        .map(|line| line.trim().to_string())
        .collect()
}

#[test]
fn the_manifest_of_each_package_denies_the_four_doc_lints() {
    for manifest in MANIFESTS {
        let lines = clippy_lints(manifest);
        for lint in DOC_LINTS {
            let denied = format!("{lint} = \"deny\"");
            assert!(
                lines.contains(&denied),
                "{manifest}: [lints.clippy] must hold `{denied}`, and it holds {lines:?}"
            );
        }
    }
}

/// The folders of the source files and of the tests of each package of [`MANIFESTS`].
const SOURCE_FOLDERS: [&str; 8] = [
    "src",
    "tests",
    "crates/strata-preflight/src",
    "crates/strata-preflight/tests",
    "crates/strata-tui/src",
    "crates/strata-tui/tests",
    "crates/strata-report-endpoint/src",
    "crates/strata-report-endpoint/tests",
];

#[test]
fn no_source_file_turns_off_one_of_the_four_doc_lints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let own = root.join("tests/doc_lints.rs");
    let mut found = Vec::new();
    for dir in SOURCE_FOLDERS {
        for file in walk(&root.join(dir)) {
            if file == own || file.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for (n, line) in text.lines().enumerate() {
                if DOC_LINTS
                    .iter()
                    .any(|lint| line.contains(&format!("clippy::{lint}")))
                {
                    found.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "fix the comment, and do not turn off the lint:\n{}",
        found.join("\n")
    );
}
