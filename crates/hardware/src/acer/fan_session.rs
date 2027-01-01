//! Bounded manual-control transactions. There is no live driver implementation
//! for the observed profile. A sensor-only adapter cannot grant a lease.
use super::fan_protocol::{self, Fan, Packet, Percent, Target};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    Unsupported,
    Conflict,
    UnsafeTarget,
    SensorLost,
    OverTemperature,
    Expired,
    Transport,
    Protocol(fan_protocol::Error),
}

impl From<fan_protocol::Error> for Fault {
    fn from(error: fan_protocol::Error) -> Self {
        Self::Protocol(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Failure {
    pub cause: Fault,
    /// No change was attempted if this is None. Never infer restoration
    /// from an accepted command without a matching mode readback.
    pub recovery: Option<Recovery>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Recovery {
    pub cpu: Result<(), Fault>,
    pub gpu: Result<(), Fault>,
    pub release: Result<(), Fault>,
}

impl Recovery {
    pub fn confirmed(self) -> bool {
        self.cpu.is_ok() && self.gpu.is_ok() && self.release.is_ok()
    }
}

/// A driver must atomically check identity, exclusivity, both automatic modes,
/// sensors, verified duty limits and transition support before arming. No
/// hardware changes on acquisition failure. The independent deadline must
/// restore automatic cooling even if the owning process dies. Expired handles
/// must never be able to affect a later owner.
pub trait GuardedDriver {
    type Lease: Lease;
    fn acquire(&mut self, targets: [Target; 2]) -> Result<Self::Lease, Fault>;
}

/// Only for drivers verified to stage duty before entering manual mode.
/// A transport must recheck ownership and thermal safety for every change.
/// Restore and readback must remain available during a thermal fault.
/// No raw packets from an IPC client may be forwarded to this interface.
pub trait Lease {
    fn check(&mut self) -> Result<(), Fault>;
    fn exchange(&mut self, command: Packet) -> Result<[u8; 8], Fault>;
    /// End an unused acquisition without touching an ambiguous baseline.
    fn cancel_unused(self);
    /// Renew only after both channels and their independent sensors pass.
    fn renew(&mut self) -> Result<(), Fault>;
    /// Disarm only after independently confirming both modes are automatic.
    fn release(&mut self) -> Result<(), Fault>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Request {
    Both(Target),
    Separate { cpu: Target, gpu: Target },
}

impl Request {
    pub fn manual(cpu: u8, gpu: u8) -> Result<Self, Fault> {
        let target = |value| {
            Percent::try_from(value)
                .map(Target::Manual)
                .map_err(|_| Fault::UnsafeTarget)
        };
        Ok(Self::Separate {
            cpu: target(cpu)?,
            gpu: target(gpu)?,
        })
    }

    fn targets(self) -> [Target; 2] {
        match self {
            Self::Both(value) => [value; 2],
            Self::Separate { cpu, gpu } => [cpu, gpu],
        }
    }

    pub fn start<D: GuardedDriver>(self, driver: &mut D) -> Result<Session<D::Lease>, Failure> {
        let targets = self.targets();
        let rejected = |cause| Failure {
            cause,
            recovery: None,
        };
        if targets == [Target::Automatic; 2] {
            return Err(rejected(Fault::UnsafeTarget));
        }
        let mut lease = driver.acquire(targets).map_err(rejected)?;
        // Never take over another controller's settings on an ambiguous start.
        for fan in [Fan::Cpu, Fan::Gpu] {
            if let Err(cause) = verify(&mut lease, fan, Target::Automatic) {
                lease.cancel_unused();
                return Err(rejected(cause));
            }
        }
        let mut session = Session {
            lease,
            targets,
            active: true,
        };
        if let Err(cause) = session.apply() {
            return Err(session.abort(cause));
        }
        Ok(session)
    }
}

fn verify(lease: &mut impl Lease, fan: Fan, target: Target) -> Result<(), Fault> {
    let before = lease.exchange(fan.mode_query())?;
    let duty = if matches!(target, Target::Manual(_)) {
        Some(lease.exchange(fan.duty_query())?)
    } else {
        None
    };
    let after = lease.exchange(fan.mode_query())?;
    fan.verify(target, &before, duty.as_ref().map(|d| d.as_slice()), &after)?;
    Ok(())
}

fn send(lease: &mut impl Lease, packet: Packet) -> Result<(), Fault> {
    fan_protocol::verify_ack(&lease.exchange(packet)?)?;
    Ok(())
}

#[must_use = "Dropping a session requests automatic cooling"]
pub struct Session<L: Lease> {
    lease: L,
    targets: [Target; 2],
    active: bool,
}

impl<L: Lease> Session<L> {
    fn apply(&mut self) -> Result<(), Fault> {
        for (fan, target) in [Fan::Cpu, Fan::Gpu].into_iter().zip(self.targets) {
            if target == Target::Automatic {
                continue;
            }
            let commands = fan.commands(target);
            if let Some(duty) = commands.duty {
                self.lease.check()?;
                send(&mut self.lease, duty)?;
            }
            self.lease.check()?;
            send(&mut self.lease, commands.mode)?;
            verify(&mut self.lease, fan, target)?;
        }
        self.check_pair()
    }

    fn check_pair(&mut self) -> Result<(), Fault> {
        self.lease.check()?;
        for (fan, target) in [Fan::Cpu, Fan::Gpu].into_iter().zip(self.targets) {
            verify(&mut self.lease, fan, target)?;
        }
        self.lease.renew()
    }

    /// A failed heartbeat latches the session closed. Never resume a
    /// previous manual session automatically after suspend or failure.
    pub fn heartbeat(&mut self) -> Result<(), Failure> {
        if !self.active {
            return Err(Failure {
                cause: Fault::Expired,
                recovery: None,
            });
        }
        self.check_pair().map_err(|cause| self.abort(cause))
    }

    fn abort(&mut self, cause: Fault) -> Failure {
        Failure {
            cause,
            recovery: Some(self.restore()),
        }
    }

    fn restore(&mut self) -> Recovery {
        self.active = false;
        let mut reset = |fan: Fan| {
            let ack = send(&mut self.lease, fan.commands(Target::Automatic).mode);
            let state = verify(&mut self.lease, fan, Target::Automatic);
            ack.and(state)
        };
        // Always try both, even after transport failure on the first.
        let cpu = reset(Fan::Cpu);
        let gpu = reset(Fan::Gpu);
        let release = if cpu.is_ok() && gpu.is_ok() {
            self.lease.release()
        } else {
            Err(Fault::Transport)
        };
        Recovery { cpu, gpu, release }
    }

    /// Explicit stop, client loss, sleep or shutdown. The lease's watchdog
    /// remains responsible for recovery if the transport stops responding.
    pub fn stop(mut self) -> Option<Recovery> {
        self.active.then(|| self.restore())
    }
}

impl<L: Lease> Drop for Session<L> {
    fn drop(&mut self) {
        if self.active {
            self.restore();
        }
    }
}

#[cfg(test)]
mod tests;
