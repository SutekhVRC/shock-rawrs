//! Hubs running OpenShock's firmware, over USB serial.
//!
//! Commands are lines starting with `$`; replies are `$SYS$|Success|`,
//! `$SYS$|Error|` or `$SYS$|Response|` lines, with the hub's log lines in
//! between. A shocker is addressed by its model and RF id, which the hub
//! doesn't list: they come from the user.
//!
//! Written from the firmware's serial command handlers (1.2 to 1.6); not
//! yet tried on a hub.

pub mod command;
pub mod reply;
mod serial;

pub use command::{Kind, Model, Shocker, Transmit};
pub use reply::{Reply, VersionInfo};
pub use serial::OpenShockSerialHandle;

#[cfg(test)]
mod tests;
