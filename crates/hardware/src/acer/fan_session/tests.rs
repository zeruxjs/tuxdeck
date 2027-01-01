//! Synthetic firmware with independent response decoding. No Linux I/O.
use super::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct State {
    modes: [u8; 2],
    duties: [u8; 2],
    writes: Vec<Packet>,
    reject: Option<Packet>,
    fault: Option<Fault>,
    refused: bool,
    armed: bool,
    renewals: usize,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<State>>);
impl Fake {
    fn new() -> Self {
        Self(Rc::new(RefCell::new(State {
            modes: [1, 1],
            ..State::default()
        })))
    }
}

impl GuardedDriver for Fake {
    type Lease = Fake;
    fn acquire(&mut self, targets: [Target; 2]) -> Result<Self::Lease, Fault> {
        let mut state = self.0.borrow_mut();
        if state.armed || state.modes != [1, 1] {
            return Err(Fault::Conflict);
        }
        if state.refused {
            return Err(Fault::Unsupported);
        }
        // This floor is a test fixture only, never an Acer calibration.
        let floor = Percent::try_from(50)?;
        if targets
            .iter()
            .any(|t| matches!(t,Target::Manual(v) if v < &floor))
        {
            return Err(Fault::UnsafeTarget);
        }
        state.armed = true;
        drop(state);
        Ok(self.clone())
    }
}

impl Lease for Fake {
    fn check(&mut self) -> Result<(), Fault> {
        self.0.borrow().fault.map_or(Ok(()), Err)
    }

    fn exchange(&mut self, packet: Packet) -> Result<[u8; 8], Fault> {
        let mut state = self.0.borrow_mut();
        let mut reply = [0u8; 8];
        if matches!(packet, Packet::SetMode(_) | Packet::SetDuty(_)) {
            state.writes.push(packet);
            if Some(packet) == state.reject {
                reply[0] = 2;
                return Ok(reply);
            }
        }
        match packet {
            Packet::ReadMode(_) => reply[1] = state.modes[0] | (state.modes[1] << 6),
            Packet::ReadDuty([1, 0, 0, 0]) => reply[1] = state.duties[0],
            Packet::ReadDuty([4, 0, 0, 0]) => reply[1] = state.duties[1],
            Packet::SetMode([1, 0, m, 0, 0, 0, 0, 0]) => state.modes[0] = m,
            Packet::SetMode([8, 0, m, 0, 0, 0, 0, 0]) => state.modes[1] = m >> 6,
            Packet::SetDuty([1, d, 0, 0, 0, 0, 0, 0]) => state.duties[0] = d,
            Packet::SetDuty([4, d, 0, 0, 0, 0, 0, 0]) => state.duties[1] = d,
            _ => return Err(Fault::Transport),
        }
        Ok(reply)
    }

    fn cancel_unused(self) {
        self.0.borrow_mut().armed = false;
    }
    fn renew(&mut self) -> Result<(), Fault> {
        self.check()?;
        self.0.borrow_mut().renewals += 1;
        Ok(())
    }

    fn release(&mut self) -> Result<(), Fault> {
        let mut s = self.0.borrow_mut();
        if s.modes != [1, 1] {
            return Err(Fault::Conflict);
        }
        s.armed = false;
        Ok(())
    }
}

#[test]
fn separate_manual_then_explicit_stop() -> Result<(), Failure> {
    let mut d = Fake::new();
    let plan = Request::manual(62, 85).map_err(|cause| Failure {
        cause,
        recovery: None,
    })?;
    let mut session = plan.start(&mut d)?;
    assert_eq!(d.0.borrow().duties, [62, 85]);
    assert_eq!(d.0.borrow().modes, [3, 3]);
    session.heartbeat()?;
    assert_eq!(d.0.borrow().renewals, 2);
    assert!(session.stop().is_some_and(Recovery::confirmed));
    assert_eq!(d.0.borrow().modes, [1, 1]);
    assert!(!d.0.borrow().armed);
    Ok(())
}

