//! Rolling starts. All times are seconds on the input worker's monotonic clock.
//! The vehicle model is independent of the selected exercise. Its assumptions
//! and the distinction between catalog data and estimates are in rolling-physics.md.
use crate::{
    exercise::Sample,
    rolling_config::{CARS, Car, RollingOptions, SpeedRule, car},
    scoring::{Attempt, Issue},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct RollingFrame {
    pub speed: f64,
    pub speed_rate: f64,
    pub average_speed: Option<f64>,
    pub rpm: f64,
    pub boost: Option<f64>,
    pub brake_temp: f64,
    pub target_pedal: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RollingReport {
    pub time_in: f64,
    pub average_speed: Option<f64>,
    pub green_speed: f64,
    pub end_speed: f64,
    pub pedal_time: Option<f64>,
    pub brake_temp: f64,
    pub rpm: f64,
    pub boost: Option<f64>,
}

struct Vehicle {
    mass: f64,
    power: f64,
    rpm_scale: f64,
    turbo: bool,
    // SI units internally. Throttle and turbo response are normalized.
    velocity: f64,
    speed_rate: f64,
    throttle: f64,
    boost: f64,
    brake_temp: f64,
}

impl Vehicle {
    // Prefer a model-specific scale: peak-power speed, then the documented
    // rev limit. The display scale does not enter longitudinal forces.
    fn rpm_scale(model: &Car) -> f64 {
        fn class(car: &Car) -> &str {
            car.profile
                .split_once('-')
                .map_or(&car.profile, |(_, class)| class)
        }
        let mean = |same_class: bool| {
            let values = CARS
                .iter()
                .filter(|c| !same_class || class(c) == class(model))
                .filter_map(|c| c.rpm);
            let n = values.clone().count();
            (n > 0).then(|| values.sum::<f64>() / n as f64)
        };
        model
            .rpm
            .or(model.rpm_limit)
            .or_else(|| mean(true))
            .or_else(|| mean(false))
            .expect("catalog contains RPM data")
    }

    fn new(model: &Car, speed: f64) -> Self {
        Self {
            mass: model.mass_kg,
            power: 1000. * model.power_kw,
            rpm_scale: Self::rpm_scale(model),
            turbo: model.turbo,
            velocity: speed / 3.6,
            speed_rate: 0.,
            throttle: 0.,
            boost: 0.,
            brake_temp: 20.,
        }
    }

    fn revs(&self) -> f64 {
        (self.velocity / 40.).clamp(0.15, 1.)
    }

    fn boost_target(&self, throttle: f64) -> f64 {
        if self.turbo {
            throttle * (2. * self.revs()).min(1.)
        } else {
            0.
        }
    }

    fn brake_force(&self, brake: f64) -> f64 {
        13. * self.mass * brake
    }

    fn net_force(&self, throttle: f64, boost: f64, brake: f64) -> f64 {
        let load = if self.turbo { 0.7 + 0.3 * boost } else { 1. };
        let drive =
            self.power * 0.9 * throttle * load * (0.7 + 0.3 * self.revs()) / self.velocity.max(40.);
        let drag = 0.5 * 1.225 * self.velocity.powi(2);
        let resistance = self.mass * (0.015 * 9.81 + 0.6 * (1. - throttle));
        drive - self.brake_force(brake) - drag - resistance
    }

    fn balance(&self, two_pedals: bool) -> f64 {
        if two_pedals {
            return (self.net_force(1., self.boost_target(1.), 0.) / self.brake_force(1.))
                .clamp(0., 1.);
        }
        // The steady-state turbo contribution depends on the throttle itself.
        let (mut low, mut high) = (0., 1.);
        for _ in 0..32 {
            let mid = (low + high) / 2.;
            if self.net_force(mid, self.boost_target(mid), 0.) < 0. {
                low = mid;
            } else {
                high = mid;
            }
        }
        (low + high) / 2.
    }

    fn step(&mut self, dt: f64, throttle: f64, brake: f64) {
        self.throttle += (throttle - self.throttle) * (1. - (-dt / 0.08).exp());
        self.boost += (self.boost_target(self.throttle) - self.boost) * (1. - (-dt / 0.30).exp());
        let acceleration = self.net_force(self.throttle, self.boost, brake) / (1.05 * self.mass);
        let next = (self.velocity + acceleration * dt).max(0.);
        let heat = self.brake_force(brake) * (self.velocity + next) / 2.;
        self.brake_temp += dt * (heat / 20_000. - (self.brake_temp - 20.) / 45.);
        self.speed_rate = if next > 0. { acceleration * 3.6 } else { 0. };
        self.velocity = next;
    }
}

#[derive(Clone, Copy)]
struct Reading {
    at: f64,
    pedal: Sample,
    frame: RollingFrame,
}

const CONFIRM: f64 = 0.012;

pub struct Rolling {
    options: RollingOptions,
    two_pedals: bool,
    noise: f64,
    vehicle: Vehicle,
    target: f64,
    drive_time: Option<f64>,
    average_speed: Option<f64>,
    green: Option<f64>,
    trace: Vec<Reading>,
}

impl Rolling {
    pub fn new(o: &RollingOptions, two_pedals: bool, noise: f64) -> Self {
        let model = car(&o.car_id).expect("validated rolling start car");
        let speed = if o.rule != SpeedRule::Band {
            o.speed - o.tolerance / 2.
        } else {
            o.speed
        };
        let vehicle = Vehicle::new(model, speed);
        let target = vehicle.balance(two_pedals);
        Self {
            options: o.clone(),
            two_pedals,
            noise,
            vehicle,
            target,
            drive_time: None,
            average_speed: None,
            green: None,
            trace: Vec::new(),
        }
    }

    pub fn frame(&self) -> RollingFrame {
        let v = &self.vehicle;
        RollingFrame {
            speed: v.velocity * 3.6,
            speed_rate: v.speed_rate,
            average_speed: self.average_speed,
            rpm: v.rpm_scale * v.revs(),
            boost: v.turbo.then_some(v.boost),
            brake_temp: v.brake_temp,
            target_pedal: self.target,
        }
    }

    fn deadband(&self) -> f64 {
        (3. * self.noise).clamp(0.02, 0.05)
    }

    fn limits(&self) -> (f64, f64) {
        let o = &self.options;
        (
            o.speed - o.tolerance,
            if o.rule != SpeedRule::Band {
                o.speed
            } else {
                o.speed + o.tolerance
            },
        )
    }

    fn pedal_hint(&self, s: Sample) -> Option<&'static str> {
        let rest = self.deadband();
        if self.two_pedals {
            if s.throttle < 1. - rest {
                return Some("floorGas");
            }
            if s.brake <= rest {
                return Some("addBrake");
            }
        } else {
            if s.brake > rest {
                return Some("liftBrake");
            }
            if s.throttle <= rest {
                return Some("addGas");
            }
            if s.throttle >= 1. - rest {
                return Some("easeGas");
            }
        }
        None
    }

    fn take_control(&mut self, s: Sample) {
        self.vehicle.throttle = s.throttle;
        self.vehicle.boost = self.vehicle.boost_target(s.throttle);
        self.drive_time = Some(0.);
    }

    fn balanced_pedals(&self) -> Sample {
        Sample {
            throttle: if self.two_pedals { 1. } else { self.target },
            brake: if self.two_pedals { self.target } else { 0. },
            wheel: 0.,
        }
    }

    // Only the last part of the unscored approach requires a continuous hold.
    // Correcting a mistake never restarts the entire approach.
    pub fn preparation_progress(&self, held: f64) -> f64 {
        let duration = self.options.approach.max(0.3);
        let settling = duration.min(1.5);
        let remaining = (duration - self.drive_time.unwrap_or(0.)).max(settling - held);
        1. - remaining.max(0.) / duration
    }

    // Keep the car at its rolling speed until the driver takes the pedals.
    // After that, even a correction outside the band must move the car.
    // Preparation can last indefinitely, so only record samples from red on.
    pub fn prepare(&mut self, dt: f64, s: Sample) -> Option<&'static str> {
        let hint = self.pedal_hint(s);
        let transfer = self.options.approach.min(1.5);
        if let Some(elapsed) = self.drive_time {
            let time = elapsed + dt;
            // Blend from the rolling car's initial balance so pressing the
            // brake progressively against full throttle doesn't cause a jump.
            let weight = if time >= transfer {
                1.
            } else {
                time / transfer
            };
            let base = self.balanced_pedals();
            self.vehicle.step(
                dt,
                base.throttle + weight * (s.throttle - base.throttle),
                base.brake + weight * (s.brake - base.brake),
            );
            self.drive_time = Some(time);
        } else if hint.is_none() {
            self.take_control(if transfer > 0. {
                self.balanced_pedals()
            } else {
                s
            });
        } else {
            return hint;
        }
        let (low, high) = self.limits();
        let speed = self.vehicle.velocity * 3.6;
        if speed > high {
            Some(if self.two_pedals {
                "addBrake"
            } else {
                "easeGas"
            })
        } else if speed < low {
            Some(if self.two_pedals && s.throttle >= 1. - self.deadband() {
                "easeBrake"
            } else if self.two_pedals {
                "floorGas"
            } else {
                "addGas"
            })
        } else {
            hint
        }
    }

    pub fn start(&mut self, now: f64, s: Sample) {
        self.trace.clear();
        self.green = None;
        self.average_speed = None;
        if self.drive_time.is_none() {
            self.take_control(s);
        }
        self.trace.push(Reading {
            at: now,
            pedal: s,
            frame: self.frame(),
        });
    }

    pub fn green(&mut self, now: f64) {
        self.green.get_or_insert(now);
    }

    pub fn tick(&mut self, now: f64, s: Sample) -> Option<Attempt> {
        let prev = self.trace.last()?;
        let finish = self
            .green
            .map_or(f64::INFINITY, |t| t + self.options.sprint);
        let at = now.min(finish);
        if at <= prev.at {
            return None;
        }
        let dt = at - prev.at;
        let part = dt / (now - prev.at);
        let pedal = Sample {
            brake: prev.pedal.brake + (s.brake - prev.pedal.brake) * part,
            throttle: prev.pedal.throttle + (s.throttle - prev.pedal.throttle) * part,
            wheel: 0.,
        };
        self.vehicle.step(
            dt,
            (prev.pedal.throttle + pedal.throttle) / 2.,
            (prev.pedal.brake + pedal.brake) / 2.,
        );
        if self.green.is_none() {
            let midpoint = (prev.frame.speed + self.vehicle.velocity * 3.6) / 2.;
            let average = self.average_speed.get_or_insert(midpoint);
            *average += (midpoint - *average) * dt / (at - self.trace[0].at);
        }
        self.trace.push(Reading {
            at,
            pedal,
            frame: self.frame(),
        });
        (at >= finish).then(|| self.assess(self.green.unwrap()))
    }

    // Each run starts from a moving balance. Retraction cancels pending
    // motion. Keep the time of its first sample, not the confirmation time.
    fn onset(&self, green: f64) -> Option<f64> {
        let control = |s: Sample| {
            if self.two_pedals {
                1. - s.brake
            } else {
                s.throttle
            }
        };
        let balance = if self.two_pedals {
            1. - self.target
        } else {
            self.target
        };
        let mut low = control(self.trace[0].pedal);
        let mut high = low;
        let mut first = None;
        let mut crossing = None;
        let threshold = self.deadband();
        let jitter = self.noise.max(0.001);
        let mut plateau = (self.trace[0].at, low);
        for p in &self.trace {
            let value = control(p.pedal);
            if (value - plateau.1).abs() > jitter {
                plateau = (p.at, value);
            }
            // Small trims can leave the pedal slightly off the original
            // balance point. A steady hold is a fresh baseline.
            let settled = value <= balance + threshold && p.at - plateau.0 >= CONFIRM;
            if settled || value < low || value < high - threshold {
                low = value;
                high = value;
                first = None;
                crossing = None;
            }
            high = high.max(value);
            if value <= low + jitter {
                first = None;
            } else {
                first.get_or_insert(p.at);
            }
            if value <= low.max(balance) + threshold {
                crossing = None;
            } else if p.at - *crossing.get_or_insert(p.at) >= CONFIRM && p.at >= green {
                return first;
            }
        }
        None
    }

    fn sustained(&self, test: impl Fn(&Reading) -> bool) -> Option<f64> {
        let mut start = None;
        for p in &self.trace {
            if !test(p) {
                start = None;
            } else if p.at - *start.get_or_insert(p.at) >= CONFIRM {
                return start;
            }
        }
        None
    }

    fn assess(&self, green: f64) -> Attempt {
        let mut attempt = Attempt::default();
        let issues = &mut attempt.issues;
        let o = &self.options;
        let (low, high) = self.limits();
        let mut inside = 0.;
        let mut distance = 0.;
        let mut error = 0.;
        let mut at_green = self.trace[0].frame;
        for pair in self.trace.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            if a.at >= green {
                break;
            }
            let dt = b.at.min(green) - a.at;
            let ratio = dt / (b.at - a.at);
            let mix = |x: f64, y: f64| x + ratio * (y - x);
            let start = a.frame.speed;
            let end = mix(start, b.frame.speed);
            let min = start.min(end);
            let max = start.max(end);
            if o.rule == SpeedRule::Strict && max > high + 1e-8 {
                issues.insert(Issue::SpeedLimit);
            }
            // Linear interpolation counts the fraction of a polling interval
            // inside the band even when a boundary is crossed mid-sample.
            if min >= low && max <= high {
                inside += dt;
            } else if max > min {
                inside += dt * (max.min(high) - min.max(low)).max(0.) / (max - min);
            }
            distance += dt * (start + end) / 2.;
            error += dt * ((start + end) / 2. - o.speed).abs();
            if b.at >= green {
                at_green = RollingFrame {
                    speed: end,
                    rpm: mix(a.frame.rpm, b.frame.rpm),
                    brake_temp: mix(a.frame.brake_temp, b.frame.brake_temp),
                    boost: a.frame.boost.zip(b.frame.boost).map(|(x, y)| mix(x, y)),
                    ..a.frame
                };
            }
        }
        let duration = (green - self.trace[0].at).max(1e-9);
        let time_in = (inside / duration).clamp(0., 1.);
        let average = distance / duration;
        if o.rule == SpeedRule::Average {
            // Training approximation: allow the driver to recover from a
            // warning. The average and the speed at green are separate checks.
            if average > high + 1e-8 {
                issues.insert(Issue::AverageSpeed);
            }
            if at_green.speed >= high + o.tolerance.min(5.) {
                issues.insert(Issue::SpeedLimit);
            }
            if average < low - 1e-8 || at_green.speed < low - 1e-8 {
                issues.insert(Issue::BelowSpeed);
            }
        } else if time_in < 0.8 {
            issues.insert(Issue::Outside);
        }
        let eps = self.deadband();
        let onset = self.onset(green);
        let full = onset.and_then(|start| {
            self.sustained(|p| {
                p.at >= start && p.pedal.brake <= eps && p.pedal.throttle >= 1. - eps
            })
        });
        match onset {
            None => {
                issues.insert(Issue::Missing);
            }
            Some(t) if t < green => {
                issues.insert(Issue::FalseStart);
            }
            Some(t) => {
                attempt.reaction = Some(t - green);
                if o.rule != SpeedRule::Average && t - green > 0.25 {
                    issues.insert(Issue::Reaction);
                }
                if full.is_none() {
                    issues.insert(Issue::UnderPress);
                }
            }
        }
        let after_full = |p: &Reading| full.is_some_and(|t| p.at >= t);
        if self
            .sustained(|p| (self.two_pedals || after_full(p)) && p.pedal.throttle < 1. - eps)
            .is_some()
        {
            issues.insert(Issue::ThrottleLift);
        }
        if self
            .sustained(|p| (!self.two_pedals || after_full(p)) && p.pedal.brake > eps)
            .is_some()
        {
            issues.insert(Issue::Overlap);
        }
        attempt.passed = issues.is_empty();
        attempt.accuracy = if attempt.reaction.is_some() && full.is_some() {
            time_in
        } else {
            0.
        };
        attempt.mae = error / (duration * o.speed);
        attempt.rolling = Some(RollingReport {
            time_in,
            average_speed: Some(average),
            green_speed: at_green.speed,
            end_speed: self.frame().speed,
            pedal_time: full.zip(onset).map(|(end, start)| (end - start).max(0.)),
            brake_temp: at_green.brake_temp,
            rpm: at_green.rpm,
            boost: at_green.boost,
        });
        attempt
    }
}
