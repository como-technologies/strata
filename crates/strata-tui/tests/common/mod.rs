//! The helpers that two test files of strata-tui use.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{Value, json};
use strata::{TOOL_NAME, TOOL_VERSION};
use strata_tui::app::App;
use strata_tui::read::Document;

/// Press the keys of `keys` in order.
pub fn press(app: &mut App, keys: &[KeyCode]) {
    for code in keys {
        app.key(KeyEvent::new(*code, KeyModifiers::NONE));
    }
}

/// A document of strata with `schema` and the fields of `fields`.
pub fn strata_document(schema: &str, fields: Value) -> Vec<Document> {
    let mut document = json!({
        "schema": schema,
        "tool": {"name": TOOL_NAME, "version": TOOL_VERSION},
        "generatedAt": "2026-09-17T09:30:00Z",
    });
    for (key, value) in fields.as_object().unwrap() {
        document[key] = value.clone();
    }
    vec![Document {
        args: Vec::new(),
        document,
    }]
}
