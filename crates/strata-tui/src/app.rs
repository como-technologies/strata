//! The state of the UI, and what each key does to it.
//!
//! The state holds no terminal and makes no read. A key asks for a read with
//! [`App::take_wanted`], and the loop of the binary gives each answer back with [`App::answer`].
//! So a read runs off the thread of the UI, and a test drives the keys and the answers with no
//! terminal and no network.

use std::collections::BTreeMap;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::clusters::{self, REPAVE_QUESTION};
use crate::compare::{Compared, DIFF_QUESTION, REPAVE, RefCommand};
use crate::detail::{NO_RECORD, Part};
use crate::failure::Failure;
use crate::packs::{PackName, Place};
use crate::profiles::{self, IMPACT_QUESTION};
use crate::read::{Answer, Document, Read, RolesAnswer, Settings};
use crate::screen::Screen;
use crate::table::{Table, TableRow};
use crate::write::{Pending, Write, Written};

mod actions;
mod glob;
mod header;
mod held;
mod screens;
mod view;

pub use actions::NOTHING_WRITTEN;
use glob::Glob;
pub use header::{Header, KeyState, Roles};
use held::typed;
pub use held::{Got, Held, NO_ERROR_GIVEN, Typed};
pub use view::View;

/// The keys of the UI, and what each one does: the help that `?` shows.
pub const KEYS: [(&str, &str); 17] = [
    (
        ":",
        "open a screen, such as :records, :packs NAME, or :compare A B",
    ),
    ("/", "keep the rows that hold a text"),
    ("Enter", "open the row"),
    ("Esc", "go back, or clear the filter"),
    (
        "Space",
        "mark a row of :records, :profiles, or :clusters, or a pack version, or clear its mark",
    ),
    ("d", "open the diff of the two marked rows, side by side"),
    (
        "s",
        "write the record of the row, as strata snapshot -o writes it",
    ),
    (
        "c",
        "write the candidate file of the row, as strata candidate -o writes it",
    ),
    (
        "o",
        "write the report of the screen, as the --format of its command writes it",
    ),
    (
        "a",
        "ask Palette about a move to the newest version, as strata behind asks it",
    ),
    (
        "R",
        "ask Palette whether a move replaces the nodes of a cluster, also in a diff",
    ),
    ("S", "show whether the marked records are one release"),
    ("?", "show each key, or go back"),
    ("r", "read the screen again from Palette"),
    ("j, Down", "go to the next row, or the next line of a diff"),
    ("k, Up", "go to the row before, or the line before"),
    ("q, Ctrl-C", "end the UI"),
];

/// The status line after `d` with no two marked rows.
pub const MARK_TWO: &str = "mark two rows with Space, then press d";

/// The status line after `S` with fewer than two marked records.
pub const MARK_RECORDS: &str = "mark two or more records of :records with Space, then press S";

/// The status line after `r`, until an answer comes.
pub const READING_AGAIN: &str = "reading again";

/// A view to go back to with Esc, with its selection and its filter.
#[derive(Debug, Clone)]
struct Back {
    view: View,
    selected: usize,
    filter: String,
}

/// A line that the status line edits after `:`, `/`, `s`, `c`, or `o`, or a question that it asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The name of a screen, after `:`.
    Command(String),
    /// The text of the filter, after `/`.
    Filter(String),
    /// The path of the file that `s`, `c`, or `o` writes. Enter writes it.
    Path {
        /// What the key writes.
        pending: Pending,
        /// The path, which the person can edit.
        path: String,
    },
    /// The second question, for a path that exists: `y` writes over the file.
    Replace(Write),
}

/// The state of the UI.
#[derive(Debug, Clone)]
pub struct App {
    header: Header,
    glob: Glob,
    answers: BTreeMap<Read, Held>,
    asked: Vec<Read>,
    wanted: Vec<Read>,
    view: View,
    back: Vec<Back>,
    help: bool,
    selected: usize,
    filter: String,
    input: Option<Input>,
    marks: Vec<String>,
    status: String,
    key: KeyState,
    roles: Roles,
    quit: bool,
    scope: Vec<String>,
    writes: Vec<Write>,
    written: Vec<(Write, Written)>,
    moves: BTreeMap<String, String>,
}

