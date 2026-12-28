use crate::{
    acc::{self, AccAttempt, AccMetrics, AccSummary},
    exercise::{Pedal, Phase, Sample, Technique},
    settings::Options,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Declaration order is also the feedback priority.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Ord, PartialOrd, Eq, PartialEq)]
pub enum Issue {
    FalseStart,
    SpeedLimit,
    AverageSpeed,
    BelowSpeed,
    Timeout,
    Missing,
    WrongWay,
    EarlyTurn,
    Overlap,
    UnderPress,
    SlowPress,
    ExcessiveBrake,
    ThrottleLift,
    LostAngle,
    AbruptTail,
    BrakeDump,
    Reapply,
    Correction,
    Stall,
    TooSlow,
    TooFast,
    Reaction,
    EarlyRelease,
    LateRelease,
    EarlyThrottle,
    LateThrottle,
    ExcessiveThrottle,
    FastRelease,
    SlowRelease,
    Outside,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Metrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acc: Option<AccMetrics>,
    pub name: String,
    pub seconds: f64,
    pub expected: f64,
    pub accuracy: f64,
    pub time_in: f64,
    pub angle_in: Option<f64>,
    pub mae: f64,
    pub peak: f64,
    pub end_error: f64,
    pub speed: Option<f64>,
    pub roughness: f64,
    pub issues: BTreeSet<Issue>,
}

#[derive(Clone, Copy)]
pub struct Point {
    pub t: f64,
    pub u: f64,
    pub sample: Sample,
}

/// Analyse one phase in elapsed seconds. The trace is recycled at each transition.
/// No wall clock reads, frame counters or artificially generated samples.
pub fn analyse(
    phase: &Phase,
    options: &Options,
    trace: &[Point],
    noise: f64,
    guard_center: bool,
    timed_out: bool,
) -> Metrics {
    analyse_phase(phase, options, trace, noise, guard_center, timed_out, None)
}

