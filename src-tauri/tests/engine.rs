use simgym::{
    exercise::{Exercise, Pedal, Phase, Sample, catalog},
    input::Reading,
    scoring::{Attempt, Issue, Point, Summary, analyse},
    settings::{Binding, Filters, Options, Rig, Settings},
    training::{Stage, Training},
};
use std::collections::BTreeSet;

fn ex(id: &str) -> Exercise {
    catalog().into_iter().find(|p| p.id == id).unwrap()
}

fn sample(pedal: Pedal, y: f64, wheel: f64) -> Sample {
    match pedal {
        Pedal::Brake => Sample {
            brake: y,
            throttle: 0.,
            wheel,
        },
        Pedal::Throttle => Sample {
            brake: 0.,
            throttle: y,
            wheel,
        },
    }
}
fn trace(p: &Phase, hz: u32, seconds: f64, mut curve: impl FnMut(f64) -> f64) -> Vec<Point> {
    let n = (f64::from(hz) * seconds).round() as usize;
    (0..=n)
        .map(|i| {
            let u = i as f64 / n as f64;
            Point {
                t: u * seconds,
                u,
                sample: sample(p.pedal, curve(u), u * 90.),
            }
        })
        .collect()
}
fn issues(id: &str, curve: impl FnMut(f64) -> f64) -> BTreeSet<Issue> {
    let ex = ex(id);
    let p = ex.phases.last().unwrap();
    analyse(
        p,
        &Options::default(),
        &trace(p, 250, p.seconds, curve),
        0.,
        false,
        false,
    )
    .issues
}

#[test]
fn profiles_have_valid_endpoints_and_transition_curves() {
    let list = catalog();
    let mut ids = BTreeSet::new();
    for ex in &list {
        assert!(ids.insert(&ex.id));
        for p in &ex.phases {
            assert!(p.validate());
            for [x, y] in &p.curve {
                assert!((p.target(*x) - y).abs() < 1e-8);
            }
            assert_eq!(p.target(-1.), p.target(0.));
            assert_eq!(p.target(2.), p.target(1.));
        }
    }
    let mut p = list[0].phases[0].clone();
    p.curve[1][0] = 0.;
    assert!(!p.validate());
    p.curve = vec![[0., 0.], [1., 1.]];
    p.seconds = 0.;
    assert!(!p.validate());
    p.seconds = 1.;
    p.angles = Some([0., 0.]);
    assert!(!p.validate());
}

#[test]
fn ideal_profiles_and_noise_have_no_spurious_diagnostics() {
    for ex in catalog() {
        for p in ex.phases {
            for hz in [60, 125, 250, 500, 1000] {
                let mut v = trace(&p, hz, p.seconds, |u| {
                    p.target(u) + 0.001 * (u * 500.).sin()
                });
                if let Some([a, b]) = p.angles {
                    for point in &mut v {
                        point.sample.wheel = (a + point.u * (b - a)) * 90.;
                    }
                }
                let m = analyse(&p, &Options::default(), &v, 0.002, false, false);
                assert!((m.accuracy - 1.).abs() < 1e-8);
                assert!(
                    m.issues.is_empty(),
                    "{} {} {hz} {:?}",
                    ex.id,
                    p.name,
                    m.issues
                );
            }
        }
    }
}

#[test]
fn metrics_weight_real_time() {
    let p = &ex("brake-linear").phases[1];
    let mut v = trace(p, 250, p.seconds, |u| if u <= 0.5 { 0.8 } else { 0.85 });
    v.retain(|pt| pt.u > 0.5 || ((pt.u * 100.).round() as usize).is_multiple_of(5));
    let m = analyse(p, &Options::default(), &v, 0., false, false);
    assert!((m.mae - 0.025).abs() < 1e-9);
    assert!((m.time_in - 0.5).abs() < 1e-9);
    assert!((m.peak - 0.05).abs() < 1e-9);
}

