//! The mask of each copy of a masked value that an alias makes.
//!
//! An anchor, `&name`, gives a node a name, and an alias, `*name`, is a copy of that node. The
//! parser gives each copy as a node of its own, and so does go-yaml, which Kubernetes and Helm use.
//! So when a mask covers a value at an alias, its anchor keeps the value in clear, and the reverse.
//!
//! So when a text can hold an alias, strata writes `********` over each scalar of a document that is
//! the same as a masked value. Strata does not know if an equal value is a copy, so the mask goes
//! over each one. Each mask of strata that reads YAML text does this. They are the masks of the
//! values of a pack and of a cluster group, of the fields of a schema, and of a manifest.

use super::{Tree, documents_yaml, serialize_error, untagged_documents};
use crate::error::Result;

/// The characters after which a `*` starts a node, with spaces or tabs between. They are each line
/// break of YAML, and each indicator of YAML that a node can follow.
const BEFORE_NODE: [char; 11] = [
    '\n', '\r', '\u{85}', '\u{2028}', '\u{2029}', '-', '?', ':', '[', '{', ',',
];

/// True when `text` can hold an alias, `*name`, which is a copy of the node of the anchor `&name`.
///
/// An alias starts a node. So strata reads each `*` at the start of the text, or after a character
/// of [`BEFORE_NODE`], as an alias. A byte order mark counts as a space. A scalar can hold a `*`
/// there too, so the result can be true for text with no alias.
pub(super) fn can_hold_alias(text: &str) -> bool {
    text.match_indices('*').any(|(at, _)| {
        let before = text[..at].trim_end_matches([' ', '\t', '\u{feff}']);
        before
            .chars()
            .next_back()
            .is_none_or(|c| BEFORE_NODE.contains(&c))
    })
}

/// Write `********` over each scalar of `masked` that is a copy of a value that the mask covered.
/// `before` is the document before the mask, and `masked` the document after it. A mask changes
/// only scalars, so the two documents have the same form. A value that the mask covered is a scalar
/// of `before` whose place in `masked` holds the mask.
///
/// # Errors
///
/// [`Error::Serialize`](crate::Error::Serialize), which names the document with `what`, when a key
/// holds the text of a value that the mask covered. Strata cannot write the mask over a key.
pub(super) fn mask_copies<T: Tree + Clone + PartialEq>(
    before: &T,
    masked: &mut T,
    what: &str,
) -> Result<()> {
    let values: Vec<T> = leaves(before)
        .into_iter()
        .zip(leaves(masked))
        .filter(|(clear, after)| *after == T::masked() && clear != after)
        .map(|(clear, _)| clear)
        .collect();
    if values.is_empty() {
        return Ok(());
    }
    let texts: Vec<String> = values
        .iter()
        .filter_map(|v| v.scalar_text().map(|t| t.into_owned()))
        .collect();
    let mut key_copy = false;
    mask_each_copy(masked, &values, &texts, &mut key_copy);
    if key_copy {
        return Err(serialize_error(format!(
            "{what}: a key holds a copy of a masked value, and strata cannot write the mask over a \
             key"
        )));
    }
    Ok(())
}

/// Each node of `tree` with no child, in the order of [`Tree::each_child`].
fn leaves<T: Tree + Clone>(tree: &T) -> Vec<T> {
    fn collect<T: Tree + Clone>(node: &mut T, out: &mut Vec<T>) {
        let mut leaf = true;
        node.each_child(&mut |_, child| {
            leaf = false;
            collect(child, out);
        });
        if leaf {
            out.push(node.clone());
        }
    }
    let mut out = Vec::new();
    collect(&mut tree.clone(), &mut out);
    out
}

/// Write `********` over each node of `node` that is one of `values`, at each depth. `key_copy`
/// becomes true when a key of a map has one of `texts`, the texts of `values`.
fn mask_each_copy<T: Tree + PartialEq>(
    node: &mut T,
    values: &[T],
    texts: &[String],
    key_copy: &mut bool,
) {
    *key_copy |= node.any_key(&|key| texts.iter().any(|t| t == key));
    node.each_child(&mut |_, child| {
        if values.contains(child) {
            *child = T::masked();
        } else {
            mask_each_copy(child, values, texts, key_copy);
        }
    });
}

/// `masked`, the text `text` after one mask or more, with `********` over each copy of a value
/// that the masks covered: see [`mask_copies`]. `masked` stays as it is when `text` can hold no
/// alias, or when it holds no such copy.
///
/// A mask can write the text again from the parsed YAML, which holds no alias. So a later mask of
/// that text cannot find the copies of its values. This step reads them in `text`, as Palette
/// gives it.
///
/// # Errors
///
/// The errors of [`mask_copies`], and [`Error::Serialize`](crate::Error::Serialize) when strata
/// cannot write the masked documents.
pub(super) fn mask_text_copies(text: &str, masked: &str, what: &str) -> Result<String> {
    if masked == text || !can_hold_alias(text) {
        return Ok(masked.to_string());
    }
    let (Some(before), Some(read)) = (untagged_documents(text), untagged_documents(masked)) else {
        return Ok(masked.to_string());
    };
    let mut after = read.clone();
    for (clear, doc) in before.iter().zip(&mut after) {
        mask_copies(clear, doc, what)?;
    }
    if after == read {
        return Ok(masked.to_string());
    }
    documents_yaml(&after, what)
}
