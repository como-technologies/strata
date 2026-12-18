//! The state of the UI, and what each key does to it.
//!
//! The state holds no terminal and makes no read. A key asks for a read with
//! [`App::take_wanted`], and the loop of the binary gives each answer back with [`App::answer`].
//! So a read runs off the thread of the UI, and a test drives the keys and the answers with no
//! terminal and no network.

use std::collections::{BTreeMap, BTreeSet};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde::de::DeserializeOwned;
use strata::config::Config;
use strata::ops::{BehindReport, Chain, VerifySummary};

use crate::failure::Failure;
use crate::read::{Answer, Document, Read, Settings};
use crate::records::{self, Detail, Part, Row};
use crate::screen::Screen;

/// The keys of the UI, and what each one does: the help that `?` shows.
pub const KEYS: [(&str, &str); 10] = [
    (":", "open a screen, such as :records"),
    ("/", "keep the rows that hold a text"),
    ("Enter", "open the row"),
    ("Esc", "go back, or clear the filter"),
    ("Space", "mark the row, or clear its mark"),
    ("?", "show each key, or go back"),
    ("r", "read the screen again from Palette"),
    ("j, Down", "go to the next row"),
    ("k, Up", "go to the row before"),
    ("q, Ctrl-C", "end the UI"),
];

/// The status line after `r`, until an answer comes.
pub const READING_AGAIN: &str = "reading again";

/// What the header says about the key, from the reads of the session.
///
/// A read works when it gives its documents, and no row of them is an error. The first refusal of
/// the key stays in the header. When no read shows a refusal, the first failure stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyState {
    /// No read gave an answer yet.
    NotRead,
    /// Each read of Palette worked.
    Works,
    /// A read failed, and no read showed a refusal of the key. It holds the words of the first
    /// failure, with the error code of Palette when Palette answered.
    Failed(String),
    /// Palette refused the key: the words of the refusal, with its error code.
    Refused(String),
}

impl KeyState {
    /// The words of the header.
    pub fn words(&self) -> String {
        match self {
            KeyState::NotRead => "no read yet".to_string(),
            KeyState::Works => "each read works".to_string(),
            KeyState::Failed(words) => format!("a read failed: {words}"),
            KeyState::Refused(words) => words.clone(),
        }
    }

    /// The state that `failure` shows: a refusal of the key, or a read that failed.
    fn of(failure: &Failure) -> KeyState {
        match &failure.refusal {
            Some(refusal) => KeyState::Refused(refusal.words()),
            None => KeyState::Failed(failure.words.clone()),
        }
    }

    /// The rank of the state. A state takes the place of a state of a lower rank only, so the
    /// first state of a rank stays.
    fn rank(&self) -> u8 {
        match self {
            KeyState::NotRead => 0,
            KeyState::Works => 1,
            KeyState::Failed(_) => 2,
            KeyState::Refused(_) => 3,
        }
    }
}

/// The header of the frame: where the reads go, and what they read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The tenant: the host of the address of Palette.
    pub tenant: String,
    /// The project of the reads, by name or by uid, or `tenant scope`.
    pub project: String,
    /// The glob of the records.
    pub records: String,
}

/// The project of a session with neither a project nor a name.
const TENANT_SCOPE: &str = "tenant scope";

impl Header {
    /// The header of a session of `settings`, with `config`, the settings of the environment.
    /// `None` when strata cannot read them: the first read then names the fault.
    pub fn of(settings: &Settings, config: Option<&Config>) -> Header {
        let tenant = config.map_or_else(
            || "-".to_string(),
            |c| {
                let url = c.base_url.as_str();
                url.split_once("://")
                    .map_or(url, |(_, host)| host)
                    .to_string()
            },
        );
        let named = config.and_then(|c| c.project_name.clone());
        let project = match (&settings.project, &settings.project_name) {
            (Some(uid), _) if uid.is_empty() => TENANT_SCOPE.to_string(),
            (Some(uid), _) => uid.clone(),
            (None, Some(name)) => name.clone(),
            (None, None) => named
                .or_else(|| config.and_then(|c| c.project_uid.clone()))
                .unwrap_or_else(|| TENANT_SCOPE.to_string()),
        };
        Header {
            tenant,
            project,
            records: settings.records.clone(),
        }
    }
}

