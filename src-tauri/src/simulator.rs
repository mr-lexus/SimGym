//! Shared, versioned training targets. Pedal calibration is independent of the exercise.
use crate::exercise::{self, Exercise, Pedal, Phase, Technique};
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Debug, Serialize, serde::Deserialize)]
pub struct SimulatorProfile {
    pub id: String,
    game: String,
    name: String,
    pub version: u32,
    pub peak: f64,
    release: f64,
    throttle: f64,
    // Only archived steering exercises use this release point.
    #[serde(skip_serializing)]
    straight: Option<f64>,
    tip: String,
    evidence: String,
    source: String,
    pub url: Option<String>,
    checked: String,
}
pub static PROFILES: LazyLock<Vec<SimulatorProfile>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../resources/simulators.json")).expect("simulator profiles")
});
static TEMPLATES: LazyLock<Vec<Exercise>> = LazyLock::new(exercise::templates);

pub fn profile(id: &str) -> Result<&'static SimulatorProfile, String> {
    PROFILES
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("unknownSim|{id}"))
}

fn reference(ex: &Exercise) -> &'static SimulatorProfile {
    profile(if ex.acc() { "acc-gt3" } else { "universal" }).expect("reference profile")
}
pub fn native_catalog() -> Vec<Exercise> {
    TEMPLATES.iter().map(|ex| reference(ex).adapt(ex)).collect()
}
pub fn catalog(id: &str) -> Result<Vec<Exercise>, String> {
    let sim = profile(id)?;
    Ok(TEMPLATES.iter().map(|ex| sim.adapt(ex)).collect())
}

// Keep the full set of templates for archived traces. Live sessions must
// reject steering exercises even if requested by a stale frontend.
pub fn is_pedal(id: &str) -> bool {
    TEMPLATES.iter().any(|ex| ex.id == id && !ex.steering())
}
pub fn pedal_catalog(id: &str) -> Result<Vec<Exercise>, String> {
    let sim = profile(id)?;
    Ok(TEMPLATES
        .iter()
        .filter(|ex| !ex.steering())
        .map(|ex| sim.adapt(ex))
        .collect())
}
pub fn pedal_exercise(id: &str, variant: &str) -> Result<Exercise, String> {
    if !is_pedal(variant) {
        return Err("pedalsOnly".into());
    }
    exercise(id, variant)
}

pub fn exercise(id: &str, variant: &str) -> Result<Exercise, String> {
    let sim = profile(id)?;
    let template = TEMPLATES
        .iter()
        .find(|v| v.id == variant)
        .ok_or("missingExercise")?;
    Ok(sim.adapt(template))
}

fn percent(value: f64) -> String {
    format!("{}%", ((value + f64::EPSILON) * 1000.).round() / 10.).replace('.', ",")
}

// Resample between, and keep, every original knot. A two-point ramp also needs
// intermediate points for a different exponent to have an effect.
fn reshape(phase: &mut Phase, exponent: f64, start: f64, end: f64) {
    let a = phase.target(0.);
    let b = phase.target(1.);
    let mut out = Vec::new();
    for pair in phase.curve.windows(2) {
        let u = pair[0][0];
        let span = pair[1][0] - u;
        let steps = if exponent == 1. || a == b {
            1
        } else {
            (span * 32.).ceil() as usize
        };
        for n in 0..steps {
            let t = u + span * n as f64 / steps as f64;
            let y = if a == b || (n == 0 && u == 0.) {
                start
            } else if a > b {
                end + (start - end)
                    * ((phase.target(t) - b) / (a - b))
                        .clamp(0., 1.)
                        .powf(exponent)
            } else {
                start
                    + (end - start)
                        * ((phase.target(t) - a) / (b - a))
                            .clamp(0., 1.)
                            .powf(exponent)
            };
            out.push([t, y.clamp(0., 1.)]);
        }
    }
    out.push([1., end]);
    phase.curve = out;
}

impl SimulatorProfile {
    // {b35} scales a brake level. {p2@0.3} reads the actual reshaped
    // target at 30% progress through the third phase.
    fn label(
        &self,
        input: &str,
        phases: &[Phase],
        values: &mut std::collections::BTreeMap<String, f64>,
    ) -> String {
        let mut label = String::new();
        let mut rest = input;
        while let Some((before, token)) = rest.split_once('{') {
            label.push_str(before);
            let (field, after) = token.split_once('}').expect("target label");
            let value = if let Some(level) = field.strip_prefix('b') {
                level.parse::<f64>().expect("brake percentage") * self.peak / 10000.
            } else {
                let (index, u) = field
                    .strip_prefix('p')
                    .and_then(|s| s.split_once('@'))
                    .expect("phase target");
                phases[index.parse::<usize>().expect("phase number")]
                    .target(u.parse().expect("phase progress"))
            };
            values.insert(field.to_owned(), value);
            label.push_str(&percent(value));
            rest = after;
        }
        label.push_str(rest);
        label
    }

    fn adapt(&self, template: &Exercise) -> Exercise {
        let base = reference(template);
        let mut ex = template.clone();
        let ratio = self.peak / base.peak;
        let corner = matches!(ex.group.as_str(), "corner" | "accCorner");
        let mut carried = None;
        for phase in &mut ex.phases {
            let a = phase.target(0.);
            let b = phase.target(1.);
            phase.peak_attack = phase.kind == Technique::Attack && b == 1.;
            let brake = phase.pedal == Pedal::Brake;
            let scale = if brake { ratio } else { 1. };
            let start = carried.take().unwrap_or(a * scale);
            let end = b * scale;
            if phase.turning() {
                phase.kind = if brake {
                    Technique::Trail
                } else {
                    Technique::Exit
                };
            } else if corner && phase.kind == Technique::Standard {
                phase.kind = if a < b {
                    Technique::Attack
                } else if a > b {
                    Technique::Release
                } else {
                    Technique::Hold
                };
            }
            if corner
                && phase.kind == Technique::Hold
                && let Some(level) = self.straight
                && level / 100. < start
            {
                phase.name = "Сброс на прямой".into();
                phase.kind = Technique::Release;
                phase.curve = vec![[0., start], [1., level / 100.]];
                carried = Some(level / 100.);
                continue;
            }
            let exponent = if brake && a > b {
                self.release / base.release
            } else if !brake && b > a {
                self.throttle / base.throttle
            } else {
                1.
            };
            if start != a * scale || exponent != 1. {
                reshape(phase, exponent, start, end);
            } else if scale != 1. {
                for point in &mut phase.curve {
                    point[1] *= scale;
                }
            }
        }
        ex.name = self.label(&template.name, &ex.phases, &mut ex.label_values);
        ex.hint = self.label(&template.hint, &ex.phases, &mut ex.label_values);
        for i in 0..ex.phases.len() {
            ex.phases[i].name = self.label(&ex.phases[i].name, &ex.phases, &mut ex.label_values);
        }
        ex
    }
}
