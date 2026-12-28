use simgym::{
    exercise::{Exercise, Pedal, Sample, catalog},
    settings::Options,
    training::{Stage, Training},
};

#[test]
fn desktop_catalog_only_accepts_pedals_and_migrates_old_selection() {
    use simgym::simulator::{PROFILES, pedal_catalog, pedal_exercise};
    for sim in PROFILES.iter() {
        let list = pedal_catalog(&sim.id).unwrap();
        assert_eq!(list.len(), 51);
        assert_eq!(list.iter().filter(|ex| !ex.rolling()).count(), 49);
        for ex in list {
            let live = pedal_exercise(&sim.id, &ex.id).unwrap();
            assert!(!live.steering());
            assert!(live.sample([Some(0.), Some(0.), None], 900., 90.).is_ok());
        }
        for id in ["acc-hairpin", "acc-trail-classic", "throttle-linear"] {
            assert!(pedal_exercise(&sim.id, id).is_err());
        }
    }
    let mut settings = simgym::settings::Settings::default();
    settings.options.profile = "acc-trail-classic".into();
    settings.options.mode = "blind".into();
    settings.favorites = vec!["acc-hairpin".into(), "gas-open".into()];
    let axis = |slot| simgym::settings::Binding {
        id: "PXN".into(),
        slot,
        min: 0.,
        max: 65535.,
        center: 32767.,
        invert: true,
        low: 0.01,
        high: 0.02,
        tau: 2.,
        noise: 0.003,
    };
    settings.rigs[0].brake = Some(axis(4));
    settings.rigs[0].throttle = Some(axis(3));
    settings.rigs[0].wheel = Some(axis(0));
    settings.simulator_options.insert(
        "acc-gt3".into(),
        Options {
            simulator_id: "acc-gt3".into(),
            profile: "acc-exit-fine".into(),
            mode: "memory".into(),
            ..Options::default()
        },
    );
    settings.rigs[0].force = 7;
    settings.rigs[0].motor = true;
    settings.validate().unwrap();
    settings.prepare_pedal_catalog();
    assert_eq!(settings.rig().brake, Some(axis(4)));
    assert_eq!(settings.rig().throttle, Some(axis(3)));
    assert!(settings.rig().wheel.is_none());
    assert_eq!(settings.simulator_options["acc-gt3"].profile, "gas-open");
    assert_eq!(settings.simulator_options["acc-gt3"].mode, "memory");
    assert_eq!(settings.options.profile, "timed-double");
    assert_eq!(settings.options.mode, "free");
    assert_eq!(settings.favorites, ["gas-open"]);
    assert_eq!(settings.rig().force, 0);
    assert!(!settings.rig().motor);
    settings.validate().unwrap();
}

#[test]
fn catalog_has_consistent_phases_and_metadata() {
    let list = catalog();
    assert_eq!(list.iter().filter(|e| !e.acc() && !e.rolling()).count(), 48);
    assert_eq!(list.iter().filter(|e| e.acc()).count(), 30);
    for ex in list {
        assert!((1..=3).contains(&ex.level));
        assert!(!ex.hint.is_empty() && !ex.name.is_empty());
        assert!((0.005..=0.1).contains(&ex.precision));
        for phase in &ex.phases {
            let dir = (phase.target(1.) - phase.target(0.)).signum();
            assert!(
                phase
                    .curve
                    .windows(2)
                    .all(|p| (p[1][1] - p[0][1]) * dir >= 0.),
                "{} has a reversal inside {}",
                ex.id,
                phase.name
            );
        }
        for pair in ex.phases.windows(2) {
            let end = pair[0].curve.last().unwrap()[1];
            let start = pair[1].curve[0][1];
            assert_eq!(end, start, "pedal continuity in {}", ex.id);
            if pair[0].pedal != pair[1].pedal {
                assert_eq!(end, 0., "nonzero handover in {}", ex.id);
            }
            assert_eq!(
                pair[0].angles.unwrap_or_default()[1],
                pair[1].angles.unwrap_or_default()[0],
                "steering continuity in {}",
                ex.id
            );
        }
    }
}

