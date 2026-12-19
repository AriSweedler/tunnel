//! The chain of machines a connection crosses, side by side or stacked, the tunnel's pulse and
//! the packet that rides the route, and the key under it all.

use super::cell::{fg, fit, strong, Cell, Lines, Row, Style, PLAIN};
use super::info_box::info_box;
use super::{CommandStyle, C_ANSWER, C_CLIENTS, C_HERE, C_HOST, C_LISTEN, C_NOTE, C_PACKET, C_TUNNEL, C_YOU, FLOW, SPIN, SPINNER_SLOWDOWN};
use crate::model::{Mode, Tunnel};

/// A machine box's widest inside: two boxes and the gap then fill 80 columns.
pub const MAX_INNER: i64 = 32;
/// The open air between side-by-side machines, where only the tunnel runs.
pub const GAP: i64 = 10;
/// The same between a machine and the target it connects onward to.
pub const HOP_GAP: i64 = 8;
const FIGURE_DOWN: [&str; 3] = ["╭─────────╮", "│ clients │", "╰────┬────╯"];
const FIGURE_UP: [&str; 3] = ["╭────┴────╮", "│ clients │", "╰─────────╯"];
/// Cells from a figure line's first cell to its middle, where the arrow is.
const FIGURE_HALF: i64 = 5;
/// The title's mark on the machine where the ssh command runs.
const YOU: &str = " · you";
const PACKET: char = '◆';
/// Frames between one packet's arrival and the next one's departure.
pub const PACKET_PAUSE: i64 = 2;
/// The packet moves NUM/DEN cells a frame, not the pulse's one, so the two drift in and out of step.
pub const PACKET_NUM: i64 = 2;
pub const PACKET_DEN: i64 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Conn {
    /// The ssh tunnel.
    Tunnel,
    /// A machine's own plain connection onward to the target, in that machine's color.
    Hop(u8),
}

struct Machine {
    title: String,
    color: u8,
    label: String,
    label_color: u8,
    /// Listens: the clients' box stands over its label.
    clients: bool,
    /// Runs ssh: its title ends in " · you".
    you: bool,
}

impl Machine {
    fn title_len(&self) -> i64 {
        (self.title.chars().count() + if self.you { YOU.chars().count() } else { 0 }) as i64
    }
}

/// What the diagram draws besides the tunnel: the box's look.
pub struct Look {
    pub phase: u64,
    pub flash: bool,
    pub command: CommandStyle,
}

/// The diagram laid out for `width` columns: the info box, the chain, the key. Also returns the
/// number of the box's rows (they come first) and the route's length in connector cells.
pub fn draw(t: &Tunnel, width: i64, look: &Look, packet_at: Option<i64>) -> (Vec<Row>, usize, i64) {
    let (listen_port, answer_port) = t.listen_and_answer_ports();
    let listen = format!("[localhost:{listen_port}]");
    let answer = format!("[{}:{answer_port}]", t.target);
    let (machines, conns) = chain(t, &listen, &answer);
    let n = machines.len() as i64;
    let len = |s: &str| s.chars().count() as i64;
    let longest = machines.iter().map(|m| (len(&m.label) + 6).max(m.title_len()).max(if m.clients { len(FIGURE_DOWN[0]) + 2 } else { 0 })).max().unwrap_or(0);
    let gaps: i64 = conns.iter().map(|c| gap_of(*c)).sum();
    let wide = ((width - gaps - 2 * n) / n).min(MAX_INNER);
    let mut p = Painter {
        lines: Lines::default(),
        tidx: 0,
        packet_at: packet_at.unwrap_or(-1),
        phase: look.phase as i64,
        flowdir: if t.mode == Mode::L { 1 } else { -1 },
        conns,
        machines,
        mode: t.mode,
        box_rows: 0,
    };
    if wide >= longest {
        p.draw_wide(t, look, n * (wide + 2) + gaps, wide);
    } else {
        let tall = (width - 2).min(MAX_INNER).max(longest);
        p.draw_tall(t, look, width, tall);
    }
    (p.lines.rows, p.box_rows, p.tidx)
}

fn gap_of(c: Conn) -> i64 {
    match c {
        Conn::Tunnel => GAP,
        Conn::Hop(_) => HOP_GAP,
    }
}

