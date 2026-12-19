//! One frame of the portal as rows of styled cells: a pure function of the tunnel and the view.
//! Nothing here reads the clock, the terminal or the environment.

pub mod card;
pub mod cell;
pub mod diagram;
pub mod info_box;
pub mod svg;

use crate::model::Tunnel;
pub use cell::{render_ansi, render_plain, Row};

// 256-color foregrounds, one per role; every one is named in the key.
/// You: the machine where the ssh command runs.
pub const C_YOU: u8 = 226;
/// The clients that hit the listening port.
pub const C_CLIENTS: u8 = 196;
pub const C_HERE: u8 = 45;
pub const C_TUNNEL: u8 = 201;
pub const C_HOST: u8 = 82;
pub const C_LISTEN: u8 = 27;
pub const C_ANSWER: u8 = 208;
pub const C_NOTE: u8 = 245;
pub const C_COMMAND: u8 = 15; // the command's words when the key does not color them
pub const C_PACKET: u8 = 231;
/// The info box's border, a tan of the card's browns.
pub const C_BOX: u8 = 137;
/// The tunnel's colors along its length; the bright middle is the pulse.
pub const FLOW: [u8; 12] = [201, 201, 201, 201, 201, 207, 213, 219, 231, 219, 213, 207];
pub const SPIN: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
/// The frame and the vortex turn one step every this many frames.
pub const PORTAL_SLOWDOWN: u64 = 1;
/// The spinner steps every this many frames: the swirls turn 3x as fast.
pub const SPINNER_SLOWDOWN: u64 = 3;
/// Below this the diagram is drawn bare, with no card.
pub const MIN_FRAME_W: i64 = 40;
pub const MIN_FRAME_H: i64 = 10;
/// How many frames a copy's flash lasts.
pub const FLASH_FRAMES: u64 = 5;

pub const FOOTER_COPY: &str = "⏎ or click: copy the command";
pub const FOOTER_COPIED: &str = "✓ command in clipboard";
pub const FOOTER_PREVIEW: &str = "q or Ctrl-C ends the preview";
pub const FOOTER_TUNNEL: &str = "q or Ctrl-C closes the tunnel";

/// What the live portal is showing: a preview, or a tunnel that is open while it runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Session {
    Preview,
    Tunnel,
}

/// The card's bottom edge: whether the clipboard holds the command, and how to end the session.
pub fn footer(clipboard: bool, session: Session) -> String {
    let copy = if clipboard { FOOTER_COPIED } else { FOOTER_COPY };
    let end = if session == Session::Tunnel { FOOTER_TUNNEL } else { FOOTER_PREVIEW };
    format!(" {copy} · {end} ")
}

/// Whether the command's words wear the key's colors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommandStyle {
    Keyed,
    Plain,
}

pub struct View {
    pub width: usize,
    /// A screen this high, with the footer in the card's bottom edge; None draws the card just
    /// tall enough, with no footer (a printed card, not a screen).
    pub height: Option<usize>,
    pub phase: u64,
    /// The clipboard holds the command.
    pub clipboard: bool,
    /// A copy is flashing: the command shows inverted.
    pub flash: bool,
    pub command: CommandStyle,
    pub session: Session,
}

pub struct Frame {
    /// Never wider than the view, never more rows than its height.
    pub rows: Vec<Row>,
    /// The screen rows (0-based) the info box covers: a click on them copies.
    pub box_rows: std::ops::Range<usize>,
}