#[test]
fn drills_accept_only_a_valid_phase_index() {
    let ex = catalog()
        .into_iter()
        .find(|e| e.id == "corner-linear")
        .unwrap();
    let mut options = Options {
        profile: ex.id.clone(),
        mode: "drill".into(),
        ..Default::default()
    };
    assert!(ex.for_options(&options).is_err());
    options.phase = Some(ex.phases.len());
    assert!(ex.for_options(&options).is_err());
    options.phase = Some(3);
    let turn = ex.for_options(&options).unwrap();
    assert_eq!(turn.phases.len(), 1);
    assert_eq!(turn.phases[0].name, ex.phases[3].name);
    assert!(turn.steering() && turn.needs(Pedal::Brake) && !turn.needs(Pedal::Throttle));
    options.mode = "free".into();
    assert!(ex.for_options(&options).is_err());
    options.phase = None;
    assert_eq!(ex.for_options(&options).unwrap().phases.len(), 5);
}

#[test]
fn isolated_transitions_require_both_pedals() {
    for ex in catalog().into_iter().filter(|e| e.group == "switch") {
        let ex = ex
            .for_options(&Options {
                profile: ex.id.clone(),
                mode: "drill".into(),
                phase: Some(0),
                ..Default::default()
            })
            .unwrap();
        for pedals in [[Some(0.), None, None], [None, Some(0.), None]] {
            assert!(ex.sample(pedals, 900., 90.).is_err());
        }
        assert!(ex.sample([Some(0.), Some(0.), None], 900., 90.).is_ok());
    }
}

// Generate the input from the definition alone, without synchronizing to
// the engine's frame or phase transitions.
fn ideal_input(ex: &Exercise, mut t: f64, angle: f64) -> Sample {
    for (i, phase) in ex.phases.iter().enumerate() {
        let duration = phase.seconds + if phase.turning() { 0.03 } else { 0. };
        if t <= duration || i + 1 == ex.phases.len() {
            let u = (t / phase.seconds).clamp(0., 1.);
            let [from, to] = phase.angles.unwrap_or_default();
            let mut s = Sample {
                wheel: angle * (from + u * (to - from)),
                ..Default::default()
            };
            match phase.pedal {
                Pedal::Brake => s.brake = phase.target(u),
                Pedal::Throttle => s.throttle = phase.target(u),
            }
            return s;
        }
        t -= duration;
    }
    unreachable!()
}

