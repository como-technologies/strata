//! The values of an output that come from the clock, and the fixed value of each.

use regex::Regex;

/// The values of an output that come from the clock: a time stamp, and the time that a step
/// took. The time of a step changes with the load of the machine, so the runner writes one fixed
/// value in its place.
pub(super) struct Clock {
    stamp: Regex,
    /// The milliseconds of a preflight check, in each form that preflight prints.
    millis: Regex,
    /// The seconds of a preflight watch.
    seconds: Regex,
}

impl Clock {
    pub(super) fn new() -> Clock {
        Clock {
            stamp: Regex::new(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z").expect("a pattern"),
            // the column of the text table, the cell of the Markdown table, the field of the JSON
            // report, and the end of a verbose line
            millis: Regex::new(
                r#"(?P<pad> +)\d+ ms\b|\| \d+ ms \||"elapsedMs": \d+|(?P<lead>-> |, )\d+ ms,"#,
            )
            .expect("a pattern"),
            seconds: Regex::new(r"\bafter \d+s\b").expect("a pattern"),
        }
    }

    /// Replace each time stamp with `2026-09-17T09:30:00Z`, each count of milliseconds with 1,
    /// and each count of seconds with 0.
    pub(super) fn fixed(&self, text: &str) -> String {
        let text = self.stamp.replace_all(text, "2026-09-17T09:30:00Z");
        let text = self.millis.replace_all(&text, |c: &regex::Captures| {
            if c.name("pad").is_some() {
                // the same width as the field had, so the columns stay where they were
                let width = c[0].len() - " ms".len();
                format!("{:>width$} ms", 1)
            } else if let Some(lead) = c.name("lead") {
                format!("{}1 ms,", lead.as_str())
            } else if c[0].starts_with('|') {
                "| 1 ms |".to_string()
            } else {
                "\"elapsedMs\": 1".to_string()
            }
        });
        self.seconds.replace_all(&text, "after 0s").into_owned()
    }
}
