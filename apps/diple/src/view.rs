//! How a document's lines are laid out in a window: which character range of which line sits on each row (a long line
//! wraps into several), and where a position is on screen. Measuring goes through the painter, so the layout is made in the
//! frame that draws it; the wrapped lines it found are kept by the text of the line, so only edited lines are measured again.

use crate::buffer::{byte, len, Doc, Pos};
use chebrium::draw::Align;
use chebrium::ui::Ui;
use std::collections::HashMap;

/// How the text is set: a size and a face. Tabs are shown as `tab` spaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub size: f32,
    pub mono: bool,
    pub tab: usize,
}

impl Face {
    pub fn line_h(&self) -> f32 {
        (self.size * 1.55).round()
    }

    /// The text as it is shown: tabs become spaces.
    pub fn shown(&self, s: &str) -> String {
        if s.contains('\t') {
            s.replace('\t', &" ".repeat(self.tab))
        } else {
            s.to_string()
        }
    }

    pub fn width(&self, ui: &mut Ui<'_>, s: &str) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let t = self.shown(s);
        if self.mono {
            ui.measure_code(&t, self.size)
        } else {
            ui.measure_raw(&t, self.size, false)
        }
    }

    pub fn draw(&self, ui: &mut Ui<'_>, x: f32, baseline: f32, s: &str, ink: [f32; 3], alpha: f32) {
        if s.is_empty() {
            return;
        }
        let t = self.shown(s);
        if self.mono {
            ui.text_code(x, baseline, &t, self.size, ink, alpha, Align::Left);
        } else {
            ui.text_raw(x, baseline, &t, self.size, false, ink, alpha, Align::Left);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub line: usize,
    pub a: usize,
    pub b: usize,
}

#[derive(Default)]
pub struct Layout {
    pub rows: Vec<Row>,
    /// the first row of each line
    pub first: Vec<usize>,
    key: Option<(u64, u32, u32, bool, usize, bool)>,
    version: u64,
    breaks: HashMap<String, Vec<usize>>,
    pub width: f32,
}

impl Layout {
    /// Lay the document out for `width` (None: no wrapping). Does nothing when nothing it depends on changed.
    pub fn build(&mut self, doc: &Doc, ui: &mut Ui<'_>, face: Face, width: Option<f32>) {
        let key = (doc.version, width.unwrap_or(0.0).to_bits(), face.size.to_bits(), face.mono, face.tab, width.is_some());
        if self.key == Some(key) && self.version == doc.version {
            return;
        }
        // what was measured stays good while the width and the face do
        if self.key.map(|k| (k.1, k.2, k.3, k.4)) != Some((key.1, key.2, key.3, key.4)) {
            self.breaks.clear();
        }
        if self.breaks.len() > 20_000 {
            self.breaks.clear();
        }
        self.key = Some(key);
        self.version = doc.version;
        self.rows.clear();
        self.first.clear();
        for (li, line) in doc.lines.iter().enumerate() {
            self.first.push(self.rows.len());
            let n = len(line);
            let starts: Vec<usize> = match width {
                None => vec![0],
                Some(w) => {
                    if let Some(b) = self.breaks.get(line) {
                        b.clone()
                    } else {
                        let b = wrap(ui, face, line, w);
                        if n > 40 {
                            self.breaks.insert(line.clone(), b.clone());
                        }
                        b
                    }
                }
            };
            for (k, a) in starts.iter().enumerate() {
                let b = starts.get(k + 1).copied().unwrap_or(n);
                self.rows.push(Row { line: li, a: *a, b });
            }
        }
        self.width = width.unwrap_or(0.0);
    }

    pub fn height(&self, face: Face) -> f32 {
        self.rows.len() as f32 * face.line_h()
    }

    /// The row a position is on. A position at the break of a wrapped line belongs to the row after it.
    pub fn row_of(&self, p: Pos) -> usize {
        let Some(&first) = self.first.get(p.line) else { return self.rows.len().saturating_sub(1) };
        let last = self.first.get(p.line + 1).copied().unwrap_or(self.rows.len());
        for r in first..last {
            if p.col < self.rows[r].b || r + 1 == last {
                return r;
            }
        }
        first
    }

    /// x of the position inside its row (from the row's left).
    pub fn x_of(&self, doc: &Doc, ui: &mut Ui<'_>, face: Face, p: Pos) -> f32 {
        let row = self.rows[self.row_of(p)];
        let l = &doc.lines[row.line];
        let (a, c) = (byte(l, row.a), byte(l, p.col.clamp(row.a, row.b)));
        face.width(ui, &l[a..c])
    }

    /// The position nearest to `x` (from the row's left) in row `r`.
    pub fn pos_at(&self, doc: &Doc, ui: &mut Ui<'_>, face: Face, r: usize, x: f32) -> Pos {
        let row = self.rows[r.min(self.rows.len() - 1)];
        let l = &doc.lines[row.line];
        let cs: Vec<char> = l.chars().collect();
        // the last row of a line may end after its last character; the others end before the space that broke them
        let (mut lo, mut hi) = (row.a, row.b);
        if x <= 0.0 {
            return Pos::new(row.line, lo);
        }
        let mut part = |c: usize| -> f32 { face.width(ui, &cs[row.a..c].iter().collect::<String>()) };
        while lo < hi {
            let mid = (lo + hi) / 2;
            if part(mid + 1) <= x {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        // lo is the first column whose right edge is past x: choose the nearer edge
        if lo < row.b {
            let (left, right) = (part(lo), part(lo + 1));
            if x - left > right - x {
                lo += 1;
            }
        }
        let wrapped = row.b < cs.len();
        // at a soft break the caret may not sit after the space that is the row's last character
        let top = if wrapped { row.b.saturating_sub(1).max(row.a) } else { row.b };
        Pos::new(row.line, lo.min(top.max(row.a)))
    }
}

/// Where each row of `line` starts when it may be `width` wide: after the last space that fits, or in the middle of a
/// word that is wider than the row.
fn wrap(ui: &mut Ui<'_>, face: Face, line: &str, width: f32) -> Vec<usize> {
    let cs: Vec<char> = line.chars().collect();
    let n = cs.len();
    let slice = |a: usize, b: usize| cs[a..b].iter().collect::<String>();
    if n < 2 || face.width(ui, line) <= width {
        return vec![0];
    }
    let mut starts = vec![0usize];
    let mut a = 0usize;
    while a < n {
        if face.width(ui, &slice(a, n)) <= width {
            break;
        }
        // the most characters that fit
        let (mut lo, mut hi) = (a + 1, n);
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            if face.width(ui, &slice(a, mid)) <= width {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let mut end = lo.max(a + 1);
        if end < n {
            // back up to after a space, if the row holds one
            if let Some(sp) = (a + 1..=end).rev().find(|&i| cs[i - 1] == ' ' || cs[i - 1] == '-' && i < end) {
                end = sp;
            }
        }
        starts.push(end);
        a = end;
    }
    if starts.last() == Some(&n) && starts.len() > 1 {
        starts.pop();
    }
    starts
}