#[test]
fn full_catalog_passes_at_each_poll_rate() {
    let mut failures = Vec::new();
    let mut runs = 0;
    for sim in simgym::simulator::PROFILES.iter() {
        let list = simgym::simulator::catalog(&sim.id).unwrap();
        assert_eq!(list.len(), 80);
        // Rolling starts use the vehicle model and a displayed green light.
        // rolling_session exercises those with both pedal techniques.
        for ex in list.into_iter().filter(|ex| !ex.rolling()) {
            assert!(!ex.name.contains('{') && !ex.hint.contains('{'));
            for p in &ex.phases {
                assert!(
                    p.validate() && !p.name.contains('{'),
                    "{} {} {:?}",
                    sim.id,
                    ex.id,
                    p
                );
            }
            for pair in ex.phases.windows(2) {
                assert!(
                    (pair[0].target(1.) - pair[1].target(0.)).abs() < 1e-8,
                    "{} {}",
                    sim.id,
                    ex.id
                );
            }
            let first = &ex.phases[0];
            let movement = first.angles.is_none() && first.curve[0][1] != first.curve[1][1];
            // 300 ms steady position, 1 s countdown, then 60 ms reaction for a pedal start.
            let onset = if movement { 1.36 } else { 1.3 };
            let options = Options {
                simulator_id: sim.id.clone(),
                profile_version: sim.version,
                angle: ex.recommended_angle.unwrap_or(90.),
                signal: true,
                profile: ex.id.clone(),
                tolerance: ex.precision,
                ..Default::default()
            };
            for hz in [250, 500, 1000] {
                runs += 1;
                let mut run = Training::new(ex.clone(), options.clone(), 0., 0.);
                let goal = run.exercise.clone();
                for i in 0..15 * hz {
                    let t = f64::from(i) / f64::from(hz);
                    run.tick(t, ideal_input(&goal, t - onset, options.angle));
                    if run.stage == Stage::Feedback {
                        break;
                    }
                }
                assert_eq!(run.stage, Stage::Feedback, "{} {hz} Hz", ex.id);
                let attempt = run.summary.last.unwrap();
                assert_eq!(attempt.phases.len(), ex.phases.len(), "{} {hz} Hz", ex.id);
                assert_eq!(attempt.reaction.is_some(), movement, "{} {hz} Hz", ex.id);
                if !attempt.passed || !attempt.issues.is_empty() || attempt.accuracy < 0.96 {
                    failures.push(format!(
                        "{} {} {hz} Hz: {:.3} {:?}",
                        sim.id, ex.id, attempt.accuracy, attempt.issues
                    ));
                }
            }
        }
    }
    assert_eq!(runs, 2340);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn wheel_preparation_needs_a_fresh_hold_after_an_input_gap() {
    let mut run = series("acc-trail-classic", "memory");
    let ready = ideal_input(&run.exercise, 0., run.options.angle);
    for i in 0..=100 {
        run.tick(f64::from(i) / 500., ready);
    }
    run.tick(0.36, ready);
    assert_eq!(run.stage, Stage::Prepare);
    assert_eq!(run.frame().elapsed, 0.);
    for i in 1..=152 {
        run.tick(0.36 + f64::from(i) / 500., ready);
    }
    assert_eq!(run.stage, Stage::Countdown);
    run.tick(0.8, ready);
    assert_eq!(run.stage, Stage::Paused);
}

#[test]
fn wheel_exercises_start_and_finish_in_memory_mode_on_both_sides() {
    let sim = simgym::simulator::profile("acc-gt3").unwrap();
    let mut count = 0;
    for ex in simgym::simulator::catalog(&sim.id)
        .unwrap()
        .into_iter()
        .filter(Exercise::steering)
    {
        count += 1;
        let options = Options {
            simulator_id: sim.id.clone(),
            profile_version: sim.version,
            profile: ex.id.clone(),
            mode: "memory".into(),
            alternate: true,
            angle: ex.recommended_angle.unwrap_or(90.),
            tolerance: ex.precision,
            signal: false,
            ..Default::default()
        };
        options.validate().unwrap();
        let mut run = Training::new(ex.for_options(&options).unwrap(), options, 0., 0.);
        let mut start = 0.;
        let onset = if ex.phases[0].angles.is_some() {
            1.30
        } else {
            0.36
        };
        for side in [1, -1] {
            assert_eq!(run.options.side, side);
            let angle = run.options.angle;
            for i in 0..7500 {
                let t = f64::from(i) / 500.;
                let s = ideal_input(&ex, t - onset, angle * f64::from(side));
                let sample = ex
                    .sample(
                        [Some(s.brake), Some(s.throttle), Some(s.wheel)],
                        900.,
                        angle,
                    )
                    .unwrap();
                run.tick(start + t, sample);
                if run.stage == Stage::Feedback {
                    start += t;
                    break;
                }
            }
            assert_eq!(run.stage, Stage::Feedback, "{} side {side}", ex.id);
            assert!(
                run.summary.last.as_ref().unwrap().passed,
                "{} side {side}",
                ex.id
            );
            run.restart(start);
        }
    }
    assert_eq!(count, 29);
}

fn series(id: &str, mode: &str) -> Training {
    series_in(id, mode, "acc-gt3")
}
fn series_in(id: &str, mode: &str, sim: &str) -> Training {
    let ex = simgym::simulator::exercise(sim, id).unwrap();
    let options = Options {
        simulator_id: sim.into(),
        profile: id.into(),
        mode: mode.into(),
        signal: true,
        alternate: mode == "race",
        angle: ex.recommended_angle.unwrap_or(90.),
        tolerance: ex.precision,
        ..Default::default()
    };
    Training::new(ex.for_options(&options).unwrap(), options, 0., 0.)
}

fn drive(run: &mut Training, start: f64, hz: u32) -> f64 {
    let goal = run.exercise.clone();
    let onset = if goal.phases[0].angles.is_some() {
        1.30
    } else {
        1.36
    };
    let angle = run.options.angle * f64::from(run.options.side);
    for i in 0..15 * hz {
        let t = f64::from(i) / f64::from(hz);
        run.tick(start + t, ideal_input(&goal, t - onset, angle));
        if matches!(run.stage, Stage::Feedback | Stage::Results) {
            return start + t;
        }
    }
    panic!("{} did not finish", goal.id);
}

#[test]
fn acc_catalog_matches_categories_and_profiles() {
    let list = catalog();
    for (group, n) in [
        ("accAttack", 4),
        ("accHold", 4),
        ("accRelease", 5),
        ("accMicro", 4),
        ("accTrail", 5),
        ("accExit", 4),
        ("accCorner", 4),
    ] {
        assert_eq!(list.iter().filter(|e| e.group == group).count(), n);
    }
    for p in list.iter().filter(|p| p.acc()) {
        assert!(p.id.starts_with("acc-"));
        assert_eq!(p.steering(), p.recommended_angle.is_some());
        assert!(
            p.phases
                .iter()
                .all(|ph| ph.kind != simgym::exercise::Technique::Standard)
        );
    }
}

#[test]
fn race_alternates_and_keeps_real_goal_and_wheel_in_history() {
    for hz in [250, 500, 1000] {
        let mut run = series("acc-hairpin", "race");
        let mut start = 0.;
        for n in 0..10 {
            assert_eq!(run.options.side, if n % 2 == 0 { 1 } else { -1 });
            assert_eq!(run.exercise.recommended_angle, Some(run.options.angle));
            let finish = drive(&mut run, start, hz);
            let last = run.summary.last.as_ref().unwrap();
            assert!(last.passed, "{n} {hz} {:?}", last.issues);
            let a = last.acc.as_ref().unwrap();
            assert_eq!(a.profile.id, run.exercise.id);
            assert_eq!(a.wheel.len(), last.trace.len());
            assert!(
                a.scores.iter().all(|v| v.is_some()),
                "{} {n} {:?}",
                a.profile.id,
                a.scores
            );
            assert!((last.accuracy - 1.).abs() < 0.02);
            if n == 9 {
                break;
            }
            for k in 1..=99 {
                run.tick(finish + 0.02 * f64::from(k), Sample::default());
                assert_eq!(run.stage, Stage::Feedback);
            }
            start = finish + 2.01;
            run.tick(start, Sample::default());
            assert_eq!(run.stage, Stage::Prepare);
        }
        assert_eq!(run.stage, Stage::Results);
        let encoded = serde_json::to_string(&run.summary).unwrap();
        let data: simgym::scoring::Summary = serde_json::from_str(&encoded).unwrap();
        let acc = data.acc.unwrap();
        assert_eq!(acc.series.len(), 10);
        assert!(acc.worst.unwrap() > 0.95);
        assert!(data.phase_means.is_empty());
        assert_eq!(data.passed, 10);
    }
}

#[test]
fn release_offset_and_blind_have_finite_lengths() {
    for (id, mode, limit) in [
        ("acc-hold-medium", "offset", 15),
        ("acc-trail-classic", "blind", 10),
    ] {
        let mut run = series(id, mode);
        let mut start = 0.;
        for n in 0..limit {
            if mode == "offset" {
                assert!((run.frame().hold_seconds.unwrap() - [0.8, 0.7, 0.6][n / 5]).abs() < 1e-8);
            }
            start = drive(&mut run, start, 500);
            if n + 1 != limit {
                assert_eq!(run.stage, Stage::Feedback);
                run.restart(start);
            }
        }
        assert_eq!(run.stage, Stage::Results);
        assert_eq!(run.summary.passed as usize, limit);
        assert_eq!(run.summary.acc.unwrap().series.len(), limit);
    }
}

#[test]
fn random_hold_is_hidden_and_release_reaction_is_independent() {
    let mut run = series("acc-hold-variable", "free");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..20 {
        run.restart(0.);
        let hold = run.exercise.phases[1].seconds;
        assert!((0.5..=2.).contains(&hold));
        assert_eq!(run.frame().hold_seconds, None);
        seen.insert(hold.to_bits());
    }
    assert!(seen.len() > 1);
    let goal = run.exercise.clone();
    let drop = goal.phases[0].seconds + goal.phases[1].seconds;
    let mut cue = None;
    for i in 0..7000 {
        let t = f64::from(i) / 1000.;
        let u = cue.map_or((t - 1.36).min(drop), |time: f64| {
            drop + (t - time - 0.16).max(0.)
        });
        run.tick(t, ideal_input(&goal, u, 90.));
        if run.stage == Stage::Armed && run.frame().phase == 2 {
            cue.get_or_insert(t);
        }
        if run.stage == Stage::Feedback {
            break;
        }
    }
    let a = run.summary.last.unwrap();
    assert!(a.passed, "{:?}", a.issues);
    assert!((a.reaction.unwrap() - 0.06).abs() < 0.01);
    assert!((a.acc.unwrap().release_reaction.unwrap() - 0.16).abs() < 0.02);
}

#[test]
fn release_before_random_cue_is_not_a_completed_attempt() {
    let mut run = series("acc-hold-variable", "free");
    let goal = run.exercise.clone();
    for i in 0..5000 {
        let t = f64::from(i) / 1000.;
        let mut s = ideal_input(&goal, t - 1.36, 90.);
        if t >= 1.9 {
            s.brake = 0.1;
        }
        run.tick(t, s);
        if run.stage == Stage::Feedback {
            break;
        }
    }
    assert_eq!(run.summary.completed, 0);
    assert_eq!(run.summary.best, 0.);
    assert!(
        run.summary
            .last
            .unwrap()
            .issues
            .contains(&simgym::scoring::Issue::FalseStart)
    );
}

#[test]
fn gt3_warmup_finishes_only_at_a_complete_attempt() {
    let mut run = series("acc-medium", "warmup");
    let mut t = 0.;
    for _ in 0..20 {
        t = drive(&mut run, t, 250);
        if run.stage == Stage::Results {
            break;
        }
        assert!(t < 60.);
        run.restart(t);
    }
    assert!(run.frame().exhausted);
    assert!(run.frame().session_time >= 60.);
    assert!(run.summary.passed > 5);
}

#[test]
fn incompatible_series_settings_are_rejected() {
    let run = series("acc-hairpin", "race");
    let mut o = run.options;
    o.alternate = false;
    assert!(run.exercise.for_options(&o).is_err());
    o.mode = "blind".into();
    assert!(run.exercise.for_options(&o).is_err());
    o.mode = "offset".into();
    assert!(run.exercise.for_options(&o).is_err());
}

#[test]
fn shared_cards_cover_every_variant_once_on_every_tab() {
    #[derive(serde::Deserialize)]
    struct Card {
        name: String,
        variants: Vec<String>,
    }
    use std::collections::BTreeSet;
    let cards: Vec<Card> =
        serde_json::from_str(include_str!("../resources/families.json")).unwrap();
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let list = catalog();
    let mut wheel_cards = 0;
    for card in &cards {
        assert!(names.insert(&card.name) && !card.variants.is_empty());
        let mut wheel = None;
        for id in &card.variants {
            assert!(ids.insert(id.clone()), "duplicate {id}");
            let ex = list.iter().find(|x| &x.id == id).unwrap();
            assert_eq!(
                *wheel.get_or_insert(ex.steering()),
                ex.steering(),
                "{}",
                card.name
            );
        }
        wheel_cards += usize::from(wheel.unwrap());
    }
    assert_eq!((cards.len(), wheel_cards, ids.len()), (21, 8, 80));
    let mut tabs = BTreeSet::new();
    for sim in simgym::simulator::PROFILES.iter() {
        assert!(tabs.insert(&sim.id));
        assert!(
            sim.id == "universal" || sim.url.as_ref().is_some_and(|s| s.starts_with("https://"))
        );
        let catalog = simgym::simulator::catalog(&sim.id).unwrap();
        assert_eq!(ids, catalog.into_iter().map(|p| p.id).collect());
    }
    assert_eq!(tabs.len(), 10);
    assert!(simgym::simulator::catalog("unknown").is_err());
}

#[test]
fn simulator_targets_keep_native_knots_and_match_labels() {
    use simgym::simulator::{PROFILES, exercise};
    let native: Vec<Exercise> = [
        include_str!("../resources/exercises.json"),
        include_str!("../resources/acc.json"),
    ]
    .into_iter()
    .flat_map(|data| serde_json::from_str::<Vec<Exercise>>(data).unwrap())
    .collect();
    for ex in native {
        let sim = if ex.acc() { "acc-gt3" } else { "universal" };
        let adapted = exercise(sim, &ex.id).unwrap();
        assert_eq!(adapted.phases.len(), ex.phases.len());
        for (old, new) in ex.phases.iter().zip(adapted.phases) {
            assert_eq!(old.curve, new.curve, "{}", ex.id);
            assert_eq!((old.seconds, old.angles), (new.seconds, new.angles));
        }
    }
    for sim in PROFILES.iter() {
        let scaled = exercise(&sim.id, "hold-35").unwrap();
        assert!((scaled.phases[1].target(0.5) - 0.35 * sim.peak / 100.).abs() < 1e-8);
        let dump = exercise(&sim.id, "brake-dump").unwrap();
        let pct = ((dump.phases[2].target(0.2) + f64::EPSILON) * 1000.).round() / 10.;
        assert!(dump.name.ends_with(&format!("{pct}%").replace('.', ",")));
        let exit = exercise(&sim.id, "corner-long").unwrap();
        assert!(exit.hint.ends_with("100%."));
        assert_eq!(exit.phases.last().unwrap().target(1.), 1.);
    }
    assert_eq!(
        exercise("iracing-gt3", "hold-35").unwrap().name,
        "Удержание 24,5%"
    );
    assert_eq!(
        exercise("lmu-lmgt3", "hold-35").unwrap().name,
        "Удержание 29,8%"
    );
    let acc = exercise("acc-gt3", "acc-hairpin").unwrap();
    let ir = exercise("iracing-gt3", "acc-hairpin").unwrap();
    assert!(ir.phases[3].target(0.5) < 0.7 * acc.phases[3].target(0.5));
    assert!(ir.phases[5].target(0.5) < acc.phases[5].target(0.5));
    for (id, end) in [("lmu-hypercar", 0.7), ("lmu-lmp2", 0.75)] {
        let p = exercise(id, "acc-hairpin").unwrap();
        assert_eq!(p.phases[1].target(0.), 0.95);
        assert_eq!(p.phases[1].target(1.), end);
        assert_eq!(p.phases[2].target(0.), end);
        let hold = exercise(id, "acc-hold-medium").unwrap();
        assert_eq!(hold.phases[1].target(1.), 0.95);
    }
}

#[test]
fn pedal_targets_use_the_profile_maximum_only_for_full_scale_drills() {
    use simgym::simulator::{PROFILES, pedal_catalog};
    let peak = |ex: &Exercise, pedal: Pedal| {
        ex.phases
            .iter()
            .filter(|p| p.pedal == pedal)
            .flat_map(|p| p.curve.iter().map(|point| point[1]))
            .fold(0., f64::max)
    };
    let base = pedal_catalog("universal").unwrap();
    for sim in PROFILES.iter() {
        let drills = pedal_catalog(&sim.id).unwrap();
        let mut maximum = 0.0_f64;
        for ex in &drills {
            let template = base.iter().find(|e| e.id == ex.id).unwrap();
            let brake = peak(ex, Pedal::Brake);
            let expected = peak(template, Pedal::Brake) * sim.peak / 100.;
            assert!((brake - expected).abs() < 1e-9, "{} {}", sim.id, ex.id);
            assert_eq!(peak(ex, Pedal::Throttle), peak(template, Pedal::Throttle));
            if ex.id == "switch-clean" {
                assert!((brake - 0.65 * sim.peak / 100.).abs() < 1e-9);
            }
            maximum = maximum.max(brake);
        }
        assert_eq!(maximum, sim.peak / 100.);
    }
}

#[test]
fn changing_corners_keeps_the_selected_simulator() {
    for sim in simgym::simulator::PROFILES.iter() {
        let mut run = series_in("acc-hairpin", "race", &sim.id);
        let mut t = 0.;
        for n in 0..10 {
            let goal = simgym::simulator::exercise(&sim.id, &run.exercise.id).unwrap();
            t = drive(&mut run, t, 500);
            let result = run.summary.last.as_ref().unwrap();
            assert!(result.passed, "{} {} {:?}", sim.id, goal.id, result.issues);
            let actual = &result.acc.as_ref().unwrap().profile;
            for (p, q) in goal.phases.iter().zip(&actual.phases) {
                assert_eq!(p.curve, q.curve);
            }
            if n < 9 {
                run.restart(t);
            }
        }
        assert_eq!(run.stage, Stage::Results);
    }
}

#[test]
fn immediate_release_at_each_millisecond_offset_passes_at_250_hz() {
    // At 250 Hz the hidden cue can fall on a sample or 1–3 ms between samples.
    for sim in simgym::simulator::PROFILES.iter() {
        for ms in 700..704 {
            let mut run = series_in("acc-hold-variable", "free", &sim.id);
            run.exercise.phases[1].seconds = f64::from(ms) / 1000.;
            drive(&mut run, 0., 250);
            let result = run.summary.last.unwrap();
            assert!(
                result.passed && result.accuracy >= 0.96,
                "{} {ms}: {} {:?}",
                sim.id,
                result.accuracy,
                result.issues
            );
        }
    }
}
