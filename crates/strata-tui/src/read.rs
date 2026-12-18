//! The reads of a session. Each one runs a command of strata through the library. It gives the
//! document that the `--json` of the command prints.
//!
//! A read gives the arguments of its command with its document. So a person, a test, and the live
//! script run the same command and compare the two documents.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use strata::api::{self, HttpApi, Palette, Retry};
use strata::closed_set::ClosedSet;
use strata::config::Config;
use strata::error::Result;
use strata::ops::{
    self, BehindOptions, ListKind, ListOptions, SameReleaseOptions, SnapshotOptions, VerifyOptions,
};
use strata::reference::Ref;
use strata::render::{JsonRenderer, Renderer};
use strata::term::progress::Progress;
use strata::timestamp::now_utc;

use crate::failure::Failure;

/// A read of Palette that a screen holds: one command of strata, or one for each other record.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Read {
    /// `verify GLOB --summary`: the answer for each record of the glob. The screen `:records`.
    Records,
    /// `verify RECORD --who --summary`: who changed the version of one record.
    Who(String),
    /// `behind RECORD`: the newer versions of the packs and of the profile of one record.
    Behind(String),
    /// `same-release RECORD OTHER` for each other record of the glob: the records that are one
    /// release with it.
    SameRelease(String),
    /// `list profiles --detail`: each profile version in the scope, with its packs and the registry
    /// of each pack. The screen `:profiles`.
    Profiles,
    /// `behind GLOB`: the newer versions of each profile version that the records of the glob hold.
    /// A row of `:profiles` shows the part of its version.
    BehindAll,
    /// `consumers UID`: what uses the profile version of the uid.
    Consumers(String),
}

/// The document of one command of strata, and the arguments of `strata` that print it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    /// The arguments, such as `verify`, the glob, `--summary`, and `--json`.
    pub args: Vec<String>,
    /// The document, as `--json` prints it.
    pub document: Value,
}

/// What a read gives: the document of each of its commands, or the failure.
pub type Answer = std::result::Result<Vec<Document>, Failure>;

/// The scope and the records of a session: what each read of the session reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The pattern of the record files, such as `releases/**/*.json`.
    pub records: String,
    /// `--project`: the uid of the project. An empty text is tenant scope.
    pub project: Option<String>,
    /// `--project-name`: the name of the project.
    pub project_name: Option<String>,
}

impl Settings {
    /// The flags of the scope, as each command of the session takes them.
    fn scope_args(&self) -> Vec<String> {
        match (&self.project, &self.project_name) {
            (Some(uid), _) => vec!["--project".to_string(), uid.clone()],
            (None, Some(name)) => vec!["--project-name".to_string(), name.clone()],
            (None, None) => Vec::new(),
        }
    }

    /// The arguments of one command: `head`, the flags of the scope, and `--json`.
    fn args(&self, head: &[&str]) -> Vec<String> {
        let mut args: Vec<String> = head.iter().map(|a| (*a).to_string()).collect();
        args.extend(self.scope_args());
        args.push("--json".to_string());
        args
    }

    /// The record files of the glob, in the order that `verify` reads them.
    ///
    /// # Errors
    ///
    /// The errors of [`ops::expand_records`], such as a pattern that matches no file.
    pub fn paths(&self) -> Result<Vec<PathBuf>> {
        ops::expand_records(std::slice::from_ref(&self.records))
    }
}

/// The reads of one session, as the commands of strata make them. It keeps the uid of the project
/// of `--project-name` after the first read that finds it.
pub struct Reader {
    settings: Settings,
    project: Option<Option<String>>,
}

impl Reader {
    /// A reader of `settings`. It reads nothing before [`Reader::read`].
    pub fn new(settings: Settings) -> Reader {
        Reader {
            settings,
            project: None,
        }
    }

    /// Run `read`, as its command runs, and give its documents. A read writes no progress note,
    /// because the UI holds the terminal.
    ///
    /// # Errors
    ///
    /// The failure of the command: an error of the glob, of a record, or of a request, with the
    /// error code of Palette.
    pub fn read(&mut self, read: &Read) -> Answer {
        let answer = match read {
            Read::Records => self.verify(&self.settings.records.clone(), false),
            Read::Who(path) => self.verify(path, true),
            Read::Behind(path) => self.behind(path),
            Read::SameRelease(path) => self.same_release(path),
            Read::Profiles => self.profiles(),
            Read::BehindAll => self.behind(&self.settings.records.clone()),
            Read::Consumers(uid) => self.consumers(uid),
        };
        answer.map_err(|e| Failure::of_error(&e))
    }

    /// The project of the flags: `--project`, or the uid of `--project-name`, as `strata` finds
    /// it before its first read.
    fn project(&mut self) -> Result<Option<String>> {
        if let Some(found) = &self.project {
            return Ok(found.clone());
        }
        let found = match &self.settings.project_name {
            Some(name) if self.settings.project.is_none() => Some(api::project_uid_named(
                &Config::from_env()?,
                name,
                Progress::silent(),
            )?),
            _ => self.settings.project.clone(),
        };
        self.project = Some(found.clone());
        Ok(found)
    }

