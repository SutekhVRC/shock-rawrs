//! Opening a serial port, the same way for both hubs.

use std::path::PathBuf;

use serial2::SerialPort;

use crate::error::SerialHandleErr;

/// Both firmwares' boards talk at 115200 when they have a USB-to-serial
/// chip; boards with native USB ignore the rate.
pub(crate) const BAUD: u32 = 115200;

/// Opens `port` after checking the system lists it.
pub(crate) fn open(port: &str) -> Result<SerialPort, SerialHandleErr> {
    let Ok(ports) = SerialPort::available_ports() else {
        return Err(SerialHandleErr("Failed to get available ports!"));
    };
    if check_port(ports, port).is_err() {
        return Err(SerialHandleErr("Serial Port Check Failed!"));
    }
    SerialPort::open(port, BAUD).map_err(|_| SerialHandleErr("Failed to connect to serial device!"))
}

pub(crate) fn check_port(port_list: Vec<PathBuf>, find_port: &str) -> Result<(), SerialHandleErr> {
    if port_list.is_empty() {
        return Err(SerialHandleErr("Ports list was empty!"));
    }
    if !port_list
        .iter()
        .any(|p| p.as_path().to_str() == Some(find_port))
    {
        return Err(SerialHandleErr("Specified port was not found!"));
    }
    Ok(())
}
