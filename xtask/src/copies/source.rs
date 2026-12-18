//! The read of the tree of a commit. It reads each Rust and Go file with its literals and its
//! functions, and each value that a declaration holds.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

use super::chars::Chars;
use super::go::GoFile;
use super::place::{Context, Literal, Roles, literals, role_of};
use super::reach::{MAIN_FILE, Reach, RustPackage, rust_reach};
use super::rust::{Declared, RustFile};
use super::token::Token;
use super::{Func, Holder, Kind, go, rust};
use crate::files::{Lang, TestLines, is_go_test, is_rust_test_file, under};
use crate::git_diff::{git, git_bytes};

/// The directory of the helpers that the integration tests of a Rust package share.
pub(super) const SHARED_TESTS: &str = "tests/common";

/// A Rust or Go file of the tree, as the check reads it.
#[derive(Debug)]
pub struct Source {
    pub path: String,
    pub lang: Lang,
    /// The root of its package tree: the directory of its `Cargo.toml` or of its `go.mod`. The
    /// directory has a `/` at its end, or is empty for the root of the repository.
    pub root: String,
    /// The lines of each part that is test code.
    pub tests: TestLines,
    /// True for test code that the tests of other files share: a Go package that only tests
    /// import, or a file of `tests/common/`.
    pub shared: bool,
    pub literals: Vec<Literal>,
    pub funcs: Vec<Func>,
    /// The sets of characters of a Rust file, and its other character literals.
    pub chars: Chars,
}

/// The files of the tree of a commit, and each value that a declaration of the tree holds.
#[derive(Debug, Default)]
pub struct Tree {
    pub files: Vec<Source>,
    pub holders: Vec<Holder>,
}

/// A file that the read parsed, before the walk of its literals.
enum Parsed {
    Rust(RustFile, Vec<Token>),
    Go(GoFile),
}

/// Read each Rust and Go file of the tree of the commit `head`.
///
/// The error names a file of the tree whose name is not UTF-8, as `just comment-words` does.
pub fn read_tree(repo: &Path, head: &str) -> Result<Tree, String> {
    let listing = git_bytes(repo, &["ls-tree", "-r", "-z", "--name-only", head])?;
    let paths = tree_paths(&listing)?;
    let tracked = Tracked::of(&paths);
    let mut roots: BTreeMap<Lang, Vec<String>> = BTreeMap::new();
    for path in &paths {
        for lang in Lang::ALL {
            if let Some(dir) = path
                .strip_suffix(lang.root_file())
                .filter(|d| d.is_empty() || d.ends_with('/'))
            {
                roots.entry(lang).or_default().push(dir.to_string());
            }
        }
    }
    let mut parsed = Vec::new();
    let sources: Vec<&str> = paths
        .into_iter()
        .filter(|p| Lang::of(p).is_some())
        .collect();
    for (path, text) in archive(repo, head, &sources)? {
        let Some(lang) = Lang::of(&path) else {
            continue;
        };
        let Some(root) = root_of(&path, roots_of(&roots, lang)) else {
            continue;
        };
        let file = match lang {
            Lang::Rust => {
                rust::read(&text).and_then(|file| Ok(Parsed::Rust(file, rust::tokens(&text)?)))
            }
            Lang::Go => go::read(&text).map(Parsed::Go),
        }
        .map_err(|e| format!("{path}: {e}"))?;
        parsed.push((path, root, file));
    }
    let modules = go_modules(repo, head, roots_of(&roots, Lang::Go))?;
    Ok(build(parsed, &roots, &modules, &tracked))
}