#[test]
fn different_sampling_rates_preserve_accuracy() {
    let p = &ex("trail-linear").phases[0];
    let values: Vec<_> = [125, 250, 500, 1000]
        .into_iter()
        .map(|hz| {
            let v = trace(p, hz, p.seconds, |u| p.target(u) + u * 0.08);
            let m = analyse(p, &Options::default(), &v, 0., false, false);
            assert!((m.mae - 0.04).abs() < 0.001);
            m.accuracy
        })
        .collect();
    for v in values {
        assert!((v - 0.5).abs() < 0.01)
    }
}

#[test]
fn brake_diagnostics() {
    let brake = "brake-linear";
    assert!(issues(brake, |u| 0.8 * (1. - u - 0.15).max(0.)).contains(&Issue::EarlyRelease));
    assert!(issues(brake, |u| 0.8 * (1. - (u - 0.2).max(0.))).contains(&Issue::LateRelease));
    assert!(issues(brake, |u| 0.8 * (1. - u * 1.6).max(0.)).contains(&Issue::FastRelease));
    assert!(issues(brake, |u| 0.8 * (1. - u * 0.6)).contains(&Issue::SlowRelease));
    assert!(issues(brake, |u| if u < 0.45 { 0.8 } else { 0. }).contains(&Issue::BrakeDump));
    assert!(
        issues(brake, |u| 0.8 * (1. - u)
            + if (0.5..0.75).contains(&u) { 0.22 } else { 0. })
        .contains(&Issue::Reapply)
    );
}
#[test]
fn one_spike_is_not_a_brake_dump_or_reapplication() {
    let p = &ex("brake-linear").phases[2];
    let mut data = trace(p, 250, 1.2, |x| p.target(x));
    data[8].sample.brake = 0.;
    let m = analyse(p, &Options::default(), &data, 0., false, false);
    assert!(m.issues.is_empty());
    assert!(m.peak > 0.7);
}
#[test]
fn throttle_diagnostics() {
    assert!(issues("throttle-late", |u| u).contains(&Issue::EarlyThrottle));
    assert!(issues("throttle-linear", |u| (u - 0.3).max(0.)).contains(&Issue::LateThrottle));
    assert!(issues("throttle-linear", |u| (u + 0.12).min(1.)).contains(&Issue::ExcessiveThrottle));
}
#[test]
fn wrong_direction_stall_reversal_and_overlap_are_detected() {
    let p = &ex("trail-linear").phases[0];
    let mut v = trace(p, 250, 2., |u| p.target(u));
    for point in &mut v {
        if (0.15..0.55).contains(&point.u) {
            point.u = 0.01;
        }
        if point.u > 0.7 {
            point.sample.throttle = 0.2;
        }
    }
    v[1].u = -0.3;
    let m = analyse(p, &Options::default(), &v, 0., false, false);
    for i in [
        Issue::Stall,
        Issue::Correction,
        Issue::WrongWay,
        Issue::Overlap,
        Issue::TooSlow,
    ] {
        assert!(m.issues.contains(&i), "{i:?}")
    }
    assert!(m.accuracy < 0.8);
}

#[test]
fn small_steering_correction_does_not_count_twice() {
    let p = &ex("trail-linear").phases[0];
    let mut v = trace(p, 250, 1.2, |u| p.target(u));
    for point in &mut v {
        if (0.4..0.5).contains(&point.u) {
            point.u -= 0.015
        }
    }
    let m = analyse(p, &Options::default(), &v, 0., false, false);
    assert!(m.issues.is_empty());
    assert_eq!(m.angle_in, Some(1.));
}
#[test]
fn perfect_but_slow_trail_is_not_a_pass() {
    let p = &ex("trail-linear").phases[0];
    let m = analyse(
        p,
        &Options::default(),
        &trace(p, 250, 2., |u| p.target(u)),
        0.,
        false,
        false,
    );
    let mut a = Attempt {
        phases: vec![m],
        ..Default::default()
    };
    a.finish(None);
    assert_eq!(a.accuracy, 1.);
    assert!(!a.passed);
    assert!(a.issues.contains(&Issue::TooSlow));
}

