//! A frame as an SVG, for screenshots made with no other tool: a terminal-dark background, one
//! <tspan> per run of a style (split at blanks), each placed at its cell and stretched to its cells' width, so the
//! picture is cell-exact whatever glyphs the viewer's monospace font has.

use super::cell::{Row, Style};

// --- Constants ---

const CELL_W: f64 = 8.4;
const CELL_H: f64 = 17.0;
/// Where a row's text sits in its cell, from the cell's top.
const BASELINE: f64 = 13.0;
const PAD: f64 = 12.0;
const FONT_SIZE: f64 = 14.0;
const FONT: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'DejaVu Sans Mono', 'Liberation Mono', monospace";
const BACKGROUND: &str = "#1c1c1c";
const FOREGROUND: &str = "#d0d0d0";

// --- Helpers ---

/// xterm's 256-color palette as hex.
pub fn hex(color: u8) -> String {
    const SYSTEM: [&str; 16] = [
        "#000000", "#800000", "#008000", "#808000", "#000080", "#800080", "#008080", "#c0c0c0", "#808080", "#ff0000", "#00ff00", "#ffff00", "#0000ff",
        "#ff00ff", "#00ffff", "#ffffff",
    ];
    match color {
        0..=15 => SYSTEM[color as usize].to_string(),
        16..=231 => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            let n = color - 16;
            format!("#{:02x}{:02x}{:02x}", level(n / 36), level((n / 6) % 6), level(n % 6))
        }
        232..=255 => {
            let v = 8 + 10 * (color - 232);
            format!("#{v:02x}{v:02x}{v:02x}")
        }
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn color_of(style: Style) -> String {
    style.fg.map(hex).unwrap_or_else(|| FOREGROUND.to_string())
}

// --- The picture ---

pub fn render_svg(rows: &[Row]) -> String {
    let columns = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let width = PAD * 2.0 + columns as f64 * CELL_W;
    let height = PAD * 2.0 + rows.len() as f64 * CELL_H;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.1}\" height=\"{height:.1}\" viewBox=\"0 0 {width:.1} {height:.1}\">\n\
         <rect width=\"100%\" height=\"100%\" rx=\"6\" fill=\"{BACKGROUND}\"/>\n\
         <g font-family=\"{FONT}\" font-size=\"{FONT_SIZE}\" xml:space=\"preserve\">\n"
    );
    for (y, row) in rows.iter().enumerate() {
        let top = PAD + y as f64 * CELL_H;
        let mut spans = String::new();
        let mut start = 0;
        while start < row.len() {
            let style = row[start].style;
            let end = (start..row.len()).find(|&i| row[i].style != style).unwrap_or(row.len());
            let text: String = row[start..end].iter().map(|c| c.ch).collect();
            let x = PAD + start as f64 * CELL_W;
            let span_w = (end - start) as f64 * CELL_W;
            let fill = if style.inverse {
                // inverse: the color becomes the cell's background, the text the terminal's
                out.push_str(&format!("<rect x=\"{x:.1}\" y=\"{top:.1}\" width=\"{span_w:.1}\" height=\"{CELL_H:.1}\" fill=\"{}\"/>\n", color_of(style)));
                BACKGROUND.to_string()
            } else {
                color_of(style)
            };
            // each stretch of glyphs between blanks is placed on its own cells: a stretched run
            // of spaces would stretch its glyphs too
            let weight = if style.bold { " font-weight=\"bold\"" } else { "" };
            let chars: Vec<char> = text.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if chars[i] == ' ' {
                    i += 1;
                    continue;
                }
                let j = (i..chars.len()).find(|&k| chars[k] == ' ').unwrap_or(chars.len());
                let word: String = chars[i..j].iter().collect();
                spans.push_str(&format!(
                    "<tspan x=\"{:.1}\" textLength=\"{:.1}\" lengthAdjust=\"spacingAndGlyphs\" fill=\"{fill}\"{weight}>{}</tspan>",
                    x + i as f64 * CELL_W,
                    (j - i) as f64 * CELL_W,
                    escape(&word)
                ));
                i = j;
            }
            start = end;
        }
        if !spans.is_empty() {
            out.push_str(&format!("<text y=\"{:.1}\">{spans}</text>\n", top + BASELINE));
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::cell::{cells, fg, strong};

    #[test]
    fn the_palette() {
        assert_eq!(hex(201), "#ff00ff");
        assert_eq!(hex(27), "#005fff");
        assert_eq!(hex(137), "#af875f");
        assert_eq!(hex(245), "#8a8a8a");
        assert_eq!(hex(15), "#ffffff");
    }

    #[test]
    fn one_span_per_run_at_its_cell() {
        let mut row = cells("ab", fg(45));
        row.extend(cells("<c", strong(82)));
        let svg = render_svg(&[row]);
        assert_eq!(svg.matches("<tspan").count(), 2);
        assert!(svg.contains("x=\"12.0\" textLength=\"16.8\" lengthAdjust=\"spacingAndGlyphs\" fill=\"#00d7ff\">ab</tspan>"));
        assert!(svg.contains("x=\"28.8\" textLength=\"16.8\" lengthAdjust=\"spacingAndGlyphs\" fill=\"#5fff00\" font-weight=\"bold\">&lt;c</tspan>"));
    }
}