/// The names of `listing`, the output of `git ls-tree -z`. The check reads a Rust or a Go file, and
/// the file at the root of a package tree. Another file with a name that is not UTF-8 is out.
///
/// The error names a file that the check reads and whose name is not UTF-8.
pub fn tree_paths(listing: &[u8]) -> Result<Vec<&str>, String> {
    let mut paths = Vec::new();
    for name in listing
        .split(|b| *b == b'\0')
        .filter(|name| !name.is_empty())
    {
        match std::str::from_utf8(name) {
            Ok(path) => paths.push(path),
            Err(_) if !is_read(&String::from_utf8_lossy(name)) => {}
            Err(_) => {
                return Err(format!(
                    "git ls-tree: the file name {} is not UTF-8",
                    name.escape_ascii()
                ));
            }
        }
    }
    Ok(paths)
}

/// True for the name of a file that the check reads. It is a Rust or a Go file, or the file at
/// the root of a package tree.
fn is_read(path: &str) -> bool {
    Lang::of(path).is_some()
        || Lang::ALL
            .iter()
            .any(|lang| path.ends_with(lang.root_file()))
}

/// The path and the text of each file of `paths` in the tree of `head`.
fn archive(repo: &Path, head: &str, paths: &[&str]) -> Result<Vec<(String, String)>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    // a path is a path, and no pattern of git
    let mut args = vec!["--literal-pathspecs", "archive", "--format=tar", head, "--"];
    args.extend(paths);
    let bytes = git_bytes(repo, &args)?;
    let archive_error = |e: std::io::Error| format!("git archive: {e}");
    let mut out = Vec::new();
    let mut tar = tar::Archive::new(bytes.as_slice());
    for entry in tar.entries().map_err(archive_error)? {
        let mut entry = entry.map_err(archive_error)?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(archive_error)?
            .to_string_lossy()
            .into_owned();
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .map_err(|e| format!("{path}: {e}"))?;
        out.push((path, text));
    }
    Ok(out)
}

/// The roots of the package trees of `lang`. A language with no tree has none.
fn roots_of(roots: &BTreeMap<Lang, Vec<String>>, lang: Lang) -> &[String] {
    roots.get(&lang).map_or(&[], Vec::as_slice)
}

/// The deepest root of `roots` that holds `path`.
fn root_of(path: &str, roots: &[String]) -> Option<String> {
    roots
        .iter()
        .filter(|root| path.starts_with(root.as_str()))
        .max_by_key(|root| root.len())
        .cloned()
}

/// The path of the module of each `go.mod`, by the root of the module.
fn go_modules(
    repo: &Path,
    head: &str,
    roots: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for root in roots {
        let text = git(
            repo,
            &["show", &format!("{head}:{root}{}", Lang::Go.root_file())],
        )?;
        if let Some(module) = text.lines().find_map(|line| line.strip_prefix("module ")) {
            out.insert(root.clone(), module.trim().to_string());
        }
    }
    Ok(out)
}

/// The directory of a path, with a `/` at its end, or empty at the root.
pub fn dir_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..=at])
}