impl App {
    /// The UI on `screen`, with the records of `settings`. It asks for the reads of the screen at
    /// once. A glob that matches no file leaves the records empty, and the status line says so.
    /// Then no screen asks for a read of the glob, so no read fails for it. A glob that strata
    /// cannot read, such as a pattern that is not valid, leaves the records empty too. But each
    /// read of the glob runs, and fails as `verify` of the glob does. The header shows that the
    /// roles of the key are reading until [`App::answer_roles`]: the binary reads them first.
    pub fn new(header: Header, settings: &Settings, screen: Screen) -> App {
        App::at(header, settings, View::of(screen))
    }

    /// The UI on `view`, as [`App::new`] opens a screen. `--print` opens a view that `:` names.
    pub fn at(header: Header, settings: &Settings, view: View) -> App {
        let mut app = App {
            header,
            glob: Glob::Unread,
            answers: BTreeMap::new(),
            asked: Vec::new(),
            wanted: Vec::new(),
            view,
            back: Vec::new(),
            help: false,
            selected: 0,
            filter: String::new(),
            input: None,
            marks: Vec::new(),
            status: String::new(),
            key: KeyState::NotRead,
            roles: Roles::Reading,
            quit: false,
            scope: settings.scope_args(),
            writes: Vec::new(),
            written: Vec::new(),
            moves: BTreeMap::new(),
        };
        app.load(settings);
        for read in app.reads_of(&app.view) {
            app.ask(read);
        }
        app
    }

    /// Read the files of the glob. The status line says when the glob holds no record, or why
    /// strata cannot read it.
    fn load(&mut self, settings: &Settings) {
        self.glob = match settings.paths() {
            Ok(paths) => {
                if paths.is_empty() {
                    self.status = NO_RECORD.to_string();
                }
                Glob::Files(paths.iter().map(|p| p.display().to_string()).collect())
            }
            Err(e) => {
                self.status = Failure::of_error(&e).words;
                Glob::Unread
            }
        };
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

    /// Ask for the reads of each row of the table, as Enter on each row asks. `--print` with
    /// `--json` writes the documents of each row so.
    pub fn ask_details(&mut self) {
        let keys: Vec<String> = self
            .table_of(&self.view)
            .map_or_else(Vec::new, |t| t.rows.into_iter().map(|r| r.key).collect());
        for key in keys {
            let Some(view) = self.opens(&key) else {
                continue;
            };
            for read in self.reads_of(&view) {
                self.ask_once(read);
            }
        }
    }

    /// The reads that the keys asked for since the last call, in order.
    pub fn take_wanted(&mut self) -> Vec<Read> {
        std::mem::take(&mut self.wanted)
    }

    /// Keep `answer`, the answer of `read`. A read that failed sets the status line and the header:
    /// it gave no document, or the command of a document exits 2 on it. The screen stays. The
    /// answer of `r`, or of `a` on a record, clears the line that says that the read runs.
    pub fn answer(&mut self, read: Read, answer: Answer) {
        let held = match answer.and_then(|documents| typed(&read, documents)) {
            Ok(got) => Held::Got(got),
            Err(failure) => Held::Failed(failure),
        };
        let failures = held.failures();
        match failures.first() {
            Some(first) => self.status = self.failure_line(&read, first),
            None if self.status == READING_AGAIN || self.asks(&read) => {
                self.status.clear();
            }
            None => {}
        }
        if failures.is_empty() {
            self.note(KeyState::Works);
        }
        for failure in &failures {
            self.note(KeyState::of(failure, self.failure_line(&read, failure)));
        }
        self.note_asked(&read);
        self.answers.insert(read, held);
    }

    /// Keep `answer`, the answer of the read of the roles of the key. A failure shows in the header
    /// only: the screens and the status line stay.
    pub fn answer_roles(&mut self, answer: RolesAnswer) {
        self.roles = match answer {
            Ok(roles) => Roles::Got(roles),
            Err(failure) => Roles::Failed(failure),
        };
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
            KeyCode::Char('d') => self.diff(),
            KeyCode::Char('s') => self.record(),
            KeyCode::Char('c') => self.candidate(),
            KeyCode::Char('o') => self.report(),
            KeyCode::Char('a') => match &self.view {
                View::Row(Screen::Profiles, _) => self.ask_impact(),
                _ => self.ask_move(),
            },
            KeyCode::Char('R') if matches!(self.view, View::Diff(_)) => self.repave_diff(),
            KeyCode::Char('R') => self.ask_repave(),
            KeyCode::Char('S') => self.same_release(),
            KeyCode::Char('j') | KeyCode::Down => self.go(1),
            KeyCode::Char('k') | KeyCode::Up => self.go(-1),
            KeyCode::Enter => self.open(),
            KeyCode::Esc => self.back(),
            _ => {}
        }
    }

