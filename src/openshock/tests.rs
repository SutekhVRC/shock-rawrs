//! Replies here are written from the firmware's source (1.6.0), not yet
//! recorded from a hub.

use std::time::Duration;

use super::{Kind, Model, Reply, Shocker, Transmit, VersionInfo, serial::Core};
use crate::{
    error::SerialSendErr,
    hub::{Action, transmit_for},
    line::fake::FakeLink,
};

const LOG: &str = "[    5123][I][CommandHandler.cpp:210] Sending command\r\n";

fn core(replies: &[&[&str]]) -> Core<FakeLink> {
    let mut core = Core::new(FakeLink::new(replies));
    core.reply_wait = Duration::from_millis(150);
    core.prove_wait = Duration::from_millis(150);
    core.quiet = Duration::from_millis(50);
    core
}

fn caix(id: u16) -> Shocker {
    Shocker::new(Model::CaiXianlin, id)
}

// The lines written

#[test]
fn transmit_line() {
    let cmd = Transmit::new(caix(12345), Kind::Vibrate, 99, 500);
    assert_eq!(
        cmd.line(),
        "$rftransmit {\"model\":\"caixianlin\",\"id\":12345,\"type\":\"vibrate\",\"intensity\":99,\"durationMs\":500}\n"
    );
}

#[test]
fn stop_line_sends_every_field() {
    let cmd = Transmit::stop(Shocker::new(Model::Petrainer998DR, 7));
    assert_eq!(
        cmd.line(),
        "$rftransmit {\"model\":\"petrainer998dr\",\"id\":7,\"type\":\"stop\",\"intensity\":0,\"durationMs\":0}\n"
    );
}

#[test]
fn model_and_kind_names() {
    let names: Vec<_> = Model::ALL.iter().map(|m| m.as_str()).collect();
    assert_eq!(
        names,
        [
            "caixianlin",
            "petrainer",
            "petrainer998dr",
            "wellturnt330",
            "d80"
        ]
    );
    for m in Model::ALL {
        assert_eq!(Model::from_wire(m.as_str()), Some(m));
    }
    assert_eq!(Model::from_wire("CaiXianlin"), None);
    let kinds: Vec<_> = [
        Kind::Shock,
        Kind::Vibrate,
        Kind::Sound,
        Kind::Light,
        Kind::Stop,
    ]
    .iter()
    .map(|k| k.as_str())
    .collect();
    assert_eq!(kinds, ["shock", "vibrate", "sound", "light", "stop"]);
}

#[test]
fn hub_actions_map_to_kinds() {
    let s = caix(1);
    assert_eq!(transmit_for(s, Action::Beep, 40, 300).kind, Kind::Sound);
    assert_eq!(
        transmit_for(s, Action::Vibrate, 40, 300).kind,
        Kind::Vibrate
    );
    assert_eq!(transmit_for(s, Action::Shock, 40, 300).kind, Kind::Shock);
    // Too long for the hub: sent as the longest it takes
    assert_eq!(
        transmit_for(s, Action::Shock, 40, 100_000).duration_ms,
        65535
    );
    assert_eq!(transmit_for(s, Action::Shock, 40, 300).intensity, 40);
}

// Reading replies

#[test]
fn parse_replies() {
    assert_eq!(
        Reply::parse("$SYS$|Success|Command sent"),
        Some(Reply::Success("Command sent".into()))
    );
    assert_eq!(
        Reply::parse("$SYS$|Error|Failed to parse JSON: {bad"),
        Some(Reply::Error("Failed to parse JSON: {bad".into()))
    );
    assert_eq!(
        Reply::parse("$SYS$|Response|RTOSInfo|Free Heap|123456"),
        Some(Reply::Response(vec![
            "RTOSInfo".into(),
            "Free Heap".into(),
            "123456".into()
        ]))
    );
    assert_eq!(Reply::parse(LOG.trim_end()), None);
    assert_eq!(Reply::parse("$SYS$|Something|new"), None);
    assert_eq!(Reply::parse(""), None);
}

#[test]
fn transmit_success_after_log_lines() {
    let mut c = core(&[&[LOG, "$SYS$|Success|Command sent\r\n"]]);
    let cmd = Transmit::new(caix(42), Kind::Shock, 10, 300);
    assert_eq!(c.transmit(&cmd), Ok(()));
    assert_eq!(c.conn.link().written(), cmd.line());
}

#[test]
fn reply_split_across_reads_with_lf_only() {
    // 1.3 and older end lines with \n alone
    let mut c = core(&[&["$SYS$|Succ", "ess|Command", " sent\n"]]);
    assert_eq!(c.transmit(&Transmit::stop(caix(1))), Ok(()));
}

