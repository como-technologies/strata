//! `--print SCREEN`: one screen on standard output, with no UI. The book, the tests, and the live
//! script read a screen so.

use serde::Serialize;

use crate::app::App;
use crate::draw;
use crate::read::{Document, Reader};

/// The schema id of the document that `--print SCREEN --json` writes.
pub const PRINT_SCHEMA: &str = "strata-tui-screen/1";

/// The document that `--print SCREEN --json` writes: each document of the screen and its rows.
/// Each one has the arguments of `strata` that print the same document.
#[derive(Debug, Serialize)]
pub struct Printed<'a> {
    /// The schema id of this document.
    pub schema: &'static str,
    /// The screen, with its colon, such as `:records` or `:packs kubernetes`.
    pub screen: String,
    /// The documents, in the order of the reads: the screen, then the rows in the order of the
    /// table.
    pub documents: Vec<&'a Document>,
}

/// Run each read that `app` asks for with `reader`, until it asks for no more. [`App::failures`]
/// then names each read that failed.
pub fn read_all(app: &mut App, reader: &mut Reader) {
    loop {
        let wanted = app.take_wanted();
        if wanted.is_empty() {
            return;
        }
        for read in wanted {
            let answer = reader.read(&read);
            app.answer(read, answer);
        }
    }
}

/// The text of the view of `app`, as the UI draws it, with no frame: the table, or the lines of a
/// detail.
pub fn text(app: &App) -> String {
    draw::view_text(app)
}

/// The document of the view of `app`: each document that its reads gave.
pub fn printed(app: &App) -> Printed<'_> {
    Printed {
        schema: PRINT_SCHEMA,
        screen: app.view().command(),
        documents: app.documents(),
    }
}
