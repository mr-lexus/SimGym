//! Virtual controllers exercise the same slot mask, filters and training input as the desktop.
use simgym::{
    input::{Axis, Device, Reading},
    settings::{Binding, Button, Filters, Rig, Settings},
    simulator::pedal_exercise,
};
fn axis(id: &str, slot: usize, first: i32, last: i32) -> Binding {
    Binding {
        id: id.into(),
        slot,
        min: first.min(last).into(),
        max: first.max(last).into(),
        center: (f64::from(first) + f64::from(last)) / 2.,
        invert: first > last,
        low: 0.,
        high: 0.,
        tau: 0.,
        noise: 0.,
    }
}
fn controller(binding: &Binding, value: i32) -> Reading {
    let device = Device {
        id: binding.id.clone(),
        name: "USB Pedals".into(),
        axes: vec![Axis {
            slot: binding.slot,
            name: "Z".into(),
            min: binding.min as i32,
            max: binding.max as i32,
        }],
        buttons: 8,
        pov: 1,
        error: None,
    };
    let mut reading = Reading::from_device(&device);
    reading.valid = true;
    reading.axes[binding.slot] = value;
    reading
}

#[test]
fn signed_unsigned_inverted_and_sparse_axes() {
    for (lo, hi) in [
        (0, 255),
        (0, 1023),
        (0, 4095),
        (0, 65535),
        (-32768, 32767),
        (-512, 511),
    ] {
        for (start, end) in [(lo, hi), (hi, lo)] {
            for slot in 0..8 {
                let b = axis("pedals", slot, start, end);
                b.validate(false).unwrap();
                for (raw, expected) in [(start, 0.), (end, 1.), ((start + end) / 2, 0.5)] {
                    let r = controller(&b, raw);
                    assert!(
                        (b.read(&[r], false).unwrap() - expected).abs() <= 1. / f64::from(hi - lo)
                    );
                }
            }
        }
    }
}

#[test]
fn identical_product_names_different_instances_and_button_box() {
    let brake = axis("instance1/product", 5, 4095, 0);
    let gas = axis("instance2/product", 5, 0, 1023);
    let mut readings = [
        controller(&gas, 1023),
        controller(&brake, 4095),
        controller(&axis("box", 0, 0, 255), 0),
    ];
    let mut rig = Rig {
        brake: Some(brake),
        throttle: Some(gas),
        ..Default::default()
    };
    rig.buttons.insert(
        "start".into(),
        Button {
            id: "box".into(),
            code: 128,
        },
    );
    rig.validate().unwrap();
    let mut filters = Filters::default();
    for hz in [250, 500, 1000] {
        assert_eq!(
            filters.update(&rig, &readings, 1. / hz as f64),
            [Some(0.), Some(1.), None]
        );
        readings.swap(0, 1);
    }
    readings[0].down.push(128);
    assert!(!rig.buttons["start"].down(&readings));
    readings[2].down.push(128);
    assert!(rig.buttons["start"].down(&readings));
}

#[test]
fn axis_loss_is_not_zero_and_restored_filter_starts_fresh() {
    let mut brake = axis("base", 3, 0, 255);
    brake.tau = 25.;
    let gas = axis("usb", 1, 0, 255);
    let mut data = [controller(&brake, 255), controller(&gas, 0)];
    let rig = Rig {
        brake: Some(brake),
        throttle: Some(gas),
        ..Default::default()
    };
    let both = pedal_exercise("universal", "switch-clean").unwrap();
    let only_gas = pedal_exercise("universal", "gas-open").unwrap();
    let mut f = Filters::default();
    assert_eq!(f.update(&rig, &data, 0.004)[0], Some(1.));
    data[0].present = 1;
    let values = f.update(&rig, &data, 0.004);
    assert_eq!(values[0], None);
    assert_eq!(both.sample(values, 900., 90.).unwrap_err(), "needBrake");
    assert!(only_gas.sample(values, 900., 90.).is_ok());
    data[0].present = 1 << 3;
    data[0].invalidate();
    assert_eq!(f.update(&rig, &data, 0.004)[0], None);
    data[0].valid = true;
    data[0].axes[3] = 0;
    assert_eq!(f.update(&rig, &data, 0.004)[0], Some(0.));
    assert_eq!(f.update(&rig, &[], 0.004), [None; 3]);
}

#[test]
fn combined_axis_requires_opposite_halves_and_rejects_overlap_drills() {
    for (a, b) in [(-300, 700), (700, -300)] {
        let brake = axis("wheel", 4, 100, a);
        let gas = axis("wheel", 4, 100, b);
        let mut rig = Rig {
            brake: Some(brake.clone()),
            throttle: Some(gas),
            ..Default::default()
        };
        assert_eq!(rig.validate().unwrap_err(), "duplicateAxis");
        rig.combined_pedals = true;
        rig.validate().unwrap();
        let mut f = Filters::default();
        for (raw, left, right) in [
            (a, 1., 0.),
            ((a + 100) / 2, 0.5, 0.),
            (100, 0., 0.),
            ((b + 100) / 2, 0., 0.5),
            (b, 0., 1.),
        ] {
            assert_eq!(
                f.update(&rig, &[controller(&brake, raw)], 0.004),
                [Some(left), Some(right), None]
            );
        }
        let mut count = 0;
        for ex in simgym::simulator::pedal_catalog("universal").unwrap() {
            if ex.id == "rolling-brake" {
                assert_eq!(rig.check_exercise(&ex).unwrap_err(), "independentRequired");
            } else if ex.group == "switch" {
                assert_eq!(rig.check_exercise(&ex).unwrap_err(), "independentRequired");
                for phase in 0..ex.phases.len() {
                    let drill = ex
                        .for_options(&simgym::settings::Options {
                            mode: "drill".into(),
                            phase: Some(phase),
                            ..Default::default()
                        })
                        .unwrap();
                    assert!(rig.check_exercise(&drill).is_err());
                }
            } else {
                rig.check_exercise(&ex).unwrap();
                count += 1;
            }
        }
        assert_eq!(count, 46);
        rig.throttle = Some(axis("wheel", 4, 100, 100));
        assert_eq!(rig.validate().unwrap_err(), "invalidCombined");
        for invalid in [
            None,
            Some(brake.clone()),
            Some(axis("other", 4, 100, b)),
            Some(axis("wheel", 4, 101, b)),
            Some(axis("wheel", 5, 100, b)),
        ] {
            rig.throttle = invalid;
            assert!(rig.validate().is_err());
        }
    }
}

#[test]
fn old_settings_keep_calibration_and_language_round_trips() {
    let mut original = Settings::default();
    original.rigs[0].brake = Some(axis("base", 7, 65535, 0));
    original.rigs[0].name = "Мой стенд".into();
    original.favorites.push("hold-35".into());
    let mut old = serde_json::to_value(&original).unwrap();
    old.as_object_mut().unwrap().remove("language");
    old["rigs"][0]
        .as_object_mut()
        .unwrap()
        .remove("combined_pedals");
    let mut settings: Settings = serde_json::from_value(old).unwrap();
    assert_eq!(settings.language, None);
    assert!(!settings.rig().combined_pedals);
    for code in ["en", "es", "de", "fr", "ru"] {
        settings.language = Some(code.into());
        settings.validate().unwrap();
        let loaded: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(loaded.language.as_deref(), Some(code));
        assert!(loaded.rigs == original.rigs);
        assert_eq!(loaded.favorites, original.favorites);
    }
}
