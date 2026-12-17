//! The tag of binary data of YAML, `!!binary`.
//!
//! go-yaml reads a scalar with this tag as the text of its base64, and Kubernetes and Helm read
//! YAML with go-yaml. So a key with the tag can name a password for Helm, and a value of `kind` with
//! the tag can be `Secret` for Kubernetes. The parser of strata reads the base64 text, and gives
//! no tag. So strata cannot find such a key or such a value of `kind` in the parsed YAML.
//!
//! So each mask of strata that reads keys refuses a text that can hold the tag: see
//! [`no_binary_tag`]. Strata then writes no record and saves no file of the text.

use super::serialize_error;
use crate::error::Result;

/// The tag of binary data, in the short form that a text writes most often.
pub(super) const BINARY_TAG: &str = "!!binary";

/// The line breaks of go-yaml: a line feed, a carriage return, and the Unicode breaks NEL, LS, and
/// PS.
const LINE_BREAKS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

/// The byte order mark. go-yaml skips it at the start of a line.
const BOM: char = '\u{feff}';

/// The characters that start and stop a tag token in a line. go-yaml can read a tag after each of
/// them: a blank, the byte order mark, a quote, an indicator of a flow collection, `?`, and `:`.
/// The tag of binary data holds none of them, so a stop in a tag cannot hide the tag.
const TOKEN_BOUNDS: [char; 12] = [' ', '\t', BOM, '"', '\'', ',', '[', ']', '{', '}', '?', ':'];

/// True when `text` can hold a node with the tag of binary data.
///
/// The check reads each tag token as YAML reads it. A tag token starts with `!` at the start of a
/// line or after a [bound](TOKEN_BOUNDS). It stops at the next bound or at the end of the line.
/// The result is true for each of these:
///
/// - the tag token [`BINARY_TAG`];
/// - a tag token that starts with `!!` and holds a `%`, which can write a letter of `binary` with an
///   escape, such as `%61`;
/// - a verbatim tag token, which starts with `!<`;
/// - a `%TAG` directive at the start of a line, which can give a handle the prefix of the tag.
///
/// So a `!!` and a `%` in two tokens, or in a word, give false. The result can be true for a text
/// with no such tag, such as a comment that holds a tag token.
pub(super) fn can_hold_binary(text: &str) -> bool {
    text.split(LINE_BREAKS).any(|line| {
        line.trim_start_matches(BOM).starts_with("%TAG")
            || line.split(TOKEN_BOUNDS).any(is_binary_tag)
    })
}

/// True when `token`, a token of a line, is a tag that can name binary data: see
/// [`can_hold_binary`].
fn is_binary_tag(token: &str) -> bool {
    token == BINARY_TAG
        || token.starts_with("!<")
        || (token.starts_with("!!") && token.contains('%'))
}

/// An error when `text`, which `what` names, can hold a node with the tag of binary data: see
/// [`can_hold_binary`].
///
/// The parser of strata gives no such tag, so strata cannot tell a key with the tag from a value
/// with it. So the error holds for each such text.
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize), which names the text with `what`, when the text
/// can hold the tag.
pub(super) fn no_binary_tag(text: &str, what: &str) -> Result<()> {
    if can_hold_binary(text) {
        return Err(serialize_error(format!(
            "{what}: they can hold the tag {BINARY_TAG}, which Kubernetes and Helm read as other \
             text, so strata cannot find each secret in them"
        )));
    }
    Ok(())
}