    /// Edit the line of `:`, `/`, or a path with the key `code`, or answer the question of a file
    /// that exists.
    fn edit(&mut self, code: KeyCode) {
        if let Some(Input::Replace(_)) = &self.input {
            self.answer_replace(code);
            return;
        }
        let Some(input) = &mut self.input else {
            return;
        };
        let text = match input {
            Input::Command(text) | Input::Filter(text) | Input::Path { path: text, .. } => text,
            Input::Replace(_) => return,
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
                match input {
                    Input::Filter(_) => self.filter.clear(),
                    Input::Path { .. } => self.status = NOTHING_WRITTEN.to_string(),
                    Input::Command(_) | Input::Replace(_) => {}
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
            Some(Input::Command(text)) => match View::named(&text) {
                Some(view) => {
                    self.go_to(view);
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
            Some(Input::Path { pending, path }) => self.confirm(pending, &path),
            Some(Input::Replace(_)) | None => {}
        }
    }

    /// Open `view`, and ask for its reads that no answer keeps. Esc goes back to the view before,
    /// with its selection and its filter.
    fn go_to(&mut self, view: View) {
        let back = Back {
            view: std::mem::replace(&mut self.view, view),
            selected: self.selected,
            filter: std::mem::take(&mut self.filter),
        };
        self.back.push(back);
        self.selected = 0;
        for read in self.reads_of(&self.view) {
            self.ask_once(read);
        }
    }

    /// Open the versions of `pack` on the screen `:packs`. A pack line of the detail of a row
    /// opens its pack so.
    fn open_pack(&mut self, pack: PackName) {
        self.go_to(View::Packs(Place::Versions(pack)));
    }

    /// Move the selection by `step` rows, inside the rows that the filter keeps. In the detail of
    /// a row, move it over the pack lines.
    fn go(&mut self, step: isize) {
        let count = match &self.view {
            View::Row(..) => self.detail_packs().len(),
            view if view.is_table() => self.rows().len(),
            view if view.scrolls() => self.lines().len(),
            _ => 0,
        };
        if count == 0 {
            return;
        }
        self.selected = self.selected.saturating_add_signed(step).min(count - 1);
    }

    /// The key of the selected row, when the view is a table with one.
    fn selected_key(&self) -> Option<String> {
        if !self.view.is_table() {
            return None;
        }
        self.rows().into_iter().nth(self.selected).map(|r| r.key)
    }

    /// Open the selected row, or the selected pack line of the detail of a row.
    fn open(&mut self) {
        if let View::Row(..) = &self.view {
            if let Some(pack) = self.detail_packs().into_iter().nth(self.selected) {
                self.open_pack(pack);
            }
            return;
        }
        let Some(key) = self.selected_key() else {
            return;
        };
        if let Some(view) = self.opens(&key) {
            self.go_to(view);
        }
    }

    /// The view that Enter opens on the row `key` of the table.
    fn opens(&self, key: &str) -> Option<View> {
        match &self.view {
            View::Table(screen @ (Screen::Records | Screen::Profiles | Screen::Clusters)) => {
                Some(View::Row(*screen, key.to_string()))
            }
            View::Table(Screen::Registries) => Some(View::Packs(Place::Named {
                registry: Some(key.to_string()),
            })),
            View::Packs(Place::Named { registry }) => self
                .named_packs(registry.as_deref())
                .into_iter()
                .find(|p| p.key() == key)
                .and_then(|p| p.pack_name())
                .map(|pack| View::Packs(Place::Versions(pack))),
            View::Packs(Place::Versions(_)) => Some(View::Packs(Place::Version(key.to_string()))),
            _ => None,
        }
    }

    /// Go back to the view before. In a table with a filter, clear the filter first.
    fn back(&mut self) {
        if self.view.is_table() && !self.filter.is_empty() {
            self.filter.clear();
            self.selected = 0;
            return;
        }
        match self.back.pop() {
            Some(back) => {
                self.view = back.view;
                self.selected = back.selected;
                self.filter = back.filter;
            }
            None => self.selected = 0,
        }
    }

    /// Mark the selected row, or clear its mark, in a view whose rows `d` compares: see
    /// [`View::marks`].
    fn mark(&mut self) {
        let Some(key) = self.selected_key().filter(|_| self.view.marks()) else {
            return;
        };
        match self.marks.iter().position(|m| *m == key) {
            Some(at) => {
                self.marks.remove(at);
            }
            None => self.marks.push(key),
        }
    }

    /// Open the diff of the two marked rows, side by side: see [`App::two_marked`]. With no two
    /// marked rows, the status line says what to do.
    fn diff(&mut self) {
        match self.two_marked() {
            Some((a, b)) => self.go_to(View::Diff(Compared::new(&a, &b))),
            None => self.status = MARK_TWO.to_string(),
        }
    }

    /// The two marked rows that `d` compares, A first.
    ///
    /// When the table of the view holds two marked rows, they go in the order of the table. The
    /// versions of a pack come newest first, so two versions go the older first. Else the two
    /// marks of the session go in the order of the marks, such as a record and then a cluster.
    /// `None` with no such two rows.
    fn two_marked(&self) -> Option<(String, String)> {
        let rows = self.table_of(&self.view).map(|t| t.rows);
        let mut here: Vec<String> = rows
            .into_iter()
            .flatten()
            .map(|r| r.key)
            .filter(|key| self.marked(key))
            .collect();
        if matches!(self.view, View::Packs(Place::Versions(_))) {
            here.reverse();
        }
        match (here.as_slice(), self.marks.as_slice()) {
            ([a, b], _) | (_, [a, b]) => Some((a.clone(), b.clone())),
            _ => None,
        }
    }

    /// In a diff that `compare A B --repave` takes, add the answer of Palette to it, and name the
    /// question on the status line. Else the status line gives the error of the rule of
    /// `--repave`, which says why it asks nothing: see [`Compared::repave_check`].
    fn repave_diff(&mut self) {
        let View::Diff(compared) = &self.view else {
            return;
        };
        if let Err(e) = compared.repave_check() {
            self.status = Failure::of_error(&e).words;
            return;
        }
        let command = compared.repave_command();
        self.status = format!("R asks Palette: {DIFF_QUESTION} {command}");
        // the view takes the place of the diff, so Esc goes back to the view before the diff
        self.view = View::Diff(Compared {
            repave: true,
            ..compared.clone()
        });
        for read in self.reads_of(&self.view) {
            self.ask_once(read);
        }
    }

    /// Ask Palette the repave question about the cluster of the detail, and name the question on
    /// the status line. Enter and `r` do not ask it: see [`REPAVE_QUESTION`].
    fn ask_repave(&mut self) {
        let Some(cluster) = self.detail_cluster(&self.view) else {
            return;
        };
        let command = clusters::repave_command(&cluster.reference());
        let read = Read::Repave(cluster);
        if !self.readable(&read) {
            self.status = format!("{NO_RECORD}: R asks Palette no question");
            return;
        }
        self.ask(read);
        self.status = format!("R asks Palette: {REPAVE_QUESTION} {command}");
    }

    /// On the detail of a profile version, ask Palette about the moves of the records of the glob,
    /// as `behind GLOB` asks it. The status line names the question. Enter and `r` read
    /// `behind GLOB --no-impact`: see [`IMPACT_QUESTION`].
    fn ask_impact(&mut self) {
        let View::Row(Screen::Profiles, _) = &self.view else {
            return;
        };
        if !self.readable(&Read::Impact) {
            self.status = format!("{NO_RECORD}: a asks Palette no question");
            return;
        }
        self.ask(Read::Impact);
        let command = profiles::impact_command(&self.header.records);
        self.status = format!("a asks Palette: {IMPACT_QUESTION} {command}");
    }

    /// Open the answer of `same-release` for the marked records, in the order of the glob. With
    /// fewer than two marked records, the status line says what to do.
    fn same_release(&mut self) {
        let records: Vec<String> = self
            .glob
            .files()
            .iter()
            .filter(|path| self.marked(path))
            .cloned()
            .collect();
        if records.len() < 2 {
            self.status = MARK_RECORDS.to_string();
            return;
        }
        self.go_to(View::Release(records));
    }

    /// Read the reads of the view again: the table, or the detail of the row.
    fn read_again(&mut self) {
        for read in self.reads_of(&self.view) {
            self.ask(read);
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

    /// The roles of the key, as the header shows them.
    pub fn roles(&self) -> &Roles {
        &self.roles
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

    /// The index of the selected row, in the rows that the filter keeps. In the detail of a row,
    /// the index of the selected pack line. In a diff and in the answer of `same-release`, the
    /// index of the first line that shows.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// True when the row of `key` has a mark.
    pub fn marked(&self, key: &str) -> bool {
        self.marks.iter().any(|m| m == key)
    }

    /// True while a read of the view runs.
    pub fn waiting(&self) -> bool {
        self.waiting_on(&self.view)
    }

    /// True while a read of `view` runs.
    fn waiting_on(&self, view: &View) -> bool {
        self.reads_of(view)
            .iter()
            .any(|read| matches!(self.answers.get(read), Some(Held::Waiting)))
    }

    /// The table of the view, with the rows that the filter keeps. `None` for a view that is no
    /// table.
    pub fn table(&self) -> Option<Table> {
        self.table_of(&self.view).map(|t| t.kept(&self.filter))
    }

    /// The rows of the table of the view that the filter keeps.
    pub fn rows(&self) -> Vec<TableRow> {
        self.table().map(|t| t.rows).unwrap_or_default()
    }

    /// The part of a view that the answer of `read` gives, through `pick`.
    fn part<T: ?Sized>(&self, read: &Read, pick: fn(&Got) -> Option<&T>) -> Part<'_, T> {
        match self.answers.get(read) {
            None => Part::NotRead,
            Some(Held::Waiting) => Part::Reading,
            Some(Held::Failed(failure)) => Part::Failed(failure),
            Some(Held::Got(got)) => pick(got).map_or(Part::NotRead, Part::Got),
        }
    }

    /// Each document that the session holds, in the order of the first ask of its reads. The view
    /// comes first, then the rows in the order of the table.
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

    /// The line of each read that failed, in the order of [`App::documents`], then the line of
    /// each write that failed. A line names the read and its first failure, or the file, as the
    /// status line does. `--print` writes these lines to standard error.
    pub fn failures(&self) -> Vec<String> {
        let reads = self
            .held_in_order()
            .into_iter()
            .filter_map(|(read, held)| Some(self.failure_line(read, held.failures().first()?)));
        let writes = self.written.iter().filter_map(|(write, written)| {
            let failure = written.as_ref().err()?;
            Some(actions::write_failure_line(write, failure))
        });
        reads.chain(writes).collect()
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
            Read::SameRelease(path) => format!("{} of {path}", RefCommand::SameRelease.as_str()),
            Read::Profiles => Screen::Profiles.command(),
            Read::BehindAll => format!("behind of {}", self.header.records),
            Read::Impact => format!("the impact of the moves of {}", self.header.records),
            Read::Consumers(uid) => format!("consumers of {uid}"),
            Read::Clusters => Screen::Clusters.command(),
            Read::Compare(a, b) => format!("compare of {a} {b}"),
            Read::CompareRepave(a, b) => format!("compare of {a} {b} {REPAVE}"),
            Read::OneRelease(records) => {
                format!(
                    "{} of {}",
                    RefCommand::SameRelease.as_str(),
                    records.join(" ")
                )
            }
            Read::Releases(cluster) => format!("records of {}", cluster.reference()),
            Read::Repave(cluster) => format!("the repave question of {}", cluster.reference()),
            Read::Selects(filter) => format!("clusters of the filter {filter}"),
            Read::Registries => Screen::Registries.command(),
            Read::Packs { name, .. } => format!("packs of {name}"),
            Read::PackConsumers(reference) => format!("consumers of {reference}"),
            Read::Move { path, pin } => format!("the move of {pin} in {path}"),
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
