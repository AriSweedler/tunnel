/// Which way the tunnel carries a connection: -L listens here and comes out on the host; -R
/// listens on the host and comes out here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    L,
    R,
}

#[derive(Clone, Debug)]
pub struct Tunnel {
    pub mode: Mode,
    /// The port on this machine.
    pub local_port: u16,
    /// The port on the remote host.
    pub remote_port: u16,
    /// Where the far end connects, as that end sees it.
    pub target: String,
    /// This machine's name.
    pub here: String,
    /// The remote host's name.
    pub host: String,
    /// What ssh connects to, user@host.
    pub ssh_host: String,
}

/// What a word of the command is, so the command can be colored by the key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    Program,
    /// -N, -o and an -o value.
    Flag,
    /// -L or -R.
    Forward,
    /// The forward's bind address and its separators.
    Bind,
    /// The port a client hits.
    Listen,
    /// target:port, where the connection comes out.
    Answer,
    /// user@host.
    Host,
}

impl Tunnel {
    pub fn target_is_local(&self) -> bool {
        matches!(self.target.as_str(), "localhost" | "127.0.0.1" | "::1")
    }

    /// The listening port and the port it comes out on.
    pub fn listen_and_answer_ports(&self) -> (u16, u16) {
        match self.mode {
            Mode::L => (self.local_port, self.remote_port),
            Mode::R => (self.remote_port, self.local_port),
        }
    }

    /// The command's words, each a run of (text, kind) pieces: the one source of the printed
    /// command, the copy and (later) the spawn.
    pub fn command_words(&self) -> Vec<Vec<(String, Word)>> {
        let (listen, answer) = self.listen_and_answer_ports();
        let one = |text: &str, kind: Word| vec![(text.to_string(), kind)];
        vec![
            one("ssh", Word::Program),
            one("-N", Word::Flag),
            one("-o", Word::Flag),
            one("ExitOnForwardFailure=yes", Word::Flag),
            one("-o", Word::Flag),
            one("ServerAliveInterval=30", Word::Flag),
            one(if self.mode == Mode::L { "-L" } else { "-R" }, Word::Forward),
            vec![
                ("127.0.0.1:".to_string(), Word::Bind),
                (listen.to_string(), Word::Listen),
                (":".to_string(), Word::Bind),
                (format!("{}:{answer}", self.target), Word::Answer),
            ],
            one(&self.ssh_host, Word::Host),
        ]
    }

    pub fn ssh_argv(&self) -> Vec<String> {
        self.command_words().iter().map(|pieces| pieces.iter().map(|(text, _)| text.as_str()).collect()).collect()
    }

    /// The one-line command: what a copy puts in the clipboard.
    pub fn command_line(&self) -> String {
        self.ssh_argv().join(" ")
    }

    pub fn run_comment(&self) -> String {
        format!("# run on {}: opens this tunnel without the script (Ctrl-C closes it)", self.here)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn tunnel(mode: Mode, target: &str) -> Tunnel {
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

    #[test]
    fn argv_for_l() {
        assert_eq!(
            tunnel(Mode::L, "localhost").command_line(),
            "ssh -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 -L 127.0.0.1:8080:localhost:3000 user@example.invalid"
        );
    }

    #[test]
    fn argv_for_r_with_a_remote_target() {
        let argv = tunnel(Mode::R, "10.0.0.5").ssh_argv();
        assert_eq!(argv[6], "-R");
        assert_eq!(argv[7], "127.0.0.1:3000:10.0.0.5:8080");
        assert_eq!(argv.len(), 9);
    }

    #[test]
    fn local_targets() {
        for target in ["localhost", "127.0.0.1", "::1"] {
            assert!(tunnel(Mode::L, target).target_is_local());
        }
        assert!(!tunnel(Mode::L, "10.0.0.5").target_is_local());
    }
}
