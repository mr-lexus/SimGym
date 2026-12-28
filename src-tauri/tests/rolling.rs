use simgym::{
    exercise::Sample,
    rolling::Rolling,
    rolling_config::{CARS, RollingOptions, SpeedRule, car},
    scoring::{Attempt, Issue},
};

fn porsche() -> RollingOptions {
    RollingOptions {
        rule: SpeedRule::Strict,
        tolerance: 2.,
        ..RollingOptions::for_car(car("acc-gt4-porsche-718").unwrap())
    }
}

fn hold(two: bool, target: f64) -> Sample {
    Sample {
        throttle: if two { 1. } else { target },
        brake: if two { target } else { 0. },
        wheel: 0.,
    }
}

fn press(two: bool, start: Sample, u: f64) -> Sample {
    let fraction = u.clamp(0., 1.);
    if two {
        Sample {
            brake: start.brake * (1. - fraction),
            ..start
        }
    } else {
        Sample {
            throttle: start.throttle + (1. - start.throttle) * fraction,
            ..start
        }
    }
}

fn run(
    options: &RollingOptions,
    two: bool,
    hz: i32,
    input: impl Fn(f64, Sample) -> Sample,
) -> Attempt {
    let mut run = Rolling::new(options, two, 0.002);
    let initial = run.frame().speed;
    let s = hold(two, run.frame().target_pedal);
    assert!(run.prepare(0., Sample::default()).is_some());
    assert!(run.prepare(0., s).is_none());
    run.start(0., s);
    for i in 1..=hz * 14 {
        let now = f64::from(i) / f64::from(hz);
        if i == 2 * hz {
            run.green(now);
        }
        let result = run.tick(now, input(now - 2., s));
        if now < 2. + options.sprint {
            assert!(result.is_none());
        } else {
            let attempt = result.unwrap();
            let report = attempt.rolling.as_ref().unwrap();
            assert!(report.green_speed.is_finite() && report.rpm > 0.);
            assert!(report.time_in >= 0. && report.time_in <= 1.);
            assert_eq!(report.end_speed, run.frame().speed);
            if attempt.passed {
                assert!(report.end_speed > initial);
            }
            return attempt;
        }
    }
    panic!("attempt never ended");
}

#[test]
fn balance_and_launch_are_possible_on_every_model() {
    for car in CARS.iter() {
        let options = RollingOptions::for_car(car);
        for two in [false, true] {
            let attempt = run(&options, two, 250, |t, s| press(two, s, (t - 0.18) / 0.09));
            assert!(attempt.passed, "{} {two} {attempt:?}", car.id);
            let report = attempt.rolling.unwrap();
            let target = options.speed
                - if options.rule != SpeedRule::Band {
                    options.tolerance / 2.
                } else {
                    0.
                };
            assert!((report.green_speed - target).abs() < 0.001);
            assert!((report.time_in - 1.).abs() < 1e-8);
            assert_eq!(report.brake_temp > 20., two);
            assert_eq!(report.boost.is_some(), car.turbo);
        }
    }
}

#[test]
fn reaction_and_motion_keep_their_original_time_at_all_poll_rates() {
    for two in [false, true] {
        let mut speeds = vec![];
        for hz in [250, 500, 1000] {
            let a = run(&porsche(), two, hz, |t, s| press(two, s, (t - 0.18) / 0.09));
            assert!(a.passed);
            let r = a.rolling.unwrap();
            let dt = 1. / f64::from(hz);
            assert!((a.reaction.unwrap() - 0.18).abs() <= dt + 1e-9);
            assert!((r.pedal_time.unwrap() - 0.09).abs() <= dt + 0.008);
            speeds.push(r.end_speed);
        }
        assert!((speeds[0] - speeds[2]).abs() < 0.05);
    }
}

#[test]
fn launch_across_green_fails_even_inside_the_band_but_at_green_is_allowed() {
    let mut o = porsche();
    o.rule = SpeedRule::Band;
    for two in [false, true] {
        for hz in [250, 500, 1000] {
            for start in [-0.100, -0.008, 0.] {
                let a = run(&o, two, hz, |t, s| press(two, s, (t - start) / 0.20));
                assert_eq!(a.passed, start >= 0., "{two} {hz} {start} {a:?}");
                assert_eq!(a.issues.contains(&Issue::FalseStart), start < 0.);
                assert_eq!(a.completed(), start >= 0.);
                assert!((a.rolling.unwrap().green_speed - o.speed).abs() < o.tolerance);
            }
        }
    }
}

