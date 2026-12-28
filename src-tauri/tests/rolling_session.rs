use simgym::{
    exercise::{Pedal, Sample},
    rolling_config::{CARS, RollingOptions, SpeedRule, car},
    scoring::Issue,
    settings::{Options, Rig, Settings},
    simulator::{PROFILES, pedal_exercise},
    training::{Stage, Training},
};
use std::collections::BTreeSet;

fn setup(sim: &str, two: bool) -> Options {
    let model = CARS
        .iter()
        .find(|c| c.profile == sim)
        .unwrap_or_else(|| car("acc-gt4-porsche-718").unwrap());
    let mut rule = RollingOptions::for_car(model);
    // Exercise the short preparation path independently of the preset lead-in.
    rule.approach = 0.;
    if rule.rule == SpeedRule::Average {
        rule.rule = SpeedRule::Strict;
        rule.tolerance = 2.;
    }
    rule.hold_min = 1.;
    rule.hold_max = 1.;
    let mut o = Options {
        simulator_id: sim.into(),
        profile: if two { "rolling-brake" } else { "rolling-gas" }.into(),
        rolling: Some(rule),
        ..Default::default()
    };
    o.use_current_profile().unwrap();
    o.validate().unwrap();
    o
}

fn start(o: Options) -> (Training, Sample) {
    let ex = pedal_exercise(&o.simulator_id, &o.profile)
        .unwrap()
        .for_options(&o)
        .unwrap();
    let two = ex.needs(Pedal::Brake);
    let session = Training::new(ex, o, 0.002, 0.);
    let target = session.frame().rolling.unwrap().target_pedal;
    let sample = Sample {
        throttle: if two { 1. } else { target },
        brake: if two { target } else { 0. },
        wheel: 0.,
    };
    (session, sample)
}

#[test]
fn catalog_and_rules_are_valid_and_scoped_to_the_originating_game() {
    let mut ids = BTreeSet::new();
    for sim in PROFILES.iter().filter(|s| s.id != "universal") {
        assert!(CARS.iter().any(|c| c.profile == sim.id), "{}", sim.id);
    }
    for model in CARS.iter() {
        assert!(ids.insert(&model.id) && model.id.starts_with(&model.profile));
        assert!(PROFILES.iter().any(|s| s.id == model.profile));
        assert!(!model.name.is_empty() && model.url.starts_with("https://"));
        assert!(model.mass_kg > 0. && model.power_kw > 0.);
        assert!(model.rpm.is_none_or(|rpm| rpm > 0.));
        assert!(
            model
                .rpm_limit
                .is_none_or(|limit| limit > 0. && limit >= model.rpm.unwrap_or(0.))
        );
        let rule = RollingOptions::for_car(model);
        assert_eq!(rule.sprint, 3.);
        for sim in PROFILES.iter() {
            assert_eq!(
                rule.validate(&sim.id).is_ok(),
                sim.id == "universal" || sim.id == model.profile
            );
        }
    }
}

#[test]
fn invalid_options_cannot_start_a_session() {
    let mut o = setup("acc-gt4", false);
    let ex = pedal_exercise(&o.simulator_id, &o.profile).unwrap();
    let base = o.rolling.take().unwrap();
    assert!(ex.for_options(&o).is_err());
    for bad in [
        RollingOptions {
            car_id: "missing".into(),
            ..base.clone()
        },
        RollingOptions {
            approach: 61.,
            ..base.clone()
        },
        RollingOptions {
            model_version: 0,
            ..base.clone()
        },
        RollingOptions {
            speed: f64::NAN,
            ..base.clone()
        },
        RollingOptions {
            hold_min: 5.,
            hold_max: 4.,
            ..base.clone()
        },
        RollingOptions {
            sprint: 0.,
            ..base.clone()
        },
        RollingOptions {
            tolerance: -1.,
            ..base.clone()
        },
    ] {
        o.rolling = Some(bad);
        assert_eq!(o.validate().unwrap_err(), "invalidRolling");
    }
    o.rolling = Some(base);
    o.mode = "drill".into();
    o.phase = Some(0);
    assert!(ex.for_options(&o).is_err());
}