/// During a pedal switch the inactive pedal has a zero target. Carry the
/// overlap timer across phase boundaries, including a coasting interval.
pub(crate) fn analyse_phase(
    phase: &Phase,
    options: &Options,
    trace: &[Point],
    noise: f64,
    guard_center: bool,
    timed_out: bool,
    switch_overlap: Option<&mut f64>,
) -> Metrics {
    let mut issues = BTreeSet::new();
    let expected = phase.duration(options);
    let secs = trace.last().unwrap().t;
    let angular = phase.turning();
    let brake = phase.pedal == Pedal::Brake;
    let first = phase.target(0.);
    let span = phase.target(1.) - first;
    let release = brake && span < -0.001;
    let width = options.tolerance;
    let mut mae = 0.;
    let mut peak = 0.0_f64;
    let mut inside = 0.;
    let mut progress = 0.0_f64;
    let mut angle_in = 0.;
    let mut last_advance = 0.;
    let mut last_u = 0.;
    let mut first10 = None;
    let mut first90 = None;
    let mut min_brake = first;
    let mut drop_start = 0;
    let mut reversed = 0.;
    let mut overlap = switch_overlap.as_deref().copied().unwrap_or_default();
    let mut excessive = 0.;
    let mut reapply = 0.;
    let mut early = 0.;
    let mut early_turn = 0.;
    let mut end_error = 0.;
    let mut end_window = 0.;
    let mut roughness = 0.;
    let mut window = (0., 0.);
    let mut previous: Option<f64> = None;
    let threshold = (3. * noise).max(0.02);
    // Isolated input spikes must remain visible in the peak error, but must
    // not look like the start of a release, a dump or a second press.
    let diagnostic_value = |i: usize| {
        let value = |k: usize| trace[k].sample.value(phase.pedal);
        let left = value(i.saturating_sub(1));
        let right = value((i + 1).min(trace.len() - 1));
        value(i).clamp(left.min(right), left.max(right))
    };
    let mut last = 0.;
    let mut full_pressure = false;
    for (i, p) in trace.iter().enumerate() {
        let dt = (p.t - last).max(0.);
        last = p.t;
        let x = p.u.clamp(0., 1.);
        let y = p.sample.value(phase.pedal);
        // Reaching the selected peak early is allowed. Going past it is not.
        let target = if phase.peak_attack {
            let limit = phase.target(1.);
            full_pressure |= diagnostic_value(i) >= limit - width;
            if full_pressure {
                limit
            } else {
                phase.target(x).max(y.min(limit))
            }
        } else {
            phase.target(x)
        };
        let err = y - target;
        let error = if switch_overlap.is_some() {
            let inactive = if brake {
                p.sample.throttle
            } else {
                p.sample.brake
            };
            err.abs().max(inactive)
        } else {
            err.abs()
        };
        mae += error * dt;
        peak = peak.max(error);
        let delta = (x - progress).max(0.);
        progress = progress.max(x);
        if error <= width + 1e-9 {
            inside += dt;
            angle_in += delta;
        }
        let end_dt = dt.min((p.t - (secs - 0.08)).max(0.));
        end_error += err * end_dt;
        end_window += end_dt;
        window.0 += dt;
        window.1 += dt * err;
        if window.0 >= 0.05 {
            let mean = window.1 / window.0;
            if let Some(prev) = previous {
                roughness += ((prev - mean).abs() - noise).max(0.);
            }
            previous = Some(mean);
            window = (0., 0.);
        }
        let y = diagnostic_value(i);
        if span.abs() > threshold {
            let change = (y - first) / span;
            if change >= 0.1 {
                first10.get_or_insert((p.t, x));
            }
            if change >= 0.9 {
                first90.get_or_insert((p.t, x));
            }
        }
        let sustained = |elapsed: &mut f64, condition: bool, limit: f64| -> bool {
            *elapsed = if condition { *elapsed + dt } else { 0. };
            *elapsed >= limit
        };
        if sustained(
            &mut overlap,
            p.sample.brake > threshold.max(0.03) && p.sample.throttle > threshold.max(0.03),
            0.1,
        ) {
            issues.insert(Issue::Overlap);
        }
        if guard_center && sustained(&mut early_turn, p.sample.wheel.abs() > 5., 0.08) {
            issues.insert(Issue::EarlyTurn);
        }
        if angular {
            if p.u * options.angle < -5. || p.u * options.angle > options.angle + 5. {
                issues.insert(Issue::WrongWay);
            }
            if sustained(&mut reversed, (progress - p.u) * options.angle > 5., 0.08) {
                issues.insert(Issue::Correction);
            }
            if (progress - last_u) * options.angle >= 1. {
                last_advance = p.t;
                last_u = progress;
            }
            if p.t - last_advance > 0.3 && progress < 1. - 2. / options.angle {
                issues.insert(Issue::Stall);
            }
        }
        if brake
            && phase.kind == Technique::Standard
            && sustained(
                &mut excessive,
                y > first.max(phase.target(1.)) + width.max(3. * noise) + 1e-9,
                0.1,
            )
        {
            issues.insert(Issue::ExcessiveBrake);
        }
        if !brake && sustained(&mut excessive, err > width, 0.1) {
            issues.insert(Issue::ExcessiveThrottle);
        }
        if brake && span.abs() < 1e-6 && sustained(&mut early, err < -width, 0.08) {
            issues.insert(Issue::EarlyRelease);
        }
        if release {
            while drop_start < i && p.t - trace[drop_start].t > 0.080001 {
                drop_start += 1;
            }
            let old = trace[drop_start];
            let drop = diagnostic_value(drop_start) - y;
            let excess = drop - (phase.target(old.u) - target);
            let jump = (0.3 * span.abs()).min(0.1).max(threshold * 1.5);
            if excess > jump && drop > jump && p.t - old.t >= 0.04 {
                issues.insert(Issue::BrakeDump);
            }
            if x + 0.001 < progress {
                min_brake = y;
            }
            min_brake = min_brake.min(y);
            if sustained(
                &mut reapply,
                y - min_brake > threshold.max(width) && x + 0.001 >= progress,
                0.08,
            ) {
                issues.insert(Issue::Reapply);
            }
        }
    }
    if let Some(carried) = switch_overlap {
        *carried = overlap;
    }
    if timed_out {
        issues.insert(Issue::Timeout);
    }
    if angular {
        if secs < expected * 0.8 {
            issues.insert(Issue::TooFast);
        }
        if secs > expected * 1.2 {
            issues.insert(Issue::TooSlow);
        }
    }
    if span.abs() > threshold && first10.is_none() {
        issues.insert(Issue::Missing);
    }
    if let (Some((_, actual)), Some(goal)) = (first10, phase.crossing(0.1)) {
        // On very small movements the first 10% can lie inside the starting
        // tolerance. Do not flag early input for an in-band deviation.
        let margin = 0.08_f64.max(width.max(noise * 3.) / span.abs());
        if release || !brake {
            if actual < goal - margin {
                issues.insert(if brake {
                    Issue::EarlyRelease
                } else {
                    Issue::EarlyThrottle
                });
            }
            if actual > goal + margin {
                issues.insert(if brake {
                    Issue::LateRelease
                } else {
                    Issue::LateThrottle
                });
            }
        }
    }
    let speed = match (first10, first90) {
        (Some((t0, u0)), Some((t1, u1))) if t1 > t0 => {
            if release && !issues.contains(&Issue::BrakeDump) {
                let goal = phase.crossing(0.9).unwrap() - phase.crossing(0.1).unwrap();
                if u1 - u0 < 0.8 * goal {
                    issues.insert(Issue::FastRelease);
                }
                if u1 - u0 > 1.2 * goal {
                    issues.insert(Issue::SlowRelease);
                }
            }
            Some(span.abs() * 0.8 / (t1 - t0))
        }
        _ => None,
    };
    if release && first10.is_some() && first90.is_none() {
        issues.insert(Issue::SlowRelease);
    }
    let time_in = inside / secs.max(1e-9);
    let angle_in = angular.then_some(angle_in / progress.max(1e-9));
    let accuracy = time_in.min(angle_in.unwrap_or(1.));
    if accuracy < 0.8 {
        issues.insert(Issue::Outside);
    }
    let mut metrics = Metrics {
        acc: None,
        name: phase.name.clone(),
        seconds: secs,
        expected,
        accuracy,
        time_in,
        angle_in,
        mae: mae / secs.max(1e-9),
        peak,
        end_error: end_error / end_window.max(1e-9),
        speed,
        roughness,
        issues,
    };
    if phase.kind != Technique::Standard {
        acc::assess(&mut metrics, phase, trace, options, noise);
    }
    metrics
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Attempt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolling: Option<crate::rolling::RollingReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acc: Option<AccAttempt>,
    pub phases: Vec<Metrics>,
    pub accuracy: f64,
    pub mae: f64,
    pub passed: bool,
    pub reaction: Option<f64>,
    pub issues: BTreeSet<Issue>,
    /// [phase index, progress, brake, throttle] for the review chart.
    #[serde(default)]
    pub trace: Vec<[f64; 4]>,
}
impl Attempt {
    pub fn completed(&self) -> bool {
        (self.rolling.is_some() || !self.phases.is_empty())
            && !self.issues.contains(&Issue::Timeout)
            && !self.issues.contains(&Issue::FalseStart)
    }

