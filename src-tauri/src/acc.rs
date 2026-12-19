//! Training targets for scored phases. All diagnostics use controller input, never inferred tyre forces.
use crate::{
    exercise::{Exercise, Phase, Technique},
    scoring::{Attempt, Issue, Metrics, Point},
    settings::Options,
};
use serde::{Deserialize, Serialize};

// Attack speed, peak/hold, release timing, release shape, steering coordination,
// final 15% of brake, throttle on unwind. None means not part of this exercise.
const WEIGHTS: [u8; 7] = [10, 10, 15, 20, 20, 10, 15];
type Scores = [Option<f64>; 7];

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct AccMetrics {
    pub scores: Scores,
    pub peak_input: f64,
    pub reached: Option<f64>,
    pub release_delta: Option<f64>,
    pub checkpoints: [Option<f64>; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccAttempt {
    pub profile: Exercise,
    pub angle: f64,
    pub side: i8,
    pub series: String,
    pub scores: Scores,
    pub release_reaction: Option<f64>,
    // Aligned with Attempt.trace, including duplicate points at phase boundaries.
    pub wheel: Vec<f64>,
}

impl AccAttempt {
    pub fn new(ex: &Exercise, o: &Options) -> Self {
        Self {
            profile: ex.clone(),
            angle: o.angle,
            side: o.side,
            series: o.mode.clone(),
            scores: [None; 7],
            release_reaction: None,
            wheel: Vec::new(),
        }
    }

    pub fn score(&mut self, phases: &[Metrics]) -> f64 {
        let mut total = 0.;
        let mut weight = 0.;
        for (i, w) in WEIGHTS.iter().enumerate() {
            let mut sum = 0.;
            let mut n = 0;
            for m in phases.iter().filter_map(|m| m.acc.as_ref()) {
                if let Some(value) = m.scores[i] {
                    sum += value;
                    n += 1;
                }
            }
            if n > 0 {
                let v = sum / f64::from(n);
                self.scores[i] = Some(v);
                total += v * f64::from(*w);
                weight += f64::from(*w);
            }
        }
        total / weight.max(1.)
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct AccSummary {
    pub worst: Option<f64>,
    pub series: Vec<Round>,
    pub scores: Scores,
    pub checkpoints: [Option<f64>; 3],
    #[serde(skip)]
    counts: [u32; 10],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Round {
    pub profile: String,
    pub side: i8,
    pub accuracy: f64,
    pub passed: bool,
    pub hold: Option<f64>,
    pub issue: Option<Issue>,
}

impl AccSummary {
    pub fn add(&mut self, a: &AccAttempt, attempt: &Attempt, index: u32) {
        let completed = attempt.completed();
        let score = if completed { attempt.accuracy } else { 0. };
        self.worst = Some(self.worst.map_or(score, |v| v.min(score)));
        if index < 15 && matches!(a.series.as_str(), "race" | "offset" | "blind" | "stability") {
            self.series.push(Round {
                profile: a.profile.name.clone(),
                side: a.side,
                accuracy: score,
                passed: attempt.passed,
                hold: a
                    .profile
                    .phases
                    .iter()
                    .find(|p| p.kind == Technique::Hold)
                    .map(|p| p.seconds),
                issue: attempt.issues.first().copied(),
            });
        }
        if !completed {
            return;
        }
        let checkpoints = attempt
            .phases
            .iter()
            .filter_map(|m| m.acc.as_ref())
            .find(|m| m.checkpoints.iter().any(Option::is_some))
            .map(|m| m.checkpoints)
            .unwrap_or_default();
        for (i, (mean, input)) in self
            .scores
            .iter_mut()
            .chain(&mut self.checkpoints)
            .zip(a.scores.iter().chain(&checkpoints))
            .enumerate()
        {
            if let Some(v) = input {
                self.counts[i] += 1;
                let avg = mean.get_or_insert(0.);
                *avg += (v - *avg) / f64::from(self.counts[i]);
            }
        }
    }
}

pub fn assess(m: &mut Metrics, phase: &Phase, trace: &[Point], o: &Options, noise: f64) {
    use Technique::*;
    let kind = phase.kind;
    let width = o.tolerance;
    let margin = width.max(3. * noise);
    let start = phase.target(0.);
    let end = phase.target(1.);
    let mut a = AccMetrics::default();
    let mut tail_duration = 0.;
    let mut tail_in = 0.;
    let mut last_time = 0.;
    let mut excess = 0.;
    let mut drop = 0.;
    let mut drift = 0.;
    let mut angle_error = 0.;
    let mut last_u = 0.;
    let mut peak_time = None;
    let mut early = None;
    let mut first_drop = None;
    let mut tail_miss = 0.;
    let mut last_value = start;
    let value = |i: usize| trace[i].sample.value(phase.pedal);
    for (i, p) in trace.iter().enumerate() {
        let dt = (p.t - last_time).max(0.);
        last_time = p.t;
        let y = value(i);
        // Reject one-sample peaks without introducing a time lag on a ramp.
        let l = value(i.saturating_sub(1));
        let r = value((i + 1).min(trace.len() - 1));
        let filtered = y.clamp(l.min(r), l.max(r));
        a.peak_input = a.peak_input.max(filtered);
        let target = phase.target(p.u);
        let err = filtered - target;
        if kind == Attack && filtered >= end - width - 1e-9 {
            peak_time.get_or_insert(p.t);
        }
        if kind == Hold {
            if err < -margin {
                early.get_or_insert(p.t);
            } else {
                early = None;
            }
        }
        if matches!(kind, Release | Micro | Trail) {
            let threshold = ((start - end) * 0.1).max(3. * noise);
            if start - filtered >= threshold {
                first_drop.get_or_insert(p.u);
            }
            if target <= 0.15 && target > 0. && end == 0. {
                tail_duration += dt;
                if err.abs() <= width + 1e-9 {
                    tail_in += dt;
                }
                if err < -margin && filtered < 0.02 {
                    tail_miss += dt;
                }
            }
        }
        if kind == Trail {
            for (j, u) in [0.25, 0.50, 0.75].into_iter().enumerate() {
                if p.u >= u && a.checkpoints[j].is_none() {
                    let t = ((u - last_u) / (p.u - last_u).max(1e-9)).clamp(0., 1.);
                    a.checkpoints[j] = Some(last_value + (filtered - last_value) * t);
                }
            }
            if p.u >= 0.25 && err > margin {
                excess += dt;
            } else {
                excess = 0.;
            }
            if excess >= 0.08 {
                m.issues.insert(Issue::ExcessiveBrake);
            }
        }
        if kind == Exit {
            if a.peak_input - filtered > margin.max(0.03) {
                drop += dt;
            } else {
                drop = 0.;
            }
            if drop >= 0.08 {
                m.issues.insert(Issue::ThrottleLift);
            }
        }
        if kind == Coast {
            if (p.sample.wheel - f64::from(o.side) * o.angle).abs() > 5. {
                drift += dt;
                angle_error += dt;
            } else {
                drift = 0.;
            }
            if drift >= 0.08 {
                m.issues.insert(Issue::LostAngle);
            }
        }
        last_u = p.u;
        last_value = filtered;
    }

    match kind {
        Attack => {
            a.reached = peak_time;
            let peak_error = (a.peak_input - end).abs();
            let peak = (1. - (peak_error - width).max(0.) / end).max(0.);
            let speed = if peak_time.is_none() {
                m.issues.insert(if a.peak_input < 0.9 * end {
                    Issue::UnderPress
                } else {
                    Issue::SlowPress
                });
                0.
            } else {
                m.time_in
            };
            a.scores[0] = Some(speed);
            a.scores[1] = Some(peak);
            if a.peak_input > end + margin {
                m.issues.insert(Issue::ExcessiveBrake);
            }
            if a.peak_input >= end - width
                && a.peak_input <= end + margin
                && m.time_in < 0.8
                && phase.peak_attack
            {
                m.issues.insert(Issue::SlowPress);
            }
            m.accuracy = (speed + peak) / 2.;
        }
        Hold => {
            a.scores[1] = Some(m.time_in);
            if let Some(t) = early.filter(|&t| m.seconds - t >= 0.08) {
                a.release_delta = Some(t - m.seconds);
                a.scores[2] = Some((1. - (m.seconds - t) / 0.25).max(0.));
            }
            if start > 0. && a.peak_input < start - margin {
                m.issues.insert(Issue::UnderPress);
            }
            if a.peak_input > start + margin {
                m.issues.insert(Issue::ExcessiveBrake);
            }
        }
        Release | Micro | Trail => {
            if (start - end) * 0.1 > 3. * noise && (end > 0. || (start - end) * 0.1 > margin) {
                let goal = phase.crossing(0.1).unwrap_or(0.);
                let delta = (first_drop.unwrap_or(1.) - goal) * m.expected;
                a.release_delta = Some(delta);
                a.scores[2] = Some((1. - (delta.abs() - 0.04).max(0.) / 0.21).max(0.));
            }
            a.scores[3] = Some(m.time_in);
            if let Some(angle_in) = m.angle_in {
                let on_time = (0.8..=1.2).contains(&(m.seconds / m.expected));
                a.scores[4] = Some(if on_time { angle_in } else { angle_in * 0.5 });
            }
            if tail_duration > 0. {
                a.scores[5] = Some(tail_in / tail_duration);
                if tail_miss > 0.04 {
                    m.issues.insert(Issue::AbruptTail);
                }
            }
        }
        Coast => {
            m.accuracy = m
                .time_in
                .min((1. - angle_error / m.seconds.max(1e-9)).max(0.));
            a.scores[4] = Some(m.accuracy);
        }
        Exit => {
            a.scores[6] = Some(
                if m.issues.contains(&Issue::ThrottleLift)
                    || m.issues.contains(&Issue::TooFast)
                    || m.issues.contains(&Issue::TooSlow)
                {
                    m.accuracy * 0.75
                } else {
                    m.accuracy
                },
            );
        }
        Standard => unreachable!(),
    }
    m.acc = Some(a);
}
