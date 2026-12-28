use crate::{
    acc::AccAttempt,
    exercise::{Exercise, Pedal, Phase, Sample},
    rolling::{Rolling, RollingFrame},
    scoring::{Attempt, Issue, Point, Summary, analyse_phase},
    settings::Options,
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Stage {
    Prepare,
    Countdown,
    Armed,
    Active,
    Feedback,
    Paused,
    Results,
}

#[derive(Serialize, Clone, Copy)]
pub struct Frame {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rolling: Option<RollingFrame>,
    pub angle: f64,
    pub hold_seconds: Option<f64>,
    pub stage: Stage,
    pub phase: usize,
    pub target: f64,
    pub elapsed: f64,
    pub progress: f64,
    pub attempts: u32,
    pub session_time: f64,
    pub reason: Option<&'static str>,
    pub side: i8,
    pub run_id: u32,
    pub exhausted: bool,
}

pub struct Training {
    rolling: Option<Rolling>,
    green_delay: f64,
    race: Vec<Exercise>,
    pub exercise: Exercise,
    pub options: Options,
    pub summary: Summary,
    pub stage: Stage,
    phase: usize,
    since: f64,
    phase_progress: f64,
    last: f64,
    duration: f64,
    holding: Option<f64>,
    ready_value: f64,
    switch_overlap: f64,
    run_id: u32,
    change_side: bool,
    exhausted: bool,
    attempt: Attempt,
    trace: Vec<Point>,
    noise: f64,
    reason: Option<&'static str>,
}

impl Training {
    pub fn new(exercise: Exercise, options: Options, noise: f64, now: f64) -> Self {
        let race = if options.mode == "race" {
            crate::simulator::catalog(&options.simulator_id)
                .expect("validated simulator")
                .into_iter()
                .filter(|ex| ex.group == "accCorner")
                .collect()
        } else {
            Vec::new()
        };
        let mut session = Self {
            rolling: None,
            green_delay: 0.,
            race,
            exercise,
            options,
            summary: Summary::default(),
            stage: Stage::Prepare,
            phase: 0,
            since: now,
            phase_progress: 0.,
            last: now,
            duration: 0.,
            holding: None,
            ready_value: 0.,
            switch_overlap: 0.,
            run_id: 0,
            change_side: false,
            exhausted: false,
            attempt: Attempt::default(),
            trace: Vec::with_capacity(4096),
            noise,
            reason: None,
        };
        session.set_goal();
        session
    }

    fn variable_hold(&self) -> bool {
        self.exercise.id == "acc-hold-variable" && self.options.mode != "drill"
    }

    fn set_goal(&mut self) {
        if self.exercise.rolling() {
            let rule = self
                .options
                .rolling
                .as_ref()
                .expect("validated rolling options");
            self.rolling = Some(Rolling::new(
                rule,
                self.exercise.id == "rolling-brake",
                self.noise,
            ));
            self.green_delay = rule.hold_min + (rule.hold_max - rule.hold_min) * fastrand::f64();
            return;
        }
        let index = self.summary.attempts as usize;
        if self.options.mode == "race" {
            // Alternating direction, with the same corner practised on both sides.
            let sequence = [0, 1, 2, 3, 1, 0, 3, 2, 0, 1];
            self.exercise
                .clone_from(&self.race[sequence[index % sequence.len()]]);
            self.options.angle = self.exercise.recommended_angle.unwrap();
        }
        let hold = if self.variable_hold() {
            Some(f64::from(fastrand::u32(500..=2000)) / 1000. * self.options.tempo)
        } else if self.options.mode == "offset" {
            Some(0.8 - (index / 5) as f64 * 0.1)
        } else {
            None
        };
        if let Some(seconds) = hold {
            self.exercise.phases[1].seconds = seconds;
        }
        self.attempt.acc = Some(AccAttempt::new(&self.exercise, &self.options));
    }

    fn def(&self) -> &Phase {
        &self.exercise.phases[self.phase]
    }
    pub fn frame(&self) -> Frame {
        Frame {
            rolling: self.rolling.as_ref().map(Rolling::frame),
            angle: self.options.angle,
            hold_seconds: if self.options.mode == "offset"
                || self.variable_hold() && self.phase >= 2
            {
                Some(self.exercise.phases[1].seconds)
            } else {
                None
            },
            stage: self.stage,
            phase: self.phase,
            target: self.def().target(self.phase_progress),
            elapsed: if self.stage == Stage::Prepare {
                self.holding.map_or(0., |since| self.last - since)
            } else {
                self.last - self.since
            },
            progress: self.phase_progress.clamp(0., 1.),
            attempts: self.summary.attempts,
            session_time: self.duration,
            reason: self.reason,
            side: self.options.side,
            run_id: self.run_id,
            exhausted: self.exhausted,
        }
    }
    fn enter(&mut self, stage: Stage, t: f64) {
        self.stage = stage;
        self.since = t;
        self.holding = None;
    }
    pub fn restart(&mut self, t: f64) {
        self.run_id = self.run_id.wrapping_add(1);
        if self.change_side {
            self.options.side *= -1;
            self.change_side = false;
        }
        self.exhausted = false;
        self.switch_overlap = 0.;
        self.reason = None;
        self.attempt = Attempt::default();
        self.set_goal();
        self.phase = 0;
        self.phase_progress = 0.;
        self.trace.clear();
        self.last = t;
        self.enter(Stage::Prepare, t);
    }
    pub fn pause(&mut self, reason: &'static str) {
        if self.stage != Stage::Results {
            self.enter(Stage::Paused, self.last);
            self.reason = Some(reason);
        }
    }
    pub(crate) fn input_gap(&mut self, now: f64) {
        if self.stage == Stage::Prepare {
            // The first poll can include idle time from before Start. Require
            // a new uninterrupted hold, without pausing an unarmed attempt.
            self.last = now;
            self.holding = None;
            self.phase_progress = 0.;
        } else {
            self.pause("inputGap");
        }
    }
    pub fn stop(&mut self) {
        self.enter(Stage::Results, self.last);
    }
    fn finish(&mut self, now: f64, issue: Option<Issue>) {
        self.attempt.finish(issue);
        self.summary.push(std::mem::take(&mut self.attempt));
        self.change_side = self.options.alternate && self.exercise.steering();
        self.exhausted = self.options.mode == "warmup" && self.duration >= 60.;
        let complete = self.exhausted
            || match self.options.mode.as_str() {
                "race" | "stability" | "blind" => self.summary.attempts >= 10,
                "offset" => self.summary.attempts >= 15,
                _ => false,
            };
        self.enter(
            if complete {
                Stage::Results
            } else {
                Stage::Feedback
            },
            now,
        );
    }
    fn start(&mut self, t: f64, s: Sample) {
        self.enter(Stage::Active, t);
        self.trace.push(Point {
            t: 0.,
            u: 0.,
            sample: s,
        });
    }

    fn movement_start(&self) -> bool {
        let p = self.def();
        p.angles.is_none() && p.curve[0][1] != p.curve[1][1]
    }

    fn start_threshold(&self) -> f64 {
        // A fixed 2% threshold adds hundreds of milliseconds to a slow ramp.
        let p = self.def();
        let u = (0.030 / p.duration(&self.options)).min(p.curve[1][0]);
        // At the random cue, movement is measured from the first sampled
        // plateau value. Leave room for both polling intervals in a fast drop.
        let fraction = if self.variable_hold() && self.phase == 2 {
            0.25
        } else {
            0.5
        };
        (self.options.tolerance * fraction)
            .min(0.02)
            .min((p.target(u) - p.target(0.)).abs())
            .max(self.noise * 3.)
    }

    fn moving(&self, s: Sample) -> bool {
        let p = self.def();
        let sign = (p.curve[1][1] - p.curve[0][1]).signum();
        (s.value(p.pedal) - self.ready_value) * sign > self.start_threshold()
    }

    fn prepare_hint(&self, s: Sample) -> Option<&'static str> {
        let start = self.def();
        if self.exercise.steering() {
            let at = start.angles.unwrap_or_default()[0]
                * self.options.angle
                * f64::from(self.options.side);
            if (s.wheel - at).abs() > 2. {
                return Some(if at == 0. { "centerWheel" } else { "turnWheel" });
            }
        }
        let target = start.target(0.);
        let rest = (self.noise * 3.).max(0.02);
        if (start.pedal == Pedal::Brake && s.throttle > rest)
            || (start.pedal == Pedal::Throttle && s.brake > rest)
        {
            return Some(if start.pedal == Pedal::Brake {
                "liftGas"
            } else {
                "liftBrake"
            });
        }
        let actual = s.value(start.pedal);
        let rest_limit = if self.movement_start() {
            self.start_threshold()
        } else {
            rest
        };
        if target == 0. && actual <= rest_limit {
            return None;
        }
        if target == 0. {
            return Some("liftPedal");
        }
        if (actual - target).abs() > self.options.tolerance {
            return Some("matchLevel");
        }
        None
    }

    /// A frame requesting green may sit in the UI queue. Measure only from
    /// the first acknowledged green frame of this attempt, on the input clock.
    pub fn green_shown(&mut self, run_id: u32) {
        if self.stage == Stage::Armed
            && self.run_id == run_id
            && let Some(car) = &mut self.rolling
        {
            car.green(self.last);
            self.enter(Stage::Active, self.last);
        }
    }

    fn rolling_tick(&mut self, now: f64, dt: f64, elapsed: f64, s: Sample) {
        let car = self.rolling.as_mut().expect("rolling session");
        match self.stage {
            Stage::Prepare => {
                self.reason = car.prepare(dt, s);
                let held = if self.reason.is_some() {
                    self.holding = None;
                    0.
                } else {
                    now - *self.holding.get_or_insert(now)
                };
                self.phase_progress = car.preparation_progress(held);
                if self.phase_progress >= 1. {
                    car.start(now, s);
                    self.phase_progress = 0.;
                    self.enter(Stage::Countdown, now);
                }
            }
            Stage::Countdown | Stage::Armed => {
                // Pedal input before the visible signal still counts, including
                // the polling intervals between requesting and painting green.
                car.tick(now, s);
                if self.stage == Stage::Countdown && elapsed >= self.green_delay {
                    self.enter(Stage::Armed, now);
                } else if self.stage == Stage::Armed && elapsed > 1. {
                    self.pause("inputGap");
                }
            }
            Stage::Active => {
                self.phase_progress = elapsed / self.options.rolling.as_ref().unwrap().sprint;
                if let Some(attempt) = car.tick(now, s) {
                    self.summary.push(attempt);
                    self.enter(Stage::Feedback, now);
                }
            }
            Stage::Feedback if self.options.auto_repeat && elapsed >= 4. => self.restart(now),
            _ => {}
        }
    }

    pub fn tick(&mut self, now: f64, s: Sample) {
        let dt = now - self.last;
        if dt < 0. || matches!(self.stage, Stage::Paused | Stage::Results) {
            return;
        }
        self.last = now;
        if dt > 0.05 && self.stage != Stage::Feedback {
            self.input_gap(now);
            return;
        }
        self.duration += dt;
        let elapsed = now - self.since;
        if self.rolling.is_some() {
            self.rolling_tick(now, dt, elapsed, s);
            return;
        }
        match self.stage {
            Stage::Prepare => {
                self.reason = self.prepare_hint(s);
                if self.reason.is_some() {
                    self.holding = None;
                } else if now - *self.holding.get_or_insert(now)
                    >= 0.3 + f64::from(self.options.delay)
                {
                    self.ready_value = if self.def().target(0.) == 0. {
                        0.
                    } else {
                        s.value(self.def().pedal)
                    };
                    let countdown = !self.movement_start() || self.options.signal;
                    self.enter(
                        if countdown {
                            Stage::Countdown
                        } else {
                            Stage::Armed
                        },
                        now,
                    );
                }
            }
            Stage::Countdown => {
                // Require sustained movement to distinguish a false start from a spike.
                if self.movement_start()
                    && self.moving(s)
                    && (elapsed < 1. || self.holding.is_some())
                {
                    if now - *self.holding.get_or_insert(now) >= 0.012 {
                        self.finish(now, Some(Issue::FalseStart));
                    }
                    return;
                }
                self.holding = None;
                if elapsed >= 1. {
                    let go = self.since + 1.;
                    if self.movement_start() {
                        self.enter(Stage::Armed, go);
                    } else {
                        self.start(go, s);
                    }
                } else if self.prepare_hint(s).is_some() {
                    self.restart(now);
                }
            }
            Stage::Armed => {
                let release_cue = self.variable_hold() && self.phase == 2;
                if self.moving(s) {
                    // The cue can land between samples. Include the interval in
                    // which the pedal first crossed the release threshold.
                    let onset = if release_cue {
                        (now - dt).max(self.since)
                    } else {
                        now
                    };
                    let t = *self.holding.get_or_insert(onset);
                    if now - t >= 0.012 {
                        if release_cue {
                            let reaction = t - self.since;
                            if let Some(acc) = &mut self.attempt.acc {
                                acc.release_reaction = Some(reaction);
                            }
                            if reaction > 0.25 {
                                self.attempt.issues.insert(Issue::Reaction);
                            }
                        } else if self.options.signal {
                            self.attempt.reaction = Some(t - self.since);
                        }
                        self.enter(Stage::Active, t);
                        self.active(now, s);
                    } else {
                        // Keep the measurements from the 12 ms debounce interval.
                        self.trace.push(Point {
                            t: now - t,
                            u: (now - t) / self.def().duration(&self.options),
                            sample: s,
                        });
                    }
                } else {
                    self.holding = None;
                    self.trace.clear();
                    if (release_cue || self.options.signal) && elapsed > 2. {
                        self.finish(now, Some(Issue::Timeout));
                    } else if !release_cue && self.prepare_hint(s).is_some() {
                        self.restart(now);
                    }
                }
            }
            Stage::Active => self.active(now, s),
            Stage::Feedback
                if self.options.auto_repeat
                    && elapsed >= if self.options.mode == "race" { 2. } else { 1.2 } =>
            {
                self.restart(now);
            }
            _ => {}
        }
    }
    fn active(&mut self, now: f64, s: Sample) {
        // Split intervals at planned time boundaries, without adding drift to later phases.
        loop {
            let elapsed = now - self.since;
            let angular = self.def().turning();
            let duration = self.def().duration(&self.options);
            self.phase_progress = self.def().progress(elapsed, s.wheel, &self.options);
            let u = self.phase_progress;
            let timeout = angular && elapsed >= duration * 2.;
            let done = if angular {
                if (u - 1.).abs() * self.options.angle <= 2. {
                    now - *self.holding.get_or_insert(now) >= 0.03
                } else {
                    self.holding = None;
                    false
                }
            } else {
                elapsed >= duration
            };
            self.trace.push(Point {
                t: if angular {
                    elapsed
                } else {
                    elapsed.min(duration)
                },
                u,
                sample: s,
            });
            if !done && !timeout {
                return;
            }
            let metrics = analyse_phase(
                &self.exercise.phases[self.phase],
                &self.options,
                &self.trace,
                self.noise,
                self.exercise.steering() && self.def().angles.is_none(),
                timeout,
                matches!(self.exercise.group.as_str(), "switch" | "accCorner")
                    .then_some(&mut self.switch_overlap),
            );
            self.attempt.record_phase(metrics, &self.trace);
            if timeout || self.phase + 1 == self.exercise.phases.len() {
                self.finish(now, timeout.then_some(Issue::Timeout));
                return;
            }
            self.phase += 1;
            self.since = if angular { now } else { self.since + duration };
            self.holding = None;
            self.trace.clear();
            if self.variable_hold() && self.phase == 2 {
                // The driver reacts to an unpredictable cue. Start scoring the release
                // curve on movement, not while the cue is still being perceived.
                self.ready_value = s.brake;
                self.phase_progress = 0.;
                if s.brake < self.def().target(0.) - self.options.tolerance.max(self.noise * 3.) {
                    self.finish(now, Some(Issue::FalseStart));
                } else {
                    self.enter(Stage::Armed, now);
                }
                return;
            }
            self.phase_progress = self.def().progress(0., s.wheel, &self.options);
            self.trace.push(Point {
                t: 0.,
                u: self.phase_progress,
                sample: s,
            });
            if now <= self.since {
                return;
            }
        }
    }
}
