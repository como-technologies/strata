//! The view under the header, and the view that `:` and a text name.

use crate::compare::{Compared, REPAVE, RefCommand};
use crate::packs::{PackName, Place};
use crate::screen::Screen;

/// The view under the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// The table of a screen: `:records`, `:profiles`, `:clusters`, or `:registries`.
    Table(Screen),
    /// The detail of one row of the table of a screen: the key of the row, such as the path of a
    /// record.
    Row(Screen, String),
    /// A place of the screen `:packs`.
    Packs(Place),
    /// The diff of two refs, side by side: two marked rows, or `:compare A B`.
    Diff(Compared),
    /// Whether the records of the paths are one release: the marked records, or
    /// `:same-release A B ...`.
    Release(Vec<String>),
}

impl View {
    /// The view that `:` and the name of `screen` open.
    pub fn of(screen: Screen) -> View {
        match screen {
            Screen::Packs => View::Packs(Place::Named { registry: None }),
            Screen::Records | Screen::Profiles | Screen::Clusters | Screen::Registries => {
                View::Table(screen)
            }
        }
    }

    /// The view that `text` names after `:`, such as `records` or `packs NAME`. `None` for a text
    /// that names no view.
    ///
    /// `packs NAME` opens the versions of the pack. `packs NAME VERSION` opens where the version
    /// runs, and `packs NAME A B` opens the diff of the versions `A` and `B`. `compare A B` opens
    /// the diff of two refs, and `--repave` after them adds the answer of Palette.
    /// `same-release A B ...` opens the answer of `same-release` for two or more records.
    pub fn named(text: &str) -> Option<View> {
        let text = text.trim();
        let text = text.strip_prefix(':').unwrap_or(text);
        let mut words = text.split_whitespace();
        let first = words.next()?;
        let rest: Vec<&str> = words.collect();
        if let Some(command) = RefCommand::from_text(first) {
            return View::of_refs(command, &rest);
        }
        let screen = Screen::named(first)?;
        let pack = |name: &str, version: &str| {
            strata::reference::Ref::pack(None, name, version).to_string()
        };
        match (screen, rest.as_slice()) {
            (_, []) => Some(View::of(screen)),
            (Screen::Packs, [name]) => Some(View::Packs(Place::Versions(PackName {
                name: (*name).to_string(),
                registry: None,
            }))),
            (Screen::Packs, [name, version]) => {
                Some(View::Packs(Place::Version(pack(name, version))))
            }
            (Screen::Packs, [name, a, b]) => {
                Some(View::Diff(Compared::new(&pack(name, a), &pack(name, b))))
            }
            _ => None,
        }
    }

    /// The view of `command` on the refs `refs`. `None` when `compare` gets no two refs, or
    /// `same-release` gets fewer than two.
    fn of_refs(command: RefCommand, refs: &[&str]) -> Option<View> {
        match (command, refs) {
            (RefCommand::Compare, [a, b]) => Some(View::Diff(Compared::new(a, b))),
            (RefCommand::Compare, [a, b, option]) if *option == REPAVE => {
                Some(View::Diff(Compared {
                    repave: true,
                    ..Compared::new(a, b)
                }))
            }
            (RefCommand::SameRelease, [_, _, ..]) => Some(View::Release(
                refs.iter().map(|r| (*r).to_string()).collect(),
            )),
            _ => None,
        }
    }

    /// The screen of the view. `None` for a diff and for the answer of `same-release`, which no
    /// screen holds.
    pub fn screen(&self) -> Option<Screen> {
        match self {
            View::Table(screen) | View::Row(screen, _) => Some(*screen),
            View::Packs(_) => Some(Screen::Packs),
            View::Diff(_) | View::Release(_) => None,
        }
    }

    /// The name of the view, as `:` opens it, such as `:packs kubernetes` or `:compare A B`.
    pub fn command(&self) -> String {
        match self {
            View::Packs(Place::Versions(p)) => format!("{} {}", Screen::Packs.command(), p.name),
            View::Diff(compared) => compared.command(),
            View::Release(records) => crate::compare::release_command(records),
            View::Table(screen) | View::Row(screen, _) => screen.command(),
            View::Packs(_) => Screen::Packs.command(),
        }
    }

    /// True when the view is a table, whose rows `j`, `k`, Space, and Enter select.
    pub(super) fn is_table(&self) -> bool {
        matches!(
            self,
            View::Table(_) | View::Packs(Place::Named { .. } | Place::Versions(_))
        )
    }

    /// True when Space marks the rows of the view: the tables of `:records`, `:profiles`, and
    /// `:clusters`, and the versions of a pack. `d` opens `compare` on two marked rows, and the
    /// library refuses a row that `compare` does not take, such as a saved tag filter.
    pub(super) fn marks(&self) -> bool {
        matches!(
            self,
            View::Table(Screen::Records | Screen::Profiles | Screen::Clusters)
                | View::Packs(Place::Versions(_))
        )
    }

    /// True when `j` and `k` move the lines of the view: a diff and the answer of `same-release`
    /// can be longer than the terminal.
    pub(crate) fn scrolls(&self) -> bool {
        matches!(self, View::Diff(_) | View::Release(_))
    }
}