#[test]
fn both_techniques_use_the_displayed_green_across_all_tabs_and_rates() {
    for profile in PROFILES.iter() {
        for two in [false, true] {
            for hz in [250, 500, 1000] {
                let (mut run, hold) = start(setup(&profile.id, two));
                let at = |i| f64::from(i) / f64::from(hz);
                // Simulate 80 ms of display lag after the hold timer expires.
                let cue = 138 * hz / 100;
                for i in 0..=cue {
                    run.tick(at(i), hold);
                }
                assert_eq!(run.stage, Stage::Armed);
                run.green_shown(999);
                assert_eq!(run.stage, Stage::Armed);
                run.green_shown(0);
                assert_eq!(run.stage, Stage::Active);
                for i in 1..=3 * hz + 1 {
                    let dt = at(i);
                    let u = ((dt - 0.18) / 0.09).clamp(0., 1.);
                    let input = Sample {
                        throttle: hold.throttle + u * (1. - hold.throttle),
                        brake: hold.brake * (1. - u),
                        wheel: 0.,
                    };
                    run.tick(at(cue + i), input);
                    if dt < 3. {
                        assert_eq!(run.stage, Stage::Active);
                    }
                }
                assert_eq!(run.stage, Stage::Feedback);
                let a = run.summary.last.as_ref().unwrap();
                assert!(a.passed, "{} {two} {hz} {:?}", profile.id, a.issues);
                assert!((a.reaction.unwrap() - 0.18).abs() <= 1. / f64::from(hz) + 1e-8);
                assert_eq!(run.summary.completed, 1);
                assert!(run.summary.best_attempt.as_ref().unwrap().rolling.is_some());
                run.tick(at(cue) + 7.1, hold);
                assert_eq!(run.stage, Stage::Prepare);
                assert_eq!(run.frame().run_id, 1);
                assert_eq!(run.summary.attempts, 1);
            }
        }
    }
}

#[test]
fn off_target_pedals_move_the_car_and_arm_by_speed() {
    for two in [false, true] {
        let (mut run, hold) = start(setup("acc-gt3", two));
        let initial = run.frame().rolling.unwrap().speed;
        // A driver trimming the speed can be well outside the old ±3 pp
        // pedal window while still inside the legal 68–70 km/h corridor.
        let mut trim = hold;
        if two {
            trim.brake += 0.05;
        } else {
            trim.throttle += 0.05;
        }
        for i in 0..=50 {
            run.tick(f64::from(i) / 250., trim);
        }
        let v = run.frame().rolling.unwrap();
        if two {
            assert!(v.speed < initial && v.brake_temp > 20.);
        } else {
            assert!(v.speed > initial);
        }
        assert_eq!(run.stage, Stage::Prepare);
        for i in 51..=85 {
            run.tick(f64::from(i) / 250., trim);
        }
        assert_eq!(run.stage, Stage::Countdown);
        for i in 86..=350 {
            run.tick(f64::from(i) / 250., hold);
        }
        assert_eq!(run.stage, Stage::Armed);
        run.green_shown(0);
        for i in 351..=1101 {
            let pedal = if i < 395 {
                hold
            } else {
                Sample {
                    throttle: 1.,
                    ..Default::default()
                }
            };
            run.tick(f64::from(i) / 250., pedal);
        }
        assert_eq!(run.stage, Stage::Feedback);
        let last = run.summary.last.as_ref().unwrap();
        assert!(last.passed, "{two}: {last:?}");
        assert!((last.reaction.unwrap() - 0.18).abs() < 0.001);
    }
}