#[test]
fn replay_full_corner_in_both_directions_at_different_display_rates() {
    for side in [-1, 1] {
        let options = Options {
            side,
            profile: "corner-linear".into(),
            ..Default::default()
        };
        let mut outcomes = vec![];
        for hz in [0, 15, 30, 60, 120] {
            let mut session = Training::new(ex("corner-linear"), options.clone(), 0., 0.);
            let mut next = 0.;
            for i in 0..1100 {
                let now = i as f64 / 250.;
                let t = now - 0.5;
                let b = if t < 0.3 {
                    0.8 * (t / 0.3).max(0.)
                } else if t < 0.7 {
                    0.8
                } else if t < 0.9 {
                    0.8 - 2. * (t - 0.7)
                } else {
                    0.4 * (1. - (t - 0.9) / 1.2).max(0.)
                };
                let gas = ((t - 2.14) / 1.4).clamp(0., 1.);
                let angle = 90. * f64::from(side) * (((t - 0.9) / 1.2).clamp(0., 1.) - gas);
                session.tick(
                    now,
                    Sample {
                        brake: b,
                        throttle: gas,
                        wheel: angle,
                    },
                );
                if hz > 0 && now >= next {
                    let _ = session.frame();
                    next += 1. / f64::from(hz);
                }
            }
            let a = session.summary.last.unwrap();
            assert_eq!(a.phases.len(), 5);
            assert!(a.passed, "{a:?}");
            outcomes.push(a.accuracy);
        }
        assert!(outcomes.iter().all(|n| *n == outcomes[0]));
    }
}

#[test]
fn starts_reaction_false_start_and_repetition() {
    for onset in [0.8, 1.5, 1.7] {
        let mut t = Training::new(
            ex("brake-linear"),
            Options {
                signal: true,
                ..Default::default()
            },
            0.,
            0.,
        );
        for i in 0..950 {
            let now = i as f64 / 250.;
            let u = now - onset;
            let y = if u <= 0.3 {
                0.8 * (u / 0.3).max(0.)
            } else if u < 0.7 {
                0.8
            } else {
                0.8 * (1. - (u - 0.7) / 1.2).max(0.)
            };
            t.tick(now, sample(Pedal::Brake, y, 0.));
        }
        let a = t.summary.last.as_ref().unwrap();
        if onset < 1. {
            assert!(a.issues.contains(&Issue::FalseStart))
        } else {
            assert!((a.reaction.unwrap() - (onset - 1.3)).abs() < 0.025);
            assert_eq!(a.passed, onset < 1.6);
        }
    }
}
#[test]
fn signal_ignores_a_single_spike_before_go() {
    let options = Options {
        signal: true,
        ..Default::default()
    };
    let mut t = Training::new(ex("brake-linear"), options, 0., 0.);
    for i in 0..400 {
        t.tick(
            i as f64 / 250.,
            sample(Pedal::Brake, if i == 249 { 0.4 } else { 0. }, 0.),
        );
    }
    assert_eq!(t.stage, Stage::Armed);
    assert_eq!(t.summary.attempts, 0);
}

#[test]
fn pedal_onset_uses_the_requested_pedal_direction_and_noise_floor() {
    for id in ["gas-open", "gas-return", "ramp-down"] {
        let mut exercise = ex(id);
        exercise.phases.truncate(1);
        let p = &exercise.phases[0];
        let options = Options {
            signal: true,
            tolerance: exercise.precision,
            ..Default::default()
        };
        for onset in [0.8, 1.4] {
            let mut t = Training::new(exercise.clone(), options.clone(), 0.002, 0.);
            for i in 0..2500 {
                let now = f64::from(i) / 250.;
                let y = p.target((now - onset) / p.seconds);
                let noise = if now < onset {
                    0.001 * (now * 20.).sin()
                } else {
                    0.
                };
                t.tick(now, sample(p.pedal, (y + noise).clamp(0., 1.), 0.));
                if t.stage == Stage::Feedback {
                    break;
                }
            }
            let a = t.summary.last.unwrap();
            if onset < 1. {
                assert!(a.issues.contains(&Issue::FalseStart), "{id}");
            } else {
                assert!(a.passed, "{id} {:?}", a.issues);
                assert!((0.08..0.21).contains(&a.reaction.unwrap()), "{id}");
            }
        }
    }
}

