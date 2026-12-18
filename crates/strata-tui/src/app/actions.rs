//! The keys that act on a row: `s`, `c`, and `o` write a local file, and `a` asks Palette about a
//! move. Each one does what a command of strata does, and no key writes to Palette.

use std::path::Path;

use crossterm::event::KeyCode;
use strata::reference::Ref;
use strata::render::{self, RowState};
use strata::term::color::Paint;

use super::{App, Held, Input, View};
use crate::clusters;
use crate::failure::Failure;
use crate::packs::Place;
use crate::profiles;
use crate::read::Read;
use crate::screen::Screen;
use crate::write::{self, Content, Pending, Write, Written};

/// The status line after Esc on a path, or after another key than `y` on a file that exists.
pub const NOTHING_WRITTEN: &str = "wrote nothing";

/// The status line after `s` on a row that has no record.
const NO_RECORD: &str = "s writes the record of a profile version, a cluster, or a pack version";

/// The status line after `c` on a row that has no candidate file.
const NO_CANDIDATE: &str = "c writes the candidate file of a profile version or of a record";

/// The status line after `o` on a view that no one command writes.
const NO_REPORT: &str =
    "o writes the report of a screen with one command, such as :records or :packs NAME";

/// The status line after `a` on a line that is no pack line of the detail of a record.
const NO_MOVE: &str =
    "a asks about the move of a pack line of the detail of a record: select one with j and k";

/// What `s` or `c` writes the file of: the ref that its command takes, and the name of the file.
struct Source {
    /// The ref, such as a uid, `cluster:NAME`, or a record file.
    reference: String,
    /// The name of the file, with no extension, such as `aws-stack@1.1.1`.
    name: String,
}

impl App {
    /// `s`: ask for the path of the record of the selected profile version, cluster, or pack
    /// version. The path is in the folder of the glob, so the glob holds the record.
    pub(super) fn record(&mut self) {
        match self.recorded() {
            Some(Source { reference, name }) => {
                let path = write::record_path(&self.header.records, &name);
                self.ask_path(Pending::Record(reference), path);
            }
            None => self.status = NO_RECORD.to_string(),
        }
    }

    /// `c`: ask for the path of the candidate file of the selected profile version or record.
    pub(super) fn candidate(&mut self) {
        match self.candidate_source() {
            Some(Source { reference, name }) => {
                let path = write::candidate_path(&name);
                self.ask_path(Pending::Candidate(reference), path);
            }
            None => self.status = NO_CANDIDATE.to_string(),
        }
    }

    /// `o`: ask for the path of the report of the view. The view must be a screen with one
    /// command, and that command must have given its document.
    pub(super) fn report(&mut self) {
        let Some(read) = self.report_read() else {
            self.status = NO_REPORT.to_string();
            return;
        };
        match self.answers.get(&read) {
            Some(Held::Got(got)) => {
                let args = got.documents.first().map(|d| d.args.clone());
                // the file has the name of the view, such as `records.md` or `packs-kubernetes.md`
                let name = match &self.view {
                    View::Packs(Place::Version(reference)) => reference.clone(),
                    view => view.command().trim_start_matches(':').to_string(),
                };
                let path = write::report_path(&name);
                self.ask_path(Pending::Report(args.unwrap_or_default()), path);
            }
            _ => self.status = format!("{}: no document yet", self.read_name(&read)),
        }
    }

    /// `a`: ask Palette about the move of the selected pack line of the detail of a record, as
    /// `behind RECORD --pin LAYER/NAME` asks it. Each `a` asks again, and the answer shows in the
    /// detail.
    pub(super) fn ask_move(&mut self) {
        let View::Row(Screen::Records, path) = &self.view else {
            self.status = NO_MOVE.to_string();
            return;
        };
        let path = path.clone();
        let Some(detail) = self.record_detail(&path) else {
            self.status = NO_MOVE.to_string();
            return;
        };
        let Some(pin) = detail.pins().into_iter().nth(self.selected) else {
            self.status = NO_MOVE.to_string();
            return;
        };
        let key = format!("{}/{}", pin.layer, pin.name);
        let state = RowState::of_pin(pin);
        if state != RowState::Behind {
            let (version, state) = (&pin.version, state.as_str());
            self.status = format!("{key} {version} is {state}: no move to ask about");
            return;
        }
        self.status = asking_line(&key);
        self.moves.insert(path.clone(), key.clone());
        self.ask(Read::Move { path, pin: key });
    }

    /// True when the status line says that `read`, the question of `a`, runs.
    pub(super) fn asks(&self, read: &Read) -> bool {
        matches!(read, Read::Move { pin, .. } if self.status == asking_line(pin))
    }

    /// Open the line of the path of `pending`, with `path`, the path that the key proposes.
    fn ask_path(&mut self, pending: Pending, path: String) {
        self.input = Some(Input::Path { pending, path });
    }

    /// The command of strata that writes the file of `pending` at `path`, with the flags of the
    /// scope of the session. The status line shows it while the person edits the path.
    pub fn command_of(&self, pending: &Pending, path: &str) -> String {
        pending.command(&self.scope, path)
    }

    /// Enter on the path `path` of `pending`: write the file, or ask again when it exists. A
    /// report takes its text from the document of the view now, in the format of the path.
    pub(super) fn confirm(&mut self, pending: Pending, path: &str) {
        let path = path.trim().to_string();
        if path.is_empty() {
            self.status = NOTHING_WRITTEN.to_string();
            return;
        }
        let content = match pending {
            Pending::Record(reference) => Content::Record(reference),
            Pending::Candidate(reference) => Content::Candidate(reference),
            Pending::Report(_) => match self.report_text(&path) {
                Ok(text) => Content::Report(text),
                Err(failure) => {
                    self.status = failure.words;
                    return;
                }
            },
        };
        let write = Write {
            path,
            content,
            replace: false,
        };
        if write.blocked().is_some() {
            self.input = Some(Input::Replace(write));
        } else {
            self.send(write);
        }
    }

