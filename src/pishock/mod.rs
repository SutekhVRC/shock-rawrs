//! Hubs running PiShock's firmware: JSON commands, replies on
//! `TERMINALINFO: ` lines. Shockers are addressed by their PiShock id.

pub mod commands;
pub mod model;
mod serial;

pub use serial::{PiShockSerialCommandResponse, PiShockSerialHandle};

#[cfg(test)]
mod tests;
