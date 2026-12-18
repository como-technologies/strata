//! The state of the UI, and what each key does to it.
//!
//! The state holds no terminal and makes no read. A key asks for a read with
//! [`App::take_wanted`], and the loop of the binary gives each answer back with [`App::answer`].
//! So a read runs off the thread of the UI, and a test drives the keys and the answers with no
//! terminal and no network.

use std::collections::{BTreeMap, BTreeSet};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use strata::config::Config;
use strata::ops::Listing;

use crate::detail::{Line, Part};
use crate::failure::Failure;
use crate::read::{Answer, Document, Read, Settings};
use crate::screen::Screen;
use crate::table::TableRow;
use crate::{profiles, records};

mod held;

use held::typed;
pub use held::{Got, Held, Typed};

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
    /// The detail of one row of the table of a screen: the key of the row, such as the path of a
    /// record.
    Row(Screen, String),
}

/// A line that the status line edits after `:` or `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The name of a screen, after `:`.
    Command(String),
    /// The text of the filter, after `/`.
    Filter(String),
}

/// The state of the UI.
#[derive(Debug, Clone)]
pub struct App {
    header: Header,
    paths: Vec<String>,
    answers: BTreeMap<Read, Held>,
    asked: Vec<Read>,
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
    /// The UI on `screen`, with the records of `settings`. It asks for the read of the screen at
    /// once. A glob that strata cannot read leaves the table of `:records` empty, and the status
    /// line says why.
    pub fn new(header: Header, settings: &Settings, screen: Screen) -> App {
        let mut app = App {
            header,
            paths: Vec::new(),
            answers: BTreeMap::new(),
            asked: Vec::new(),
            wanted: Vec::new(),
            view: View::Table(screen),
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
        app.ask(screen_read(screen));
        app
    }

    /// Read the files of the glob.
    fn load(&mut self, settings: &Settings) {
        match settings.paths() {
            Ok(paths) => self.paths = paths.iter().map(|p| p.display().to_string()).collect(),
            Err(e) => {
                self.paths.clear();
                self.status = Failure::of_error(&e).words;
            }
        }
    }

    /// Ask for `read`, and note that it waits.
    fn ask(&mut self, read: Read) {
        self.note_asked(&read);
        self.answers.insert(read.clone(), Held::Waiting);
        self.wanted.push(read);
    }

    /// Keep the place of `read` in the order of [`App::documents`]: the order of its first ask.
    fn note_asked(&mut self, read: &Read) {
        if !self.answers.contains_key(read) {
            self.asked.push(read.clone());
        }
    }

    /// Ask for `read` when no answer is kept: a move back and forth reads Palette one time.
    fn ask_once(&mut self, read: Read) {
        if !self.answers.contains_key(&read) {
            self.ask(read);
        }
    }

    /// Ask for the detail of each row of the screen, as Enter on each row asks. `--print` with
    /// `--json` writes the documents of each row so.
    pub fn ask_details(&mut self) {
        let screen = self.screen();
        let keys: Vec<String> = self.rows_of(screen).into_iter().map(|r| r.key).collect();
        for key in keys {
            for read in self.row_reads(screen, &key) {
                self.ask_once(read);
            }
        }
    }

    /// The reads of the detail of the row `key` of `screen`.
    fn row_reads(&self, screen: Screen, key: &str) -> Vec<Read> {
        match screen {
            Screen::Records => detail_reads(key).to_vec(),
            Screen::Profiles if self.paths.is_empty() => vec![Read::Consumers(key.to_string())],
            Screen::Profiles => vec![Read::BehindAll, Read::Consumers(key.to_string())],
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
            Some(first) => self.status = self.failure_line(&read, first),
            None if self.status == READING_AGAIN => self.status.clear(),
            None => {}
        }
        if failures.is_empty() {
            self.note(KeyState::Works);
        }
        for failure in &failures {
            self.note(KeyState::of(failure));
        }
        self.note_asked(&read);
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
                Some(screen) => self.show(screen),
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

    /// Show the table of `screen`, and ask for its read when no answer is kept. Another screen
    /// starts with no filter, on its first row.
    fn show(&mut self, screen: Screen) {
        if self.screen() != screen {
            self.filter.clear();
            self.selected = 0;
        }
        self.view = View::Table(screen);
        self.status.clear();
        self.ask_once(screen_read(screen));
    }

    /// Move the selection by `step` rows, inside the rows that the filter keeps.
    fn go(&mut self, step: isize) {
        let count = self.rows().len();
        if count == 0 || !matches!(self.view, View::Table(_)) {
            return;
        }
        self.selected = self.selected.saturating_add_signed(step).min(count - 1);
    }

    /// The key of the selected row, when the table has one.
    fn selected_key(&self) -> Option<String> {
        self.rows().into_iter().nth(self.selected).map(|r| r.key)
    }

    /// Open the selected row, and ask for the reads of its detail that no answer keeps.
    fn open(&mut self) {
        let View::Table(screen) = self.view else {
            return;
        };
        let Some(key) = self.selected_key() else {
            return;
        };
        for read in self.row_reads(screen, &key) {
            self.ask_once(read);
        }
        self.view = View::Row(screen, key);
    }

    /// Go back from a row to its table, or clear the filter of the table.
    fn back(&mut self) {
        match self.view {
            View::Row(screen, _) => self.view = View::Table(screen),
            View::Table(_) => {
                self.filter.clear();
                self.selected = 0;
            }
        }
    }

    /// Mark the selected row, or clear its mark.
    fn mark(&mut self) {
        let Some(key) = self.selected_key() else {
            return;
        };
        if !self.marks.remove(&key) {
            self.marks.insert(key);
        }
    }

    /// Read the reads of the view again: the table, or the detail of the row.
    fn read_again(&mut self) {
        match self.view.clone() {
            View::Table(screen) => self.ask(screen_read(screen)),
            View::Row(screen, key) => {
                for read in self.row_reads(screen, &key) {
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

    /// The screen of the view: the screen of the table, or of the row.
    pub fn screen(&self) -> Screen {
        match self.view {
            View::Table(screen) | View::Row(screen, _) => screen,
        }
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

    /// True when the row of `key` has a mark.
    pub fn marked(&self, key: &str) -> bool {
        self.marks.contains(key)
    }

    /// True while the read of the table of `screen` runs.
    pub fn waiting(&self, screen: Screen) -> bool {
        matches!(self.answers.get(&screen_read(screen)), Some(Held::Waiting))
    }

    /// The rows of the table of the view that the filter keeps.
    pub fn rows(&self) -> Vec<TableRow> {
        self.rows_of(self.screen())
            .into_iter()
            .filter(|row| row.holds(&self.filter))
            .collect()
    }

    /// Each row of the table of `screen`, with no filter.
    pub fn rows_of(&self, screen: Screen) -> Vec<TableRow> {
        match screen {
            Screen::Records => {
                let waiting = self.waiting(screen);
                self.records()
                    .iter()
                    .map(|row| row.table_row(waiting))
                    .collect()
            }
            Screen::Profiles => self
                .listing()
                .into_iter()
                .flat_map(|l| l.profiles.iter().flatten())
                .map(profiles::table_row)
                .collect(),
        }
    }

    /// The lines of the detail of the row `key` of `screen`. `None` when the screen holds no such
    /// row.
    pub fn detail(&self, screen: Screen, key: &str) -> Option<Vec<Line>> {
        match screen {
            Screen::Records => Some(self.record_detail(key)?.lines()),
            Screen::Profiles => Some(self.profile_detail(key)?.lines()),
        }
    }

    /// The detail of the row of the record `path`. `None` when the glob holds no such record.
    fn record_detail(&self, path: &str) -> Option<records::Detail<'_>> {
        let row = self.records().into_iter().find(|r| r.path == path)?;
        Some(records::Detail {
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

    /// The detail of the row of the profile version `uid`. `None` when the listing holds no such
    /// version.
    fn profile_detail(&self, uid: &str) -> Option<profiles::Detail<'_>> {
        let profile = profiles::profile(self.listing()?, uid)?;
        Some(profiles::Detail {
            profile,
            glob: &self.header.records,
            records: !self.paths.is_empty(),
            behind: self.part(&Read::BehindAll, |t| match t {
                Typed::Behind(b) => Some(b.as_ref()),
                _ => None,
            }),
            consumers: self.part(&Read::Consumers(uid.to_string()), |t| match t {
                Typed::Consumers(c) => Some(c.as_ref()),
                _ => None,
            }),
        })
    }

    /// Each row of the screen `:records`, with no filter.
    fn records(&self) -> Vec<records::Row<'_>> {
        let summary = match self.answers.get(&Read::Records) {
            Some(Held::Got(Got {
                typed: Typed::Verify(summary),
                ..
            })) => Some(summary.as_ref()),
            _ => None,
        };
        records::rows(&self.paths, summary)
    }

    /// The document of `list` of the screen `:profiles`, when a read gave it.
    fn listing(&self) -> Option<&Listing> {
        match self.answers.get(&Read::Profiles) {
            Some(Held::Got(Got {
                typed: Typed::List(listing),
                ..
            })) => Some(listing.as_ref()),
            _ => None,
        }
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

    /// Each document that the screen holds, in the order of the first ask of its reads. The table
    /// comes first, then the detail of each row that a read gave.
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
            .filter_map(|(read, held)| Some(self.failure_line(read, held.failures().first()?)))
            .collect()
    }

    /// Each read and its answer, in the order of the first ask of each read.
    fn held_in_order(&self) -> Vec<(&Read, &Held)> {
        self.asked
            .iter()
            .filter_map(|read| Some((read, self.answers.get(read)?)))
            .collect()
    }

    /// The name of `read` on the status line.
    fn read_name(&self, read: &Read) -> String {
        match read {
            Read::Records => Screen::Records.command(),
            Read::Who(path) => format!("who of {path}"),
            Read::Behind(path) => format!("behind of {path}"),
            Read::SameRelease(path) => format!("same-release of {path}"),
            Read::Profiles => Screen::Profiles.command(),
            Read::BehindAll => format!("behind of {}", self.header.records),
            Read::Consumers(uid) => format!("consumers of {uid}"),
        }
    }

    /// The line of `failure`, a failure of `read`: the name of the read, and the words of the
    /// failure.
    fn failure_line(&self, read: &Read, failure: &Failure) -> String {
        format!("{}: {}", self.read_name(read), failure.words)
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

/// The read of the table of `screen`.
fn screen_read(screen: Screen) -> Read {
    match screen {
        Screen::Records => Read::Records,
        Screen::Profiles => Read::Profiles,
    }
}

/// The headings of the columns of the table of `screen`.
pub fn columns(screen: Screen) -> &'static [&'static str] {
    match screen {
        Screen::Records => &records::COLUMNS,
        Screen::Profiles => &profiles::COLUMNS,
    }
}