    /// The answer to the question of a file that exists: `y` writes over it, and another key
    /// writes nothing.
    pub(super) fn answer_replace(&mut self, code: KeyCode) {
        let Some(Input::Replace(write)) = self.input.take() else {
            return;
        };
        if code == KeyCode::Char('y') {
            self.send(Write {
                replace: true,
                ..write
            });
        } else {
            self.status = NOTHING_WRITTEN.to_string();
        }
    }

    /// Ask for `write`, and say on the status line that it runs.
    fn send(&mut self, write: Write) {
        self.status = format!("writing {}", write.path);
        self.writes.push(write);
    }

    /// The writes that the keys asked for since the last call, in order. The binary runs each one
    /// off the thread of the UI, and gives the result back with [`App::written`].
    pub fn take_writes(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.writes)
    }

    /// Keep `written`, the result of `write`. The status line gives the note of the command, or the
    /// failure.
    pub fn written(&mut self, write: Write, written: Written) {
        self.status = match &written {
            Ok(note) => note.clone(),
            Err(failure) => write_failure_line(&write, failure),
        };
        self.written.push((write, written));
    }

    /// The key of the selected row of the table, or of the row of the detail.
    fn row_key(&self) -> Option<String> {
        match &self.view {
            View::Row(_, key) => Some(key.clone()),
            _ => self.selected_key(),
        }
    }

    /// The ref of the selected profile version, cluster, or pack version, and the name of its
    /// record file.
    fn recorded(&self) -> Option<Source> {
        match &self.view {
            View::Table(Screen::Profiles) | View::Row(Screen::Profiles, _) => self.profile_source(),
            View::Table(Screen::Clusters) | View::Row(Screen::Clusters, _) => {
                let key = self.row_key()?;
                let rows = clusters::rows(self.listing(&Read::Clusters));
                rows.into_iter().find_map(|row| match row {
                    clusters::Row::Cluster { cluster, .. } if cluster.reference() == key => {
                        Some(Source {
                            reference: key.clone(),
                            name: cluster.name,
                        })
                    }
                    _ => None,
                })
            }
            View::Packs(Place::Versions(_)) => pack_source(&self.selected_key()?),
            View::Packs(Place::Version(reference)) => pack_source(reference),
            _ => None,
        }
    }

    /// The ref of the selected profile version or record, as `candidate` takes it, and the name of
    /// its candidate file. A record gives its subject.
    fn candidate_source(&self) -> Option<Source> {
        match &self.view {
            View::Table(Screen::Profiles) | View::Row(Screen::Profiles, _) => self.profile_source(),
            View::Table(Screen::Records) | View::Row(Screen::Records, _) => {
                let path = self.row_key()?;
                let row = self.records().into_iter().find(|r| r.path == path)?;
                let name = match row.record {
                    Some(record) => record.subject.clone(),
                    None => Path::new(&path).file_stem()?.to_string_lossy().into_owned(),
                };
                Some(Source {
                    reference: path,
                    name,
                })
            }
            _ => None,
        }
    }

    /// The uid of the selected profile version, and its name with its version.
    fn profile_source(&self) -> Option<Source> {
        let uid = self.row_key()?;
        let profile = profiles::profile(self.listing(&Read::Profiles)?, &uid)?;
        Some(Source {
            reference: profile.uid.clone(),
            name: profile.reference.clone(),
        })
    }

    /// The one read of the view, whose command writes the report of the view. `None` for a view
    /// that is no screen of one command: the detail of a row, `:packs`, and a diff.
    fn report_read(&self) -> Option<Read> {
        if !matches!(
            self.view,
            View::Table(_) | View::Packs(Place::Versions(_) | Place::Version(_))
        ) {
            return None;
        }
        match self.reads_of(&self.view).as_slice() {
            [read] => Some(read.clone()),
            _ => None,
        }
    }

    /// The report of the view in the format of `path`, from the document of its read, as its
    /// command writes it.
    fn report_text(&self, path: &str) -> Result<String, Failure> {
        let no_report = || Failure {
            words: NO_REPORT.to_string(),
            refusal: None,
        };
        let read = self.report_read().ok_or_else(no_report)?;
        let Some(Held::Got(got)) = self.answers.get(&read) else {
            return Err(no_report());
        };
        let renderer = render::renderer(write::format_of(path), Paint::off(), false);
        let text = got.typed.report(renderer.as_ref()).ok_or_else(no_report)?;
        text.map_err(|e| Failure::of_error(&e))
    }
}

/// The ref of the pack version `reference`, and the name of its record file: the pack name and
/// the version.
fn pack_source(reference: &str) -> Option<Source> {
    match Ref::parse(reference) {
        Ref::Pack { name, version, .. } => Some(Source {
            reference: reference.to_string(),
            name: format!("{name}@{version}"),
        }),
        _ => None,
    }
}

/// The line of a write that failed: the file, and the words of the failure.
pub(super) fn write_failure_line(write: &Write, failure: &Failure) -> String {
    format!("the write of {}: {}", write.path, failure.words)
}

/// The status line while Palette answers the question of `a` about the move of the pack `pin`.
fn asking_line(pin: &str) -> String {
    format!("asking Palette about the move of {pin}")
}
