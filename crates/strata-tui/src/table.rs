//! The table of a screen, as each screen gives it: the key and the cells of each row.

/// One row of the table of a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// What names the row in its screen: the path of a record, the uid of a profile version, the
    /// ref of a cluster, or `filter:NAME`. The selection, the mark, and the detail of the row read
    /// it.
    pub key: String,
    /// The text of each column, in the order of the headings. The first cell names the row for a
    /// person, and the detail of the row shows it in its title.
    pub cells: Vec<String>,
}

impl TableRow {
    /// True when a cell of the row holds `filter`, with no regard to case.
    pub fn holds(&self, filter: &str) -> bool {
        let filter = filter.to_lowercase();
        self.cells
            .iter()
            .any(|cell| cell.to_lowercase().contains(&filter))
    }
}
