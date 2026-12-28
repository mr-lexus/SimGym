use crate::settings::Options;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pedal {
    Brake,
    Throttle,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub brake: f64,
    pub throttle: f64,
    pub wheel: f64,
}
impl Sample {
    pub fn value(self, pedal: Pedal) -> f64 {
        match pedal {
            Pedal::Brake => self.brake,
            Pedal::Throttle => self.throttle,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Technique {
    #[default]
    Standard,
    Attack,
    Hold,
    Release,
    Micro,
    Trail,
    Coast,
    Exit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Phase {
    #[serde(default)]
    pub peak_attack: bool,
    #[serde(default)]
    pub kind: Technique,
    pub name: String,
    pub pedal: Pedal,
    pub seconds: f64,
    pub curve: Vec<[f64; 2]>,
    // Direction-independent fractions of the selected turn angle.
    pub angles: Option<[f64; 2]>,
}
impl Phase {
    pub fn duration(&self, options: &Options) -> f64 {
        self.seconds / options.tempo
    }
    pub fn progress(&self, elapsed: f64, angle: f64, options: &Options) -> f64 {
        match self.angles {
            Some([a, b]) if a != b => {
                (angle * f64::from(options.side) / options.angle - a) / (b - a)
            }
            _ => elapsed / self.duration(options),
        }
    }
    pub fn turning(&self) -> bool {
        self.angles.is_some_and(|[a, b]| a != b)
    }
    pub fn target(&self, x: f64) -> f64 {
        let x = x.clamp(0., 1.);
        let i = self.curve.partition_point(|p| p[0] < x).max(1);
        let [a, p] = self.curve[i - 1];
        let [b, q] = self.curve[i];
        if x == b {
            return q;
        }
        p + (q - p) * (x - a) / (b - a)
    }
    pub fn crossing(&self, fraction: f64) -> Option<f64> {
        let start = self.target(0.);
        let span = self.target(1.) - start;
        if span.abs() < 1e-6 {
            return None;
        }
        let at = start + span * fraction;
        self.curve.windows(2).find_map(|pair| {
            let [[a, p], [b, q]] = [pair[0], pair[1]];
            if p == q || at < p.min(q) || at > p.max(q) {
                return None;
            }
            Some(a + (b - a) * (at - p) / (q - p))
        })
    }
    pub fn validate(&self) -> bool {
        self.seconds.is_finite()
            && self.seconds > 0.
            && self.curve.len() >= 2
            && self.curve[0][0] == 0.
            && self.curve.last().unwrap()[0] == 1.
            && self.curve.iter().flatten().all(|x| (0.0..=1.).contains(x))
            && self.curve.windows(2).all(|p| p[0][0] < p[1][0])
            && self.angles.is_none_or(|[a, b]| {
                (a != b || self.kind == Technique::Coast)
                    && (0.0..=1.).contains(&a)
                    && (0.0..=1.).contains(&b)
            })
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Exercise {
    // Keep the exact targets used in labels with the attempt, including phase drills.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub label_values: std::collections::BTreeMap<String, f64>,
    pub recommended_angle: Option<f64>,
    pub id: String,
    pub group: String,
    pub name: String,
    pub level: u8,
    pub hint: String,
    pub precision: f64,
    pub phases: Vec<Phase>,
}
impl Exercise {
    pub fn rolling(&self) -> bool {
        self.group == "rollingStart"
    }

    pub fn acc(&self) -> bool {
        self.group.starts_with("acc")
    }

    pub fn for_options(&self, options: &Options) -> Result<Self, String> {
        if self.rolling() && (options.mode != "free" || options.rolling.is_none()) {
            return Err("invalidRolling".into());
        }
        let mut exercise = self.clone();
        let valid = match options.mode.as_str() {
            "race" => {
                self.id == "acc-hairpin"
                    && options.angle == 135.
                    && options.alternate
                    && options.auto_repeat
            }
            "offset" => self.id == "acc-hold-medium" && options.tempo == 1.,
            "blind" => {
                self.phases.len() == 1
                    && self.phases[0].turning()
                    && self.phases[0].pedal == Pedal::Brake
            }
            _ => true,
        };
        if !valid {
            return Err("invalidSeries".into());
        }
        match (options.mode.as_str(), options.phase) {
            ("drill", Some(i)) if i < self.phases.len() => {
                exercise.phases = vec![exercise.phases.swap_remove(i)];
            }
            ("drill", _) => return Err("selectPhase".into()),
            (_, Some(_)) => return Err("drillsOnly".into()),
            _ => {}
        }
        Ok(exercise)
    }

    pub fn steering(&self) -> bool {
        self.phases.iter().any(|p| p.angles.is_some())
    }
    pub fn needs(&self, p: Pedal) -> bool {
        // A transition drill still checks the other pedal when practising one phase.
        self.id == "rolling-brake"
            || self.group == "switch"
            || self.group == "accCorner"
            || self.phases.iter().any(|x| x.pedal == p)
    }
    pub fn sample(
        &self,
        [brake, throttle, wheel]: [Option<f64>; 3],
        rotation: f64,
        angle: f64,
    ) -> Result<Sample, String> {
        if self.needs(Pedal::Brake) && brake.is_none() {
            return Err("needBrake".into());
        }
        if self.needs(Pedal::Throttle) && throttle.is_none() {
            return Err("needThrottle".into());
        }
        if self.steering() && wheel.is_none() {
            return Err("needWheel".into());
        }
        if self.steering() && angle > rotation / 2. {
            return Err("invalidAngle".into());
        }
        Ok(Sample {
            brake: brake.unwrap_or_default(),
            throttle: throttle.unwrap_or_default(),
            wheel: wheel.unwrap_or_default(),
        })
    }
}

pub(crate) fn templates() -> Vec<Exercise> {
    let mut list: Vec<Exercise> = serde_json::from_str(include_str!("../resources/exercises.json"))
        .expect("exercise definitions");
    list.extend(
        serde_json::from_str::<Vec<Exercise>>(include_str!("../resources/acc.json"))
            .expect("ACC GT3 definitions"),
    );
    assert!(
        list.iter()
            .all(|p| !p.phases.is_empty() && p.phases.iter().all(Phase::validate))
    );
    list
}

/// Original targets used by 0.3 sessions and regression tests.
pub fn catalog() -> Vec<Exercise> {
    crate::simulator::native_catalog()
}
