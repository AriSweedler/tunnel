//! The box at the top: the summary, then the grey "# run on" comment and the raw ssh command,
//! in a rounded border drawn as gum's `style --border rounded --padding "0 1" --width W` draws it.

use super::cell::{cells, fg, fit, strong, Cell, Lines, Row, Style, BLANK, PLAIN};
use super::{CommandStyle, C_ANSWER, C_BOX, C_COMMAND, C_HERE, C_HOST, C_LISTEN, C_NOTE, C_TUNNEL};
use crate::model::{Mode, Tunnel, Word};

/// The box `width` cells wide, border included; a line longer than the inside wraps as gum's
/// does: at a space, and a word longer than the inside is cut where the inside ends.
pub fn info_box(t: &Tunnel, width: i64, flash: bool, style: CommandStyle) -> Vec<Row> {
    let inner = (width - 4).max(1);
    let mut content = vec![header(t, inner), Row::new(), cells(&fit(&t.run_comment(), inner), fg(C_NOTE))];
    content.extend(command_lines(t, inner, flash, style));
    let border = fg(C_BOX);
    let edge = |left: char, right: char| -> Row {
        let mut row = vec![Cell { ch: left, style: border }];
        row.extend(std::iter::repeat_n(Cell { ch: '─', style: border }, (inner + 2) as usize));
        row.push(Cell { ch: right, style: border });
        row
    };
    let mut rows = vec![edge('╭', '╮')];
    for line in content.iter().flat_map(|line| wrap(line, inner as usize)) {
        let mut row = vec![Cell { ch: '│', style: border }, BLANK];
        row.extend(line.iter().copied());
        row.resize(inner as usize + 3, BLANK);
        row.push(Cell { ch: '│', style: border });
        rows.push(row);
    }
    rows.push(edge('╰', '╯'));
    rows
}

/// The one-line summary, shortened to the machines and ports when the long form does not fit.
pub fn header(t: &Tunnel, width: i64) -> Row {
    let (from, on_from, c_from, to, on_to, c_to) = match t.mode {
        Mode::L => (format!("localhost:{}", t.local_port), &t.here, C_HERE, format!("{}:{}", t.target, t.remote_port), &t.host, C_HOST),
        Mode::R => (format!("localhost:{}", t.remote_port), &t.host, C_HOST, format!("{}:{}", t.target, t.local_port), &t.here, C_HERE),
    };
    let len = |s: &str| s.chars().count() as i64;
    let mut l = Lines::default();
    // A third machine is the target: the far end of ssh is a hop the traffic goes through, so it
    // is named as one, not as where the traffic comes "from".
    let hop = !t.target_is_local();
    let long = if hop { 33 } else { 26 };
    if hop && len(&from) + len(on_from) + len(&to) + len(on_to) + long <= width {
        l.seg(strong(C_TUNNEL), "forwarding ");
        l.seg(strong(C_LISTEN), &from);
        l.seg(PLAIN, " on ");
        l.seg(strong(c_from), on_from);
        l.seg(PLAIN, " ");
        l.seg(strong(C_TUNNEL), "──▶");
        l.seg(PLAIN, " through ");
        l.seg(strong(c_to), on_to);
        l.seg(PLAIN, " ");
        l.seg(strong(C_TUNNEL), "──▶");
        l.seg(strong(C_ANSWER), &format!(" {to}"));
    } else if hop {
        l.seg(strong(c_from), on_from);
        l.seg(strong(C_LISTEN), &format!(":{}", from.strip_prefix("localhost:").unwrap_or(&from)));
        l.seg(strong(C_TUNNEL), " ──▶ ");
        l.seg(strong(c_to), on_to);
        l.seg(strong(C_TUNNEL), " ──▶ ");
        l.seg(strong(C_ANSWER), &to);
    } else if len(&from) + len(on_from) + len(&to) + len(on_to) + long <= width {
        l.seg(strong(C_TUNNEL), "forwarding ");
        l.seg(strong(C_LISTEN), &from);
        l.seg(PLAIN, " on ");
        l.seg(strong(c_from), on_from);
        l.seg(PLAIN, " ");
        l.seg(strong(C_TUNNEL), "──▶");
        l.seg(strong(C_ANSWER), &format!(" {to}"));
        l.seg(PLAIN, " from ");
        l.seg(strong(c_to), on_to);
    } else {
        l.seg(strong(c_from), on_from);
        l.seg(strong(C_LISTEN), &format!(":{}", from.strip_prefix("localhost:").unwrap_or(&from)));
        l.seg(strong(C_TUNNEL), " ──▶ ");
        l.seg(strong(c_to), on_to);
        l.seg(strong(C_ANSWER), &format!(":{}", to.strip_prefix("localhost:").unwrap_or(&to)));
    }
    l.line
}

