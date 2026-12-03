//! The files that a declaration reaches: where a line can name it in place of a copy of its value.

use std::collections::BTreeSet;

use super::Scope;
use super::source::dir_of;
use crate::files::{Lang, RUST_TESTS};

/// The directories of a Rust package that hold crates of their own, apart from the library, by
/// the layout of Cargo. The check reads each directory as one crate, as it reads [`RUST_TESTS`].
const OTHER_CRATES: [&str; 4] = [RUST_TESTS, "examples", "benches", "src/bin"];

/// The root file of the binary of a Rust package, by the layout of Cargo. The binary is a crate
/// of its own: the file and the modules that it declares.
pub const MAIN_FILE: &str = "src/main.rs";

/// The files that a declaration reaches. A directory has a `/` at its end, or is empty for the
/// root of the repository.
///
/// The value of a declaration of test code reaches only the test code of these files: `tests` is
/// true for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Each file under a directory of `parts`, and each file of `parts`, apart from the files under
    /// each directory of `apart`. It is a Rust crate or a module, without the packages inside it.
    Tree {
        parts: Vec<String>,
        apart: Vec<String>,
        tests: bool,
    },
    /// Each file under `dir`, apart from the files directly in each directory of `apart`. It is a Go
    /// module, without the packages that the package of the const imports.
    Module {
        dir: String,
        apart: BTreeSet<String>,
        tests: bool,
    },
    /// The files directly in `dir`: a Go package.
    Package { dir: String, tests: bool },
    /// The file `file` and each file under `dir`: a Rust module and its children.
    File {
        file: String,
        dir: String,
        tests: bool,
    },
}

impl Reach {
    /// True when the declaration reaches the file `path`. `test` is true for a place of test code.
    pub fn holds(&self, path: &str, test: bool) -> bool {
        let (tests, reaches) = match self {
            Reach::Tree {
                parts,
                apart,
                tests,
            } => (
                tests,
                parts.iter().any(|p| path.starts_with(p.as_str()))
                    && !apart.iter().any(|a| path.starts_with(a.as_str())),
            ),
            Reach::Module { dir, apart, tests } => (
                tests,
                path.starts_with(dir.as_str()) && !apart.contains(dir_of(path)),
            ),
            Reach::Package { dir, tests } => (tests, dir_of(path) == dir),
            Reach::File { file, dir, tests } => {
                (tests, path == file || path.starts_with(dir.as_str()))
            }
        };
        reaches && (test || !tests)
    }
}

/// A Rust package: its root, and each crate of it apart from its library.
#[derive(Debug, Default)]
pub struct RustPackage {
    /// The directory of its `Cargo.toml`, with a `/` at its end, or empty at the root.
    pub root: String,
    /// The files and the directories of each crate apart from the library. A directory has a `/`
    /// at its end.
    pub crates: Vec<Vec<String>>,
}

impl RustPackage {
    /// The package at `root`. `main_modules` names each module that the file [`MAIN_FILE`] of the
    /// package declares, or is `None` when the package has no such file.
    ///
    /// The integration tests, the examples, the benchmarks, and each binary are crates of their
    /// own. So they cannot name a `pub(crate)` item of the library.
    pub fn new(root: &str, main_modules: Option<&[String]>) -> RustPackage {
        let mut crates: Vec<Vec<String>> = OTHER_CRATES
            .iter()
            .map(|dir| vec![format!("{root}{dir}/")])
            .collect();
        if let Some(modules) = main_modules {
            let src = dir_of(MAIN_FILE);
            let extension = Lang::Rust.extension();
            let mut binary = vec![format!("{root}{MAIN_FILE}")];
            for module in modules {
                binary.push(format!("{root}{src}{module}.{extension}"));
                binary.push(format!("{root}{src}{module}/"));
            }
            crates.push(binary);
        }
        RustPackage {
            root: root.to_string(),
            crates,
        }
    }

    /// The crate of the file `path`: the files and the directories of a crate apart from the
    /// library, or `None` for a file of the library.
    fn crate_of(&self, path: &str) -> Option<&[String]> {
        self.crates
            .iter()
            .find(|parts| parts.iter().any(|p| path.starts_with(p.as_str())))
            .map(Vec::as_slice)
    }
}

/// The reach of a Rust declaration of the file `path` in `package`, with the scope `scope`.
/// `roots` are the roots of each package of the repository, and `test` is true for a declaration
/// of test code.
///
/// A module file `mod.rs`, `lib.rs`, or `main.rs` holds the module of its directory. Another file
/// `name.rs` holds the module `name`, whose children are under `name/`.
///
/// A declaration reaches no file outside its crate. A `pub` item of the library also reaches each
/// other crate of its package, because they can name it.
pub fn rust_reach(
    path: &str,
    package: &RustPackage,
    roots: &[String],
    scope: Scope,
    test: bool,
) -> Reach {
    let root = package.root.as_str();
    let dir = dir_of(path);
    let module_file = ["mod.rs", "lib.rs", "main.rs"]
        .iter()
        .any(|name| path.strip_prefix(dir) == Some(name));
    let own = package.crate_of(path);
    // the files of the crate under the directory `under`, and the crates that the library does
    // not reach
    let tree = |under: &str, others: bool| {
        let parts: Vec<String> = match own {
            Some(parts) => parts
                .iter()
                .filter_map(|part| {
                    if part.starts_with(under) {
                        Some(part.clone())
                    } else {
                        under.starts_with(part.as_str()).then(|| under.to_string())
                    }
                })
                .collect(),
            None => vec![under.to_string()],
        };
        let others = (own.is_none() && others).then(|| package.crates.iter().flatten().cloned());
        let nested = roots.iter().filter(|other| {
            other.as_str() != root
                && parts
                    .iter()
                    .any(|p| other.len() > p.len() && other.starts_with(p.as_str()))
        });
        Reach::Tree {
            apart: nested
                .cloned()
                .chain(others.into_iter().flatten())
                .collect(),
            parts,
            tests: test,
        }
    };
    match scope {
        Scope::Package => tree(root, false),
        Scope::Crate => tree(root, true),
        Scope::Module if module_file => tree(dir, true),
        Scope::Module => Reach::File {
            file: path.to_string(),
            dir: format!(
                "{}/",
                path.trim_end_matches(&format!(".{}", Lang::Rust.extension()))
            ),
            tests: test,
        },
        Scope::Parent if module_file => tree(dir_of(dir.trim_end_matches('/')), true),
        Scope::Parent => tree(dir, true),
    }
}
