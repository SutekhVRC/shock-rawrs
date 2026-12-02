//! Drives an OpenShock hub over serial, for trying each command by hand.
//!
//! cargo run --example openshock -- <port> info
//! cargo run --example openshock -- <port> keepalive [true|false]
//! cargo run --example openshock -- <port> <sound|vibrate|shock|light> <model> <rf id> <intensity> <ms>
//! cargo run --example openshock -- <port> stop <model> <rf id>
//!
//! Models: caixianlin, petrainer, petrainer998dr, wellturnt330, d80.
//! Start with sound or a low vibrate.

use std::process::exit;

use shock_rawrs::openshock::{Kind, Model, OpenShockSerialHandle, Shocker, Transmit};

fn usage() -> ! {
    eprintln!(
        "usage:\n  openshock <port> info\n  openshock <port> keepalive [true|false]\n  \
         openshock <port> <sound|vibrate|shock|light> <model> <rf id> <intensity> <ms>\n  \
         openshock <port> stop <model> <rf id>"
    );
    exit(2)
}

fn parse<T: std::str::FromStr>(s: Option<&String>, what: &str) -> T {
    let Some(s) = s else { usage() };
    s.parse().unwrap_or_else(|_| {
        eprintln!("not a valid {what}: {s}");
        exit(2)
    })
}

fn shocker(args: &[String]) -> Shocker {
    let Some(model) = args.get(3) else { usage() };
    let Some(model) = Model::from_wire(model) else {
        eprintln!("unknown model: {model}");
        exit(2)
    };
    Shocker::new(model, parse(args.get(4), "RF id (0 to 65535)"))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(port), Some(cmd)) = (args.get(1), args.get(2)) else {
        usage()
    };

    let mut hub = OpenShockSerialHandle::new(port).unwrap_or_else(|e| {
        eprintln!("{port}: {e}");
        exit(1)
    });
    println!("{hub}");

    let result = match cmd.as_str() {
        "info" => {
            match hub.version() {
                Ok(v) => println!("{v:#?}"),
                Err(e) => println!("version: {e}"),
            }
            match hub.sysinfo() {
                Ok(lines) => lines.iter().for_each(|l| println!("{}", l.join(" | "))),
                Err(e) => println!("sysinfo: {e}"),
            }
            hub.keepalive().map(|on| println!("keep-alive: {on}"))
        }
        "keepalive" => match args.get(3) {
            None => hub.keepalive().map(|on| println!("keep-alive: {on}")),
            Some(_) => hub.set_keepalive(parse(args.get(3), "true or false")),
        },
        "stop" => hub.stop(shocker(&args)),
        kind => {
            let kind = match kind {
                "sound" => Kind::Sound,
                "vibrate" => Kind::Vibrate,
                "shock" => Kind::Shock,
                "light" => Kind::Light,
                _ => usage(),
            };
            let cmd = Transmit::new(
                shocker(&args),
                kind,
                parse(args.get(5), "intensity (0 to 255)"),
                parse(args.get(6), "duration (0 to 65535 ms)"),
            );
            print!("{}", cmd.line());
            hub.transmit(&cmd)
        }
    };

    match result {
        Ok(()) => println!("ok"),
        Err(e) => {
            eprintln!("{e}");
            exit(1)
        }
    }
}
