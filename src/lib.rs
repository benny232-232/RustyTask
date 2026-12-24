use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Refresh,
    Help,
    Quit,
    Kill(u32),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParseCommandError;

impl fmt::Display for ParseCommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Use r, k <pid>, h, or q.")
    }
}

impl std::error::Error for ParseCommandError {}

pub fn parse_command(input: &str) -> Result<Command, ParseCommandError> {
    let mut parts = input.split_whitespace();
    let Some(command) = parts.next() else {
        return Ok(Command::Refresh);
    };

    match (command, parts.next(), parts.next()) {
        ("r" | "refresh", None, None) => Ok(Command::Refresh),
        ("h" | "help", None, None) => Ok(Command::Help),
        ("q" | "quit" | "exit", None, None) => Ok(Command::Quit),
        ("k" | "kill", Some(pid), None) => pid
            .parse::<u32>()
            .ok()
            .filter(|pid| *pid > 0)
            .map(Command::Kill)
            .ok_or(ParseCommandError),
        _ => Err(ParseCommandError),
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, format_bytes, parse_command};

    #[test]
    fn parses_supported_commands_and_empty_refresh() {
        assert_eq!(parse_command("").unwrap(), Command::Refresh);
        assert_eq!(parse_command("r").unwrap(), Command::Refresh);
        assert_eq!(parse_command("help").unwrap(), Command::Help);
        assert_eq!(parse_command("quit").unwrap(), Command::Quit);
        assert_eq!(parse_command("kill 42").unwrap(), Command::Kill(42));
    }

    #[test]
    fn rejects_invalid_or_unsafe_pid_commands() {
        assert!(parse_command("kill").is_err());
        assert!(parse_command("kill 0").is_err());
        assert!(parse_command("kill -1").is_err());
        assert!(parse_command("kill 42 extra").is_err());
        assert!(parse_command("unexpected").is_err());
    }

    #[test]
    fn formats_memory_in_binary_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1_572_864), "1.5 MiB");
    }
}