#[test]
fn idle_pedals_prompt_the_driver_instead_of_starting_on_their_own() {
    for two in [false, true] {
        let (mut run, hold) = start(setup("acc-gt3", two));
        let initial = run.frame().rolling.unwrap().speed;
        // A newly connected device can report both uncalibrated axes at centre.
        let middle = Sample {
            throttle: 0.495,
            brake: 0.495,
            wheel: 0.,
        };
        let full = Sample {
            throttle: 1.,
            ..Default::default()
        };
        for (i, (pedals, hint)) in [
            (middle, if two { "floorGas" } else { "liftBrake" }),
            (Sample::default(), if two { "floorGas" } else { "addGas" }),
            (full, if two { "addBrake" } else { "easeGas" }),
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..250 {
                run.tick(i as f64 + f64::from(j) / 250., pedals);
            }
            assert_eq!(run.stage, Stage::Prepare);
            assert_eq!(run.frame().reason, Some(hint));
            assert_eq!(run.frame().rolling.unwrap().speed, initial);
            assert_eq!(run.frame().progress, 0.);
        }
        for i in 0..=80 {
            run.tick(3. + f64::from(i) / 250., hold);
        }
        assert_eq!(run.stage, Stage::Countdown);
        assert!(run.frame().reason.is_none());
    }
}

#[test]
fn correcting_an_overshoot_restarts_the_hold_without_resetting_the_car() {
    let (mut run, hold) = start(setup("acc-gt3", false));
    let accelerate = Sample {
        throttle: 0.7,
        ..Default::default()
    };
    for i in 0..=100 {
        run.tick(f64::from(i) / 250., accelerate);
    }
    assert_eq!(run.stage, Stage::Prepare);
    assert_eq!(run.frame().reason, Some("easeGas"));
    assert_eq!(run.frame().progress, 0.);
    let fast = run.frame().rolling.unwrap().speed;
    assert!(fast > 70.);
    let mut stabilized = None;
    for i in 101..=1250 {
        let speed = run.frame().rolling.unwrap().speed;
        let s = if speed > 69.5 {
            Sample::default()
        } else {
            hold
        };
        run.tick(f64::from(i) / 250., s);
        if run.frame().reason.is_none() {
            stabilized.get_or_insert(i);
        }
        if run.stage == Stage::Countdown {
            assert!(i - stabilized.unwrap() >= 75);
            assert!((68.0..69.6).contains(&run.frame().rolling.unwrap().speed));
            assert_eq!(run.summary.attempts, 0);
            return;
        }
    }
    panic!("returning to the speed band did not start the hold");
}

#[test]
fn movement_while_green_is_waiting_for_render_is_a_false_start() {
    for two in [false, true] {
        let (mut run, hold) = start(setup("universal", two));
        for i in 0..=4500 {
            let at = f64::from(i) / 1000.;
            let u = ((at - 1.34) / 0.1).clamp(0., 1.);
            run.tick(
                at,
                Sample {
                    throttle: hold.throttle + u * (1. - hold.throttle),
                    brake: hold.brake * (1. - u),
                    wheel: 0.,
                },
            );
            if i == 1350 {
                run.green_shown(0);
            }
        }
        let last = run.summary.last.as_ref().unwrap();
        assert!(last.issues.contains(&Issue::FalseStart));
        assert!(!last.passed && run.summary.best_attempt.is_none());
        assert_eq!(run.summary.completed, 0);
    }
}

#[test]
fn single_axis_and_interrupted_input() {
    let combined = Rig {
        combined_pedals: true,
        ..Default::default()
    };
    let (gas, _) = start(setup("acc-gt4", false));
    assert!(combined.check_exercise(&gas.exercise).is_ok());
    assert!(
        gas.exercise
            .sample([None, Some(0.), None], 900., 90.)
            .is_ok()
    );
    let (mut run, hold) = start(setup("acc-gt4", true));
    assert_eq!(
        combined.check_exercise(&run.exercise).unwrap_err(),
        "independentRequired"
    );
    assert!(
        run.exercise
            .sample([None, Some(1.), None], 900., 90.)
            .is_err()
    );
    for i in 0..=400 {
        run.tick(f64::from(i) / 1000., hold);
    }
    run.tick(0.5, hold);
    assert_eq!(run.stage, Stage::Paused);
    run.restart(1.);
    assert_eq!(run.stage, Stage::Prepare);
    assert_eq!(run.summary.attempts, 0);
}

