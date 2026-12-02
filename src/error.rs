//! Errors shared by both hubs. Each carries a fixed message.

use std::fmt;

/// Opening a hub failed: no such port, it didn't open, or the device on it
/// didn't answer like the expected firmware.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialHandleErr(pub &'static str);

/// Sending a command failed: the write failed, no reply came, or the hub
/// refused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialSendErr(pub &'static str);

/// A reply couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialParseErr(pub &'static str);

macro_rules! impl_error {
    ($($t:ty),*) => {$(
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.0)
            }
        }
        impl std::error::Error for $t {}
    )*};
}

impl_error!(SerialHandleErr, SerialSendErr, SerialParseErr);
