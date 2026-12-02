//! Which firmware the hub on a port runs.
//!
//! cargo run --example detect -- /dev/ttyUSB0      (Windows: COM3)

use shock_rawrs::detect::detect;

fn main() {
    let Some(port) = std::env::args().nth(1) else {
        eprintln!("usage: detect <port>");
        std::process::exit(2);
    };
    match detect(&port) {
        Ok(Some(firmware)) => println!("{port}: {firmware:?}"),
        Ok(None) => println!("{port}: nothing answered like PiShock or OpenShock"),
        Err(e) => {
            eprintln!("{port}: {e}");
            std::process::exit(1);
        }
    }
}
