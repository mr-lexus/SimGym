use serde_json::Value;
use simgym::simulator::{PROFILES, pedal_catalog};
use std::collections::BTreeSet;

const LANGUAGES: [&str; 5] = [
    include_str!("../../src/locales/ru.json"),
    include_str!("../../src/locales/en.json"),
    include_str!("../../src/locales/es.json"),
    include_str!("../../src/locales/fr.json"),
    include_str!("../../src/locales/de.json"),
];

fn fields(s: &str) -> Vec<&str> {
    let mut list = Vec::new();
    for fragment in s.split('{').skip(1) {
        let (key, _) = fragment
            .split_once('}')
            .expect("unclosed translation field");
        list.push(key);
    }
    list.sort();
    list
}

fn check(expected: &Value, actual: &Value, path: &str) {
    match expected {
        Value::Object(o) => {
            assert_eq!(o.len(), actual.as_object().unwrap().len(), "{path}");
            for (key, value) in o {
                check(value, &actual[key], &format!("{path}.{key}"));
            }
        }
        Value::Array(a) => {
            assert_eq!(a.len(), actual.as_array().unwrap().len(), "{path}");
            for (i, v) in a.iter().enumerate() {
                check(v, &actual[i], &format!("{path}[{i}]"));
            }
        }
        Value::String(s) => {
            let translated = actual.as_str().unwrap_or_default();
            assert!(!translated.trim().is_empty(), "empty {path}");
            assert_eq!(fields(s), fields(translated), "{path}");
            assert!(
                !translated
                    .chars()
                    .any(|c| ('\u{400}'..='\u{4ff}').contains(&c)),
                "untranslated {path}"
            );
        }
        _ => panic!("invalid translation {path}"),
    }
}

#[test]
fn all_languages_have_the_same_keys_and_parameters() {
    let ru: Value = serde_json::from_str(LANGUAGES[0]).unwrap();
    for text in LANGUAGES.iter().skip(1) {
        check(&ru, &serde_json::from_str(text).unwrap(), "lang");
    }
}

#[test]
fn all_pedal_variants_and_targets_have_translations() {
    let ru: Value = serde_json::from_str(LANGUAGES[0]).unwrap();
    let exercises = ru["exercises"].as_object().unwrap();
    assert_eq!(exercises.len(), 49);
    assert_eq!(ru["families"].as_object().unwrap().len(), 12);
    assert_eq!(ru["simulators"].as_object().unwrap().len(), PROFILES.len());
    for sim in PROFILES.iter() {
        assert!(ru["simulators"][&sim.id]["tip"].is_string());
        for ex in pedal_catalog(&sim.id).unwrap() {
            let labels = &exercises[&ex.id];
            let phases = labels["phases"].as_array().unwrap();
            assert_eq!(phases.len(), ex.phases.len());
            let tokens: BTreeSet<_> = phases
                .iter()
                .chain([&labels["name"], &labels["hint"]])
                .flat_map(|v| fields(v.as_str().unwrap()))
                .collect();
            assert_eq!(
                tokens,
                ex.label_values.keys().map(String::as_str).collect(),
                "{} {}",
                sim.id,
                ex.id
            );
        }
    }
    let families: Value = serde_json::from_str(include_str!("../resources/families.json")).unwrap();
    for family in families.as_array().unwrap() {
        let id = family["variants"][0].as_str().unwrap();
        if exercises.contains_key(id) {
            assert_eq!(ru["families"][id], family["name"]);
        }
    }
}