    pub(crate) fn record_phase(&mut self, metrics: Metrics, points: &[Point]) {
        // Keep real measurements in time order, even during a steering
        // correction. Always include both sides of each phase transition.
        let phase = self.phases.len() as f64;
        let last = points.len() - 1;
        let steps = last.min(240);
        for i in 0..=steps {
            let p = points[i * last / steps.max(1)];
            self.trace
                .push([phase, p.u.clamp(0., 1.), p.sample.brake, p.sample.throttle]);
            if let Some(acc) = &mut self.acc {
                acc.wheel.push(p.sample.wheel);
            }
        }
        self.phases.push(metrics);
    }

    pub fn finish(&mut self, issue: Option<Issue>) {
        self.issues.extend(issue);
        for m in &self.phases {
            self.issues.extend(&m.issues)
        }
        if self.reaction.is_some_and(|t| t > 0.25) {
            self.issues.insert(Issue::Reaction);
        }
        let n = self.phases.len().max(1) as f64;
        self.accuracy = self.phases.iter().map(|m| m.accuracy).sum::<f64>() / n;
        if let Some(acc) = &mut self.acc {
            if self.phases.iter().any(|m| m.acc.is_some()) {
                self.accuracy = acc.score(&self.phases);
            }
            if !self.completed() {
                self.accuracy = 0.;
            }
        }
        let t = self.phases.iter().map(|m| m.seconds).sum::<f64>();
        self.mae = self.phases.iter().map(|m| m.seconds * m.mae).sum::<f64>() / t.max(1e-9);
        self.passed = !self.phases.is_empty()
            && self.issues.iter().all(|i| {
                matches!(
                    i,
                    Issue::EarlyRelease
                        | Issue::LateRelease
                        | Issue::EarlyThrottle
                        | Issue::LateThrottle
                        | Issue::ExcessiveThrottle
                        | Issue::BrakeDump
                        | Issue::Reapply
                        | Issue::FastRelease
                        | Issue::SlowRelease
                )
            });
    }
}

