use serde_json::Value;
use shock_rawrs::pishock::{
    PiShockSerialCommandResponse, PiShockSerialHandle, commands::PiShockCommand,
};

fn remove_network() {
    let mut handle = PiShockSerialHandle::new("/dev/ttyUSB0").unwrap();

    let res_data = handle
        .send_command(PiShockCommand::remove_network("PiShock"))
        .unwrap();

    if let PiShockSerialCommandResponse::Data(res) = res_data {
        let j: Value = serde_json::from_str(res.as_str()).unwrap();
        println!("{}", serde_json::to_string_pretty(&j).unwrap());
    }
}

fn main() {
    remove_network();
}