/// The path from the root of the repository of `relative`, a path from the directory `dir`. A
/// `..` goes up one directory. A path that goes above the root gives `None`.
fn joined(dir: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Each file and each folder of the tree of a commit, from the root of the repository.
#[derive(Debug)]
pub struct Tracked(BTreeSet<String>);

impl Tracked {
    /// The files of `paths`, and each folder that holds one of them.
    pub fn of(paths: &[&str]) -> Tracked {
        let mut out = BTreeSet::new();
        for path in paths {
            out.insert(path.to_string());
            let mut folder = *path;
            // a folder that is already in the set holds its own folders too
            while let Some(at) = folder.rfind('/') {
                folder = &folder[..at];
                if !out.insert(folder.to_string()) {
                    break;
                }
            }
        }
        Tracked(out)
    }

    /// True when `path` is a file or a folder of the tree. A folder can have a `/` at its end.
    pub fn holds(&self, path: &str) -> bool {
        self.0.contains(path.strip_suffix('/').unwrap_or(path))
    }
}

/// The Go packages of the tree: what each one imports, and whether only tests import it.
#[derive(Default)]
struct GoPackages {
    /// The directories of the packages that each package imports, through its other files than
    /// its tests, at any depth.
    imports: BTreeMap<String, BTreeSet<String>>,
    /// The packages that only test files import.
    test_only: BTreeSet<String>,
    /// The packages `main`, which no package can import.
    main: BTreeSet<String>,
    /// The fields of each struct type, by the directory of its package.
    structs: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

/// Read the Go packages of `parsed`: what each one imports, and the packages that only tests
/// import. It also reads the packages `main` and the fields of each struct type. `modules` gives
/// the path of each module.
fn go_packages(
    parsed: &[(String, String, Parsed)],
    modules: &BTreeMap<String, String>,
) -> GoPackages {
    let mut packages = GoPackages::default();
    let mut direct: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut importers: BTreeMap<String, BTreeSet<bool>> = BTreeMap::new();
    for (path, root, file) in parsed {
        let Parsed::Go(file) = file else { continue };
        let dir = dir_of(path).to_string();
        let test = is_go_test(path);
        if file.package == "main" {
            packages.main.insert(dir.clone());
        }
        let structs = packages.structs.entry(dir.clone()).or_default();
        structs.extend(file.structs.iter().cloned());
        for import in &file.imports {
            let Some(module) = modules.get(root) else {
                continue;
            };
            // an import of the module is its path, or its path and a `/`
            let Some(rest) = import
                .strip_prefix(module.as_str())
                .filter(|rest| rest.is_empty() || rest.starts_with('/'))
            else {
                continue;
            };
            let target = match rest.trim_start_matches('/') {
                "" => root.clone(),
                package => format!("{root}{package}/"),
            };
            importers.entry(target.clone()).or_default().insert(test);
            if !test {
                direct.entry(dir.clone()).or_default().insert(target);
            }
        }
    }
    packages.test_only = importers
        .into_iter()
        .filter(|(_, tests)| !tests.contains(&false))
        .map(|(dir, _)| dir)
        .collect();
    for dir in direct.keys() {
        let mut seen = BTreeSet::new();
        let mut next: Vec<&String> = direct[dir].iter().collect();
        while let Some(target) = next.pop() {
            if seen.insert(target.clone()) {
                next.extend(direct.get(target).into_iter().flatten());
            }
        }
        packages.imports.insert(dir.clone(), seen);
    }
    packages
}

/// The class of each argument of a function of a tree that holds a label or a word, by the name
/// of the function. A Go variable that names a function takes the classes of that function.
fn roles_of(funcs: &[&Func], aliases: &[(String, String)]) -> Roles {
    let mut out = Roles::new();
    for func in funcs {
        for (at, param) in func.params.iter().enumerate() {
            if let Some(class) = role_of(param) {
                out.entry(func.name.clone()).or_default().insert(at, class);
            }
        }
    }
    for (alias, target) in aliases {
        if let Some(classes) = out.get(target).cloned() {
            out.entry(alias.clone()).or_default().extend(classes);
        }
    }
    out
}

/// The parts of a Rust file that are test code. A file that holds only tests is test code from
/// start to end. Another file has its items for the tests.
fn rust_tests(path: &str, file: &RustFile) -> TestLines {
    if is_rust_test_file(path) {
        TestLines::whole()
    } else {
        file.tests.clone()
    }
}

/// Build the tree from the parsed files: the holders of each file, then the literals of each
/// file with the roles of its tree. `tracked` gives each path of the tree.
fn build(
    parsed: Vec<(String, String, Parsed)>,
    roots: &BTreeMap<Lang, Vec<String>>,
    modules: &BTreeMap<String, String>,
    tracked: &Tracked,
) -> Tree {
    let packages = go_packages(&parsed, modules);
    let rust_roots = roots_of(roots, Lang::Rust);
    let crates = rust_packages(&parsed, rust_roots);
    let mut tree = Tree::default();
    for (path, root, file) in &parsed {
        match file {
            Parsed::Rust(file, _) => {
                tree.holders
                    .extend(rust_holders(path, &crates[root], rust_roots, file, tracked))
            }
            Parsed::Go(file) => tree.holders.extend(go_holders(path, root, file, &packages)),
        }
    }
    let roles = tree_roles(&parsed);
    let walked: Vec<_> = parsed
        .iter()
        .map(|(path, root, file)| walk(path, root, file, &packages, &roles))
        .collect();
    for ((path, root, mut file), (tests, literals)) in parsed.into_iter().zip(walked) {
        let chars = match &mut file {
            Parsed::Rust(file, tokens) => Chars::of(std::mem::take(&mut file.sets), tokens),
            Parsed::Go(_) => Chars::default(),
        };
        let (lang, funcs, shared) = match file {
            Parsed::Rust(file, _) => (Lang::Rust, file.funcs, under(&path, SHARED_TESTS)),
            Parsed::Go(file) => {
                let shared = packages.test_only.contains(dir_of(&path));
                (Lang::Go, file.funcs, shared)
            }
        };
        tree.files.push(Source {
            path,
            lang,
            root,
            tests,
            shared,
            literals,
            funcs,
            chars,
        });
    }
    tree
}

/// The roles of the parameters of each package tree, by the language and the root of the tree:
/// see [`roles_of`].
///
/// A Rust file that includes a file of another tree with `#[path]` calls its functions. So their
/// roles join the tree of the file. An example is `set` of `tests/common/closed_set.rs`, which the
/// tests of the closed sets of `strata-preflight` call.
fn tree_roles(parsed: &[(String, String, Parsed)]) -> BTreeMap<(Lang, &str), Roles> {
    let rust_files: BTreeMap<&str, &RustFile> = parsed
        .iter()
        .filter_map(|(path, _, file)| match file {
            Parsed::Rust(file, _) => Some((path.as_str(), file)),
            Parsed::Go(_) => None,
        })
        .collect();
    let mut funcs: BTreeMap<(Lang, &str), Vec<&Func>> = BTreeMap::new();
    let mut aliases: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
    for (path, root, file) in parsed {
        match file {
            Parsed::Rust(file, _) => {
                let included = file
                    .included
                    .iter()
                    .filter_map(|relative| joined(dir_of(path), relative))
                    .filter_map(|target| rust_files.get(target.as_str()));
                let tree = funcs.entry((Lang::Rust, root)).or_default();
                tree.extend(&file.funcs);
                for other in included {
                    tree.extend(&other.funcs);
                }
            }
            Parsed::Go(file) => {
                funcs
                    .entry((Lang::Go, root))
                    .or_default()
                    .extend(&file.funcs);
                aliases
                    .entry(root)
                    .or_default()
                    .extend(file.aliases.iter().cloned());
            }
        }
    }
    funcs
        .iter()
        .map(|(key, funcs)| {
            let aliases = aliases.get(key.1).map_or(&[][..], Vec::as_slice);
            (*key, roles_of(funcs, aliases))
        })
        .collect()
}

/// The test code of a parsed file, and its literals with the class of each place.
fn walk(
    path: &str,
    root: &str,
    file: &Parsed,
    packages: &GoPackages,
    roles: &BTreeMap<(Lang, &str), Roles>,
) -> (TestLines, Vec<Literal>) {
    let (lang, tests, tokens) = match file {
        Parsed::Rust(file, tokens) => (Lang::Rust, rust_tests(path, file), tokens),
        Parsed::Go(file) => (Lang::Go, go_tests(path, packages), &file.code),
    };
    let (no_roles, no_structs) = (BTreeMap::new(), BTreeMap::new());
    let context = Context {
        lang,
        roles: roles.get(&(lang, root)).unwrap_or(&no_roles),
        structs: packages.structs.get(dir_of(path)).unwrap_or(&no_structs),
        tests: &tests,
    };
    let literals = literals(tokens, &context);
    (tests, literals)
}

/// The Rust package of each root of `roots`, by its root, with the modules that its file
/// [`MAIN_FILE`] declares in `parsed`.
fn rust_packages(
    parsed: &[(String, String, Parsed)],
    roots: &[String],
) -> BTreeMap<String, RustPackage> {
    roots
        .iter()
        .map(|root| {
            let main = format!("{root}{MAIN_FILE}");
            let modules = parsed.iter().find_map(|(path, _, file)| match file {
                Parsed::Rust(file, _) if *path == main => Some(file.modules.as_slice()),
                _ => None,
            });
            (root.clone(), RustPackage::new(root, modules))
        })
        .collect()
}

/// The holders of the values of a Rust file of `package`, with the reach of each one.
///
/// A string of a list that names a path of `tracked` is a [`Kind::RepoPath`]: it owns no value. A
/// string const of a path owns its value: it is the one name of the path in the code.
fn rust_holders(
    path: &str,
    package: &RustPackage,
    roots: &[String],
    file: &RustFile,
    tracked: &Tracked,
) -> Vec<Holder> {
    let tests = rust_tests(path, file);
    file.values
        .iter()
        .map(|value| Holder {
            name: value.name.clone(),
            value: value.value.clone(),
            path: path.to_string(),
            line: value.line,
            kind: match value.declared {
                Declared::Set => Kind::Text(rust::set_of(&value.name).to_string()),
                Declared::List if tracked.holds(&value.value) => Kind::RepoPath,
                Declared::Const | Declared::List => Kind::Const,
            },
            lang: Lang::Rust,
            reach: rust_reach(path, package, roots, value.scope, tests.holds(value.line)),
        })
        .collect()
}

/// The test code of a Go file: a file `_test.go`, or each file of a package that only tests
/// import.
fn go_tests(path: &str, packages: &GoPackages) -> TestLines {
    if is_go_test(path) || packages.test_only.contains(dir_of(path)) {
        TestLines::whole()
    } else {
        TestLines::default()
    }
}

/// The reach of a Go declaration of the file `path` in the module at `root`. `exported` is true
/// for a name with a capital letter.
///
/// An exported name of a package that is not `main` reaches the module, apart from the packages
/// that its package imports: they cannot import it. The value of a test file or of a package that
/// only tests import reaches only test code.
fn go_reach(path: &str, root: &str, exported: bool, packages: &GoPackages) -> Reach {
    let dir = dir_of(path);
    let test_file = is_go_test(path);
    let tests = test_file || packages.test_only.contains(dir);
    if exported && !test_file && !packages.main.contains(dir) {
        Reach::Module {
            dir: root.to_string(),
            // a package that imports no package of the module has no such package
            apart: packages.imports.get(dir).cloned().unwrap_or_default(),
            tests,
        }
    } else {
        Reach::Package {
            dir: dir.to_string(),
            tests,
        }
    }
}

/// The holders of the consts and of the tables of a Go file, with the reach of each one.
fn go_holders(path: &str, root: &str, file: &GoFile, packages: &GoPackages) -> Vec<Holder> {
    let qualified = |name: &str| match name.contains('.') {
        true => name.to_string(),
        false => format!("{}.{name}", file.package),
    };
    let consts = file.consts.iter().map(|c| (c, false));
    let tables = file.tables.iter().map(|c| (c, true));
    consts
        .chain(tables)
        .map(|(c, table)| Holder {
            name: qualified(&c.name),
            value: c.value.clone(),
            path: path.to_string(),
            line: c.line,
            kind: match (&c.typ, table) {
                (Some(typ), true) => Kind::Text(qualified(typ)),
                (Some(typ), false) => Kind::Typed(qualified(typ)),
                (None, _) => Kind::Const,
            },
            lang: Lang::Go,
            reach: go_reach(path, root, go::exported(&c.name), packages),
        })
        .collect()
}