/// A word's look in the command: the key's color for what it names, else white. Only the ` \`
/// continuations are grey (Ari: "No grey in the command except for the newline backslashes").
pub fn word_style(kind: Word, style: CommandStyle) -> Style {
    if style == CommandStyle::Plain {
        return fg(C_COMMAND);
    }
    match kind {
        Word::Program | Word::Flag | Word::Bind => fg(C_COMMAND),
        Word::Forward => strong(C_TUNNEL),
        Word::Listen => strong(C_LISTEN),
        Word::Answer => strong(C_ANSWER),
        Word::Host => strong(C_HOST),
    }
}

/// The raw command wrapped to `width` with ` \` continuations; a flag and its value wrap as one
/// unit when they fit on a line together. While a copy flashes, the lines show inverted.
pub fn command_lines(t: &Tunnel, width: i64, flash: bool, style: CommandStyle) -> Vec<Row> {
    let words: Vec<Row> =
        t.command_words().iter().map(|pieces| pieces.iter().flat_map(|(text, kind)| cells(text, word_style(*kind, style))).collect()).collect();
    let text = |row: &Row| row.iter().map(|c| c.ch).collect::<String>();
    let mut units: Vec<Row> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let word = &words[i];
        if matches!(text(word).as_str(), "-o" | "-L" | "-R") && i + 1 < words.len() && (word.len() + 1 + words[i + 1].len() + 5) as i64 <= width {
            let mut unit = word.clone();
            unit.push(BLANK);
            unit.extend(words[i + 1].iter().copied());
            units.push(unit);
            i += 2;
        } else {
            units.push(word.clone());
            i += 1;
        }
    }
    let continuation = cells(" \\", fg(C_NOTE));
    let strip_one = |line: &mut Row| {
        if line.first().is_some_and(|c| c.ch == ' ') {
            line.remove(0);
        }
    };
    let mut out: Vec<Row> = Vec::new();
    let mut line: Row = Vec::new();
    for unit in units {
        let has_text = line.iter().any(|c| c.ch != ' ');
        if has_text && (line.len() + 1 + unit.len() + 2) as i64 > width {
            strip_one(&mut line);
            while (line.len() + 2) as i64 > width && line.first().is_some_and(|c| c.ch == ' ') {
                line.remove(0);
            }
            line.extend(continuation.iter().copied());
            out.push(std::mem::take(&mut line));
            line = vec![BLANK; 3];
            line.extend(unit);
        } else {
            line.push(BLANK);
            line.extend(unit);
        }
    }
    strip_one(&mut line);
    out.push(line);
    if flash {
        for row in &mut out {
            for cell in row.iter_mut() {
                cell.style.inverse = true;
            }
        }
    }
    out
}

