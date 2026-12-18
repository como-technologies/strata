//! The reads of a session. Each one runs a command of strata through the library. It gives the
//! document that the `--json` of the command prints.
//!
//! A read gives the arguments of its command with its document. So a person, a test, and the live
//! script run the same command and compare the two documents.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use strata::api::{self, HttpApi, KeyRoles, Palette, Retry};
use strata::candidate::{self, Candidate};
use strata::closed_set::ClosedSet;
use strata::config::Config;
use strata::diff::{Diff, Full, Side};
use strata::error::Result;
use strata::ops::{
    self, BehindOptions, ClusterQuery, ConsumersOptions, ListKind, ListOptions, PackOptions,
    PaletteQuestions, SameReleaseOptions, SnapshotOptions, VerifyOptions,
};
use strata::reference::Ref;
use strata::render::{JsonRenderer, Renderer, short};
use strata::snapshot::Snapshot;
use strata::term::progress::Progress;
use strata::timestamp::now_utc;

use crate::clusters::{self, Cluster};
use crate::compare::{REPAVE, RefCommand};
use crate::failure::Failure;
use crate::write::{Content, Write, Written};

/// A read of Palette that a screen holds: one command of strata, or one for each other record.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Read {
    /// `verify GLOB --summary`: the answer for each record of the glob. The screen `:records`.
    Records,
    /// `verify RECORD --who --summary`: who changed the version of one record.
    Who(String),
    /// `behind RECORD --no-impact`: the newer versions of the packs and of the profile of one
    /// record. It compares no move and asks Palette nothing: `a` asks about the move of one pin.
    Behind(String),
    /// `same-release RECORD OTHER` for each other record of the glob: the records that are one
    /// release with it.
    SameRelease(String),
    /// `list profiles --detail`: each profile version in the scope, with its packs and the registry
    /// of each pack. The screen `:profiles`, and the packs that `:packs` lists.
    Profiles,
    /// `behind GLOB --no-impact`: each pin and each profile version that the records of the glob
    /// hold, against its newer versions. A row of `:profiles` shows the part of its version, and
    /// `:packs` lists the packs of the pins. It compares no move and asks Palette nothing.
    BehindAll,
    /// `behind GLOB`: the same, with the impact of each move. It asks Palette about the move of
    /// each pin that is behind. Only the key `a` on a profile version asks it.
    Impact,
    /// `consumers UID`: what uses the profile version of the uid.
    Consumers(String),
    /// `list clusters filters --detail`: each cluster of the scope with the profiles that it runs,
    /// and each saved tag filter of the tenant. The screen `:clusters`.
    Clusters,
    /// `compare A B`: what changed between two refs, such as a cluster and the update that waits
    /// for it, or two marked rows.
    Compare(String, String),
    /// `compare A B --repave`: what changed, and whether Palette replaces the nodes of the cluster
    /// side for the change. `R` asks it in the diff of two marked rows.
    CompareRepave(String, String),
    /// `same-release RECORD...`: whether the marked records are one release.
    OneRelease(Vec<String>),
    /// `compare RECORD cluster:NAME` for each record of the glob that names the cluster.
    Releases(Cluster),
    /// `compare RECORD cluster:NAME --repave` for each record of the glob that moves the cluster to
    /// a newer version. It asks the validate route of the cluster a question, and only the key `R`
    /// asks it.
    Repave(Cluster),
    /// `list clusters --filter NAME`: the clusters that a saved tag filter selects.
    Selects(String),
    /// `list registries`: each registry in the scope. The screen `:registries`.
    Registries,
    /// `packs NAME`, with `--registry` when `registry` names one: the versions that the registries
    /// offer for the pack.
    Packs {
        /// The pack name.
        name: String,
        /// The registry, by name or by uid. `None` reads each registry.
        registry: Option<String>,
    },
    /// `consumers REF` for the pack ref `REF`: where the pack version runs.
    PackConsumers(String),
    /// `behind RECORD --pin LAYER/NAME`: the question to Palette about the move of one pin of a
    /// record to its newest version. Only the key `a` on a pack line of a record asks it.
    Move {
        /// The record file.
        path: String,
        /// The key of the pack, `<layer>/<name>`.
        pin: String,
    },
}