fn plateau(options: Options) -> Training {
    let mut exercise = ex("ramp-micro");
    exercise.phases.truncate(1);
    Training::new(exercise, options, 0., 0.)
}

#[test]
fn initial_plateau_waits_for_stable_position_then_counts_down_and_waits_for_repeat() {
    let mut t = plateau(Options {
        mode: "drill".into(),
        phase: Some(0),
        delay: 1,
        auto_repeat: false,
        tolerance: 0.01,
        ..Default::default()
    });
    for i in 0..650 {
        let pressure = if i == 100 { 0. } else { 0.02 };
        t.tick(f64::from(i) / 100., sample(Pedal::Brake, pressure, 0.));
        match i {
            100 => assert_eq!(t.frame().elapsed, 0.),
            220 => assert_eq!(t.stage, Stage::Prepare),
            240 => assert_eq!(t.stage, Stage::Countdown),
            340 => assert_eq!(t.stage, Stage::Active),
            _ => {}
        }
    }
    assert_eq!(t.summary.attempts, 1);
    assert_eq!(t.stage, Stage::Feedback);
    assert_eq!(t.summary.last.as_ref().unwrap().reaction, None);
    t.restart(6.5);
    assert_eq!(t.stage, Stage::Prepare);
    assert_eq!(t.frame().run_id, 1);
}

#[test]
fn stability_stops_at_ten_and_warmup_finishes_the_current_attempt() {
    for mode in ["stability", "warmup"] {
        let mut t = plateau(Options {
            mode: mode.into(),
            ..Default::default()
        });
        for i in 0..7000 {
            t.tick(f64::from(i) / 100., sample(Pedal::Brake, 0.02, 0.));
        }
        assert_eq!(t.stage, Stage::Results);
        assert_eq!(t.frame().exhausted, mode == "warmup");
        if mode == "stability" {
            assert_eq!(t.summary.attempts, 10);
        } else {
            assert!((60.0..64.0).contains(&t.frame().session_time));
        }
        assert_eq!(t.summary.streak, t.summary.completed);
        assert_eq!(t.summary.streak, t.summary.top_streak);
    }
    let mut manual = plateau(Options {
        mode: "warmup".into(),
        ..Default::default()
    });
    manual.stop();
    assert!(!manual.frame().exhausted);
}

#[test]
fn steering_alternates_only_when_the_next_attempt_starts() {
    let mut t = Training::new(
        ex("trail-linear"),
        Options {
            alternate: true,
            auto_repeat: false,
            ..Default::default()
        },
        0.,
        0.,
    );
    for i in 0..300 {
        let now = f64::from(i) / 100.;
        let u = ((now - 1.3) / 1.2).clamp(0., 1.);
        t.tick(now, sample(Pedal::Brake, 0.4 * (1. - u), u * 90.));
    }
    assert_eq!(t.stage, Stage::Feedback);
    assert_eq!(t.frame().side, 1);
    t.restart(3.);
    assert_eq!(t.frame().side, -1);
    t.pause("pause");
    t.restart(3.1);
    assert_eq!(t.frame().side, -1);
    assert_eq!(t.frame().run_id, 2);
}

