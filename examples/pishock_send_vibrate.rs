use serde_json::Value;
use shock_rawrs::pishock::{
    PiShockSerialCommandResponse, PiShockSerialHandle,
    commands::{PiShockCommand, PiShockOperationParams},
};

fn send_vibrate() {
    let mut handle = PiShockSerialHandle::new("/dev/ttyUSB0").unwrap();
    let op_params = PiShockOperationParams::Vibrate {
        id: 1337,
        duration: 1000,
        intensity: 100,
    };
    let res_data = handle
        .send_command(PiShockCommand::operate(op_params))
        .unwrap();

    if let PiShockSerialCommandResponse::Data(res) = res_data {
        let j: Value = serde_json::from_str(res.as_str()).unwrap();
        println!("{}", serde_json::to_string_pretty(&j).unwrap());
    }
}

fn main() {
    send_vibrate();
}
