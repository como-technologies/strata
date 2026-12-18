//! strata-tui shows the answers of strata on screens in a terminal, as `k9s` shows Kubernetes. A
//! person moves between the screens with keys. `strata tui` and `strata` on a terminal run it.
//!
//! Each screen holds the document of a command of strata: the document that its `--json` prints.
//! The screen draws that document, so the UI and the command always agree. The UI writes nothing
//! to Palette, and makes the reads of the commands. It asks Palette a question only on a key of
//! its own, or when the view names the question, such as `:compare A B --repave`. `a` asks
//! `behind` for the impact of a move, or `behind --pin` for the move of one pin, and `R` asks
//! `compare --repave`. `s`, `c`, and `o` write a local file, as a command writes it.
//!
//! The pieces:
//!
//! - [`read`]: the reads of a session. Each one runs a command through the library, and gives its
//!   document with the arguments of the command.
//! - [`app`]: the state of the UI, and what each key does to it. It makes no read: the binary runs
//!   each read off the thread of the UI, and gives the answer back.
//! - [`records`]: the screen `:records`, its rows, and the detail of a row.
//! - [`profiles`]: the screen `:profiles`, its rows, and the detail of a row.
//! - [`clusters`]: the screen `:clusters`, its rows, and the detail of a row.
//! - [`packs`]: the screen `:packs`: the packs that the scope names, the versions of one pack,
//!   and where each version runs.
//! - [`compare`]: the diff of two marked rows, side by side, and the answer of `same-release`
//!   for the marked records.
//! - [`registries`]: the screen `:registries`, one row for each registry in the scope.
//! - [`consumers`]: the readings of a document of `consumers` that failed, as each screen counts
//!   them.
//! - [`table`] and [`detail`]: the row of a table and the lines of a detail, as each screen gives
//!   them.
//! - [`draw`]: the frame and the views, with ratatui.
//! - [`console`]: the terminal, which the UI gives back at the end and after a panic.
//! - [`print`](mod@print): `--print SCREEN`, one screen with no UI.
//! - [`failure`]: a read that failed, with the error code of Palette.
//! - [`screen`]: the names of the screens.
//! - [`write`](mod@write): the files that the keys `s`, `c`, and `o` write.

pub mod app;
pub mod clusters;
pub mod compare;
pub mod console;
pub mod consumers;
pub mod detail;
pub mod draw;
pub mod failure;
pub mod packs;
pub mod print;
pub mod profiles;
pub mod read;
pub mod records;
pub mod registries;
pub mod screen;
pub mod table;
pub mod write;

/// The name of the tool, in the header and in each message.
pub const TOOL_NAME: &str = strata::TUI_BINARY;

// The routes and the answers of Palette that the tests of strata use, in the file that they use.
// The unit tests use some of them, so the others are dead code here.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../tests/common/palette.rs"]
mod routes;