#[test]
fn legacy_acc_settings_keep_custom_timing_and_archived_rules() {
    let stored = r#"{"car_id":"acc-gt3-aston-v12","model_version":1,"strict":true,
        "speed":70,"tolerance":2,"hold_min":3,"hold_max":10,"sprint":3}"#;
    let archived: RollingOptions = serde_json::from_str(stored).unwrap();
    assert_eq!(archived.rule, SpeedRule::Strict);
    assert_eq!(archived.approach, 0.);
    let mut current = archived.clone();
    current.use_current_model();
    current.validate("acc-gt3").unwrap();
    assert_eq!(current.rule, SpeedRule::Average);
    assert_eq!(
        (current.approach, current.tolerance, current.hold_max),
        (8., 5., 10.)
    );
    current.rule = SpeedRule::Strict;
    current.approach = 20.;
    current.use_current_model();
    assert_eq!(current.rule, SpeedRule::Strict);
    assert_eq!(current.approach, 20.);
}

#[test]
fn staged_approach_is_unscored_and_survives_a_late_correction() {
    for two in [false, true] {
        let mut o = setup("acc-gt3", two);
        let rule = RollingOptions::for_car(car("acc-gt3-aston-v12").unwrap());
        o.rolling = Some(RollingOptions {
            hold_min: 1.,
            hold_max: 1.,
            ..rule
        });
        let (mut run, hold) = start(o);
        let initial = run.frame().rolling.unwrap().speed;
        for i in 0..=2000 {
            let mut s = hold;
            if i < 125 {
                // Reach the balance progressively in half a second.
                let ramp = 0.2 + 0.8 * f64::from(i) / 125.;
                if two {
                    s.brake *= ramp;
                } else {
                    s.throttle *= ramp;
                }
            }
            if i == 1950 {
                s.throttle = 0.;
            }
            run.tick(f64::from(i) / 250., s);
            assert_eq!(run.stage, Stage::Prepare);
            let f = run.frame();
            assert!(f.rolling.unwrap().average_speed.is_none());
            assert!((f.rolling.unwrap().speed - initial).abs() < 1.5);
            assert_eq!(f.attempts, 0);
        }
        assert!(run.frame().progress > 0.8);
        for i in 2001..=2650 {
            run.tick(f64::from(i) / 250., hold);
        }
        assert_eq!(run.stage, Stage::Armed);
        let average = run.frame().rolling.unwrap().average_speed.unwrap();
        run.green_shown(0);
        for i in 2651..=3401 {
            let s = if i < 2730 {
                hold
            } else {
                Sample {
                    throttle: 1.,
                    ..Default::default()
                }
            };
            run.tick(f64::from(i) / 250., s);
        }
        let last = run.summary.last.as_ref().unwrap();
        assert!(last.passed, "{two}: {last:?}");
        assert!((last.rolling.as_ref().unwrap().average_speed.unwrap() - average).abs() < 1e-8);
    }
}

#[test]
fn independent_settings_survive_reopening_and_reset() {
    let mut settings = Settings::default();
    for (profile, sprint) in [("universal", 2.), ("acc-gt4", 5.), ("iracing-gt4", 4.)] {
        let mut o = setup(profile, false);
        o.rolling.as_mut().unwrap().sprint = sprint;
        settings.simulator_options.insert(profile.to_owned(), o);
    }
    let file = std::env::temp_dir().join(format!("simgym-rolling-{}.json", std::process::id()));
    settings.options = settings.simulator_options["universal"].clone();
    settings.save(&file).unwrap();
    let mut loaded = Settings::load(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(loaded.options.rolling, settings.options.rolling);
    loaded
        .simulator_options
        .get_mut("universal")
        .unwrap()
        .rolling = Some(RollingOptions::for_car(car("acc-gt4-porsche-718").unwrap()));
    for (profile, sprint) in [("universal", 3.), ("acc-gt4", 5.), ("iracing-gt4", 4.)] {
        assert_eq!(
            loaded.simulator_options[profile]
                .rolling
                .as_ref()
                .unwrap()
                .sprint,
            sprint
        );
    }
}