    /// `verify PATTERN --summary`, with `--who` when `who` is true.
    fn verify(&mut self, pattern: &str, who: bool) -> Result<Vec<Document>> {
        let paths = ops::expand_records(&[pattern.to_string()])?;
        let project = self.project()?;
        let options = VerifyOptions {
            who,
            ..VerifyOptions::default()
        };
        let summary = ops::verify_many(
            &paths,
            project.as_deref(),
            connect,
            &now_utc(),
            &options,
            &Progress::silent(),
        );
        let head: &[&str] = if who {
            &["verify", pattern, "--who", "--summary"]
        } else {
            &["verify", pattern, "--summary"]
        };
        let text = JsonRenderer { compact: false }.render_verify_summary(&summary)?;
        Ok(vec![document(self.settings.args(head), &text)?])
    }

    /// `behind PATH`, with the impact of each move.
    fn behind(&mut self, path: &str) -> Result<Vec<Document>> {
        let paths = ops::expand_records(&[path.to_string()])?;
        let project = self.project()?;
        let report = ops::behind(
            &paths,
            &BehindOptions {
                impact: true,
                ..BehindOptions::default()
            },
            |scope| connect(scope.or(project.as_deref())),
            &now_utc(),
            &Progress::silent(),
        )?;
        let text = JsonRenderer { compact: false }.render_behind(&report, false)?;
        Ok(vec![document(
            self.settings.args(&["behind", path]),
            &text,
        )?])
    }

    /// `list profiles --detail`. The flag sets two options: the packs of each profile version, and
    /// the profiles of each cluster. So both options are on.
    fn profiles(&mut self) -> Result<Vec<Document>> {
        let options = ListOptions {
            kinds: vec![ListKind::Profiles],
            project: self.project()?,
            packs: true,
            applied: true,
            ..ListOptions::default()
        };
        let listing = ops::list(&options, connect, &now_utc(), &Progress::silent())?;
        let text = JsonRenderer { compact: false }.render_list(&listing)?;
        let head = ["list", ListKind::Profiles.as_str(), "--detail"];
        Ok(vec![document(self.settings.args(&head), &text)?])
    }

    /// `consumers UID`. A uid names one version, and a name with a version can name two: one of
    /// the project, and one of the tenant.
    fn consumers(&mut self, uid: &str) -> Result<Vec<Document>> {
        let project = self.project()?;
        let report = ops::consumers(
            &Ref::parse(uid),
            |scope| connect(scope.or(project.as_deref())),
            &now_utc(),
            &Progress::silent(),
        )?;
        let text = JsonRenderer { compact: false }.render_consumers(&report)?;
        Ok(vec![document(
            self.settings.args(&["consumers", uid]),
            &text,
        )?])
    }

    /// `same-release PATH OTHER` for each other record of the glob, in the order of the glob.
    fn same_release(&mut self, path: &str) -> Result<Vec<Document>> {
        let project = self.project()?;
        let now = now_utc();
        let mine = record(path, &now)?;
        let mut documents = Vec::new();
        for other in self.settings.paths()? {
            let other = other.display().to_string();
            if other == path {
                continue;
            }
            let records = [
                (path.to_string(), mine.clone()),
                (other.clone(), record(&other, &now)?),
            ];
            let chain = ops::same_release_with(
                &records,
                SameReleaseOptions::default(),
                |scope| connect(scope.or(project.as_deref())),
                &now,
                &Progress::silent(),
            )?;
            let text = JsonRenderer { compact: false }.render_chain(&chain)?;
            documents.push(document(
                self.settings.args(&["same-release", path, &other]),
                &text,
            )?);
        }
        Ok(documents)
    }
}

/// The record of the file `path`, as `same-release` reads a ref of a file. A file sends no request.
fn record(path: &str, now: &str) -> Result<strata::snapshot::Snapshot> {
    ops::snapshot_for(
        &Ref::parse(path),
        &SnapshotOptions::default(),
        || connect(None),
        now,
        &Progress::silent(),
    )
}

/// A client of Palette for `scope`, as `strata` connects: the project of the scope, or the
/// project of the environment when there is no scope. An empty scope is tenant scope.
fn connect(scope: Option<&str>) -> Result<Palette<Retry<HttpApi>>> {
    match scope {
        Some(scope) => {
            let mut config = Config::from_env()?;
            config.project_uid = ops::scope_of(scope).map(str::to_string);
            Ok(api::connect_with(config, Progress::silent()))
        }
        None => api::connect_from_env(Progress::silent()),
    }
}

/// The document that `text` holds, as `--json` printed it, with the arguments `args`.
fn document(args: Vec<String>, text: &str) -> Result<Document> {
    Ok(Document {
        args,
        document: serde_json::from_str(text)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_command_takes_the_flag_of_the_scope_and_json_last() {
        let tenant = Settings {
            records: "r/*.json".to_string(),
            project: Some(String::new()),
            project_name: None,
        };
        assert_eq!(
            tenant.args(&["behind", "r/a.json"]),
            ["behind", "r/a.json", "--project", "", "--json"]
        );
        let named = Settings {
            project: None,
            project_name: Some("dev".to_string()),
            ..tenant.clone()
        };
        assert_eq!(
            named.args(&["verify", "r/*.json", "--summary"]),
            [
                "verify",
                "r/*.json",
                "--summary",
                "--project-name",
                "dev",
                "--json"
            ]
        );
    }
}
