//! The view under the header, and the view that `:` and a text name.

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
    /// runs, and `packs NAME A B` opens the diff of the versions `A` and `B`.
    pub fn named(text: &str) -> Option<View> {
        let text = text.trim();
        let text = text.strip_prefix(':').unwrap_or(text);
        let mut words = text.split_whitespace();
        let screen = Screen::named(words.next()?)?;
        let rest: Vec<&str> = words.collect();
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
                Some(View::Packs(Place::Diff(pack(name, a), pack(name, b))))
            }
            _ => None,
        }
    }

    /// The screen of the view.
    pub fn screen(&self) -> Screen {
        match self {
            View::Table(screen) | View::Row(screen, _) => *screen,
            View::Packs(_) => Screen::Packs,
        }
    }

    /// The name of the view, as `:` opens it, such as `:packs kubernetes`.
    pub fn command(&self) -> String {
        match self {
            View::Packs(Place::Versions(p)) => format!("{} {}", Screen::Packs.command(), p.name),
            _ => self.screen().command(),
        }
    }

    /// True when the view is a table, whose rows `j`, `k`, Space, and Enter select.
    pub(super) fn is_table(&self) -> bool {
        matches!(
            self,
            View::Table(_) | View::Packs(Place::Named { .. } | Place::Versions(_))
        )
    }
}
