//! Shocker hubs over USB serial, locally: nothing goes through a cloud.
//!
//! - [`pishock`]: hubs running PiShock's firmware.
//! - [`openshock`]: hubs running OpenShock's firmware.
//! - [`detect`]: which of the two a port has, found by asking (the same
//!   boards can run either, so a USB id can't tell).
//! - [`hub::Hub`]: what both can do, for code that drives either.

pub mod detect;
pub mod error;
pub mod hub;
pub mod openshock;
pub mod pishock;

mod line;
mod port;