impl Read {
    /// True when the read reads the records of the glob: `verify GLOB`, `behind GLOB`,
    /// `same-release`, and the compares of the records that name a cluster. A session whose glob
    /// matches no file makes no such read, because it can only fail.
    pub fn of_glob(&self) -> bool {
        matches!(
            self,
            Read::Records
                | Read::BehindAll
                | Read::Impact
                | Read::SameRelease(_)
                | Read::Releases(_)
                | Read::Repave(_)
        )
    }
}

/// What a read of `behind` compares, and what it asks Palette.
#[derive(Debug, Clone, Copy)]
enum Moves<'a> {
    /// `--no-impact`: the newer versions alone, as the cycles of the observer read them.
    Listed,
    /// The impact of each move, and the question to Palette about the move of each pin.
    Compared,
    /// `--pin KEY`: the pins of the pack `KEY` alone, and the question to Palette about each move.
    /// The click "Ask Palette" of the observer asks it so.
    Pin(&'a str),
}

/// The flag of each command that writes its document. Each read names it last.
pub const JSON_FLAG: &str = "--json";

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

/// What the read of the roles of the key gives: the names of the roles, or the failure.
pub type RolesAnswer = std::result::Result<KeyRoles, Failure>;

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
    pub(crate) fn scope_args(&self) -> Vec<String> {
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
        args.push(JSON_FLAG.to_string());
        args
    }

    /// The record files of the glob, in the order that `verify` reads them. No file when the glob
    /// matches none: the session then holds no record.
    ///
    /// # Errors
    ///
    /// The error of [`ops::record_files`]: a pattern that is not valid.
    pub fn paths(&self) -> Result<Vec<PathBuf>> {
        ops::record_files(&self.records)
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
            Read::Behind(path) => self.behind(path, Moves::Listed),
            Read::SameRelease(path) => self.same_release(path),
            Read::Profiles => self.list(&[ListKind::Profiles], true, None),
            Read::BehindAll => self.behind(&self.settings.records.clone(), Moves::Listed),
            Read::Impact => self.behind(&self.settings.records.clone(), Moves::Compared),
            Read::Consumers(uid) => self.consumers(uid),
            Read::Clusters => self.list(&clusters::KINDS, true, None),
            Read::Compare(a, b) => self
                .compare(a, b, false)
                .map(|(document, _)| vec![document]),
            Read::CompareRepave(a, b) => {
                self.compare(a, b, true).map(|(document, _)| vec![document])
            }
            Read::OneRelease(paths) => self.chain(paths, &now_utc()).map(|d| vec![d]),
            Read::Releases(cluster) => self.releases(cluster),
            Read::Repave(cluster) => self.repave(cluster),
            Read::Selects(filter) => self.list(&[ListKind::Clusters], false, Some(filter)),
            Read::Registries => self.list(&[ListKind::Registries], false, None),
            Read::Packs { name, registry } => self.packs(name, registry.as_deref()),
            Read::PackConsumers(reference) => self.pack_consumers(reference),
            Read::Move { path, pin } => self.behind(path, Moves::Pin(pin)),
        };
        answer.map_err(|e| Failure::of_error(&e))
    }

    /// The names of the roles of the user of the key: in the tenant, and in the project of the
    /// session when it has one. The header shows them.
    ///
    /// # Errors
    ///
    /// The failure of the first request that fails, with the error code of Palette.
    pub fn roles(&mut self) -> RolesAnswer {
        self.key_roles().map_err(|e| Failure::of_error(&e))
    }

    /// The roles of the key, read with a client of the tenant. The project of the session comes
    /// from the flags, or else from the environment, as each read finds it.
    fn key_roles(&mut self) -> Result<KeyRoles> {
        let project = match self.project()? {
            Some(project) => ops::scope_of(&project).map(str::to_string),
            None => connect(None)?.project_uid().map(str::to_string),
        };
        let tenant = api::connect_with(Config::from_env()?.without_project(), Progress::silent());
        tenant.key_roles(project.as_deref())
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

    /// `behind PATH`, and the flag of `moves`: what it compares and asks Palette.
    fn behind(&mut self, path: &str, moves: Moves<'_>) -> Result<Vec<Document>> {
        let paths = ops::expand_records(&[path.to_string()])?;
        let project = self.project()?;
        let pin = match moves {
            Moves::Pin(key) => Some(key.to_string()),
            Moves::Listed | Moves::Compared => None,
        };
        let report = ops::behind(
            &paths,
            &BehindOptions {
                impact: !matches!(moves, Moves::Listed),
                pin,
                ..BehindOptions::default()
            },
            |scope| connect(scope.or(project.as_deref())),
            &now_utc(),
            &Progress::silent(),
        )?;
        let text = JsonRenderer { compact: false }.render_behind(&report, false)?;
        let mut head = vec!["behind", path];
        match moves {
            Moves::Listed => head.push("--no-impact"),
            Moves::Pin(key) => head.extend(["--pin", key]),
            Moves::Compared => {}
        }
        Ok(vec![document(self.settings.args(&head), &text)?])
    }

    /// Write the file of `write`, as its command writes it. Give the note of the command, such as
    /// `wrote r.json (root 1a2b3c4d5e6f)`. A write must not replace a file that exists, unless the
    /// person said yes a second time.
    ///
    /// # Errors
    ///
    /// The failure of the write: a file that exists, or an error of the file. A record and a
    /// candidate also give the error of a read of Palette, with its error code.
    pub fn write(&mut self, write: &Write) -> Written {
        if let Some(blocked) = write.blocked() {
            return Err(blocked);
        }
        self.write_file(write).map_err(|e| Failure::of_error(&e))
    }

    /// The write of [`Reader::write`], after the check of the file. A record and a candidate read
    /// Palette as `snapshot` and `candidate` do: in the scope of the session, or in the project of
    /// the ref.
    fn write_file(&mut self, write: &Write) -> Result<String> {
        let path = Path::new(&write.path);
        let now = now_utc();
        match &write.content {
            Content::Record(reference) => {
                let project = self.project()?;
                let reference = Ref::parse(reference);
                let snap = ops::snapshot_for(
                    &reference,
                    &SnapshotOptions::default(),
                    || connect_named(reference.project(), project.as_deref()),
                    &now,
                    &Progress::silent(),
                )?;
                ops::write_file(path, &snap.to_json(false)?)?;
                Ok(format!("wrote {} (root {})", write.path, short(&snap.root)))
            }
            Content::Candidate(reference) => {
                let project = self.project()?;
                let snap = ops::snapshot_for_candidate(
                    reference,
                    || connect(project.as_deref()),
                    &now,
                    &Progress::silent(),
                )?;
                candidate::write(&Candidate::from_snapshot(&snap)?, path, None)?;
                Ok(format!(
                    "wrote {} from {} (root {})",
                    write.path,
                    snap.source.reference,
                    short(&snap.root)
                ))
            }
            Content::Report(text) => {
                ops::write_file(path, text)?;
                Ok(format!("wrote {}", write.path))
            }
        }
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
        let now = now_utc();
        let mut documents = Vec::new();
        for other in self.settings.paths()? {
            let other = other.display().to_string();
            if other == path {
                continue;
            }
            documents.push(self.chain(&[path.to_string(), other], &now)?);
        }
        Ok(documents)
    }

    /// `same-release PATH...` on the record files `paths`, in order, at the time `now`.
    fn chain(&mut self, paths: &[String], now: &str) -> Result<Document> {
        let project = self.project()?;
        let records = paths
            .iter()
            .map(|path| Ok((path.clone(), record(path, now)?)))
            .collect::<Result<Vec<_>>>()?;
        let chain = ops::same_release_with(
            &records,
            SameReleaseOptions::default(),
            |scope| connect(scope.or(project.as_deref())),
            now,
            &Progress::silent(),
        )?;
        let text = JsonRenderer { compact: false }.render_chain(&chain)?;
        let mut head = vec![RefCommand::SameRelease.as_str()];
        head.extend(paths.iter().map(String::as_str));
        document(self.settings.args(&head), &text)
    }

    /// `list KIND...` of `kinds`, with `--detail` when `detail` is true, and `--filter FILTER` for
    /// the clusters that the saved tag filter `filter` selects. `--detail` sets two options: the
    /// packs of each profile version, and the profiles of each cluster. So both options are on.
    fn list(
        &mut self,
        kinds: &[ListKind],
        detail: bool,
        filter: Option<&str>,
    ) -> Result<Vec<Document>> {
        let options = ListOptions {
            kinds: kinds.to_vec(),
            project: self.project()?,
            packs: detail,
            applied: detail,
            query: ClusterQuery {
                tags: Vec::new(),
                filter: filter.map(str::to_string),
            },
            ..ListOptions::default()
        };
        let listing = ops::list(&options, connect, &now_utc(), &Progress::silent())?;
        let mut head = vec!["list"];
        head.extend(kinds.iter().map(|k| k.as_str()));
        if detail {
            head.push("--detail");
        }
        if let Some(filter) = filter {
            head.extend(["--filter", filter]);
        }
        let text = JsonRenderer { compact: false }.render_list(&listing)?;
        Ok(vec![document(self.settings.args(&head), &text)?])
    }

    /// `compare A B`, and `--repave` when `repave` is true. It gives the document, and the diff
    /// that the document holds.
    fn compare(&mut self, a: &str, b: &str, repave: bool) -> Result<(Document, Diff)> {
        let (ra, rb) = (Ref::parse(a), Ref::parse(b));
        PaletteQuestions {
            repave,
            validate: false,
        }
        .check(&ra, &rb)?;
        let project = self.project()?;
        let now = now_utc();
        let connect_side = |side: Side| {
            let named = match side {
                Side::A => ra.project(),
                Side::B => rb.project(),
            };
            connect_named(named, project.as_deref())
        };
        let (sa, sb) = ops::snapshot_pair(&ra, &rb, connect_side, &now, &Progress::silent())?;
        let mut diff = ops::compare(&sa, &sb, &now);
        ops::read_version_defaults(&mut diff, &ra, &rb, connect_side, &Progress::silent())?;
        if repave {
            // the question goes to the project of the cluster side, as `compare` sends it
            let scope = [&sa, &sb]
                .into_iter()
                .find(|s| s.source.cluster.is_some())
                .and_then(|s| ops::scope_of(&s.source.project_uid));
            let palette = connect(scope.or(project.as_deref()))?;
            let level = diff.summary.max_impact;
            diff.palette_repave = Some(ops::palette_repave(&palette, &sa, &sb, level)?);
        }
        let text = JsonRenderer { compact: false }.render(&diff, &sa, &sb, Full::Off)?;
        let mut head = vec![RefCommand::Compare.as_str(), a, b];
        if repave {
            head.push(REPAVE);
        }
        Ok((document(self.settings.args(&head), &text)?, diff))
    }

    /// `compare RECORD cluster:NAME` for each record of the glob that names `cluster`, in the
    /// order of the glob.
    fn releases(&mut self, cluster: &Cluster) -> Result<Vec<Document>> {
        let reference = cluster.reference();
        let mut documents = Vec::new();
        for path in self.naming(cluster)? {
            documents.push(self.compare(&path, &reference, false)?.0);
        }
        Ok(documents)
    }

    /// `compare RECORD cluster:NAME --repave` for each record of the glob that moves `cluster` to a
    /// newer version, in the order of the glob. `--repave` must take the pair: see
    /// [`clusters::asks_repave`]. The compare of each record gives the move first, as
    /// [`Reader::releases`] reads it.
    fn repave(&mut self, cluster: &Cluster) -> Result<Vec<Document>> {
        let reference = cluster.reference();
        let mut documents = Vec::new();
        for path in self.naming(cluster)? {
            let (_, diff) = self.compare(&path, &reference, false)?;
            if clusters::asks_repave(&path, &reference, &diff) {
                documents.push(self.compare(&path, &reference, true)?.0);
            }
        }
        Ok(documents)
    }

    /// The path of each record of the glob that names `cluster`, in the order of the glob.
    fn naming(&self, cluster: &Cluster) -> Result<Vec<String>> {
        let now = now_utc();
        let mut named = Vec::new();
        for path in self.settings.paths()? {
            let path = path.display().to_string();
            if cluster.named_by(&record(&path, &now)?) {
                named.push(path);
            }
        }
        Ok(named)
    }

    /// `packs NAME`, with `--registry REGISTRY` when `registry` names one.
    fn packs(&mut self, name: &str, registry: Option<&str>) -> Result<Vec<Document>> {
        let project = self.project()?;
        let options = PackOptions {
            registry: registry.map(str::to_string),
            ..PackOptions::default()
        };
        let listing = ops::registry_packs(
            name,
            &options,
            |scope| connect(scope.or(project.as_deref())),
            &now_utc(),
            &Progress::silent(),
        )?;
        let text = JsonRenderer { compact: false }.render_packs(&listing)?;
        let mut head = vec!["packs", name];
        if let Some(registry) = registry {
            head.extend(["--registry", registry]);
        }
        Ok(vec![document(self.settings.args(&head), &text)?])
    }

    /// `consumers REF`, for the pack ref `reference`.
    fn pack_consumers(&mut self, reference: &str) -> Result<Vec<Document>> {
        let project = self.project()?;
        let report = ops::pack_consumers(
            &Ref::parse(reference),
            &ConsumersOptions::default(),
            |scope| connect(scope.or(project.as_deref())),
            &now_utc(),
            &Progress::silent(),
        )?;
        let text = JsonRenderer { compact: false }.render_pack_consumers(&report)?;
        Ok(vec![document(
            self.settings.args(&["consumers", reference]),
            &text,
        )?])
    }
}