pub fn render(t: &Tunnel, view: &View) -> Frame {
    let w = view.width as i64;
    let look = diagram::Look { phase: view.phase, flash: view.flash, command: view.command };
    let bare = match view.height {
        Some(h) => (h as i64) < MIN_FRAME_H || w < MIN_FRAME_W,
        None => w < MIN_FRAME_W,
    };
    let inner = if bare { w } else { w - 4 };
    // The packet rides a route whose length is known once the diagram is laid out.
    let (_, _, route) = diagram::draw(t, inner, &look, None);
    let packet = diagram::packet_position(t.mode, route, view.phase);
    let (body, box_n, _) = diagram::draw(t, inner, &look, packet);
    let (mut rows, first) = if bare {
        (body, 0)
    } else {
        let height = view.height.map(|h| h as i64).unwrap_or(body.len() as i64 + 4);
        let footer = match view.height {
            None => String::new(),
            Some(_) => footer(view.clipboard, view.session),
        };
        card::frame(&body, w, height, &footer, view.phase)
    };
    for row in &mut rows {
        row.truncate(view.width);
    }
    if let Some(h) = view.height {
        rows.truncate(h);
    }
    Frame { rows, box_rows: first..first + box_n }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mode;
    use diagram::{flow_color, packet_position, spinner};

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

    fn view(width: usize, height: Option<usize>, phase: u64) -> View {
        View { width, height, phase, clipboard: false, flash: false, command: CommandStyle::Keyed, session: Session::Preview }
    }

    #[test]
    fn no_row_is_wider_or_taller_than_the_screen() {
        for mode in [Mode::L, Mode::R] {
            for target in ["localhost", "10.0.0.5"] {
                for (w, h) in [(120, 40), (100, 30), (80, 24), (50, 16), (38, 9), (20, 5), (44, 10), (200, 60)] {
                    let frame = render(&tunnel(mode, target), &view(w, Some(h), 7));
                    assert!(frame.rows.len() <= h, "{w}x{h}");
                    assert!(frame.rows.iter().all(|r| r.len() <= w), "{w}x{h}");
                }
            }
        }
    }

    #[test]
    fn a_framed_screen_fills_it() {
        let frame = render(&tunnel(Mode::L, "localhost"), &view(100, Some(30), 0));
        assert_eq!(frame.rows.len(), 30);
        assert!(frame.rows.iter().all(|r| r.len() == 100));
    }

    #[test]
    fn the_box_rows_are_the_info_box() {
        let frame = render(&tunnel(Mode::L, "localhost"), &view(120, Some(40), 0));
        let first = &frame.rows[frame.box_rows.start];
        let last = &frame.rows[frame.box_rows.end - 1];
        assert!(render_plain(first).contains('╭'));
        assert!(render_plain(last).contains('╰'));
    }

    #[test]
    fn the_pulse_moves_one_cell_a_frame_with_the_flow() {
        // -L flows toward higher indexes: the color at i+1 on the next frame is the color at i now
        for i in 0..20 {
            for phase in 0..30 {
                assert_eq!(flow_color(1, i + 1, phase + 1), flow_color(1, i, phase));
                assert_eq!(flow_color(-1, i, phase + 1), flow_color(-1, i + 1, phase));
            }
        }
    }

    #[test]
    fn the_packet_moves_two_thirds_of_a_cell_a_frame() {
        let route = 30;
        let positions: Vec<Option<i64>> = (0..60).map(|p| packet_position(Mode::L, route, p)).collect();
        assert_eq!(positions[0], Some(0));
        assert_eq!(positions[3], Some(2));
        assert_eq!(positions[30], Some(20));
        // a trip of ceil(30 * 3 / 2) frames, then a pause of 2
        assert_eq!(positions[44], Some(29));
        assert_eq!(positions[45], None);
        assert_eq!(positions[46], None);
        assert_eq!(positions[47], Some(0));
        // -R starts at the far end
        assert_eq!(packet_position(Mode::R, route, 0), Some(29));
        assert_eq!(packet_position(Mode::R, route, 3), Some(27));
    }

    #[test]
    fn the_spinner_is_a_third_as_fast_as_the_swirl() {
        assert_eq!(spinner(0), spinner(2));
        assert_ne!(spinner(2), spinner(3));
        assert_eq!(spinner(30), SPIN[0]);
    }

    #[test]
    fn a_remote_target_draws_three_boxes() {
        let count = |target: &str| {
            let frame = render(&tunnel(Mode::L, target), &view(160, None, 0));
            frame.rows.iter().map(render_plain).map(|r| r.matches('╭').count()).max().unwrap()
        };
        assert_eq!(count("localhost"), 2);
        assert_eq!(count("10.0.0.5"), 3);
    }

    #[test]
    fn the_footer_says_whether_the_clipboard_holds_the_command() {
        let mut v = view(100, Some(30), 0);
        let bottom = |v: &View| render_plain(render(&tunnel(Mode::L, "localhost"), v).rows.last().unwrap());
        assert!(bottom(&v).contains("⏎ or click: copy the command"));
        v.clipboard = true;
        assert!(bottom(&v).contains("✓ command in clipboard · q or Ctrl-C ends the preview"));
        v.session = Session::Tunnel;
        assert!(bottom(&v).contains("q or Ctrl-C closes the tunnel"));
    }
}
