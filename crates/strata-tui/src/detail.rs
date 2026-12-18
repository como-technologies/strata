//! The detail of a row, as each screen gives it: the state of each read of the row, and the lines
//! that the frame draws.

use crate::failure::Failure;

/// The status of a row or a part whose read runs.
pub const READING: &str = "reading";

/// The state of one read of the detail of a row.
#[derive(Debug)]
pub enum Part<'a, T: ?Sized> {
    /// No read asked for it yet.
    NotRead,
    /// The read runs.
    Reading,
    /// The read gave its document.
    Got(&'a T),
    /// The read failed.
    Failed(&'a Failure),
}

// A part holds references only, so it is a copy for each `T`. A derive asks `T` to be a copy too.
impl<T: ?Sized> Clone for Part<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: ?Sized> Copy for Part<'_, T> {}

/// One line of a detail: a heading, or a line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// The heading of a part, with the command that gives it.
    Heading(String),
    /// A line of a part.
    Text(String),
    /// A line of a read that failed: the error code of Palette first.
    Failed(String),
    /// A line of a pack that Enter opens on the screen `:packs`. `j` and `k` select one of them.
    Pack(String),
}

/// The lines of one part: its state, or the lines that `got` gives from its document.
pub(crate) fn part_lines<T: ?Sized>(
    part: Part<'_, T>,
    got: impl FnOnce(&T) -> Vec<Line>,
) -> Vec<Line> {
    match part {
        Part::NotRead => Vec::new(),
        Part::Reading => vec![Line::Text(READING.to_string())],
        Part::Got(document) => got(document),
        Part::Failed(failure) => vec![Line::Failed(failure.words.clone())],
    }
}