/// The machines in order, left to right (top to bottom), and what joins each to the next. A
/// third box stands in when the target is not this end's own localhost.
fn chain(t: &Tunnel, listen: &str, answer: &str) -> (Vec<Machine>, Vec<Conn>) {
    let m = |title: String, color: u8, label: &str, label_color: u8, clients: bool| {
        // only this machine wears its color, and it is where ssh runs
        let you = color == C_HERE;
        Machine { title, color, label: label.to_string(), label_color, clients, you }
    };
    let here = t.here.clone();
    let host = format!("{} · remote host", t.host);
    let target = format!("{} · target", t.target);
    let local = t.target_is_local();
    match (t.mode, local) {
        (Mode::L, true) => (vec![m(here, C_HERE, listen, C_LISTEN, true), m(host, C_HOST, answer, C_ANSWER, false)], vec![Conn::Tunnel]),
        (Mode::L, false) => (
            vec![m(here, C_HERE, listen, C_LISTEN, true), m(host, C_HOST, "sshd", C_HOST, false), m(target, C_ANSWER, answer, C_ANSWER, false)],
            vec![Conn::Tunnel, Conn::Hop(C_HOST)],
        ),
        (Mode::R, true) => (vec![m(here, C_HERE, answer, C_ANSWER, false), m(host, C_HOST, listen, C_LISTEN, true)], vec![Conn::Tunnel]),
        (Mode::R, false) => (
            vec![m(target, C_ANSWER, answer, C_ANSWER, false), m(here, C_HERE, "ssh", C_HERE, false), m(host, C_HOST, listen, C_LISTEN, true)],
            vec![Conn::Hop(C_HERE), Conn::Tunnel],
        ),
    }
}

/// Where the packet is at `phase` on a route `route_len` cells long, counted in drawing order,
/// or None while it pauses between trips.
pub fn packet_position(mode: Mode, route_len: i64, phase: u64) -> Option<i64> {
    if route_len <= 0 {
        return None;
    }
    let trip = (route_len * PACKET_DEN + PACKET_NUM - 1) / PACKET_NUM + PACKET_PAUSE;
    let step = (phase as i64 % trip) * PACKET_NUM / PACKET_DEN;
    if step >= route_len {
        return None;
    }
    Some(if mode == Mode::L { step } else { route_len - 1 - step })
}

/// The tunnel's color at cell `index` of the route: the bright pulse moves one cell a frame in
/// the flow's direction.
pub fn flow_color(flowdir: i64, index: i64, phase: i64) -> u8 {
    let n = FLOW.len() as i64;
    FLOW[(flowdir * index - phase).rem_euclid(n) as usize]
}

pub fn spinner(phase: u64) -> char {
    SPIN[((phase / SPINNER_SLOWDOWN) % SPIN.len() as u64) as usize]
}

struct Painter {
    lines: Lines,
    /// The next connector cell's place along the route.
    tidx: i64,
    packet_at: i64,
    phase: i64,
    flowdir: i64,
    conns: Vec<Conn>,
    machines: Vec<Machine>,
    mode: Mode,
    box_rows: usize,
}

impl Painter {
    fn seg(&mut self, style: Style, text: &str) {
        self.lines.seg(style, text);
    }
    fn fill_to(&mut self, column: i64) {
        self.lines.fill_to(column);
    }
    fn pad(&mut self, n: i64) {
        self.lines.pad(n);
    }
    fn col(&self) -> i64 {
        self.lines.col()
    }
    fn endline(&mut self) {
        self.lines.endline();
    }

    /// N cells of connector i (tunnel or hop); the packet rides both.
    fn conn_run(&mut self, i: usize, n: i64, ch: Option<char>) {
        for _ in 0..n.max(0) {
            let cell = if self.tidx == self.packet_at {
                Cell { ch: PACKET, style: strong(C_PACKET) }
            } else {
                match self.conns[i] {
                    Conn::Tunnel => Cell { ch: ch.unwrap_or('═'), style: strong(flow_color(self.flowdir, self.tidx, self.phase)) },
                    Conn::Hop(color) => Cell { ch: ch.unwrap_or('─'), style: fg(color) },
                }
            };
            self.lines.push(cell);
            self.tidx += 1;
        }
    }

    fn conn_cross(&mut self, i: usize) {
        let ch = if self.conns[i] == Conn::Tunnel { '╪' } else { '┼' };
        self.conn_run(i, 1, Some(ch));
    }

    fn rep(&mut self, style: Style, n: i64, ch: char) {
        self.lines.rep(style, n, ch);
    }

    /// One line of the client box, its middle at an absolute column.
    fn figure_row(&mut self, line: usize, mid: i64, up: bool) {
        self.fill_to(mid - FIGURE_HALF);
        let fig = if up { FIGURE_UP } else { FIGURE_DOWN };
        self.seg(strong(C_CLIENTS), fig[line]);
    }

