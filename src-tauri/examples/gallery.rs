//! Deterministic demo session for the website screenshots. No devices or user files.
use serde_json::json;
use simgym::{
    exercise::{Pedal, Sample},
    settings::Options,
    simulator::{PROFILES, pedal_catalog, pedal_exercise},
    training::{Stage, Training},
};

fn main() {
    let options = Options {
        profile: "switch-clean".into(),
        mode: "stability".into(),
        sound: false,
        ..Options::default()
    };
    let exercise = pedal_exercise(&options.simulator_id, &options.profile).unwrap();
    let mut run = Training::new(exercise, options, 0., 0.);
    for tick in 0..16_000 {
        let f = run.frame();
        let mut sample = Sample::default();
        match f.stage {
            Stage::Results => break,
            Stage::Armed => sample.brake = 0.022,
            Stage::Active => {
                let phase = &run.exercise.phases[f.phase];
                let u = (f.progress + 0.004 / phase.seconds).min(1.);
                let offset = (u * 16. + f64::from(f.attempts)).sin() * 0.012;
                let drift = (u * std::f64::consts::PI).sin()
                    * (0.02 + 0.033 * (f64::from(f.attempts) * 2. + f.phase as f64).cos());
                let value = (phase.target(u) + offset + drift).clamp(0., 1.);
                match phase.pedal {
                    Pedal::Brake => sample.brake = value,
                    Pedal::Throttle => sample.throttle = value,
                }
            }
            _ => {}
        }
        run.tick(f64::from(tick) / 250., sample);
    }
    assert_eq!(run.summary.completed, 10);
    let mut catalogs = serde_json::Map::new();
    for id in ["universal", "acc-gt3", "iracing-gt3"] {
        catalogs.insert(id.into(), json!(pedal_catalog(id).unwrap()));
    }
    let data = json!({
        "profiles": *PROFILES, "catalogs": catalogs, "options": run.options,
        "frame": run.frame(), "summary": run.summary
    });
    println!("{data}");
}
