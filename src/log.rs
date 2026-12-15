//! Leveled logs on stderr, as /ari-skill-shellscripts' log library writes them:
//! `[LEVEL] message | key='value' …`, colored only when stderr is a terminal and NO_COLOR is unset.
//! The message never carries a value; values go in the key='value' record after the bar.

fn colored() -> bool {
    std::env::var_os("NO_COLOR").is_none() && unsafe { libc::isatty(libc::STDERR_FILENO) != 0 }
}

/// `key='value'` pairs, joined by spaces.
pub fn record(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(key, value)| format!("{key}='{value}'")).collect::<Vec<_>>().join(" ")
}

pub fn line(level: &str, color: &str, message: &str, pairs: &[(&str, &str)]) -> String {
    let tag = if colored() { format!("{color}[{level}]\x1b[0m") } else { format!("[{level}]") };
    if pairs.is_empty() {
        format!("{tag} {message}")
    } else {
        format!("{tag} {message} | {}", record(pairs))
    }
}

pub fn info(message: &str, pairs: &[(&str, &str)]) {
    eprintln!("{}", line("INFO", "\x1b[34m", message, pairs));
}

pub fn warn(message: &str, pairs: &[(&str, &str)]) {
    eprintln!("{}", line("WARN", "\x1b[33m", message, pairs));
}

pub fn err(message: &str, pairs: &[(&str, &str)]) {
    eprintln!("{}", line("ERROR", "\x1b[31m", message, pairs));
}

/// Captured multi-line output, one `[ERROR] | line` per line (the log library's log::ERR).
pub fn err_lines(text: &str) {
    for l in text.lines() {
        eprintln!("{}", line("ERROR", "\x1b[31m", "|", &[]).trim_end().to_string() + " " + l);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_record_follows_the_bar() {
        let text = super::line("ERROR", "", "unknown flag", &[("flag", "--bogus")]);
        assert!(text.ends_with("unknown flag | flag='--bogus'"), "{text}");
    }
}
