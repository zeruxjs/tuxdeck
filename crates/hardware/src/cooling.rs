//! In-memory cooling simulator. Its synthetic limits are not an Acer calibration.
//! No device handle, firmware command or real actuator is available here.
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demand {
    Firmware,
    SimulatedPercent(u8),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    SensorLost,
    Stale,
    OverTemperature,
    Conflict,
    Suspend,
    Shutdown,
    Disconnect,
    Watchdog,
    Readback,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    Manual(u8),
    Curve(Vec<(u8, u8)>),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    Range,
    Order,
    Endpoints,
}

impl Plan {
    /// Offline draft only. Never interpret draft values as an approved calibration.
    pub fn draft(values: [u8; 3]) -> Result<Self, Invalid> {
        let [a, b, c] = values;
        let plan = Self::Curve(vec![(35, a), (55, b), (70, c), (85, 100)]);
        plan.validate()?;
        Ok(plan)
    }

    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Self::Manual(40..=100) => Ok(()),
            Self::Manual(_) => Err(Invalid::Range),
            Self::Curve(points) => {
                if !(2..=12).contains(&points.len())
                    || points
                        .iter()
                        .any(|&(t, p)| t > 85 || !(40..=100).contains(&p))
                {
                    return Err(Invalid::Range);
                }
                if points
                    .windows(2)
                    .any(|w| w[0].0 >= w[1].0 || w[0].1 > w[1].1)
                {
                    return Err(Invalid::Order);
                }
                if !matches!(points.first(), Some((0..=40, _)))
                    || !matches!(points.last(), Some((_, 100)))
                {
                    return Err(Invalid::Endpoints);
                }
                Ok(())
            }
        }
    }
    fn demand(&self, temp: u8) -> u8 {
        match self {
            Self::Manual(value) => *value,
            Self::Curve(points) => {
                for pair in points.windows(2) {
                    let (a, low) = pair[0];
                    let (b, high) = pair[1];
                    if temp <= a {
                        return low;
                    }
                    if temp <= b {
                        let rise = u16::from(high - low) * u16::from(temp - a);
                        return low + rise.div_ceil(u16::from(b - a)) as u8;
                    }
                }
                100
            }
        }
    }
}

/// A failed simulation latches firmware mode until a new explicit request.
#[derive(Debug, Default)]
pub struct Simulator {
    active: Option<Plan>,
    previous: Option<(Duration, u8, u8)>,
    fault: Option<Fault>,
}
impl Simulator {
    pub fn start(plan: Plan) -> Result<Self, Invalid> {
        plan.validate()?;
        Ok(Self {
            active: Some(plan),
            ..Self::default()
        })
    }
    pub fn release(&mut self, reason: Fault) -> Demand {
        self.active = None;
        self.previous = None;
        self.fault = Some(reason);
        Demand::Firmware
    }
    pub fn fault(&self) -> Option<Fault> {
        self.fault
    }
    /// Both sensors are required. A monotonic gap of more than five seconds expires the lease.
    pub fn sample(&mut self, now: Duration, sensors: Option<(u8, u8)>) -> Demand {
        let Some(plan) = &self.active else {
            return Demand::Firmware;
        };
        let Some((cpu, gpu)) = sensors else {
            return self.release(Fault::SensorLost);
        };
        let t = cpu.max(gpu);
        if t >= 90 {
            return self.release(Fault::OverTemperature);
        }
        let demand = plan.demand(t);
        if let Some((last, peak, prior)) = self.previous {
            if now <= last {
                return self.release(Fault::Stale);
            }
            if now - last > Duration::from_secs(5) {
                return self.release(Fault::Watchdog);
            }
            // Respond immediately to heat. Require a three-degree drop before reducing.
            if demand < prior && peak.saturating_sub(t) < 3 {
                self.previous = Some((now, peak, prior));
                return Demand::SimulatedPercent(prior);
            }
            // Retain the peak until the ramp reaches the requested level.
            if demand < prior.saturating_sub(10) {
                self.previous = Some((now, peak, prior - 10));
                return Demand::SimulatedPercent(prior - 10);
            }
        }
        self.previous = Some((now, t, demand));
        Demand::SimulatedPercent(demand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validation() {
        assert!(Plan::draft([40, 70, 85]).is_ok());
        assert_eq!(Plan::draft([60, 50, 90]), Err(Invalid::Order));
        assert_eq!(Plan::draft([255, 70, 90]), Err(Invalid::Range));
        for plan in [
            Plan::Manual(0),
            Plan::Manual(101),
            Plan::Curve(vec![]),
            Plan::Curve(vec![(30, 40), (30, 100)]),
            Plan::Curve(vec![(30, 80), (60, 60), (80, 100)]),
            Plan::Curve(vec![(35, 60), (85, 90)]),
        ] {
            assert!(Simulator::start(plan).is_err());
        }
    }
    #[test]
    fn recovery_is_latched() {
        for event in [
            Fault::Conflict,
            Fault::Disconnect,
            Fault::Readback,
            Fault::Shutdown,
            Fault::Suspend,
            Fault::Watchdog,
        ] {
            let Ok(mut sim) = Simulator::start(Plan::Manual(65)) else {
                unreachable!()
            };
            assert_eq!(
                sim.sample(Duration::ZERO, Some((50, 60))),
                Demand::SimulatedPercent(65)
            );
            assert_eq!(sim.release(event), Demand::Firmware);
            assert_eq!(
                sim.sample(Duration::from_secs(1), Some((45, 50))),
                Demand::Firmware
            );
            assert_eq!(sim.fault(), Some(event));
        }
    }
    #[test]
    fn curve_and_watchdog() {
        let Ok(mut s) = Simulator::start(Plan::Curve(vec![(30, 40), (80, 100)])) else {
            unreachable!()
        };
        for (i, temp, expected) in [
            (0, 55, 70),
            (1, 80, 100),
            (2, 79, 100),
            (3, 40, 90),
            (4, 40, 80),
        ] {
            assert_eq!(
                s.sample(Duration::from_secs(i), Some((35, temp))),
                Demand::SimulatedPercent(expected)
            );
        }
        assert_eq!(
            s.sample(Duration::from_secs(10), Some((45, 50))),
            Demand::Firmware
        );
        assert_eq!(s.fault(), Some(Fault::Watchdog));
    }
    #[test]
    fn sensor_failure() {
        for (sensors, reason) in [
            (None, Fault::SensorLost),
            (Some((90, 45)), Fault::OverTemperature),
            (Some((35, 37)), Fault::Stale),
        ] {
            let Ok(mut sim) = Simulator::start(Plan::Manual(65)) else {
                unreachable!()
            };
            sim.sample(Duration::ZERO, Some((40, 40)));
            assert_eq!(sim.sample(Duration::ZERO, sensors), Demand::Firmware);
            assert_eq!(sim.fault(), Some(reason));
        }
    }
}
