//! The car model is versioned independently of the pedal-curve profiles.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Debug, Deserialize)]
pub struct Car {
    pub id: String,
    pub profile: String,
    pub name: String,
    pub mass_kg: f64,
    pub power_kw: f64,
    pub turbo: bool,
    pub rpm: Option<f64>,
    pub rpm_limit: Option<f64>,
    pub url: String,
}

pub static CARS: LazyLock<Vec<Car>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../resources/rolling-cars.json")).expect("rolling cars")
});

pub fn car(id: &str) -> Option<&'static Car> {
    CARS.iter().find(|c| c.id == id)
}

#[derive(Deserialize)]
struct Presets {
    model_version: u32,
    approach: f64,
    sprint: f64,
    profiles: BTreeMap<String, Conditions>,
}

#[derive(Deserialize)]
struct Conditions {
    speed: f64,
    tolerance: f64,
    rule: SpeedRule,
    hold_min: f64,
    hold_max: f64,
}

static PRESETS: LazyLock<Presets> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../resources/rolling-presets.json"))
        .expect("rolling presets")
});

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SpeedRule {
    Average,
    Strict,
    Band,
}

// Version 1 stored a boolean in both settings and archived sessions.
fn read_rule<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SpeedRule, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Current(SpeedRule),
        Legacy(bool),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Current(rule) => rule,
        Stored::Legacy(true) => SpeedRule::Strict,
        Stored::Legacy(false) => SpeedRule::Band,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RollingOptions {
    pub car_id: String,
    pub model_version: u32,
    pub speed: f64,
    pub tolerance: f64,
    #[serde(alias = "strict", deserialize_with = "read_rule")]
    pub rule: SpeedRule,
    #[serde(default)]
    pub approach: f64,
    pub hold_min: f64,
    pub hold_max: f64,
    pub sprint: f64,
}

impl RollingOptions {
    pub fn for_car(car: &Car) -> Self {
        let rule = &PRESETS.profiles[&car.profile];
        Self {
            car_id: car.id.clone(),
            model_version: PRESETS.model_version,
            speed: rule.speed,
            tolerance: rule.tolerance,
            rule: rule.rule,
            approach: PRESETS.approach,
            hold_min: rule.hold_min,
            hold_max: rule.hold_max,
            sprint: PRESETS.sprint,
        }
    }

    pub fn use_current_model(&mut self) {
        if self.model_version == 1 {
            self.approach = PRESETS.approach;
            if let Some(model) = car(&self.car_id) {
                let preset = &PRESETS.profiles[&model.profile];
                if preset.rule == SpeedRule::Average && self.rule == SpeedRule::Strict {
                    self.rule = preset.rule;
                    if self.tolerance == 2. {
                        self.tolerance = preset.tolerance;
                    }
                }
            }
        }
        self.model_version = PRESETS.model_version;
    }

    pub fn validate(&self, simulator: &str) -> Result<(), String> {
        if self.model_version != PRESETS.model_version
            || !car(&self.car_id)
                .is_some_and(|c| simulator == "universal" || simulator == c.profile)
            || !(30.0..=160.).contains(&self.speed)
            || !(0.5..=20.).contains(&self.tolerance)
            || !(0.0..=60.).contains(&self.approach)
            || !(1.0..=30.).contains(&self.hold_min)
            || !(self.hold_min..=30.).contains(&self.hold_max)
            || !(1.0..=10.).contains(&self.sprint)
        {
            return Err("invalidRolling".into());
        }
        Ok(())
    }
}
