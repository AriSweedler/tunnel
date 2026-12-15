/// A cell's look: a 256-color foreground, bold, inverse (a copy's flash).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub fg: Option<u8>,
    pub bold: bool,
    pub inverse: bool,
}

pub const PLAIN: Style = Style { fg: None, bold: false, inverse: false };

pub const fn fg(color: u8) -> Style {
    Style { fg: Some(color), bold: false, inverse: false }
}

pub const fn strong(color: u8) -> Style {
    Style { fg: Some(color), bold: true, inverse: false }
}

impl Style {
    fn sgr(self) -> String {
        let mut codes: Vec<String> = Vec::new();
        if self.bold {
            codes.push("1".into());
        }
        if self.inverse {
            codes.push("7".into());
        }
        if let Some(color) = self.fg {
            codes.push(format!("38;5;{color}"));
        }
        if codes.is_empty() {
            String::new()
        } else {
            format!("\x1b[{}m", codes.join(";"))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub ch: char,
    pub style: Style,
}

pub const BLANK: Cell = Cell { ch: ' ', style: PLAIN };

/// One screen line. Every glyph is one cell wide by construction, so a cell is a column.
pub type Row = Vec<Cell>;

pub fn cells(text: &str, style: Style) -> Row {
    text.chars().map(|ch| Cell { ch, style }).collect()
}

/// One SGR per run of a style, reset after it.
pub fn render_ansi(row: &Row) -> String {
    let mut out = String::new();
    let mut start = 0;
    while start < row.len() {
        let style = row[start].style;
        let end = (start..row.len()).find(|&i| row[i].style != style).unwrap_or(row.len());
        let text: String = row[start..end].iter().map(|cell| cell.ch).collect();
        let sgr = style.sgr();
        if sgr.is_empty() {
            out.push_str(&text);
        } else {
            out.push_str(&format!("{sgr}{text}\x1b[0m"));
        }
        start = end;
    }
    out
}

pub fn render_plain(row: &Row) -> String {
    row.iter().map(|cell| cell.ch).collect::<String>().trim_end().to_string()
}

/// Builds rows left to right, as the prototype's seg/pad/fill_to did: a line grows by
/// segments, and endline closes it. Columns are counted in cells.
#[derive(Default)]
pub struct Lines {
    pub rows: Vec<Row>,
    pub line: Row,
}

impl Lines {
    pub fn seg(&mut self, style: Style, text: &str) {
        self.line.extend(cells(text, style));
    }

    pub fn push(&mut self, cell: Cell) {
        self.line.push(cell);
    }

    pub fn pad(&mut self, n: i64) {
        for _ in 0..n.max(0) {
            self.line.push(BLANK);
        }
    }

    /// Pads up to an absolute column; a line already past it is left alone.
    pub fn fill_to(&mut self, column: i64) {
        let at = self.col();
        if at < column {
            self.pad(column - at);
        }
    }

    pub fn rep(&mut self, style: Style, n: i64, ch: char) {
        for _ in 0..n.max(0) {
            self.line.push(Cell { ch, style });
        }
    }

    pub fn col(&self) -> i64 {
        self.line.len() as i64
    }

    pub fn endline(&mut self) {
        self.rows.push(std::mem::take(&mut self.line));
    }
}

/// `text` cut to `width` cells with an ellipsis, as the prototype's fit().
pub fn fit(text: &str, width: i64) -> String {
    let count = text.chars().count() as i64;
    if count <= width {
        return text.to_string();
    }
    let keep = (width - 1).max(0) as usize;
    let mut out: String = text.chars().take(keep).collect();
    out.push('…');
    out
}
