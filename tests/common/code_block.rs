//! The read of the fenced code blocks of a markdown text, as the markdown of GitHub reads them.
//! The tests of the root package read a block of the book with it, and the text of a markdown
//! output outside its blocks. They also read the headings and the section under a heading with it,
//! so a line in a block is no heading.
//!
//! The unit tests of `src/text.rs`, the report tests of `strata-preflight`, the tests of
//! `strata-report-endpoint`, and the checks of `xtask` include this file with `#[path]`. So each
//! test and check reads a fence and a section in one way, and a change of the rule changes this
//! file only.

/// A line of a markdown text, and its place in or out of the fenced blocks.
enum Line<'a> {
    /// A line outside each block.
    Text(&'a str),
    /// The fence that opens a block: the spaces before it, and the info string after it.
    Open { indent: usize, info: &'a str },
    /// A line in a block.
    Code(&'a str),
    /// The fence that closes a block.
    Close,
}

/// Each line of `text`, with its place in or out of the fenced blocks.
///
/// A line of three or more backticks opens a block, when its info string holds no backtick. The
/// next line that holds only backticks, at least as many, closes it. Up to three spaces can come
/// before each fence. A block that no line closes continues to the end.
fn lines(text: &str) -> Vec<Line<'_>> {
    let mut open: Option<usize> = None;
    text.lines()
        .map(|line| {
            let rest = line.trim_start_matches(' ');
            let indent = line.len() - rest.len();
            let run = rest.len() - rest.trim_start_matches('`').len();
            let after = &rest[run..];
            let fence = indent <= 3 && run >= 3;
            match open {
                None if fence && !after.contains('`') => {
                    open = Some(run);
                    Line::Open {
                        indent,
                        info: after.trim(),
                    }
                }
                None => Line::Text(line),
                Some(n) if fence && run >= n && after.trim().is_empty() => {
                    open = None;
                    Line::Close
                }
                Some(_) => Line::Code(line),
            }
        })
        .collect()
}

/// The fenced blocks of the language `lang` in `text`, in order. A block loses the indent of its
/// opening fence, so the block of a list item reads as it does in a terminal.
pub fn code_blocks(text: &str, lang: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut block: Option<(usize, Vec<&str>)> = None;
    for line in lines(text) {
        match line {
            Line::Open { indent, info } if info == lang => block = Some((indent, Vec::new())),
            Line::Code(code) => {
                if let Some((indent, lines)) = &mut block {
                    lines.push(code.get(*indent..).unwrap_or(""));
                }
            }
            Line::Close => blocks.extend(block.take().map(|(_, lines)| lines.join("\n"))),
            Line::Open { .. } | Line::Text(_) => {}
        }
    }
    blocks
}

/// The level of the heading `line`: the count of its marks `#`, from 1 to 6. `None` when the line
/// is no heading. Up to three spaces can come before the marks. A space, a tab, or the end of the
/// line follows them.
fn heading_level(line: &str) -> Option<usize> {
    let rest = line.trim_start_matches(' ');
    let marks = rest.len() - rest.trim_start_matches('#').len();
    let after = &rest[marks..];
    (line.len() - rest.len() <= 3
        && (1..=6).contains(&marks)
        && (after.is_empty() || after.starts_with([' ', '\t'])))
    .then_some(marks)
}

/// The headings of `markdown` with `level` marks `#`, such as each `## ...` line for the level 2,
/// in order. A line in a fenced block is no heading.
pub fn headings(markdown: &str, level: usize) -> Vec<&str> {
    lines(markdown)
        .into_iter()
        .filter_map(|line| match line {
            Line::Text(text) if heading_level(text) == Some(level) => Some(text),
            _ => None,
        })
        .collect()
}

/// The section of `markdown` from the line `heading`, such as `### Install`, outside the fenced
/// blocks. `None` when no line outside a block is `heading`.
///
/// The section ends before the next heading of the same level or of a higher level, or at the end
/// of the text. So a `###` section ends at the next `##` heading too. A line in a block is no
/// heading, such as a comment `# ...` of a block of `bash`.
pub fn heading_section<'a>(markdown: &'a str, heading: &str) -> Option<&'a str> {
    let level = heading_level(heading)?;
    let mut start = None;
    let mut at = 0;
    for (raw, line) in markdown.split_inclusive('\n').zip(lines(markdown)) {
        if let Line::Text(text) = line {
            match start {
                None if text == heading => start = Some(at),
                Some(from) if heading_level(text).is_some_and(|l| l <= level) => {
                    return Some(without_line_end(&markdown[from..at]));
                }
                _ => {}
            }
        }
        at += raw.len();
    }
    start.map(|from| without_line_end(&markdown[from..]))
}

/// The section of `markdown` from the line `heading`, as [`heading_section`] cuts it.
///
/// # Panics
///
/// When no line of `markdown` outside a block is `heading`.
pub fn section<'a>(markdown: &'a str, heading: &str) -> &'a str {
    heading_section(markdown, heading)
        .unwrap_or_else(|| panic!("the text has no section {heading:?}"))
}

/// `text` without the line end of its last line.
fn without_line_end(text: &str) -> &str {
    text.strip_suffix('\n').unwrap_or(text)
}

/// The lines of `markdown` outside its fenced code blocks.
pub fn outside_code_blocks(markdown: &str) -> String {
    lines(markdown)
        .into_iter()
        .filter_map(|line| match line {
            Line::Text(text) => Some(format!("{text}\n")),
            _ => None,
        })
        .collect()
}

/// A part of a markdown text, in the order of the text.
pub enum Part<'a> {
    /// A line outside each fenced block.
    Text(&'a str),
    /// A whole fenced block, with the info string of its opening fence, such as `mermaid`.
    Block(&'a str),
}

/// The parts of `markdown`: each line outside the fenced blocks, and each block as one part.
pub fn parts(markdown: &str) -> Vec<Part<'_>> {
    lines(markdown)
        .into_iter()
        .filter_map(|line| match line {
            Line::Text(text) => Some(Part::Text(text)),
            Line::Open { info, .. } => Some(Part::Block(info)),
            Line::Code(_) | Line::Close => None,
        })
        .collect()
}