#[test]
fn correction_and_one_poll_spike_do_not_steal_the_reaction() {
    for two in [false, true] {
        for hz in [250, 500, 1000] {
            let a = run(&porsche(), two, hz, |t, s| {
                if (-0.6..-0.52).contains(&t) {
                    press(two, s, 0.12)
                } else if t.abs() < 1e-8 {
                    press(two, s, 1.)
                } else {
                    press(two, s, (t - 0.18) / 0.09)
                }
            });
            assert!(a.passed, "{a:?}");
            assert!((a.reaction.unwrap() - 0.18).abs() <= 0.004001);
        }
    }
}

#[test]
fn missing_incomplete_and_late_starts_are_distinct() {
    let o = porsche();
    for two in [false, true] {
        let absent = run(&o, two, 250, |_, s| s);
        assert!(absent.issues.contains(&Issue::Missing));
        assert_eq!(absent.reaction, None);
        assert_eq!(absent.rolling.unwrap().pedal_time, None);
        let partial = run(&o, two, 250, |t, s| {
            press(two, s, if t > 0.1 { 0.6 } else { 0. })
        });
        assert!(partial.issues.contains(&Issue::UnderPress));
        assert!(partial.reaction.is_some());
        assert_eq!(partial.rolling.unwrap().pedal_time, None);
        let late = run(&o, two, 250, |t, s| press(two, s, (t - 1.) / 0.1));
        assert!(late.issues.contains(&Issue::Reaction));
        let short = run(
            &RollingOptions {
                sprint: 2.,
                ..o.clone()
            },
            two,
            250,
            |t, s| press(two, s, t / 0.1),
        );
        assert!((late.rolling.unwrap().end_speed - short.rolling.unwrap().end_speed).abs() < 0.001);
    }
}

#[test]
fn lifting_throttle_and_braking_after_release_are_penalized() {
    let lifted = run(&porsche(), true, 250, |t, s| {
        let mut p = press(true, s, (t - 0.12) / 0.1);
        if (0.1..0.15).contains(&t) {
            p.throttle = 0.9;
        }
        p
    });
    assert!(lifted.issues.contains(&Issue::ThrottleLift));
    for two in [false, true] {
        let drag = run(&porsche(), two, 250, |t, s| {
            let mut p = press(two, s, (t - 0.12) / 0.1);
            if (0.6..0.7).contains(&t) {
                p.brake = 0.1;
            }
            p
        });
        assert!(drag.issues.contains(&Issue::Overlap));
    }
}

#[test]
fn strict_limit_penalizes_a_brief_overshoot_in_both_techniques() {
    for two in [false, true] {
        let drift = |t: f64, s| {
            if (-0.4..-0.19).contains(&t) {
                press(two, s, 0.42)
            } else {
                press(two, s, (t - 0.1) / 0.12)
            }
        };
        let strict = run(&porsche(), two, 500, drift);
        assert!(strict.issues.contains(&Issue::SpeedLimit), "{strict:?}");
        let band = run(
            &RollingOptions {
                rule: SpeedRule::Band,
                ..porsche()
            },
            two,
            500,
            drift,
        );
        assert!(band.passed, "{band:?}");
    }
}

