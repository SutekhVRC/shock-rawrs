//! A line-based connection: write a line, then read lines until one is
//! wanted or time runs out. Generic over the port so tests can stand in
//! recorded bytes for a hub.

use std::io::{self, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

use serial2::SerialPort;

use crate::error::SerialSendErr;

/// A line without a line end this long is dropped (a hub never sends one).
const MAX_LINE: usize = 8192;
/// How long one read waits; the loops around it watch their own deadline.
pub(crate) const READ_SLICE: Duration = Duration::from_millis(100);

/// What a [`Conn`] needs from a port.
pub(crate) trait Link: Read + Write {
    /// Drops whatever the port has received and not yet been read.
    fn discard_input(&mut self) -> io::Result<()>;
}

impl Link for SerialPort {
    fn discard_input(&mut self) -> io::Result<()> {
        self.discard_input_buffer()
    }
}

#[derive(Debug)]
pub(crate) struct Conn<L> {
    link: L,
    pending: Vec<u8>,
}

impl<L: Link> Conn<L> {
    pub(crate) fn new(link: L) -> Self {
        Self {
            link,
            pending: Vec::new(),
        }
    }

    /// Writes `data` after dropping anything received before it, so a late
    /// reply to an earlier command can't be taken for this one's.
    pub(crate) fn write(&mut self, data: &str) -> Result<(), SerialSendErr> {
        // Not fatal: at worst a stale line is read and skipped
        let _ = self.link.discard_input();
        self.pending.clear();
        // A hub unplugged mid-command is an error, not a panic
        if self.link.write_all(data.as_bytes()).is_err() {
            return Err(SerialSendErr("Failed to write to the serial device!"));
        }
        if self.link.flush().is_err() {
            return Err(SerialSendErr("Failed to flush the serial device!"));
        }
        Ok(())
    }

    /// The next whole line (without its `\r\n` or `\n`), or `None` once
    /// `deadline` passes.
    pub(crate) fn next_line(&mut self, deadline: Instant) -> Result<Option<String>, SerialSendErr> {
        loop {
            if let Some(line) = self.take_line() {
                return Ok(Some(line));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            let mut buf = [0u8; 1024];
            match self.link.read(&mut buf) {
                Ok(0) => thread::sleep(Duration::from_millis(10)),
                Ok(n) => {
                    self.pending.extend_from_slice(&buf[..n]);
                    if self.pending.len() > MAX_LINE && !self.pending.contains(&b'\n') {
                        self.pending.clear();
                    }
                }
                Err(e) if is_timeout(&e) => {}
                Err(_) => return Err(SerialSendErr("Failed to read from the serial device!")),
            }
        }
    }

    /// Lines until none comes for `quiet`, or `deadline` passes.
    pub(crate) fn lines_until_quiet(
        &mut self,
        quiet: Duration,
        deadline: Instant,
    ) -> Result<Vec<String>, SerialSendErr> {
        let mut lines = Vec::new();
        loop {
            let until = (Instant::now() + quiet).min(deadline);
            match self.next_line(until)? {
                Some(line) => lines.push(line),
                None => return Ok(lines),
            }
        }
    }

    fn take_line(&mut self) -> Option<String> {
        let end = self.pending.iter().position(|&b| b == b'\n')?;
        let mut line: Vec<u8> = self.pending.drain(..=end).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        line.retain(|&b| b != 0);
        Some(String::from_utf8_lossy(&line).into_owned())
    }

    #[cfg(test)]
    pub(crate) fn link(&self) -> &L {
        &self.link
    }
}

fn is_timeout(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}

/// A stand-in port for tests: hands out `replies` (one chunk per read,
/// after each write), records what was written.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug, Default)]
    pub(crate) struct FakeLink {
        /// Chunks to give out after the n-th write (0-based).
        pub(crate) replies: VecDeque<Vec<Vec<u8>>>,
        pub(crate) readable: VecDeque<Vec<u8>>,
        pub(crate) written: Vec<u8>,
        pub(crate) writes: usize,
        pub(crate) unplugged: bool,
    }

    impl FakeLink {
        pub(crate) fn new(replies: &[&[&str]]) -> Self {
            Self {
                replies: replies
                    .iter()
                    .map(|chunks| chunks.iter().map(|c| c.as_bytes().to_vec()).collect())
                    .collect(),
                ..Self::default()
            }
        }

        pub(crate) fn written(&self) -> &str {
            std::str::from_utf8(&self.written).unwrap()
        }
    }

    impl Read for FakeLink {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.unplugged {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "gone"));
            }
            match self.readable.pop_front() {
                Some(chunk) => {
                    buf[..chunk.len()].copy_from_slice(&chunk);
                    Ok(chunk.len())
                }
                None => {
                    thread::sleep(Duration::from_millis(5));
                    Err(io::Error::new(io::ErrorKind::TimedOut, "nothing"))
                }
            }
        }
    }

    impl Write for FakeLink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.unplugged {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "gone"));
            }
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            // A whole command has been written: what the hub sends back
            // becomes readable
            if let Some(chunks) = self.replies.pop_front() {
                self.readable.extend(chunks);
            }
            self.writes += 1;
            Ok(())
        }
    }

    impl Link for FakeLink {
        fn discard_input(&mut self) -> io::Result<()> {
            self.readable.clear();
            Ok(())
        }
    }
}