#[test]
fn pedal_switch_counts_overlap_across_phases_and_keeps_trace_endpoints() {
    let mut exercise = ex("switch-clean");
    exercise.phases.drain(..2);
    let release = exercise.phases[0].clone();
    let gas = exercise.phases[1].clone();
    let mut t = Training::new(exercise, Options::default(), 0., 0.);
    for i in 0..3500 {
        let now = f64::from(i) / 1000.;
        let mut s = Sample {
            brake: release.target((now - 0.5) / release.seconds),
            throttle: gas.target((now - 0.5 - release.seconds) / gas.seconds),
            wheel: 0.,
        };
        if (1.46..1.58).contains(&now) {
            s.brake = 0.12;
            s.throttle = 0.12;
        }
        t.tick(now, s);
    }
    let a = t.summary.last.as_ref().unwrap();
    assert!(!a.phases[0].issues.contains(&Issue::Overlap));
    assert!(a.phases[1].issues.contains(&Issue::Overlap));
    assert!(!a.passed);
    for phase in [0., 1.] {
        let points: Vec<_> = a.trace.iter().filter(|p| p[0] == phase).collect();
        assert_eq!(points.first().unwrap()[1], 0.);
        assert_eq!(points.last().unwrap()[1], 1.);
        assert!(points.len() <= 241);
    }
    let data = serde_json::to_vec(&t.summary).unwrap();
    let restored: Summary = serde_json::from_slice(&data).unwrap();
    assert_eq!(restored.best_attempt.unwrap().trace.len(), a.trace.len());
    assert_eq!(restored.last.unwrap().issues, a.issues);
}

#[test]
fn pedal_switch_scores_the_inactive_pedal_even_without_overlap() {
    let mut exercise = ex("switch-coast");
    exercise.phases = vec![exercise.phases[3].clone()];
    let mut t = Training::new(exercise, Options::default(), 0., 0.);
    for i in 0..200 {
        let now = f64::from(i) / 100.;
        t.tick(
            now,
            sample(Pedal::Throttle, if now > 1.3 { 0.4 } else { 0. }, 0.),
        );
    }
    let a = t.summary.last.unwrap();
    assert!(!a.issues.contains(&Issue::Overlap));
    assert!(a.issues.contains(&Issue::Outside));
    assert!(a.mae > 0.39);
}

#[test]
fn thirty_minutes_of_continuous_repetitions_with_a_simulated_clock() {
    let mut t = Training::new(ex("brake-linear"), Options::default(), 0., 0.);
    for i in 0..450_000 {
        let u = (i % 1000) as f64 / 250. - 0.6;
        let y = 0.8 * (u / 0.3).clamp(0., 1.) * (1. - (u - 0.7) / 1.2).clamp(0., 1.);
        t.tick(i as f64 / 250., sample(Pedal::Brake, y, 0.));
    }
    assert_eq!(t.summary.attempts, 450);
    assert_eq!(t.summary.passed, 450);
    assert_eq!(t.summary.phase_means.len(), 3);
    assert!(t.summary.mean > 0.99);
}

