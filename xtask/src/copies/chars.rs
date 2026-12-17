//! The sets of characters and the character literals that a change adds with a character of
//! another set of the same tree.
//!
//! A set of characters is a `char` const or a const array of `char` of Rust, such as the line
//! breaks of a parser. An ASCII character, such as `:`, is in many sets that state other rules. So
//! two sets are one rule when they hold the same characters, or one character that is not ASCII,
//! such as the byte order mark. As for a const, a set is a copy also when neither of the two can
//! name the other.

use super::hits::{Added, touches};
use super::rust::CharSet;
use super::source::{Source, Tree};
use super::token::Token;
use super::{Hit, Place};

/// The sets of characters of a file, and each character literal of the file outside them.
#[derive(Debug, Default)]
pub struct Chars {
    pub sets: Vec<CharSet>,
    /// The character and the line of each character literal outside a set.
    pub literals: Vec<(char, usize)>,
}

impl Chars {
    /// The sets `sets` of a file, and each character literal of its `tokens` outside them.
    pub fn of(sets: Vec<CharSet>, tokens: &[Token]) -> Chars {
        let literals = char_literals(tokens)
            .into_iter()
            .filter(|(_, line)| !sets.iter().any(|s| (s.line..=s.last).contains(line)))
            .collect();
        Chars { sets, literals }
    }
}

/// The character of each character literal of `tokens`, at each depth, with its line.
fn char_literals(tokens: &[Token]) -> Vec<(char, usize)> {
    let mut out = Vec::new();
    for token in tokens {
        match token {
            Token::Group { tokens, .. } => out.extend(char_literals(tokens)),
            Token::Other { text, line } => {
                // a number or a byte is no character, and does not parse as one
                if let Ok(c) = syn::parse_str::<syn::LitChar>(text) {
                    out.push((c.value(), *line));
                }
            }
            _ => {}
        }
    }
    out
}

/// True when the sets `a` and `b` state one rule: they hold the same characters, or both hold a
/// character that is not ASCII.
fn one_rule(a: &CharSet, b: &CharSet) -> bool {
    let same = |x: &CharSet, y: &CharSet| x.chars.iter().all(|c| y.chars.contains(c));
    (!a.chars.is_empty() && same(a, b) && same(b, a))
        || a.chars.iter().any(|c| !c.is_ascii() && b.chars.contains(c))
}

/// A character as a line of the report shows it, such as `'\u{feff}'`.
fn shown(c: char) -> String {
    format!("{c:?}")
}

/// The characters of `set` as a line of the report shows them: one character, or a list.
fn shown_set(set: &CharSet) -> String {
    match set.chars.as_slice() {
        [one] => shown(*one),
        many => format!("{many:?}"),
    }
}

/// The copies that the change adds: each new set with the rule of another set of its tree, and
/// each character that a set holds.
///
/// A character counts on an added line, and only when it is not ASCII.
pub fn char_copies(tree: &Tree, added: &Added) -> Vec<Hit> {
    let sets: Vec<(&Source, &CharSet)> = tree
        .files
        .iter()
        .flat_map(|file| file.chars.sets.iter().map(move |set| (file, set)))
        .collect();
    let same_tree = |a: &Source, b: &Source| (a.lang, &a.root) == (b.lang, &b.root);
    let places = |found: Vec<&(&Source, &CharSet)>| {
        let names: Vec<String> = found
            .iter()
            .map(|(file, set)| format!("{} ({}:{})", set.name, file.path, set.line))
            .collect();
        names.join(", ")
    };
    let mut out = Vec::new();
    for (file, set) in &sets {
        if !touches(added(&file.path), set.line, set.last) {
            continue;
        }
        let others: Vec<&(&Source, &CharSet)> = sets
            .iter()
            .filter(|(other_file, other)| {
                same_tree(file, other_file)
                    && (other_file.path != file.path || other.line != set.line)
                    && one_rule(set, other)
            })
            .collect();
        if !others.is_empty() {
            out.push(Hit {
                path: file.path.clone(),
                line: set.line,
                place: Place::Const,
                what: format!("{} = {}", set.name, shown_set(set)),
                copies: format!("the rule of {}", places(others)),
            });
        }
    }
    for file in &tree.files {
        let lines = added(&file.path);
        for &(c, line) in &file.chars.literals {
            if c.is_ascii() || !lines.contains(&line) {
                continue;
            }
            let holders: Vec<&(&Source, &CharSet)> = sets
                .iter()
                .filter(|(other_file, set)| same_tree(file, other_file) && set.chars.contains(&c))
                .collect();
            if !holders.is_empty() {
                out.push(Hit {
                    path: file.path.clone(),
                    line,
                    place: Place::Char,
                    what: shown(c),
                    copies: format!("{} is a character of {}", shown(c), places(holders)),
                });
            }
        }
    }
    out
}
