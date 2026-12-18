//! The table of a screen, as each screen gives it: the key and the cells of each row.

/// The heading of the column of the registry, in each screen that has one.
pub const REGISTRY_COLUMN: &str = "REGISTRY";

/// One row of the table of a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// What names the row in its screen: the path of a record, a uid, or a ref, such as
    /// `cluster:NAME` or `filter:NAME`. The selection, the mark, and the detail of the row read it.
    pub key: String,
    /// The text of each column, in the order of the headings. The first cell names the row for a
    /// person, and the detail of the row shows it in its title.
    pub cells: Vec<String>,
}

impl TableRow {
    /// True when a cell of the row holds `filter`, with no regard to case.
    fn holds(&self, filter: &str) -> bool {
        let filter = filter.to_lowercase();
        self.cells
            .iter()
            .any(|cell| cell.to_lowercase().contains(&filter))
    }
}

/// The table of a screen: the headings of its columns, and its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The heading of each column.
    pub columns: &'static [&'static str],
    /// The rows, in the order of the screen.
    pub rows: Vec<TableRow>,
}

impl Table {
    /// The rows that hold `filter`: see [`TableRow::holds`].
    pub(crate) fn kept(self, filter: &str) -> Table {
        Table {
            rows: self.rows.into_iter().filter(|r| r.holds(filter)).collect(),
            ..self
        }
    }
}
