//! The card around everything: a brown double border whose lighter band turns clockwise, and
//! behind the diagram a vortex of ascii strokes in an oval band that turns with it.

use super::cell::{fg, Cell, Lines, Row, BLANK};
use super::{C_NOTE, PORTAL_SLOWDOWN};

/// The browns of a card's back, a lighter band among them; a border cell's color is its place
/// clockwise around the edge, BAND cells to a color, less the turn.
pub const SWIRL: [u8; 16] = [52, 52, 58, 94, 94, 94, 130, 136, 137, 136, 130, 94, 94, 94, 58, 52];
pub const BAND: i64 = 3;
/// The vortex fills this percent of each side at its middle, more toward the corners: the clear
/// middle is an oval.
pub const VORTEX_DEPTH: i64 = 18;
pub const VORTEX_STATES: i64 = 36;
pub const VORTEX_ARM: i64 = 13;
pub const VORTEX_ARMS: f64 = 3.0;
pub const VORTEX_SPACING: f64 = 7.0;
pub const VORTEX_ASPECT: f64 = 2.0;
/// Along a lit arm, trailing edge to leading.
pub const VORTEX_COLORS: [u8; 13] = [52, 52, 94, 94, 94, 130, 130, 136, 137, 173, 137, 130, 94];
/// A stroke along the spin: 0°, 45°, 90°, 135°.
pub const VORTEX_GLYPHS: [char; 4] = ['-', '\\', '|', '/'];
// The prototype's pi, kept so the strokes land on the same cells.
#[allow(clippy::approx_constant)]
const PI: f64 = 3.14159265358979;

/// Each cell's place along the spiral and its stroke, or None outside the band.
pub struct Vortex {
    width: i64,
    cells: Vec<Option<(i64, char)>>,
}

impl Vortex {
    pub fn new(width: i64, height: i64) -> Vortex {
        let dw = (width * VORTEX_DEPTH / 100) as f64;
        let dh = (height * VORTEX_DEPTH / 100) as f64;
        let cx = (width - 1) as f64 / 2.0;
        let cy = (height - 1) as f64 / 2.0;
        let mut cells = Vec::with_capacity((width * height).max(0) as usize);
        for y in 0..height {
            for x in 0..width {
                let (xf, yf) = (x as f64, y as f64);
                let inside_oval = ((xf - cx) / (cx - dw)).powi(2) + ((yf - cy) / (cy - dh)).powi(2) < 1.0;
                if x < 1 || y < 1 || x > width - 2 || y > height - 2 || inside_oval {
                    cells.push(None);
                    continue;
                }
                let dx = xf - cx;
                let dy = (yf - cy) * VORTEX_ASPECT;
                let a = dy.atan2(dx);
                let r = (dx * dx + dy * dy).sqrt();
                let t = a * VORTEX_ARMS / (2.0 * PI) + r / VORTEX_SPACING;
                let state = ((t - t.floor()) * VORTEX_STATES as f64).floor() as i64;
                // the stroke follows the spin: the tangent, bent a little inward
                let t = dx.atan2(-dy) + 0.35;
                let q = ((((t / PI * 4.0) % 4.0) + 4.5).floor() as i64) % 4;
                cells.push(Some((state, VORTEX_GLYPHS[q as usize])));
            }
        }
        Vortex { width, cells }
    }

    /// The cell at (x, y) at `turn`.
    pub fn cell(&self, x: i64, y: i64, turn: i64) -> Cell {
        match self.cells[(y * self.width + x) as usize] {
            Some((state, glyph)) => {
                let k = (state - turn).rem_euclid(VORTEX_STATES);
                if k < VORTEX_ARM {
                    Cell { ch: glyph, style: fg(VORTEX_COLORS[k as usize]) }
                } else {
                    BLANK
                }
            }
            None => BLANK,
        }
    }
}

fn swirl(index: i64, turn: i64, ch: char) -> Cell {
    let n = SWIRL.len() as i64;
    Cell { ch, style: fg(SWIRL[(index / BAND - turn).rem_euclid(n) as usize]) }
}

/// `body` centered in a `width` x `height` card, the vortex around it, `footer` set into the
/// bottom edge. Returns the rows and the card row the body's first row lands on (0-based).
pub fn frame(body: &[Row], width: i64, height: i64, footer: &str, phase: u64) -> (Vec<Row>, usize) {
    let turn = (phase / PORTAL_SLOWDOWN) as i64;
    let widest = body.iter().map(|r| r.len() as i64).max().unwrap_or(0);
    let rows = height - 2;
    let left = ((width - 2 - widest) / 2).max(1);
    let top = ((rows - body.len() as i64) / 2).max(0);
    let vortex = Vortex::new(width, height);
    let right_idx = width - 1;
    let bottom_idx = width - 1 + height - 1;
    let left_idx = 2 * (width - 1) + height - 1;
    let mut l = Lines::default();

    for x in 0..width {
        let ch = if x == 0 {
            '╔'
        } else if x == width - 1 {
            '╗'
        } else {
            '═'
        };
        l.push(swirl(x, turn, ch));
    }
    l.endline();
    for y in 1..height - 1 {
        l.push(swirl(left_idx + height - 1 - y, turn, '║'));
        let i = y - top;
        let span = |l: &mut Lines, x0: i64, x1: i64| {
            for x in x0..=x1 {
                l.push(vortex.cell(x, y, turn));
            }
        };
        if i >= 1 && i <= body.len() as i64 {
            span(&mut l, 1, left);
            l.line.extend(body[(i - 1) as usize].iter().copied());
            l.fill_to(left + 1 + widest);
            span(&mut l, left + 1 + widest, width - 2);
        } else {
            span(&mut l, 1, width - 2);
        }
        l.fill_to(width - 1);
        l.push(swirl(right_idx + y, turn, '║'));
        l.endline();
    }
    let footer: Vec<char> = footer.chars().collect();
    let fstart = (width - footer.len() as i64) / 2;
    for x in 0..width {
        if !footer.is_empty() && x >= fstart && x < fstart + footer.len() as i64 {
            l.push(Cell { ch: footer[(x - fstart) as usize], style: fg(C_NOTE) });
        } else {
            let ch = if x == 0 {
                '╚'
            } else if x == width - 1 {
                '╝'
            } else {
                '═'
            };
            l.push(swirl(bottom_idx + width - 1 - x, turn, ch));
        }
    }
    l.endline();
    (l.rows, (top + 1) as usize)
}