#[test]
fn transmit_errors() {
    let cmd = Transmit::new(caix(1), Kind::Vibrate, 50, 100);
    let mut c = core(&[&["$SYS$|Error|Failed to send command\r\n"]]);
    assert_eq!(
        c.transmit(&cmd),
        Err(SerialSendErr(
            "The hub couldn't send the command (is its E-Stop on?)"
        ))
    );
    let mut c = core(&[&["$SYS$|Error|Failed to parse shocker command\r\n"]]);
    assert_eq!(
        c.transmit(&cmd),
        Err(SerialSendErr("The hub didn't understand the command!"))
    );
    let mut c = core(&[&[LOG]]);
    assert_eq!(
        c.transmit(&cmd),
        Err(SerialSendErr("No reply from the hub!"))
    );
}

#[test]
fn stale_input_is_dropped_before_a_command() {
    let mut c = core(&[&["$SYS$|Error|Failed to send command\r\n"]]);
    // A late reply to something earlier, waiting in the port
    c.conn = {
        let mut link = FakeLink::new(&[&["$SYS$|Success|Command sent\r\n"]]);
        link.readable
            .push_back(b"$SYS$|Error|Failed to send command\r\n".to_vec());
        crate::line::Conn::new(link)
    };
    assert_eq!(c.transmit(&Transmit::stop(caix(1))), Ok(()));
}

#[test]
fn unplugged_is_an_error() {
    let mut c = core(&[]);
    let mut link = FakeLink::new(&[]);
    link.unplugged = true;
    c.conn = crate::line::Conn::new(link);
    assert_eq!(
        c.transmit(&Transmit::stop(caix(1))),
        Err(SerialSendErr("Failed to write to the serial device!"))
    );
}

#[test]
fn prove_with_sysinfo() {
    let mut c = core(&[&[LOG, "$SYS$|Response|RTOSInfo|Free Heap|200000\r\n"]]);
    assert!(c.prove());
    assert_eq!(c.conn.link().written(), "$sysinfo\n");

    // Nothing the first time (booting), an answer the second
    let mut c = core(&[&[LOG], &["$SYS$|Response|RTOSInfo|Free Heap|1\r\n"]]);
    assert!(c.prove());

    // PiShock's firmware, or nothing at all
    let mut c = core(&[&["TERMINALINFO: {}\r\n"], &[]]);
    assert!(!c.prove());
}

#[test]
fn sysinfo_collects_every_response() {
    let mut c = core(&[&[
        "$SYS$|Response|RTOSInfo|Free Heap|200000\r\n",
        "$SYS$|Response|RTOSInfo|Uptime|0d 1h 2m 3s\r\n",
        LOG,
        "$SYS$|Response|WiFiInfo|Connected|false\r\n",
    ]]);
    let info = c.sysinfo().unwrap();
    assert_eq!(info.len(), 3);
    assert_eq!(info[1], ["RTOSInfo", "Uptime", "0d 1h 2m 3s"]);
    assert_eq!(info[2], ["WiFiInfo", "Connected", "false"]);
}

#[test]
fn version_block() {
    let mut c = core(&[&[
        "\r\n",
        "  Version:  1.6.0\r\n",
        "    Build:  Production\r\n",
        LOG,
        "   Commit:  6c4e48d\r\n",
        "    Board:  Wemos-D1-Mini-ESP32\r\n",
        "     Chip:  ESP32-D0WD-V3\r\n",
    ]]);
    let v = c.version().unwrap();
    assert_eq!(c.conn.link().written(), "$version\n");
    assert_eq!(v.version.as_deref(), Some("1.6.0"));
    assert_eq!(v.build.as_deref(), Some("Production"));
    assert_eq!(v.commit.as_deref(), Some("6c4e48d"));
    assert_eq!(v.board.as_deref(), Some("Wemos-D1-Mini-ESP32"));
    assert_eq!(v.chip.as_deref(), Some("ESP32-D0WD-V3"));

    assert!(VersionInfo::from_lines(&[LOG]).is_empty());
    let mut c = core(&[&[LOG]]);
    assert_eq!(c.version(), Err(SerialSendErr("No version from the hub!")));
}

#[test]
fn keepalive_read_and_set() {
    let mut c = core(&[&["$SYS$|Response|KeepAlive|true\r\n"]]);
    assert_eq!(c.keepalive(), Ok(true));
    assert_eq!(c.conn.link().written(), "$keepalive\n");

    let mut c = core(&[&["$SYS$|Response|KeepAlive|false\r\n"]]);
    assert_eq!(c.keepalive(), Ok(false));

    let mut c = core(&[&["$SYS$|Success|Saved config\r\n"]]);
    assert_eq!(c.set_keepalive(false), Ok(()));
    assert_eq!(c.conn.link().written(), "$keepalive false\n");

    let mut c = core(&[&["$SYS$|Error|Failed to save config\r\n"]]);
    assert_eq!(
        c.set_keepalive(true),
        Err(SerialSendErr("The hub couldn't save keep-alive!"))
    );
}
