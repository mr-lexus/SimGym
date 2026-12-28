use crate::{
    exercise::{Exercise, Pedal},
    input::Reading,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Binding {
    pub id: String,
    pub slot: usize,
    pub min: f64,
    pub max: f64,
    pub center: f64,
    pub invert: bool,
    pub low: f64,
    pub high: f64,
    pub tau: f64,
    pub noise: f64,
}

impl Binding {
    pub fn validate(&self, wheel: bool) -> Result<(), String> {
        if self.id.is_empty()
            || self.slot >= 8
            || ![self.min, self.max, self.center]
                .iter()
                .all(|v| v.is_finite() && *v >= i32::MIN as f64 && *v <= i32::MAX as f64)
            || self.max - self.min < 10.0
            || !(0.0..=0.25).contains(&self.low)
            || !(0.0..=0.25).contains(&self.high)
            || !(0.0..=25.).contains(&self.tau)
            || !(0.0..=0.05).contains(&self.noise)
            || wheel && (self.center - self.min < 5. || self.max - self.center < 5.)
        {
            return Err("invalidAxis".into());
        }
        Ok(())
    }
    pub fn normalize(&self, raw: f64, wheel: bool) -> f64 {
        let scale = |x: f64| ((x - self.low) / (1. - self.low - self.high)).clamp(0., 1.);
        if wheel {
            let v = if raw < self.center {
                -(self.center - raw) / (self.center - self.min)
            } else {
                (raw - self.center) / (self.max - self.center)
            };
            scale(v.abs()) * v.signum() * if self.invert { -1. } else { 1. }
        } else {
            let ratio = (raw - self.min) / (self.max - self.min);
            scale(if self.invert { 1. - ratio } else { ratio })
        }
    }
    pub fn read(&self, data: &[Reading], wheel: bool) -> Option<f64> {
        let d = data.iter().find(|r| r.valid && r.id == self.id)?;
        Some(self.normalize(f64::from(d.axis(self.slot)?), wheel))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Button {
    pub id: String,
    pub code: usize,
}
impl Button {
    pub fn down(&self, data: &[Reading]) -> bool {
        data.iter()
            .any(|r| r.id == self.id && r.valid && r.down.contains(&self.code))
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rig {
    pub name: String,
    pub combined_pedals: bool,
    pub wheel: Option<Binding>,
    pub brake: Option<Binding>,
    pub throttle: Option<Binding>,
    pub rotation: f64,
    pub hz: u32,
    #[serde(default)]
    pub force: u8,
    #[serde(default)]
    pub damper: u8,
    // Older profiles were tested with the driver's Spring condition only.
    #[serde(default)]
    pub motor: bool,
    pub buttons: BTreeMap<String, Button>,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            name: "SimGym".into(),
            combined_pedals: false,
            wheel: None,
            brake: None,
            throttle: None,
            rotation: 900.,
            hz: 250,
            force: 0,
            damper: 0,
            motor: false,
            buttons: BTreeMap::new(),
        }
    }
}
impl Rig {
    pub fn valid_feedback(spring: u8, damper: u8) -> bool {
        damper <= 3 && (damper == 0 || spring > 0) && spring <= 10 - damper
    }

    pub fn pedal_noise(&self, ex: &Exercise) -> f64 {
        [
            (Pedal::Brake, &self.brake),
            (Pedal::Throttle, &self.throttle),
        ]
        .into_iter()
        .filter(|(p, _)| ex.needs(*p))
        .filter_map(|(_, b)| b.as_ref().map(|b| b.noise))
        .fold(0., f64::max)
    }
    pub fn check_exercise(&self, ex: &Exercise) -> Result<(), String> {
        if self.combined_pedals && ex.needs(Pedal::Brake) && ex.needs(Pedal::Throttle) {
            return Err("independentRequired".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 40
            || !matches!(self.hz, 250 | 500 | 1000)
            || !Self::valid_feedback(self.force, self.damper)
            || self.motor && self.force == 0
            || self.force > 0 && self.wheel.is_none()
            || !(90.0..=2520.).contains(&self.rotation)
        {
            return Err("invalidHardware".into());
        }
        if self.combined_pedals {
            let (Some(a), Some(b)) = (&self.brake, &self.throttle) else {
                return Err("invalidCombined".into());
            };
            // Both halves start at the same neutral position and run in opposite directions.
            if a.id != b.id
                || a.slot != b.slot
                || a.min == a.max
                || b.min == b.max
                || a.invert == b.invert
                || (if a.invert {
                    a.max != b.min
                } else {
                    a.min != b.max
                })
            {
                return Err("invalidCombined".into());
            }
        }
        if let Some(wheel) = &self.wheel {
            wheel.validate(true)?;
        }
        for b in [&self.brake, &self.throttle].into_iter().flatten() {
            b.validate(false)?;
            if self
                .wheel
                .as_ref()
                .is_some_and(|w| w.id == b.id && w.slot == b.slot)
            {
                return Err("duplicateAxis".into());
            }
        }
        if !self.combined_pedals
            && let (Some(a), Some(b)) = (&self.brake, &self.throttle)
            && a.id == b.id
            && a.slot == b.slot
        {
            return Err("duplicateAxis".into());
        }
        let mut buttons = Vec::new();
        for (name, b) in &self.buttons {
            if !matches!(
                name.as_str(),
                "start"
                    | "pause"
                    | "repeat"
                    | "next"
                    | "stop"
                    | "up"
                    | "down"
                    | "left"
                    | "right"
                    | "back"
            ) || b.code >= 144
                || b.id.is_empty()
                || buttons.contains(&b)
            {
                return Err("invalidButtons".into());
            }
            buttons.push(b);
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct Filters {
    values: [Option<f64>; 3],
}
impl Filters {
    pub fn update(&mut self, rig: &Rig, data: &[Reading], dt: f64) -> [Option<f64>; 3] {
        for (i, binding) in [&rig.brake, &rig.throttle, &rig.wheel].iter().enumerate() {
            self.values[i] = binding.as_ref().and_then(|b| {
                let x = b.read(data, i == 2)?;
                Some(match self.values[i] {
                    Some(y) if b.tau > 0. && dt > 0. && dt <= 0.05 => {
                        y + (1. - (-dt * 1000. / b.tau).exp()) * (x - y)
                    }
                    _ => x,
                })
            });
        }
        [
            self.values[0],
            self.values[1],
            self.values[2].map(|v| v * rig.rotation * 0.5),
        ]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolling: Option<crate::rolling_config::RollingOptions>,
    #[serde(default)]
    pub simulator_id: String,
    #[serde(default)]
    pub profile_version: u32,
    pub profile: String,
    pub side: i8,
    pub tempo: f64,
    pub tolerance: f64,
    pub signal: bool,
    pub angle: f64,
    pub mode: String,
    pub phase: Option<usize>,
    pub auto_repeat: bool,
    pub delay: u8,
    pub hints: String,
    pub sound: bool,
    pub alternate: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            rolling: None,
            simulator_id: "universal".into(),
            profile_version: 1,
            profile: "brake-linear".into(),
            side: 1,
            tempo: 1.,
            tolerance: 0.04,
            signal: false,
            angle: 90.,
            mode: "free".into(),
            phase: None,
            auto_repeat: true,
            delay: 0,
            hints: "full".into(),
            sound: true,
            alternate: false,
        }
    }
}
impl Options {
    // Historical rows lack simulator and version. Keep their version zero
    // to avoid merging their records with newly scored attempts.
    pub fn identify_legacy(&mut self) {
        if self.simulator_id.is_empty() {
            self.simulator_id = if self.profile.starts_with("acc-") {
                "acc-gt3"
            } else {
                "universal"
            }
            .into();
        }
    }
    pub fn use_current_profile(&mut self) -> Result<(), String> {
        self.identify_legacy();
        self.profile_version = crate::simulator::profile(&self.simulator_id)?.version;
        if let Some(rolling) = &mut self.rolling {
            rolling.use_current_model();
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        if let Some(rolling) = &self.rolling {
            rolling.validate(&self.simulator_id)?;
        }
        let legacy = self.simulator_id.is_empty() && self.profile_version == 0;
        if !legacy && self.profile_version != crate::simulator::profile(&self.simulator_id)?.version
        {
            return Err("wrongVersion".into());
        }
        if !matches!(self.side, -1 | 1)
            || !(0.25..=2.).contains(&self.tempo)
            || !(0.005..=0.1).contains(&self.tolerance)
            || !(15.0..=360.).contains(&self.angle)
            || self.delay > 3
            || !matches!(
                self.mode.as_str(),
                "free" | "stability" | "memory" | "warmup" | "drill" | "race" | "blind" | "offset"
            )
            || !matches!(self.hints.as_str(), "full" | "brief" | "hidden")
        {
            return Err("invalidExercise".into());
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, skip_serializing)]
    pub other_options: Option<Options>,
    #[serde(default)]
    pub simulator_options: BTreeMap<String, Options>,
    pub version: u32,
    pub active: usize,
    pub rigs: Vec<Rig>,
    pub options: Options,
    #[serde(default)]
    pub favorites: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            other_options: None,
            simulator_options: BTreeMap::new(),
            version: 1,
            active: 0,
            rigs: vec![Rig::default()],
            options: Options::default(),
            favorites: Vec::new(),
        }
    }
}
impl Settings {
    pub fn prepare_pedal_catalog(&mut self) {
        for rig in &mut self.rigs {
            rig.wheel = None;
            rig.force = 0;
            rig.damper = 0;
            rig.motor = false;
        }
        for options in std::iter::once(&mut self.options).chain(self.simulator_options.values_mut())
        {
            if !crate::simulator::is_pedal(&options.profile) {
                let previous =
                    crate::simulator::exercise(&options.simulator_id, &options.profile).ok();
                let fallback = match previous.as_ref().map(|ex| ex.group.as_str()) {
                    Some("accExit" | "throttle") => "gas-open",
                    Some("accTrail" | "trail") => "timed-double",
                    Some("accCorner" | "corner") => "switch-clean",
                    _ => "brake-linear",
                };
                options.profile = fallback.into();
                if let Ok(ex) = crate::simulator::pedal_exercise(&options.simulator_id, fallback) {
                    options.tolerance = ex.precision;
                }
                options.phase = None;
                if !matches!(options.mode.as_str(), "memory" | "stability") {
                    options.mode = "free".into();
                }
            }
            if matches!(options.mode.as_str(), "race" | "blind") {
                options.mode = "free".into();
                options.phase = None;
            }
            options.alternate = false;
            options.side = 1;
        }
        self.favorites.retain(|id| crate::simulator::is_pedal(id));
    }

    pub fn rig(&self) -> &Rig {
        &self.rigs[self.active]
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.active >= self.rigs.len() || self.rigs.len() > 32 {
            return Err("invalidSettings".into());
        }
        for rig in &self.rigs {
            rig.validate()?
        }
        for (id, o) in &self.simulator_options {
            if *id != o.simulator_id {
                return Err("wrongProfile".into());
            }
            o.validate()?;
        }
        self.options.validate()
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut settings: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        settings.options.use_current_profile()?;
        if let Some(mut old) = settings.other_options.take() {
            old.use_current_profile()?;
            settings
                .simulator_options
                .entry(old.simulator_id.clone())
                .or_insert(old);
        }
        for o in settings.simulator_options.values_mut() {
            o.use_current_profile()?;
        }
        settings.validate()?;
        Ok(settings)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let temp = path.with_extension("tmp");
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?
            }
            let mut file = fs::File::create(&temp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            if path.exists() {
                let ext = if Self::load(path).is_ok() {
                    "bak"
                } else {
                    "invalid"
                };
                fs::copy(path, path.with_extension(ext))?;
            }
            fs::rename(&temp, path)
        };
        write().map_err(|e| format!("saveSettings|{e}"))
    }
}
