//! The tag of binary data of YAML, `!!binary`.
//!
//! go-yaml reads a scalar with this tag as the text of its base64, and Kubernetes and Helm read
//! YAML with go-yaml. So a key with the tag can name a password for Helm, and a value of `kind` with
//! the tag can be `Secret` for Kubernetes. The parser of strata reads the base64 text, and gives
//! no tag. So strata cannot find such a key or such a value of `kind` in the parsed YAML.
//!
//! So each mask of strata that reads keys refuses a text that can hold the tag: see
//! [`no_binary_tag`]. Strata then writes no record and saves no file of the text.

use super::{BOM, LINE_BREAKS, serialize_error};
use crate::error::Result;

/// The tag of binary data, in the short form that a text writes most often.
pub(super) const BINARY_TAG: &str = "!!binary";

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
/// - a tag token whose escapes decode to [`BINARY_TAG`]: see [`unescaped`]. An escape can write a
///   character of the suffix of each handle, such as `%61` for `a`. [`BINARY_TAG`] has no escape;
/// - a verbatim tag token, which starts with `!<`;
/// - a `%TAG` directive at the start of a line, which can give a handle the prefix of the tag.
///
/// So a `!` and a `%` in two tokens, or in a word, give false. So does a tag token whose escapes
/// decode to another tag, such as a password `!Qaz%123` in quotes. A `%` that starts no escape
/// gives false too: the parser refuses such a tag itself. The result can be true for a text with
/// no such tag, such as a comment that holds a tag token.
pub(super) fn can_hold_binary(text: &str) -> bool {
    text.split(LINE_BREAKS).any(|line| {
        line.trim_start_matches(BOM).starts_with("%TAG")
            || line.split(TOKEN_BOUNDS).any(is_binary_tag)
    })
}

/// True when `token`, a token of a line, is a tag that can name binary data: see
/// [`can_hold_binary`].
fn is_binary_tag(token: &str) -> bool {
    token.starts_with("!<")
        || (token.starts_with('!')
            && unescaped(token).is_some_and(|tag| tag == BINARY_TAG.as_bytes()))
}

/// The bytes of `token` with each escape decoded, as YAML reads a tag. An escape is a `%` and two
/// hex digits, in capitals or not, and it writes one byte. `None` when a `%` starts no escape.
fn unescaped(token: &str) -> Option<Vec<u8>> {
    let hex = |b: Option<u8>| match b? {
        d @ b'0'..=b'9' => Some(d - b'0'),
        d @ b'a'..=b'f' => Some(d - b'a' + 10),
        d @ b'A'..=b'F' => Some(d - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(token.len());
    let mut bytes = token.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let high = hex(bytes.next())?;
            out.push((high << 4) | hex(bytes.next())?);
        } else {
            out.push(b);
        }
    }
    Some(out)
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