#[derive(Default, Serialize, Deserialize, Clone, Debug)]
pub struct Summary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acc: Option<AccSummary>,
    pub attempts: u32,
    pub completed: u32,
    pub passed: u32,
    pub best: f64,
    pub mean: f64,
    pub mae: f64,
    pub deviation: Option<f64>,
    pub issues: BTreeMap<Issue, u32>,
    pub last: Option<Attempt>,
    pub best_attempt: Option<Attempt>,
    #[serde(default)]
    pub streak: u32,
    #[serde(default)]
    pub top_streak: u32,
    #[serde(skip)]
    m2: f64,
    pub phase_means: Vec<f64>,
    #[serde(default)]
    pub phase_issues: Vec<BTreeMap<Issue, u32>>,
}
impl Summary {
    pub fn push(&mut self, attempt: Attempt) {
        if let Some(a) = &attempt.acc {
            self.acc
                .get_or_insert_with(Default::default)
                .add(a, &attempt, self.attempts);
        }
        self.attempts += 1;
        self.passed += u32::from(attempt.passed);
        self.streak = if attempt.passed { self.streak + 1 } else { 0 };
        self.top_streak = self.top_streak.max(self.streak);
        for issue in &attempt.issues {
            *self.issues.entry(*issue).or_default() += 1;
        }
        if attempt.completed() {
            self.completed += 1;
            let n = f64::from(self.completed);
            let rank = |a: &Attempt| (a.accuracy, a.passed, -a.mae);
            if self
                .best_attempt
                .as_ref()
                .is_none_or(|best| rank(&attempt) > rank(best))
            {
                self.best = attempt.accuracy;
                self.best_attempt = Some(attempt.clone());
            }
            let delta = attempt.accuracy - self.mean;
            self.mean += delta / n;
            self.m2 += delta * (attempt.accuracy - self.mean);
            if self.completed >= 5 {
                self.deviation = Some((self.m2 / (n - 1.)).sqrt())
            }
            self.mae += (attempt.mae - self.mae) / n;
            if attempt.acc.as_ref().is_some_and(|a| a.series == "race") {
                // A race alternates profiles with different numbers and kinds of phases.
                self.last = Some(attempt);
                return;
            }
            self.phase_means.resize(attempt.phases.len(), 0.);
            self.phase_issues
                .resize_with(attempt.phases.len(), BTreeMap::new);
            for (counts, phase) in self.phase_issues.iter_mut().zip(&attempt.phases) {
                for issue in &phase.issues {
                    *counts.entry(*issue).or_default() += 1;
                }
            }
            for (p, m) in self.phase_means.iter_mut().zip(&attempt.phases) {
                *p += (m.accuracy - *p) / n;
            }
        }
        self.last = Some(attempt);
    }
}