    /// Machine b's title in its color, " · you" in yours when it runs ssh.
    fn title(&mut self, b: usize) {
        let (title, color, you) = (self.machines[b].title.clone(), self.machines[b].color, self.machines[b].you);
        self.seg(strong(color), &title);
        if you {
            self.seg(strong(C_YOU), YOU);
        }
    }

    fn info_box(&mut self, t: &Tunnel, look: &Look, width: i64) {
        let rows = info_box(t, width, look.flash, look.command);
        self.box_rows = rows.len();
        self.lines.rows.extend(rows);
    }

    /// Side by side: the chain left to right, flowing right for -L and left for -R.
    fn draw_wide(&mut self, t: &Tunnel, look: &Look, width: i64, inner: i64) {
        let n = self.machines.len();
        let len = |s: &str| s.chars().count() as i64;
        let mut col = vec![0i64];
        for b in 1..n {
            col.push(col[b - 1] + inner + 2 + gap_of(self.conns[b - 1]));
        }
        self.info_box(t, look, width);
        self.endline();

        for (b, &c) in col.iter().enumerate() {
            self.fill_to(c + (inner + 2 - self.machines[b].title_len()) / 2);
            self.title(b);
        }
        self.endline();
        for (b, &c) in col.iter().enumerate() {
            let color = fg(self.machines[b].color);
            self.fill_to(c);
            self.seg(color, "╭");
            self.rep(color, inner, '─');
            self.seg(color, "╮");
        }
        self.endline();

        // the client stands over the port it hits; each label is centered in its box
        let lab_at: Vec<i64> = (0..n).map(|b| col[b] + 1 + (inner - len(&self.machines[b].label)) / 2).collect();
        for i in 0..=FIGURE_DOWN.len() {
            for b in 0..n {
                let color = fg(self.machines[b].color);
                self.fill_to(col[b]);
                self.seg(color, "│");
                if self.machines[b].clients {
                    let head = lab_at[b] + len(&self.machines[b].label) / 2;
                    if i < FIGURE_DOWN.len() {
                        self.figure_row(i, head, false);
                    } else {
                        self.fill_to(head);
                        self.seg(strong(C_CLIENTS), "▼");
                    }
                }
                self.fill_to(col[b] + inner + 1);
                self.seg(color, "│");
            }
            self.endline();
        }

        // the label row: the one line that leaves the boxes; tidx counts its connector cells left to right
        self.tidx = 0;
        for b in 0..n {
            let (c, at) = (col[b], lab_at[b]);
            let (label, label_color, color) = (self.machines[b].label.clone(), self.machines[b].label_color, self.machines[b].color);
            if b > 0 {
                self.conn_cross(b - 1);
                if self.mode == Mode::L {
                    let run = at - 2 - self.col();
                    self.conn_run(b - 1, run, None);
                    self.conn_run(b - 1, 1, Some('▶'));
                } else {
                    let run = at - 1 - self.col();
                    self.conn_run(b - 1, run, None);
                }
                self.pad(1);
            } else {
                self.seg(fg(color), "│");
                self.fill_to(at);
            }
            self.seg(strong(label_color), &label);
            if b + 1 < n {
                self.pad(1);
                if self.mode == Mode::R {
                    self.conn_run(b, 1, Some('◀'));
                }
                let run = c + inner + 1 - self.col();
                self.conn_run(b, run, None);
                self.conn_cross(b);
                self.conn_run(b, gap_of(self.conns[b]), None);
            } else {
                self.fill_to(c + inner + 1);
                self.seg(fg(color), "│");
            }
        }
        self.endline();

        let label = spinner(look.phase).to_string();
        for (b, &c) in col.iter().enumerate() {
            let color = fg(self.machines[b].color);
            self.fill_to(c);
            self.seg(color, "╰");
            self.rep(color, inner, '─');
            self.seg(color, "╯");
            if b + 1 < n && self.conns[b] == Conn::Tunnel {
                self.fill_to(c + inner + 2 + (GAP - 1) / 2);
                self.seg(strong(C_TUNNEL), &label);
            }
        }
        self.endline();
        self.key(t, width);
    }

