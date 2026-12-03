//! A git repository of a test, in a temporary directory. It goes when the test ends.

use std::path::Path;

use crate::git::{commit_all, git, init_repo, stage_all};

/// A git repository of a test, on the branch `main`.
pub struct Repo {
    dir: tempfile::TempDir,
}

impl Repo {
    /// A repository with no commit.
    pub fn new() -> Repo {
        let repo = Repo {
            dir: tempfile::tempdir().unwrap(),
        };
        init_repo(repo.path());
        repo
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Write `text` to the file `path` of the work tree, and make its directories.
    pub fn write(&self, path: &str, text: &str) {
        let file = self.path().join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// Make the branch `name` at the commit of the work tree, and go to it.
    pub fn branch(&self, name: &str) {
        git(self.path(), &["checkout", "--quiet", "-b", name]);
    }

    /// Go to the branch `name`.
    pub fn to(&self, name: &str) {
        git(self.path(), &["checkout", "--quiet", name]);
    }

    /// Stage each file of the work tree.
    pub fn stage(&self) {
        stage_all(self.path());
    }

    /// Stage each file of the work tree, and commit it. A commit with no file is the empty base of
    /// a test.
    pub fn commit(&self, message: &str) {
        commit_all(self.path(), message);
    }
}
