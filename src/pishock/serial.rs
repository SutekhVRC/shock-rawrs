use std::fmt;

use serde_json::Value;
use serial2::SerialPort;

use crate::{
    error::{SerialHandleErr, SerialParseErr, SerialSendErr},
    pishock::commands::PiShockCommand,
    port,
};

pub enum PiShockSerialCommandResponse {
    None,
    Data(String),
}

impl fmt::Display for PiShockSerialCommandResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Data(res) = self {
            // Pretty-printed if it's JSON, as received otherwise
            match serde_json::from_str::<Value>(res.as_str())
                .ok()
                .and_then(|j| serde_json::to_string_pretty(&j).ok())
            {
                Some(pretty) => write!(f, "{pretty}"),
                None => write!(f, "{res}"),
            }
        } else {
            write!(f, "None")
        }
    }
}

#[derive(Debug)]
pub struct PiShockSerialHandle {
    device_node: String,
    device_connection: SerialPort,
}

impl PiShockSerialHandle {
    /// Opens the port and proves a PiShock hub is on it by asking for its
    /// info (two tries, each waiting up to the port's read timeout).
    pub fn new(serial_vdev: &str) -> Result<Self, SerialHandleErr> {
        let device_connection = port::open(serial_vdev)?;
        let mut handle = Self {
            device_node: serial_vdev.to_string(),
            device_connection,
        };

        if !handle.prove_connection() {
            return Err(SerialHandleErr("Connection proof failure!"));
        }
        Ok(handle)
    }

    /// The port this handle has open.
    pub fn port(&self) -> &str {
        &self.device_node
    }

    fn prove_connection(&mut self) -> bool {
        for _ in 0..2 {
            if let Ok(PiShockSerialCommandResponse::Data(res)) =
                self.send_command(PiShockCommand::Info)
            {
                return serde_json::from_str::<Value>(res.as_str()).is_ok();
            }
        }
        false
    }

    fn recv_serial_buffer(&self) -> Vec<u8> {
        let mut recvbuf = Vec::new();

        loop {
            let mut buffer = [0; 1024];
            match self.device_connection.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            recvbuf.extend_from_slice(&buffer);
        }
        recvbuf
    }

    pub fn send_command(
        &mut self,
        ps_cmd: PiShockCommand,
    ) -> Result<PiShockSerialCommandResponse, SerialSendErr> {
        let cmd_data = ps_cmd.get_cmd_string();

        // A hub unplugged mid-command is an error, not a panic
        if self
            .device_connection
            .write_all(cmd_data.as_bytes())
            .is_err()
        {
            return Err(SerialSendErr("Failed to write to the serial device!"));
        }
        if self.device_connection.flush().is_err() {
            return Err(SerialSendErr("Failed to flush the serial device!"));
        }

        if !ps_cmd.expect_response() {
            return Ok(PiShockSerialCommandResponse::None);
        }

        let response = self.recv_serial_buffer();
        if response.is_empty() {
            return Err(SerialSendErr("Response was empty!"));
        }
        match parse_cmd_response(response) {
            Ok(res) => Ok(PiShockSerialCommandResponse::Data(res)),
            Err(_) => Err(SerialSendErr("Cmd parsing failure!")),
        }
    }
}

/// Finds the `TERMINALINFO: ` line in what the hub sent and returns the
/// rest of it, up to its `\r\n`.
pub(crate) fn parse_cmd_response(response_data: Vec<u8>) -> Result<String, SerialParseErr> {
    let Ok(parse_str) = String::from_utf8(response_data) else {
        return Err(SerialParseErr(
            "Failed to parse serial response into String!",
        ));
    };
    let parse_str = parse_str.replace('\0', "");

    let Some(res_offset) = parse_str.find("TERMINALINFO: ") else {
        return Err(SerialParseErr("No response delimeter found!"));
    };
    let response_str = &parse_str[res_offset + "TERMINALINFO: ".len()..];

    let Some(newline_offset) = response_str.find("\r\n") else {
        return Err(SerialParseErr("CRLF response delimeter missing!"));
    };
    Ok(response_str[..newline_offset].to_string())
}

impl fmt::Display for PiShockSerialHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PiShock hub on {}", self.device_node)
    }
}
