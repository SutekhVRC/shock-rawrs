use std::fmt;
use std::time::{Duration, Instant};

use serial2::SerialPort;

use crate::{
    error::{SerialHandleErr, SerialSendErr},
    line::{Conn, Link, READ_SLICE},
    openshock::{
        command::{self, Shocker, Transmit},
        reply::{Reply, VersionInfo},
    },
    port,
};

/// How long a command waits for its reply.
const REPLY_WAIT: Duration = Duration::from_secs(2);
/// Opening waits this long for the first answer, twice: a board can
/// restart when its port is opened and print its boot log first.
const PROVE_WAIT: Duration = Duration::from_secs(3);
/// Multi-line output (`$sysinfo`, `$version`) is over once nothing has
/// come for this long.
const QUIET: Duration = Duration::from_millis(300);

/// A hub running OpenShock's firmware, over USB serial.
#[derive(Debug)]
pub struct OpenShockSerialHandle {
    device_node: String,
    core: Core<SerialPort>,
}

impl OpenShockSerialHandle {
    /// Opens the port and proves an OpenShock hub is on it by asking for
    /// its system info.
    pub fn new(serial_vdev: &str) -> Result<Self, SerialHandleErr> {
        let mut port = port::open(serial_vdev)?;
        if port.set_read_timeout(READ_SLICE).is_err() {
            return Err(SerialHandleErr("Failed to set the serial read timeout!"));
        }
        let mut core = Core::new(port);
        if !core.prove() {
            return Err(SerialHandleErr("Connection proof failure!"));
        }
        Ok(Self {
            device_node: serial_vdev.to_string(),
            core,
        })
    }

    /// The port this handle has open.
    pub fn port(&self) -> &str {
        &self.device_node
    }

    /// Sends one radio command. `Ok` means the hub queued it for the radio:
    /// whether the shocker heard it can't be known. A new command replaces
    /// the one running on the same shocker.
    pub fn transmit(&mut self, cmd: &Transmit) -> Result<(), SerialSendErr> {
        self.core.transmit(cmd)
    }

    /// Ends what `shocker` is doing.
    pub fn stop(&mut self, shocker: Shocker) -> Result<(), SerialSendErr> {
        self.core.transmit(&Transmit::stop(shocker))
    }

    /// The firmware's version block.
    pub fn version(&mut self) -> Result<VersionInfo, SerialSendErr> {
        self.core.version()
    }

    /// The `$sysinfo` replies, each as its fields (e.g.
    /// `["WiFiInfo", "Connected", "true"]`).
    pub fn sysinfo(&mut self) -> Result<Vec<Vec<String>>, SerialSendErr> {
        self.core.sysinfo()
    }

    /// Whether the hub keeps pinging shockers it has operated so they
    /// don't fall asleep (on by default).
    pub fn keepalive(&mut self) -> Result<bool, SerialSendErr> {
        self.core.keepalive()
    }

    /// Turns keep-alive on or off. The hub saves it.
    pub fn set_keepalive(&mut self, on: bool) -> Result<(), SerialSendErr> {
        self.core.set_keepalive(on)
    }
}

impl fmt::Display for OpenShockSerialHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OpenShock hub on {}", self.device_node)
    }
}

/// The protocol, over any [`Link`] (a port, or recorded bytes in tests).
#[derive(Debug)]
pub(crate) struct Core<L> {
    pub(crate) conn: Conn<L>,
    pub(crate) reply_wait: Duration,
    pub(crate) prove_wait: Duration,
    pub(crate) quiet: Duration,
}

impl<L: Link> Core<L> {
    pub(crate) fn new(link: L) -> Self {
        Self {
            conn: Conn::new(link),
            reply_wait: REPLY_WAIT,
            prove_wait: PROVE_WAIT,
            quiet: QUIET,
        }
    }

    /// Writes `line` and returns the first reply, skipping log lines.
    fn request(&mut self, line: &str, wait: Duration) -> Result<Reply, SerialSendErr> {
        self.conn.write(line)?;
        let deadline = Instant::now() + wait;
        while let Some(l) = self.conn.next_line(deadline)? {
            if let Some(reply) = Reply::parse(&l) {
                return Ok(reply);
            }
        }
        Err(SerialSendErr("No reply from the hub!"))
    }

    pub(crate) fn prove(&mut self) -> bool {
        (0..2).any(|_| self.request(command::SYSINFO, self.prove_wait).is_ok())
    }

    pub(crate) fn transmit(&mut self, cmd: &Transmit) -> Result<(), SerialSendErr> {
        match self.request(&cmd.line(), self.reply_wait)? {
            Reply::Success(_) => Ok(()),
            // Also what an E-Stop that's on gives: every command is
            // refused until it's cleared
            Reply::Error(e) if e.starts_with("Failed to send command") => Err(SerialSendErr(
                "The hub couldn't send the command (is its E-Stop on?)",
            )),
            Reply::Error(e) if e.starts_with("Failed to parse") => {
                Err(SerialSendErr("The hub didn't understand the command!"))
            }
            Reply::Error(_) => Err(SerialSendErr("The hub refused the command!")),
            Reply::Response(_) => Err(SerialSendErr("Unexpected reply from the hub!")),
        }
    }

    pub(crate) fn sysinfo(&mut self) -> Result<Vec<Vec<String>>, SerialSendErr> {
        let first = self.request(command::SYSINFO, self.reply_wait)?;
        let deadline = Instant::now() + self.reply_wait;
        let rest = self.conn.lines_until_quiet(self.quiet, deadline)?;
        Ok(std::iter::once(first)
            .chain(rest.iter().filter_map(|l| Reply::parse(l)))
            .filter_map(|r| match r {
                Reply::Response(fields) => Some(fields),
                _ => None,
            })
            .collect())
    }

    pub(crate) fn version(&mut self) -> Result<VersionInfo, SerialSendErr> {
        self.conn.write(command::VERSION)?;
        // The block isn't replies and has no end marker: read until quiet
        let deadline = Instant::now() + self.reply_wait;
        let lines = self.conn.lines_until_quiet(self.quiet, deadline)?;
        let info = VersionInfo::from_lines(&lines);
        if info.is_empty() {
            return Err(SerialSendErr("No version from the hub!"));
        }
        Ok(info)
    }

    pub(crate) fn keepalive(&mut self) -> Result<bool, SerialSendErr> {
        match self.request(command::KEEPALIVE, self.reply_wait)? {
            Reply::Response(f) if f.len() == 2 && f[0] == "KeepAlive" => match f[1].as_str() {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(SerialSendErr("Unexpected reply from the hub!")),
            },
            Reply::Error(_) => Err(SerialSendErr("The hub couldn't read keep-alive!")),
            _ => Err(SerialSendErr("Unexpected reply from the hub!")),
        }
    }

    pub(crate) fn set_keepalive(&mut self, on: bool) -> Result<(), SerialSendErr> {
        match self.request(&command::set_keepalive(on), self.reply_wait)? {
            Reply::Success(_) => Ok(()),
            Reply::Error(_) => Err(SerialSendErr("The hub couldn't save keep-alive!")),
            Reply::Response(_) => Err(SerialSendErr("Unexpected reply from the hub!")),
        }
    }
}
