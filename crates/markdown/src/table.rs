//! Tables (extension): reading a row into its cells and a delimiter row into the columns' alignments.

use crate::tree::Align;

/// The cells of a row. A leading and a trailing `|` are no cell; `\|` is a pipe inside a cell; other escapes are left
/// for the spans to read. Cells are trimmed.
pub fn split_row(row: &str) -> Vec<String> {
    let row = row.trim_matches([' ', '\t', '\n']);
    let row = row.strip_prefix('|').unwrap_or(row);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = row.chars().peekable();
    let mut ended_on_pipe = false;
    while let Some(c) = chars.next() {
        ended_on_pipe = false;
        match c {
            '\\' => match chars.peek() {
                Some('|') => {
                    cell.push('|');
                    chars.next();
                }
                Some(&n) => {
                    cell.push('\\');
                    cell.push(n);
                    chars.next();
                }
                None => cell.push('\\'),
            },
            '|' => {
                cells.push(std::mem::take(&mut cell));
                ended_on_pipe = true;
            }
            c => cell.push(c),
        }
    }
    if !ended_on_pipe {
        cells.push(cell);
    }
    cells.into_iter().map(|c| c.trim_matches([' ', '\t']).to_string()).collect()
}

/// The alignments a delimiter row (`| :-- | --: |`) gives, if it is one.
pub fn delimiter_row(row: &str) -> Option<Vec<Align>> {
    let row = row.trim_matches([' ', '\t']);
    if !row.contains('|') {
        return None;
    }
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    let mut aligns = Vec::new();
    for cell in row.split('|') {
        let cell = cell.trim_matches([' ', '\t']);
        let (left, rest) = match cell.strip_prefix(':') {
            Some(r) => (true, r),
            None => (false, cell),
        };
        let (right, dashes) = match rest.strip_suffix(':') {
            Some(r) => (true, r),
            None => (false, rest),
        };
        if dashes.is_empty() || !dashes.bytes().all(|c| c == b'-') {
            return None;
        }
        aligns.push(match (left, right) {
            (true, true) => Align::Center,
            (true, false) => Align::Left,
            (false, true) => Align::Right,
            (false, false) => Align::None,
        });
    }
    (!aligns.is_empty()).then_some(aligns)
}