#[test]
fn pause_drop_and_restart_discard_the_attempt() {
    let mut t = Training::new(ex("brake-linear"), Options::default(), 0., 0.);
    for i in 0..200 {
        t.tick(
            i as f64 / 250.,
            sample(Pedal::Brake, if i > 110 { 0.6 } else { 0. }, 0.),
        );
    }
    assert_eq!(t.stage, Stage::Active);
    t.tick(1.2, Sample::default());
    assert_eq!(t.stage, Stage::Paused);
    t.restart(1.3);
    assert_eq!(t.stage, Stage::Prepare);
    assert_eq!(t.summary.attempts, 0);
}
#[test]
fn unfinished_turn_times_out_then_repeats() {
    let mut t = Training::new(ex("trail-linear"), Options::default(), 0., 0.);
    for i in 0..1300 {
        t.tick(i as f64 / 250., sample(Pedal::Brake, 0.4, 0.));
    }
    assert_eq!(t.summary.completed, 0);
    assert_eq!(t.summary.attempts, 1);
    assert!(t.summary.last.unwrap().issues.contains(&Issue::Timeout));
    assert_eq!(t.stage, Stage::Prepare);
}
#[test]
fn standard_deviation_requires_five_completed_attempts() {
    let mut summary = Summary::default();
    for i in 0..5 {
        let p = &ex("brake-linear").phases[0];
        let m = analyse(
            p,
            &Options::default(),
            &trace(p, 250, p.seconds, |u| p.target(u)),
            0.,
            false,
            false,
        );
        let mut a = Attempt {
            phases: vec![m],
            ..Default::default()
        };
        a.finish(None);
        summary.push(a);
        if i < 4 {
            assert_eq!(summary.deviation, None)
        }
    }
    assert_eq!(summary.deviation, Some(0.));
    let mut failed = Attempt::default();
    failed.finish(Some(Issue::FalseStart));
    summary.push(failed);
    assert_eq!(summary.streak, 0);
    assert_eq!(summary.top_streak, 5);
    assert!(summary.best_attempt.unwrap().passed);
}
fn axis(id: &str) -> Binding {
    Binding {
        id: id.into(),
        slot: 0,
        min: 0.,
        max: 1000.,
        center: 400.,
        invert: false,
        low: 0.,
        high: 0.,
        noise: 0.,
        tau: 0.,
    }
}
#[test]
fn filters_dead_zones_inversion_and_split_devices() {
    let mut b = axis("pedals");
    b.low = 0.1;
    b.high = 0.1;
    b.invert = true;
    assert_eq!(b.normalize(980., false), 0.);
    assert_eq!(b.normalize(20., false), 1.);
    assert_eq!(b.normalize(500., false), 0.5);
    let wheel = axis("base");
    assert_eq!(wheel.normalize(200., true), -0.5);
    assert_eq!(wheel.normalize(700., true), 0.5);
    b.tau = 10.;
    let rig = Rig {
        wheel: Some(wheel),
        brake: Some(b),
        ..Default::default()
    };
    assert!(rig.validate().is_ok());
    let mut readings = ["base", "pedals"].map(|id| Reading {
        id: id.into(),
        present: 1,
        valid: true,
        ..Reading::default()
    });
    readings[0].axes[0] = 700;
    let mut filters = Filters::default();
    assert_eq!(
        filters.update(&rig, &readings, 0.01),
        [Some(1.), None, Some(225.)]
    );
    readings[1].axes[0] = 1000;
    assert!((filters.update(&rig, &readings, 0.01)[0].unwrap() - (-1.0_f64).exp()).abs() < 1e-10);
    readings[1].valid = false;
    assert_eq!(filters.update(&rig, &readings, 0.01)[0], None);
}
#[test]
fn wheel_feedback_has_a_shared_limit_and_loads_legacy_profiles() {
    let mut rig = Rig {
        wheel: Some(axis("base")),
        force: 10,
        ..Default::default()
    };
    assert!(rig.validate().is_ok());
    let mut old = serde_json::to_value(&rig).unwrap();
    old.as_object_mut().unwrap().remove("damper");
    old.as_object_mut().unwrap().remove("motor");
    let loaded: Rig = serde_json::from_value(old).unwrap();
    assert_eq!((loaded.force, loaded.damper), (10, 0));
    assert!(!loaded.motor);
    for (spring, damper, valid) in [
        (0, 0, true),
        (0, 1, false),
        (1, 1, true),
        (7, 3, true),
        (8, 3, false),
        (1, 4, false),
        (255, 255, false),
    ] {
        rig.force = spring;
        rig.damper = damper;
        assert_eq!(rig.validate().is_ok(), valid, "{spring} + {damper}");
    }
}

