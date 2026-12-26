//! What the owner can copy after a failed setup. Nothing here sends it.
use crate::{Error, Failure, Operation, Outcome, Request, Setup, Status};
use observation::{Message, redact};
use rustix::fs::OFlags;
use std::{
    fmt::Write,
    io::{Read, Seek, SeekFrom},
};

/// The lines of the log that are copied.
const LINES: usize = 200;
/// How much of the end of the log is read for them.
const TAIL: u64 = 256 * 1024;
const LINE: usize = 2000;

impl Setup {
    /// The runtime status and the end of the setup log. Call this only when
    /// the owner asks for it: it runs the helper.
    pub async fn diagnostics(&self) -> String {
        let status = match Operation::start(Request::Status, &self.state()) {
            Ok(operation) => operation.finish().await,
            Err(error) => Err(error),
        };
        let status = match status {
            Ok(Outcome::Status(status)) => Ok(status),
            Ok(_) => Err(Error::Helper(Failure::Protocol)),
            Err(error) => Err(error),
        };
        self.describe(status)
    }

    pub(crate) fn describe(&self, status: Result<Status, Error>) -> String {
        let mut text = format!("Macus {}\n\nRuntime status\n", env!("CARGO_PKG_VERSION"));
        // Writing to a string cannot fail.
        let _ = match status {
            Ok(status) => self.write_status(&mut text, &status),
            Err(error) => writeln!(text, "Not available: {error:?}"),
        };
        let _ = writeln!(text, "\nEnd of the setup log");
        match self.tail() {
            Some(lines) if !lines.is_empty() => {
                for line in lines {
                    let _ = writeln!(text, "{line}");
                }
            }
            Some(_) => text.push_str("The log is empty.\n"),
            None => text.push_str("There is no log.\n"),
        }
        text
    }

    fn write_status(&self, text: &mut String, status: &Status) -> std::fmt::Result {
        writeln!(text, "state: {}", status.state)?;
        if let Some(error) = &status.error {
            // Before anything is cut: half a secret does not look like one.
            let lines: Vec<_> = error.lines().map(|line| self.shorten(line)).collect();
            // Once by line, for keys, and once as the one line that is shown.
            let line = redact(&[redact(&lines).join(" ")]).concat();
            if let Some(error) = Message::new(&line) {
                writeln!(text, "last_error: {}", error.text())?;
            }
        }
        for (name, value) in [
            ("server_ready", status.server_ready),
            ("runtime_ready", status.runtime_ready),
            ("upgrade_available", status.upgrade_available),
        ] {
            if let Some(value) = value {
                writeln!(text, "{name}: {value}")?;
            }
        }
        if let Some(uptime) = status.uptime {
            writeln!(text, "uptime_seconds: {uptime}")?;
        }
        Ok(())
    }

    fn tail(&self) -> Option<Vec<String>> {
        let mut log = self.open("start.log", OFlags::RDONLY).ok()?;
        let start = log.metadata().ok()?.len().saturating_sub(TAIL);
        log.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::new();
        log.take(TAIL).read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let mut lines: Vec<_> = text.lines().map(|line| self.shorten(line)).collect();
        if start > 0 {
            // The first line is cut, and so can be a key that began before it.
            let key = |mark: &str| lines.iter().position(|line| line.contains(mark));
            let cut = match (key("-----END "), key("-----BEGIN ")) {
                (Some(end), begin) if begin.is_none_or(|begin| end < begin) => end + 1,
                _ => 1,
            };
            lines.drain(..cut.min(lines.len()));
        }
        // Look for secrets first. One can span lines, or be longer than what is
        // left of its line.
        let mut lines = redact(&lines);
        lines.drain(..lines.len().saturating_sub(LINES));
        for line in &mut lines {
            if let Some((end, _)) = line.char_indices().nth(LINE) {
                line.truncate(end);
                line.push('…');
            }
        }
        Some(lines)
    }
}

#[cfg(test)]
#[path = "diagnostics_tests.rs"]
mod tests;