    /// Stacked: the chain top to bottom, flowing down for -L and up for -R, centered.
    fn draw_tall(&mut self, t: &Tunnel, look: &Look, width: i64, inner: i64) {
        let n = self.machines.len();
        let len = |s: &str| s.chars().count() as i64;
        let tc = 1 + inner / 2; // the connectors' column, through the middle of every label
        self.info_box(t, look, width);
        self.endline();
        let first = self.lines.rows.len();
        self.tidx = 0;
        let label = spinner(look.phase).to_string();
        self.fill_to((inner + 2 - self.machines[0].title_len()) / 2);
        self.title(0);
        self.endline();
        for b in 0..n {
            let color = fg(self.machines[b].color);
            let clients = self.machines[b].clients;
            self.seg(color, "╭");
            if b > 0 {
                self.rep(color, tc - 1, '─');
                self.conn_cross(b - 1);
                self.rep(color, inner - tc, '─');
            } else {
                self.rep(color, inner, '─');
            }
            self.seg(color, "╮");
            self.endline();
            let wall = |p: &mut Painter| {
                p.fill_to(inner + 1);
                p.seg(color, "│");
                p.endline();
            };
            if clients && self.mode == Mode::L {
                for i in 0..FIGURE_DOWN.len() {
                    self.seg(color, "│");
                    self.figure_row(i, tc, false);
                    wall(self);
                }
                self.seg(color, "│");
                self.fill_to(tc);
                self.seg(strong(C_CLIENTS), "▼");
                wall(self);
            }
            let (lab, lab_color) = (self.machines[b].label.clone(), self.machines[b].label_color);
            self.seg(color, "│");
            self.fill_to(tc - len(&lab) / 2);
            self.seg(strong(lab_color), &lab);
            wall(self);
            if clients && self.mode == Mode::R {
                self.seg(color, "│");
                self.fill_to(tc);
                self.seg(strong(C_CLIENTS), "▲");
                wall(self);
                for i in 0..FIGURE_UP.len() {
                    self.seg(color, "│");
                    self.figure_row(i, tc, true);
                    wall(self);
                }
            }
            self.seg(color, "╰");
            if b + 1 < n {
                self.rep(color, tc - 1, '─');
                self.conn_cross(b);
                self.rep(color, inner - tc, '─');
            } else {
                self.rep(color, inner, '─');
            }
            self.seg(color, "╯");
            self.endline();
            if b + 1 < n {
                // the connector down to the next box; that box's title rides its last row
                let glyphs: &[char] = match (self.conns[b], self.mode) {
                    (Conn::Tunnel, Mode::L) => &['║', '║', '▼'],
                    (Conn::Tunnel, Mode::R) => &['▲', '║', '║'],
                    (Conn::Hop(_), Mode::L) => &['│', '▼'],
                    (Conn::Hop(_), Mode::R) => &['▲', '│'],
                };
                for (i, &glyph) in glyphs.iter().enumerate() {
                    self.fill_to(tc);
                    self.conn_run(b, 1, Some(glyph));
                    if self.conns[b] == Conn::Tunnel && i == 1 {
                        self.pad(2);
                        self.seg(strong(C_TUNNEL), &label);
                    }
                    if i + 1 == glyphs.len() {
                        self.pad(2);
                        self.title(b + 1);
                    }
                    self.endline();
                }
            }
        }
        self.endline();
        let indent = (width - inner - 2) / 2;
        if indent > 0 {
            for row in &mut self.lines.rows[first..] {
                let mut shifted = vec![super::cell::BLANK; indent as usize];
                shifted.append(row);
                *row = shifted;
            }
        }
        self.key(t, width);
    }

    fn key(&mut self, t: &Tunnel, width: i64) {
        let entries: [(u8, String); 8] = [
            (C_YOU, "you: where ssh runs".into()),
            (C_CLIENTS, "clients".into()),
            (C_LISTEN, "the port clients hit".into()),
            (C_TUNNEL, "the ssh tunnel".into()),
            (C_HERE, format!("{} (this machine)", t.here)),
            (C_HOST, format!("{} (remote host)", t.host)),
            (C_ANSWER, "where it comes out".into()),
            (C_NOTE, "notes".into()),
        ];
        let widest = entries.iter().map(|(_, name)| name.chars().count() as i64).max().unwrap_or(0);
        let colw = widest + 6;
        let cols = ((width - 2) / colw).clamp(1, 4) as usize;
        self.endline();
        self.pad(1);
        self.seg(strong(C_NOTE), "key");
        self.endline();
        for (i, (color, name)) in entries.iter().enumerate() {
            if i % cols == 0 {
                self.pad(1);
            }
            self.seg(fg(*color), "██");
            self.seg(PLAIN, " ");
            self.seg(PLAIN, &fit(name, width - 5));
            if (i + 1) % cols == 0 || i + 1 == entries.len() {
                self.endline();
            } else {
                self.fill_to(1 + ((i % cols) as i64 + 1) * colw);
            }
        }
    }
}