/// The record of the file `path`, as `same-release` reads a ref of a file. A file sends no request.
fn record(path: &str, now: &str) -> Result<Snapshot> {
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

/// A client of Palette for a ref. `named` is the project that the ref names, by uid or by name:
/// `compare` and `snapshot` read such a ref in that project. With no project in the ref, the
/// client of `project`, as [`connect`] gives it.
fn connect_named(named: Option<&str>, project: Option<&str>) -> Result<Palette<Retry<HttpApi>>> {
    match named {
        Some(text) => {
            let config = Config::from_env()?;
            connect(Some(&api::project_uid_of(
                &config,
                text,
                Progress::silent(),
            )?))
        }
        None => connect(project),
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
            ["behind", "r/a.json", "--project", "", JSON_FLAG]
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
                JSON_FLAG
            ]
        );
    }

    #[test]
    fn a_write_makes_its_folder_and_writes_over_a_file_only_after_a_second_yes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out/records.md").display().to_string();
        let mut reader = Reader::new(Settings::default());
        let write = |text: &str, replace: bool| Write {
            path: path.clone(),
            content: Content::Report(text.to_string()),
            replace,
        };
        assert_eq!(
            reader.write(&write("one", false)),
            Ok(format!("wrote {path}"))
        );
        let refused = reader.write(&write("two", false)).unwrap_err();
        assert!(
            refused.words.starts_with(&format!("{path} exists")),
            "{}",
            refused.words
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one");
        assert!(reader.write(&write("two", true)).is_ok());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
    }
}