/// The view under the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// The table of a screen.
    Table(Screen),
    /// The detail of one row of the table: the path of its record.
    Row(String),
}

/// A line that the status line edits after `:` or `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The name of a screen, after `:`.
    Command(String),
    /// The text of the filter, after `/`.
    Filter(String),
}

/// The answer of one read, as the UI keeps it.
#[derive(Debug, Clone)]
pub enum Held {
    /// The read runs.
    Waiting,
    /// The read gave its documents.
    Got(Got),
    /// The read failed.
    Failed(Failure),
}

impl Held {
    /// Each failure of the read, in order. A read that gave no document has one failure. A read
    /// that gave its documents has the failure of each row of them that is an error. Empty while
    /// the read runs, and for a read that works.
    fn failures(&self) -> Vec<Failure> {
        match self {
            Held::Waiting => Vec::new(),
            Held::Got(got) => got.typed.failures(),
            Held::Failed(failure) => vec![failure.clone()],
        }
    }
}

/// The documents of a read, and the same documents as the types of strata, which the UI draws.
#[derive(Debug, Clone)]
pub struct Got {
    /// The documents, as `--json` prints them.
    pub documents: Vec<Document>,
    /// The same documents, read into their types.
    pub typed: Typed,
}

/// The documents of a read, read into the types of strata.
#[derive(Debug, Clone)]
pub enum Typed {
    /// The document of `verify`.
    Verify(Box<VerifySummary>),
    /// The document of `behind`.
    Behind(Box<BehindReport>),
    /// The documents of `same-release`, one for each other record.
    Chains(Vec<Chain>),
}

impl Typed {
    /// The failure of each row that strata could not check, in the order of the rows. Such a row
    /// is a record of `verify`, or the audit log of `--who`. It is also a pin or a profile version
    /// of `behind`, or a project of `same-release`.
    fn failures(&self) -> Vec<Failure> {
        match self {
            Typed::Verify(summary) => summary
                .records
                .iter()
                .filter_map(|record| {
                    if let Some(error) = &record.error {
                        return Some(Failure::of_document(error));
                    }
                    let verify = record.diff.as_ref().and_then(|d| d.verify.as_ref())?;
                    verify.who_error.as_deref().map(Failure::of_reason)
                })
                .collect(),
            Typed::Behind(report) => report
                .pins
                .iter()
                .filter_map(|p| p.error.as_ref())
                .chain(report.profiles.iter().filter_map(|p| p.error.as_ref()))
                .map(Failure::of_document)
                .collect(),
            Typed::Chains(chains) => chains
                .iter()
                .flat_map(|c| &c.unread)
                .map(|u| Failure::of_document(&u.error))
                .collect(),
        }
    }
}

/// The state of the UI.
#[derive(Debug, Clone)]
pub struct App {
    header: Header,
    paths: Vec<String>,
    answers: BTreeMap<Read, Held>,
    wanted: Vec<Read>,
    view: View,
    help: bool,
    selected: usize,
    filter: String,
    input: Option<Input>,
    marks: BTreeSet<String>,
    status: String,
    key: KeyState,
    quit: bool,
}

impl App {
    /// The UI on the screen `:records`, with the rows of `settings`. It asks for the read of the
    /// screen at once. A glob that strata cannot read leaves the table empty, and the status
    /// line says why.
    pub fn new(header: Header, settings: &Settings) -> App {
        let mut app = App {
            header,
            paths: Vec::new(),
            answers: BTreeMap::new(),
            wanted: Vec::new(),
            view: View::Table(Screen::Records),
            help: false,
            selected: 0,
            filter: String::new(),
            input: None,
            marks: BTreeSet::new(),
            status: String::new(),
            key: KeyState::NotRead,
            quit: false,
        };
        app.load(settings);
        app
    }

