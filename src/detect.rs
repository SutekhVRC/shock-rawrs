//! Which firmware a hub runs, found by asking it.
//!
//! OpenShock's firmware also runs on PiShock's boards (and others), so the
//! USB id says nothing. OpenShock answers `$sysinfo` with `$SYS$|` lines;
//! PiShock answers `{"cmd":"info"}` with a `TERMINALINFO: ` line. Each
//! firmware ignores or rejects the other's question.

use std::time::{Duration, Instant};

use crate::{
    error::{SerialHandleErr, SerialSendErr},
    line::{Conn, Link, READ_SLICE},
    openshock, pishock, port,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Firmware {
    PiShock,
    OpenShock,
}

/// How long each question waits. Two rounds of both: a board can restart
/// when its port is opened and take a moment to answer. At most ~10 s.
const ASK_WAIT: Duration = Duration::from_millis(2500);

/// Opens `port`, asks, and closes it again. `None`: nothing on it
/// answered like either firmware.
pub fn detect(port: &str) -> Result<Option<Firmware>, SerialHandleErr> {
    let mut serial = port::open(port)?;
    if serial.set_read_timeout(READ_SLICE).is_err() {
        return Err(SerialHandleErr("Failed to set the serial read timeout!"));
    }
    detect_on(&mut Conn::new(serial), ASK_WAIT)
        .map_err(|_| SerialHandleErr("Lost the serial device while asking it!"))
}

pub(crate) fn detect_on<L: Link>(
    conn: &mut Conn<L>,
    wait: Duration,
) -> Result<Option<Firmware>, SerialSendErr> {
    for _ in 0..2 {
        if asks_back(conn, openshock::command::SYSINFO, wait, |l| {
            openshock::Reply::parse(l).is_some()
        })? {
            return Ok(Some(Firmware::OpenShock));
        }
        let info = pishock::commands::PiShockCommand::info().get_cmd_string();
        if asks_back(conn, &info, wait, |l| l.contains("TERMINALINFO: "))? {
            return Ok(Some(Firmware::PiShock));
        }
    }
    Ok(None)
}

/// Writes `question`; whether a line matching `answer` comes back in time.
fn asks_back<L: Link>(
    conn: &mut Conn<L>,
    question: &str,
    wait: Duration,
    answer: impl Fn(&str) -> bool,
) -> Result<bool, SerialSendErr> {
    conn.write(question)?;
    let deadline = Instant::now() + wait;
    while let Some(line) = conn.next_line(deadline)? {
        if answer(&line) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::{
        detect::{Firmware, detect_on},
        line::{Conn, fake::FakeLink},
    };

    const WAIT: Duration = Duration::from_millis(100);

    fn run(replies: &[&[&str]]) -> (Option<Firmware>, String) {
        let mut conn = Conn::new(FakeLink::new(replies));
        let found = detect_on(&mut conn, WAIT).unwrap();
        (found, conn.link().written().to_string())
    }

    #[test]
    fn openshock_answers_sysinfo() {
        let (found, written) = run(&[&["$SYS$|Response|RTOSInfo|Free Heap|1\r\n"]]);
        assert_eq!(found, Some(Firmware::OpenShock));
        assert_eq!(written, "$sysinfo\n");
    }

    #[test]
    fn pishock_answers_info() {
        let (found, written) = run(&[&["garbage\r\n"], &["TERMINALINFO: {\"version\":\"x\"}\r\n"]]);
        assert_eq!(found, Some(Firmware::PiShock));
        assert_eq!(written, "$sysinfo\n{\"cmd\":\"info\"}\r\n");
    }

    #[test]
    fn nothing_answers() {
        let (found, written) = run(&[]);
        assert_eq!(found, None);
        assert_eq!(written.matches("$sysinfo\n").count(), 2);
    }
}