#[test]
fn acc_average_allows_a_correction_but_checks_the_mean_and_speed_at_green() {
    let o = RollingOptions::for_car(car("acc-gt3-aston-v12").unwrap());
    assert_eq!(o.rule, SpeedRule::Average);
    for two in [false, true] {
        let corrected = run(&o, two, 250, |t, s| {
            if (-0.55..-0.18).contains(&t) {
                press(two, s, 0.48)
            } else {
                press(two, s, (t - 0.35) / 0.1)
            }
        });
        let r = corrected.rolling.as_ref().unwrap();
        assert!(r.green_speed > 70. && r.green_speed < 75., "{two} {r:?}");
        assert!(r.average_speed.unwrap() < 70. && r.time_in < 1.);
        assert!(
            corrected.passed && corrected.reaction.unwrap() > 0.3,
            "{two}: {corrected:?}"
        );

        let sustained = run(&o, two, 250, |t, s| {
            if (-1.9..-1.42).contains(&t) {
                press(two, s, 0.4)
            } else {
                press(two, s, (t - 0.18) / 0.1)
            }
        });
        assert!(sustained.issues.contains(&Issue::AverageSpeed));
        assert!(!sustained.issues.contains(&Issue::SpeedLimit));

        let too_fast = run(&o, two, 250, |t, s| {
            if (-0.55..-0.08).contains(&t) {
                press(two, s, 0.92)
            } else {
                press(two, s, (t - 0.18) / 0.1)
            }
        });
        assert!(
            too_fast.issues.contains(&Issue::SpeedLimit),
            "{two}: {too_fast:?}"
        );
        assert!(!too_fast.issues.contains(&Issue::AverageSpeed));
        let early = run(&o, two, 250, |t, s| press(two, s, (t + 0.08) / 0.1));
        assert!(early.issues.contains(&Issue::FalseStart));
        let too_slow = run(&o, two, 250, |t, _| {
            let below = Sample {
                throttle: if two { 1. } else { 0. },
                brake: if two { 0.7 } else { 0. },
                wheel: 0.,
            };
            press(two, below, (t - 0.18) / 0.1)
        });
        assert!(too_slow.issues.contains(&Issue::BelowSpeed));
    }
}

#[test]
fn settling_near_balance_after_a_correction_resets_the_motion_start() {
    for two in [false, true] {
        for hz in [250, 500, 1000] {
            for adjustment in [-0.04, 0.006] {
                let a = run(&porsche(), two, hz, |t, mut s| {
                    let trim = if (-0.5..-0.3).contains(&t) || (adjustment > 0. && t >= -0.5) {
                        adjustment
                    } else {
                        0.
                    };
                    let delta = trim + (t * 440.).sin() * 0.001;
                    if two {
                        s.brake -= delta;
                    } else {
                        s.throttle += delta;
                    }
                    press(two, s, (t - 0.18) / 0.09)
                });
                assert!(a.passed, "{two} {hz} {adjustment} {a:?}");
                assert!((a.reaction.unwrap() - 0.18).abs() <= 1. / f64::from(hz) + 1e-8);
            }
        }
    }
}

#[test]
fn long_correction_below_balance_is_not_a_launch() {
    for two in [false, true] {
        let a = run(&porsche(), two, 500, |t, mut s| {
            let trim = 0.05 * ((0.15 - t) / 0.5).clamp(0., 1.);
            if two {
                s.brake += trim;
            } else {
                s.throttle -= trim;
            }
            s
        });
        assert!(a.issues.contains(&Issue::Missing));
        assert_eq!(a.reaction, None);
    }
}

#[test]
fn both_techniques_require_full_throttle_through_the_measurement() {
    for two in [false, true] {
        let a = run(&porsche(), two, 500, |t, s| {
            let mut p = press(two, s, (t - 0.18) / 0.09);
            if t > 1. {
                p.throttle = 0.8;
            }
            p
        });
        assert!(a.issues.contains(&Issue::ThrottleLift));
        assert!(!a.passed);
    }
}

#[test]
fn identical_inputs_give_the_same_physics_regardless_of_technique() {
    let model = CARS.iter().find(|c| c.turbo).unwrap();
    let options = RollingOptions::for_car(model);
    let mut gas = Rolling::new(&options, false, 0.);
    let mut both = Rolling::new(&options, true, 0.);
    let s = hold(false, gas.frame().target_pedal);
    gas.start(0., s);
    both.start(0., s);
    let initial = gas.frame().boost.unwrap();
    for i in 1..=250 {
        let t = f64::from(i) / 250.;
        let input = press(false, s, t / 0.1);
        gas.tick(t, input);
        both.tick(t, input);
        let a = gas.frame();
        let b = both.frame();
        assert_eq!(
            (a.speed, a.rpm, a.boost, a.brake_temp),
            (b.speed, b.rpm, b.boost, b.brake_temp)
        );
    }
    assert!(gas.frame().boost.unwrap() > initial);
}

#[test]
fn finish_between_two_polls_uses_the_selected_duration() {
    let o = RollingOptions {
        sprint: 1.001,
        ..porsche()
    };
    let a = run(&o, false, 250, |t, s| press(false, s, t / 0.10));
    let b = run(&o, false, 1000, |t, s| press(false, s, t / 0.10));
    assert!((a.rolling.unwrap().end_speed - b.rolling.unwrap().end_speed).abs() < 0.04);
}
