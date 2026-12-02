//! What goes to an OpenShock hub. Every command starts with `$` so the hub
//! doesn't echo it back, and ends with `\n`.

use std::fmt;

/// A collar model, as the hub names it on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Model {
    CaiXianlin,
    Petrainer,
    Petrainer998DR,
    /// Firmware 1.5 and newer.
    WellturnT330,
    /// Firmware 1.5 and newer.
    D80,
}

impl Model {
    pub const ALL: [Model; 5] = [
        Model::CaiXianlin,
        Model::Petrainer,
        Model::Petrainer998DR,
        Model::WellturnT330,
        Model::D80,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Model::CaiXianlin => "caixianlin",
            Model::Petrainer => "petrainer",
            Model::Petrainer998DR => "petrainer998dr",
            Model::WellturnT330 => "wellturnt330",
            Model::D80 => "d80",
        }
    }

    /// The model named `s` on the wire, if it's one of them.
    pub fn from_wire(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == s)
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a shocker is told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Shock,
    Vibrate,
    Sound,
    /// Firmware 1.5 and newer.
    Light,
    /// Ends what the shocker is doing (the hub sends it as a short vibrate
    /// at 0).
    Stop,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Shock => "shock",
            Kind::Vibrate => "vibrate",
            Kind::Sound => "sound",
            Kind::Light => "light",
            Kind::Stop => "stop",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A shocker as an OpenShock hub addresses it: its model and RF id. The
/// hub keeps no list of them, so these come from the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shocker {
    pub model: Model,
    pub id: u16,
}

impl Shocker {
    pub fn new(model: Model, id: u16) -> Self {
        Self { model, id }
    }
}

/// One radio command for one shocker.
///
/// The hub accepts `intensity` 0 to 255 but caps it per model (99 for
/// CaiXianlin, 100 for the Petrainers, D80 in 15 steps up to 99), so 1 to
/// 99 is the range that means the same on every model. Sound on a
/// CaiXianlin is always sent at 0. Nothing here clamps: that's the
/// caller's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transmit {
    pub shocker: Shocker,
    pub kind: Kind,
    pub intensity: u8,
    pub duration_ms: u16,
}

impl Transmit {
    pub fn new(shocker: Shocker, kind: Kind, intensity: u8, duration_ms: u16) -> Self {
        Self {
            shocker,
            kind,
            intensity,
            duration_ms,
        }
    }

    /// A stop for `shocker`. The hub wants every field, so intensity and
    /// duration are sent as 0.
    pub fn stop(shocker: Shocker) -> Self {
        Self::new(shocker, Kind::Stop, 0, 0)
    }

    /// The line written to the hub.
    pub fn line(&self) -> String {
        // Every value is a fixed name or a number, so no escaping is needed
        format!(
            "$rftransmit {{\"model\":\"{}\",\"id\":{},\"type\":\"{}\",\"intensity\":{},\"durationMs\":{}}}\n",
            self.shocker.model, self.shocker.id, self.kind, self.intensity, self.duration_ms
        )
    }
}

pub(crate) const SYSINFO: &str = "$sysinfo\n";
pub(crate) const VERSION: &str = "$version\n";
pub(crate) const KEEPALIVE: &str = "$keepalive\n";

pub(crate) fn set_keepalive(on: bool) -> String {
    format!("$keepalive {on}\n")
}