#[test]
fn rejected_second_channel_restores_first() {
    let mut d = Fake::new();
    d.0.borrow_mut().reject = Some(Fan::Gpu.commands(Target::Maximum).mode);
    let result = Request::Both(Target::Maximum).start(&mut d).err();
    assert_eq!(
        result.map(|f| f.cause),
        Some(Fault::Protocol(fan_protocol::Error::Firmware(2)))
    );
    assert!(
        result
            .and_then(|f| f.recovery)
            .is_some_and(Recovery::confirmed)
    );
    assert_eq!(d.0.borrow().modes, [1, 1]);
}

#[test]
fn failed_cpu_restore_still_attempts_gpu_and_keeps_guard() -> Result<(), Failure> {
    let mut d = Fake::new();
    let session = Request::Both(Target::Maximum).start(&mut d)?;
    d.0.borrow_mut().reject = Some(Fan::Cpu.commands(Target::Automatic).mode);
    assert!(
        session
            .stop()
            .is_some_and(|r| r.cpu.is_err() && r.gpu.is_ok() && !r.confirmed())
    );
    assert_eq!(d.0.borrow().modes, [2, 1]);
    assert!(d.0.borrow().armed);
    Ok(())
}

#[test]
fn failed_heartbeat_cannot_resume() -> Result<(), Failure> {
    for cause in [
        Fault::Expired,
        Fault::OverTemperature,
        Fault::SensorLost,
        Fault::Conflict,
    ] {
        let mut d = Fake::new();
        let mut session = Request::Both(Target::Maximum).start(&mut d)?;
        d.0.borrow_mut().fault = Some(cause);
        let failure = session.heartbeat().err();
        assert_eq!(failure.map(|f| f.cause), Some(cause));
        assert!(
            failure
                .and_then(|f| f.recovery)
                .is_some_and(Recovery::confirmed)
        );
        assert_eq!(d.0.borrow().modes, [1, 1]);
        assert!(session.heartbeat().is_err());
        assert_eq!(d.0.borrow().renewals, 1);
    }
    Ok(())
}

#[test]
fn refuses_unverified_conflicting_or_unsafe_targets_before_writing() {
    let mut d = Fake::new();
    let fast = Request::Both(Target::Maximum);
    d.0.borrow_mut().refused = true;
    assert!(fast.start(&mut d).is_err());
    d.0.borrow_mut().refused = false;
    assert!(Request::manual(0, 70).is_err());
    assert!(Request::manual(80, 101).is_err());
    assert!(matches!(Request::manual(49,80),Ok(plan) if plan.start(&mut d).is_err()));
    d.0.borrow_mut().modes = [3, 1];
    assert!(fast.start(&mut d).is_err());
    assert!(d.0.borrow().writes.is_empty());
}

#[test]
fn drop_requests_automatic_and_exclusive_lease_blocks_second_owner() -> Result<(), Failure> {
    let mut d = Fake::new();
    let plan = Request::Separate {
        cpu: Target::Automatic,
        gpu: Target::Maximum,
    };
    let session = plan.start(&mut d)?;
    assert_eq!(d.0.borrow().modes, [1, 2]);
    assert!(plan.start(&mut d).is_err());
    drop(session);
    assert_eq!(d.0.borrow().modes, [1, 1]);
    Ok(())
}

#[test]
fn lost_manual_readback_restores_both() -> Result<(), Failure> {
    let mut d = Fake::new();
    let target = Percent::try_from(67).map_err(|e| Failure {
        cause: e.into(),
        recovery: None,
    })?;
    let mut s = Request::Both(Target::Manual(target)).start(&mut d)?;
    d.0.borrow_mut().duties[1] = 50;
    let failure = s.heartbeat().err();
    assert_eq!(
        failure.map(|f| f.cause),
        Some(Fault::Protocol(fan_protocol::Error::DutyMismatch))
    );
    assert!(
        failure
            .and_then(|f| f.recovery)
            .is_some_and(Recovery::confirmed)
    );
    assert_eq!(d.0.borrow().modes, [1, 1]);
    Ok(())
}