    /// Read the files of the glob, and ask for the read of the screen.
    fn load(&mut self, settings: &Settings) {
        match settings.paths() {
            Ok(paths) => self.paths = paths.iter().map(|p| p.display().to_string()).collect(),
            Err(e) => {
                self.paths.clear();
                self.status = Failure::of_error(&e).words;
            }
        }
        self.ask(Read::Records);
    }

    /// Ask for `read`, and note that it waits.
    fn ask(&mut self, read: Read) {
        self.answers.insert(read.clone(), Held::Waiting);
        self.wanted.push(read);
    }

    /// Ask for `read` when no answer is kept: a move back and forth reads Palette one time.
    fn ask_once(&mut self, read: Read) {
        if !self.answers.contains_key(&read) {
            self.ask(read);
        }
    }

    /// Ask for the detail of each row, as Enter on each row asks. `--print` with `--json` writes
    /// the documents of each row so.
    pub fn ask_details(&mut self) {
        for path in self.paths.clone() {
            for read in detail_reads(&path) {
                self.ask_once(read);
            }
        }
    }

    /// The reads that the keys asked for since the last call, in order.
    pub fn take_wanted(&mut self) -> Vec<Read> {
        std::mem::take(&mut self.wanted)
    }

    /// Keep `answer`, the answer of `read`. A read that failed, or a document with a row that is
    /// an error, sets the status line and the header. The screen stays.
    pub fn answer(&mut self, read: Read, answer: Answer) {
        let held = match answer.and_then(|documents| typed(&read, documents)) {
            Ok(got) => Held::Got(got),
            Err(failure) => Held::Failed(failure),
        };
        let failures = held.failures();
        match failures.first() {
            Some(first) => self.status = failure_line(&read, first),
            None if self.status == READING_AGAIN => self.status.clear(),
            None => {}
        }
        if failures.is_empty() {
            self.note(KeyState::Works);
        }
        for failure in &failures {
            self.note(KeyState::of(failure));
        }
        self.answers.insert(read, held);
    }

    /// Show `state` in the header, when its rank is above the rank of the state that it shows.
    fn note(&mut self, state: KeyState) {
        if state.rank() > self.key.rank() {
            self.key = state;
        }
    }

