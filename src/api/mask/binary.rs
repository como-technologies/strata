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

/// True when `text` can hold a node with the tag of binary data.
///
/// A text can write the tag as [`BINARY_TAG`], or as a verbatim tag, `!<...>`. A `%TAG` directive
/// can give a handle the prefix of the tag. A `%` after the handle `!!` can write a letter of
/// `binary` with an escape, such as `%61`. So the result can be true for text with no such tag.
pub(super) fn can_hold_binary(text: &str) -> bool {
    text.contains(BINARY_TAG)
        || text.contains("!<")
        || text.contains("%TAG")
        || (text.contains("!!") && text.contains('%'))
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