#[test]
fn invalid_ranges_duplicates_and_excess_force_are_rejected() {
    let mut rig = Rig {
        brake: Some(axis("base")),
        wheel: Some(axis("base")),
        ..Default::default()
    };
    assert!(rig.validate().is_err());
    rig.brake = None;
    rig.force = 11;
    assert!(rig.validate().is_err());
    rig.force = 0;
    let mut noisy = axis("pedal");
    noisy.noise = 0.75;
    assert!(noisy.validate(false).is_err());
    rig.wheel.as_mut().unwrap().center = 0.;
    assert!(rig.validate().is_err());
    let mut options = Settings::default();
    options.options.tempo = 0.;
    assert!(options.validate().is_err());
}
#[test]
fn version_one_settings_keep_old_choices_and_default_new_controls() {
    let mut settings: Settings = serde_json::from_value(serde_json::json!({
        "version": 1, "active": 0, "rigs": [Rig::default()],
        "options": {
            "profile": "trail-fast", "tempo": 1.5, "side": -1,
            "tolerance": 0.02, "signal": true, "angle": 45.
        }
    }))
    .unwrap();
    assert!(settings.favorites.is_empty());
    let options = &mut settings.options;
    assert_eq!(options.profile, "trail-fast");
    assert!(options.signal && options.auto_repeat && options.sound);
    assert_eq!(options.hints, "full");
    assert_eq!(options.mode, "free");
    assert!(!options.alternate && options.phase.is_none());
    options.tempo = 0.25;
    assert!(options.validate().is_ok());
    options.delay = 4;
    assert!(options.validate().is_err());
    options.delay = 3;
    options.mode = "unknown".into();
    assert!(options.validate().is_err());
}
#[test]
fn settings_round_trip_and_corrupt_file_recovery() {
    let path = std::env::temp_dir().join(format!("simgym-test-{}.json", std::process::id()));
    let mut s = Settings::default();
    s.rigs[0].brake = Some(axis("pedals"));
    s.save(&path).unwrap();
    assert!(Settings::load(&path).unwrap().rig().brake.is_some());
    std::fs::write(&path, "{bad settings").unwrap();
    assert!(Settings::load(&path).is_err());
    s.save(&path).unwrap();
    assert_eq!(
        std::fs::read_to_string(path.with_extension("invalid")).unwrap(),
        "{bad settings"
    );
    std::fs::remove_file(path.with_extension("invalid")).unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn acc_peak_is_a_deadline_and_partial_braking_is_not() {
    let full = &ex("acc-attack-150").phases[0];
    let partial = &ex("acc-fast").phases[0];
    for hz in [250, 500, 1000] {
        let eval = |p: &Phase, ms: f64, peak: f64| {
            analyse(
                p,
                &Options::default(),
                &trace(p, hz, p.seconds, |u| {
                    peak * (u * p.seconds * 1000. / ms).min(1.)
                }),
                0.002,
                false,
                false,
            )
        };
        let early = eval(full, 70., 1.);
        assert!(early.issues.is_empty());
        assert_eq!(early.accuracy, 1.);
        assert!(early.acc.unwrap().reached.unwrap() < 0.075);
        assert!(eval(full, 100., 0.78).issues.contains(&Issue::UnderPress));
        assert!(eval(full, 160., 1.).issues.contains(&Issue::SlowPress));
        assert!(
            eval(partial, 150., 1.)
                .issues
                .contains(&Issue::ExcessiveBrake)
        );
    }
}

#[test]
fn acc_trail_uses_measured_checkpoints_and_detects_a_dropped_tail() {
    let p = &ex("acc-trail-classic").phases[0];
    let points = trace(
        p,
        500,
        p.seconds,
        |u| if u > 0.53 { 0. } else { p.target(u) },
    );
    let m = analyse(p, &Options::default(), &points, 0.001, false, false);
    let acc = m.acc.unwrap();
    assert_eq!(acc.checkpoints, [Some(0.22), Some(0.12), Some(0.)]);
    assert!(m.issues.contains(&Issue::AbruptTail));
    assert!(acc.scores[5].unwrap() < 0.65);
    let too_much = trace(p, 250, p.seconds, |u| p.target(u) + 0.1);
    assert!(
        analyse(p, &Options::default(), &too_much, 0., false, false)
            .issues
            .contains(&Issue::ExcessiveBrake)
    );
}

#[test]
fn acc_coasting_holds_steering_while_both_pedals_are_off() {
    let p = &ex("acc-hairpin").phases[4];
    let o = Options::default();
    let mut points = trace(p, 500, p.seconds, |_| 0.);
    for s in &mut points {
        s.sample.wheel = 90.;
    }
    assert!(analyse(p, &o, &points, 0., false, false).issues.is_empty());
    for s in &mut points {
        s.sample.wheel = 75.;
    }
    assert!(
        analyse(p, &o, &points, 0., false, false)
            .issues
            .contains(&Issue::LostAngle)
    );
}

#[test]
fn acc_detects_a_lift_after_throttle_pickup_but_ignores_isolated_noise() {
    let p = &ex("acc-exit-smooth").phases[0];
    let mut points = trace(p, 500, p.seconds, |u| p.target(u));
    points[150].sample.throttle = 1.;
    assert!(
        !analyse(p, &Options::default(), &points, 0., false, false)
            .issues
            .contains(&Issue::ThrottleLift)
    );
    for point in &mut points[480..600] {
        point.sample.throttle = 0.1;
    }
    assert!(
        analyse(p, &Options::default(), &points, 0., false, false)
            .issues
            .contains(&Issue::ThrottleLift)
    );
}

#[test]
fn scaled_peak_accepts_early_arrival_but_rejects_full_pressure() {
    let o = Options {
        simulator_id: "iracing-gt3".into(),
        ..Default::default()
    };
    let attack = simgym::simulator::exercise(&o.simulator_id, "acc-attack-150").unwrap();
    let hold = simgym::simulator::exercise(&o.simulator_id, "hold-35").unwrap();
    for hz in [250, 500, 1000] {
        let eval = |p: &Phase, peak: f64| {
            analyse(
                p,
                &o,
                &trace(p, hz, p.seconds, |u| {
                    peak * if p.peak_attack { (2. * u).min(1.) } else { 1. }
                }),
                0.002,
                false,
                false,
            )
        };
        let p = &attack.phases[0];
        let good = eval(p, 0.70);
        assert!(good.issues.is_empty());
        assert_eq!(good.accuracy, 1.);
        assert!(eval(p, 0.50).issues.contains(&Issue::UnderPress));
        for p in [p, &attack.phases[1], &hold.phases[1]] {
            let over = eval(p, 1.);
            assert!(over.issues.contains(&Issue::ExcessiveBrake));
            assert!(over.accuracy < 0.7);
        }
    }
}

#[test]
fn settings_migrate_both_old_catalogs_without_losing_hardware_or_favorites() {
    let path = std::env::temp_dir().join(format!("simgym-migration-{}.json", std::process::id()));
    let mut legacy = serde_json::to_value(Settings::default()).unwrap();
    legacy["options"] = serde_json::json!({"profile":"acc-medium","tempo":0.75});
    legacy["other_options"] = serde_json::json!({"profile":"brake-linear","delay":2});
    legacy["favorites"] = serde_json::json!(["brake-linear", "acc-medium"]);
    legacy.as_object_mut().unwrap().remove("simulator_options");
    std::fs::write(&path, legacy.to_string()).unwrap();
    let current = Settings::load(&path).unwrap();
    assert_eq!(current.options.simulator_id, "acc-gt3");
    assert_eq!(current.options.profile_version, 1);
    assert_eq!(current.options.tempo, 0.75);
    assert_eq!(current.simulator_options["universal"].delay, 2);
    current.save(&path).unwrap();
    let saved = Settings::load(&path).unwrap();
    assert_eq!(saved.favorites, ["brake-linear", "acc-medium"]);
    assert_eq!(serde_json::to_value(saved.rigs).unwrap(), legacy["rigs"]);
    assert_eq!(saved.simulator_options["universal"].profile, "brake-linear");
    assert_eq!(saved.options.profile, "acc-medium");
    std::fs::remove_file(path.with_extension("bak")).unwrap();
    std::fs::remove_file(path).unwrap();
}