    /// Do what `key` does. [`App::quit`] says when the UI ends.
    pub fn key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.input.is_some() {
            self.edit(key.code);
            return;
        }
        if self.help {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('?' | 'q')) {
                self.help = false;
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char(':') => self.input = Some(Input::Command(String::new())),
            KeyCode::Char('/') => self.input = Some(Input::Filter(self.filter.clone())),
            KeyCode::Char('?') => self.help = true,
            KeyCode::Char('r') => self.read_again(),
            KeyCode::Char(' ') => self.mark(),
            KeyCode::Char('j') | KeyCode::Down => self.go(1),
            KeyCode::Char('k') | KeyCode::Up => self.go(-1),
            KeyCode::Enter => self.open(),
            KeyCode::Esc => self.back(),
            _ => {}
        }
    }

    /// Edit the line of `:` or `/` with the key `code`.
    fn edit(&mut self, code: KeyCode) {
        let Some(input) = &mut self.input else {
            return;
        };
        let text = match input {
            Input::Command(text) | Input::Filter(text) => text,
        };
        match code {
            KeyCode::Char(c) => text.push(c),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Enter => {
                let input = self.input.take();
                self.submit(input);
                return;
            }
            KeyCode::Esc => {
                if matches!(input, Input::Filter(_)) {
                    self.filter.clear();
                }
                self.input = None;
                return;
            }
            _ => {}
        }
        if let Some(Input::Filter(text)) = &self.input {
            self.filter = text.clone();
            self.selected = 0;
        }
    }

    /// Act on the line that Enter ends.
    fn submit(&mut self, input: Option<Input>) {
        match input {
            Some(Input::Command(text)) => match Screen::named(&text) {
                Some(screen) => {
                    self.view = View::Table(screen);
                    self.status.clear();
                }
                None if matches!(text.trim(), "q" | "quit") => self.quit = true,
                None => {
                    self.status = format!(
                        "no screen '{}': the screens are {}",
                        text.trim(),
                        Screen::listed()
                    );
                }
            },
            Some(Input::Filter(text)) => self.filter = text,
            None => {}
        }
    }

    /// Move the selection by `step` rows, inside the rows that the filter keeps.
    fn go(&mut self, step: isize) {
        let count = self.rows().len();
        if count == 0 || !matches!(self.view, View::Table(_)) {
            return;
        }
        self.selected = self.selected.saturating_add_signed(step).min(count - 1);
    }

    /// The path of the selected row, when the table has one.
    fn selected_path(&self) -> Option<String> {
        self.rows().get(self.selected).map(|r| r.path.to_string())
    }

    /// Open the selected row, and ask for the reads of its detail that no answer keeps.
    fn open(&mut self) {
        if !matches!(self.view, View::Table(_)) {
            return;
        }
        let Some(path) = self.selected_path() else {
            return;
        };
        for read in detail_reads(&path) {
            self.ask_once(read);
        }
        self.view = View::Row(path);
    }

    /// Go back from a row to its table, or clear the filter of the table.
    fn back(&mut self) {
        match self.view {
            View::Row(_) => self.view = View::Table(Screen::Records),
            View::Table(_) => {
                self.filter.clear();
                self.selected = 0;
            }
        }
    }

    /// Mark the selected row, or clear its mark.
    fn mark(&mut self) {
        let Some(path) = self.selected_path() else {
            return;
        };
        if !self.marks.remove(&path) {
            self.marks.insert(path);
        }
    }

    /// Read the reads of the view again: the table, or the detail of the row.
    fn read_again(&mut self) {
        match self.view.clone() {
            View::Table(_) => {
                self.ask(Read::Records);
            }
            View::Row(path) => {
                for read in detail_reads(&path) {
                    self.ask(read);
                }
            }
        }
        self.status = READING_AGAIN.to_string();
    }

    /// True after a key that ends the UI.
    pub fn quit(&self) -> bool {
        self.quit
    }

    /// The header of the frame.
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// What the reads of the session show about the key.
    pub fn key_state(&self) -> &KeyState {
        &self.key
    }

    /// The view under the header.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// True while the help of the keys shows.
    pub fn help(&self) -> bool {
        self.help
    }

    /// The line that `:` or `/` edits, when one is open.
    pub fn input(&self) -> Option<&Input> {
        self.input.as_ref()
    }

    /// The text of the filter. Empty when the filter keeps each row.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The last message of the status line.
    pub fn status_line(&self) -> &str {
        &self.status
    }

    /// The index of the selected row, in the rows that the filter keeps.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// True when the row of `path` has a mark.
    pub fn marked(&self, path: &str) -> bool {
        self.marks.contains(path)
    }

    /// True while the read of the table runs.
    pub fn waiting(&self) -> bool {
        matches!(self.answers.get(&Read::Records), Some(Held::Waiting))
    }

    /// The rows of the table that the filter keeps.
    pub fn rows(&self) -> Vec<Row<'_>> {
        self.rows_all()
            .into_iter()
            .filter(|row| row.holds(&self.filter))
            .collect()
    }

    /// The detail of the row of `path`. `None` when the glob holds no such record.
    pub fn detail(&self, path: &str) -> Option<Detail<'_>> {
        let row = self.rows_all().into_iter().find(|r| r.path == path)?;
        Some(Detail {
            row,
            who: self.part(&Read::Who(path.to_string()), |t| match t {
                Typed::Verify(s) => Some(s.as_ref()),
                _ => None,
            }),
            behind: self.part(&Read::Behind(path.to_string()), |t| match t {
                Typed::Behind(b) => Some(b.as_ref()),
                _ => None,
            }),
            same: self.part(&Read::SameRelease(path.to_string()), |t| match t {
                Typed::Chains(c) => Some(c.as_slice()),
                _ => None,
            }),
        })
    }

    /// Each row of the table, with no filter.
    fn rows_all(&self) -> Vec<Row<'_>> {
        let summary = match self.answers.get(&Read::Records) {
            Some(Held::Got(Got {
                typed: Typed::Verify(summary),
                ..
            })) => Some(summary.as_ref()),
            _ => None,
        };
        records::rows(&self.paths, summary)
    }

    /// The part of the detail that the answer of `read` gives, through `pick`.
    fn part<T: ?Sized>(&self, read: &Read, pick: fn(&Typed) -> Option<&T>) -> Part<'_, T> {
        match self.answers.get(read) {
            None => Part::NotRead,
            Some(Held::Waiting) => Part::Reading,
            Some(Held::Failed(failure)) => Part::Failed(failure),
            Some(Held::Got(got)) => pick(&got.typed).map_or(Part::NotRead, Part::Got),
        }
    }

    /// Each document that the screen holds, in the order of its reads: the table, then the
    /// detail of each row that a read gave.
    pub fn documents(&self) -> Vec<&Document> {
        self.held_in_order()
            .into_iter()
            .filter_map(|(_, held)| match held {
                Held::Got(got) => Some(&got.documents),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// The line of each read that failed, in the order of [`App::documents`]. It names the read
    /// and its first failure, as the status line does. `--print` writes these lines to standard
    /// error.
    pub fn failures(&self) -> Vec<String> {
        self.held_in_order()
            .into_iter()
            .filter_map(|(read, held)| Some(failure_line(read, held.failures().first()?)))
            .collect()
    }

    /// Each read and its answer, in the order of [`order_of`].
    fn held_in_order(&self) -> Vec<(&Read, &Held)> {
        let mut held: Vec<(&Read, &Held)> = self.answers.iter().collect();
        held.sort_by_key(|(read, _)| order_of(read, &self.paths));
        held
    }
}

/// The reads of the detail of the row of `path`.
pub fn detail_reads(path: &str) -> [Read; 3] {
    [
        Read::Who(path.to_string()),
        Read::Behind(path.to_string()),
        Read::SameRelease(path.to_string()),
    ]
}

/// The place of `read` in the order of [`App::documents`]. The table comes first, then the rows in
/// the order of `paths`. The reads of one row come in the order of [`detail_reads`].
fn order_of(read: &Read, paths: &[String]) -> (usize, usize) {
    let place = |path: &str| paths.iter().position(|p| p == path).unwrap_or(paths.len()) + 1;
    match read {
        Read::Records => (0, 0),
        Read::Who(path) => (place(path), 0),
        Read::Behind(path) => (place(path), 1),
        Read::SameRelease(path) => (place(path), 2),
    }
}

/// The name of `read` on the status line.
fn read_name(read: &Read) -> String {
    match read {
        Read::Records => Screen::Records.command(),
        Read::Who(path) => format!("who of {path}"),
        Read::Behind(path) => format!("behind of {path}"),
        Read::SameRelease(path) => format!("same-release of {path}"),
    }
}

/// The line of `failure`, a failure of `read`: the name of the read, and the words of the failure.
fn failure_line(read: &Read, failure: &Failure) -> String {
    format!("{}: {}", read_name(read), failure.words)
}

/// The documents of `read`, with their types. A document that does not read as its type is a
/// failure of the read.
fn typed(read: &Read, documents: Vec<Document>) -> Result<Got, Failure> {
    let typed = match read {
        Read::Records | Read::Who(_) => Typed::Verify(Box::new(one(&documents)?)),
        Read::Behind(_) => Typed::Behind(Box::new(one(&documents)?)),
        Read::SameRelease(_) => Typed::Chains(
            documents
                .iter()
                .map(|d| of_document(&d.document))
                .collect::<Result<_, _>>()?,
        ),
    };
    Ok(Got { documents, typed })
}

/// The one document of `documents`, read into its type.
fn one<T: DeserializeOwned>(documents: &[Document]) -> Result<T, Failure> {
    match documents {
        [only] => of_document(&only.document),
        _ => Err(Failure {
            words: format!("{} documents, and the read gives one", documents.len()),
            refusal: None,
        }),
    }
}

/// `document`, read into its type.
fn of_document<T: DeserializeOwned>(document: &serde_json::Value) -> Result<T, Failure> {
    T::deserialize(document).map_err(|e| Failure {
        words: format!("the document does not read: {e}"),
        refusal: None,
    })
}