/// gum's wrap: break at a space; a word longer than the width is cut at the width and goes on.
pub fn wrap(row: &Row, width: usize) -> Vec<Row> {
    if row.len() <= width || width == 0 {
        return vec![row.clone()];
    }
    let mut words: Vec<(Option<Cell>, Row)> = Vec::new(); // (the space before it, the word)
    let mut current: Row = Vec::new();
    let mut before: Option<Cell> = None;
    for &cell in row {
        if cell.ch == ' ' {
            words.push((before, std::mem::take(&mut current)));
            before = Some(cell);
        } else {
            current.push(cell);
        }
    }
    words.push((before, current));
    let mut out: Vec<Row> = Vec::new();
    let mut line: Row = Vec::new();
    for (index, (space, word)) in words.into_iter().enumerate() {
        if index == 0 {
            line = word;
        } else if line.len() + 1 + word.len() <= width {
            line.push(space.unwrap_or(BLANK));
            line.extend(word);
        } else {
            out.push(std::mem::take(&mut line));
            line = word;
        }
        while line.len() > width {
            let rest = line.split_off(width);
            out.push(std::mem::replace(&mut line, rest));
        }
    }
    out.push(line);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::cell::render_plain;

    fn tunnel(mode: Mode, target: &str) -> Tunnel {
        Tunnel {
            mode,
            local_port: 8080,
            remote_port: 3000,
            target: target.into(),
            here: "laptop".into(),
            host: "server".into(),
            ssh_host: "user@example.invalid".into(),
        }
    }

    fn plain(rows: &[Row]) -> Vec<String> {
        rows.iter().map(render_plain).collect()
    }

    #[test]
    fn box_is_exactly_its_width() {
        for width in [20, 34, 50, 78, 116] {
            for row in info_box(&tunnel(Mode::L, "10.0.0.5"), width, false, CommandStyle::Keyed) {
                assert_eq!(row.len() as i64, width);
            }
        }
    }

    #[test]
    fn a_flag_keeps_its_value() {
        let lines = plain(&command_lines(&tunnel(Mode::L, "localhost"), 44, false, CommandStyle::Plain));
        assert_eq!(
            lines,
            vec!["ssh -N -o ExitOnForwardFailure=yes \\", "  -o ServerAliveInterval=30 \\", "  -L 127.0.0.1:8080:localhost:3000 \\", "  user@example.invalid"]
        );
    }

    #[test]
    fn the_command_is_colored_by_the_key() {
        let lines = command_lines(&tunnel(Mode::L, "localhost"), 200, false, CommandStyle::Keyed);
        let row = &lines[0];
        let style_of = |needle: &str| {
            let text: String = row.iter().map(|c| c.ch).collect();
            let at = text.find(needle).unwrap();
            row[text[..at].chars().count()].style
        };
        assert_eq!(style_of("8080").fg, Some(C_LISTEN));
        assert_eq!(style_of("localhost:3000").fg, Some(C_ANSWER));
        assert_eq!(style_of("user@example.invalid").fg, Some(C_HOST));
        assert_eq!(style_of("-L").fg, Some(C_TUNNEL));
        assert_eq!(style_of("-N").fg, Some(C_COMMAND));
        assert_eq!(style_of("ServerAlive").fg, Some(C_COMMAND));
        let plain = command_lines(&tunnel(Mode::L, "localhost"), 200, false, CommandStyle::Plain);
        assert!(plain[0].iter().filter(|c| c.ch != ' ').all(|c| c.style.fg == Some(C_COMMAND)));
        let wrapped = command_lines(&tunnel(Mode::L, "localhost"), 44, false, CommandStyle::Keyed);
        let slash = wrapped[0].iter().rev().find(|c| c.ch == '\\').expect("a wrapped line ends in a backslash");
        assert_eq!(slash.style.fg, Some(C_NOTE), "only the continuation is grey");
    }

    #[test]
    fn a_flash_inverts_the_command_only() {
        let rows = info_box(&tunnel(Mode::R, "localhost"), 80, true, CommandStyle::Keyed);
        let inverted: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.iter().any(|c| c.style.inverse)).map(|(i, _)| i).collect();
        assert_eq!(inverted, vec![4, 5]);
    }

    #[test]
    fn wrap_breaks_at_spaces_and_cuts_long_words() {
        let row = cells("127.0.0.1:8080:10.0.0.5:3000 \\", PLAIN);
        assert_eq!(plain(&wrap(&row, 26)), vec!["127.0.0.1:8080:10.0.0.5:30", "00 \\"]);
        let row = cells("laptop:8080 ──▶ server:10.0.0.5:3000", PLAIN);
        assert_eq!(plain(&wrap(&row, 26)), vec!["laptop:8080 ──▶", "server:10.0.0.5:3000"]);
    }
}
