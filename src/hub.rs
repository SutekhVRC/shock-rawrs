//! What both hubs can do, for code that drives either.

use crate::{
    error::SerialSendErr,
    openshock::{self, Kind, OpenShockSerialHandle, Transmit},
    pishock::{
        PiShockSerialHandle,
        commands::{PiShockCommand, PiShockOperationParams},
    },
};

/// What a shocker is told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// A beep (OpenShock: sound).
    Beep,
    Vibrate,
    Shock,
}

/// A hub that operates shockers. Each hub addresses shockers its own way,
/// so the shocker is a type it picks.
///
/// `Ok` means the hub took the command: neither firmware can tell whether
/// the shocker heard it. Intensities aren't clamped here.
pub trait Hub {
    /// PiShock: the shocker's id. OpenShock: its model and RF id.
    type Shocker;

    /// `intensity` is ignored for a PiShock beep. OpenShock durations
    /// longer than 65535 ms are sent as 65535.
    fn operate(
        &mut self,
        shocker: &Self::Shocker,
        action: Action,
        intensity: u8,
        duration_ms: u32,
    ) -> Result<(), SerialSendErr>;

    /// Ends what the shocker is doing.
    fn stop(&mut self, shocker: &Self::Shocker) -> Result<(), SerialSendErr>;
}

impl Hub for PiShockSerialHandle {
    type Shocker = u32;

    fn operate(
        &mut self,
        &id: &u32,
        action: Action,
        intensity: u8,
        duration_ms: u32,
    ) -> Result<(), SerialSendErr> {
        let op = match action {
            Action::Beep => PiShockOperationParams::beep(id, duration_ms),
            Action::Vibrate => PiShockOperationParams::vibrate(id, duration_ms, intensity),
            Action::Shock => PiShockOperationParams::shock(id, duration_ms, intensity),
        };
        self.send_command(PiShockCommand::operate(op)).map(|_| ())
    }

    fn stop(&mut self, &id: &u32) -> Result<(), SerialSendErr> {
        self.send_command(PiShockCommand::operate(PiShockOperationParams::end(id)))
            .map(|_| ())
    }
}

impl Hub for OpenShockSerialHandle {
    type Shocker = openshock::Shocker;

    fn operate(
        &mut self,
        &shocker: &openshock::Shocker,
        action: Action,
        intensity: u8,
        duration_ms: u32,
    ) -> Result<(), SerialSendErr> {
        self.transmit(&transmit_for(shocker, action, intensity, duration_ms))
    }

    fn stop(&mut self, &shocker: &openshock::Shocker) -> Result<(), SerialSendErr> {
        OpenShockSerialHandle::stop(self, shocker)
    }
}

pub(crate) fn transmit_for(
    shocker: openshock::Shocker,
    action: Action,
    intensity: u8,
    duration_ms: u32,
) -> Transmit {
    let kind = match action {
        Action::Beep => Kind::Sound,
        Action::Vibrate => Kind::Vibrate,
        Action::Shock => Kind::Shock,
    };
    let duration_ms = u16::try_from(duration_ms).unwrap_or(u16::MAX);
    Transmit::new(shocker, kind, intensity, duration_ms)
}
