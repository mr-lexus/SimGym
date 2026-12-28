//! Explicit, passive axis recording and offline replay. No device is opened for replay.
use serde::{Deserialize, Serialize};
use simgym::{
    exercise::{Exercise, Sample},
    input::{Input, Timer},
    scoring::Summary,
    settings::{Filters, Options, Settings},
    training::{Stage, Training},
};
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
    path::Path,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HEADER: &str = "time_us,brake,throttle,steering_deg";

#[derive(Default, Serialize, Deserialize)]
struct Config {
    options: Options,
    noise: f64,
}

fn profile(config: &Config) -> Result<Exercise> {
    config.options.validate()?;
    if !(0.0..=0.05).contains(&config.noise) {
        return Err("Некорректное значение шума".into());
    }
    Ok(
        simgym::simulator::exercise(&config.options.simulator_id, &config.options.profile)?
            .for_options(&config.options)?,
    )
}

fn record(path: &str, settings_path: &str, seconds: u32) -> Result<()> {
    if !(1..=60).contains(&seconds)
        || !Path::new(settings_path).is_file()
        || Path::new(path).exists()
    {
        return Err("Укажите новый файл, существующие настройки и длительность 1–60 с".into());
    }
    let mut settings = Settings::load(Path::new(settings_path))?;
    settings.prepare_pedal_catalog();
    let rig = settings.rig();
    let mut config = Config {
        options: settings.options.clone(),
        noise: 0.,
    };
    let exercise = profile(&config)?;
    rig.check_exercise(&exercise)?;
    config.noise = rig.pedal_noise(&exercise);

    let mut input = Input::new(0)?;
    input.acquire();
    let mut data = Vec::new();
    let mut filters = Filters::default();
    let mut samples = Vec::with_capacity((rig.hz * seconds) as usize + 1);
    let timer = Timer::default();
    let step = Duration::from_secs_f64(1. / f64::from(rig.hz));
    println!("{} · {} с", config.options.profile, seconds);
    let origin = Instant::now();
    let mut last = origin;
    let mut next = origin;
    loop {
        timer.until(next);
        input.poll();
        let now = Instant::now();
        input.copy_readings(&mut data);
        let values = filters.update(rig, &data, (now - last).as_secs_f64());
        let sample = exercise.sample(values, rig.rotation, config.options.angle)?;
        samples.push(((now - origin).as_micros(), sample));
        if now.duration_since(origin) >= Duration::from_secs(seconds.into()) {
            break;
        }
        last = now;
        next += step;
        if next <= now {
            next = now + step;
        }
    }
    input.release();
    // Keep file I/O outside the sampling loop and never replace an existing trace.
    let mut out = BufWriter::new(File::create_new(path)?);
    writeln!(out, "#{}", serde_json::to_string(&config)?)?;
    writeln!(out, "{HEADER}")?;
    for (us, s) in samples {
        writeln!(out, "{us},{},{},{}", s.brake, s.throttle, s.wheel)?;
    }
    out.flush()?;
    Ok(())
}

fn replay(input: impl BufRead) -> Result<Summary> {
    let mut lines = input.lines();
    let mut header = lines.next().ok_or("Нет заголовка")??;
    let mut config = Config::default();
    if let Some(json) = header.strip_prefix('#') {
        config = serde_json::from_str(json)?;
        header = lines.next().ok_or("Нет заголовка")??;
    }
    if header != HEADER {
        return Err(format!("Ожидается заголовок {HEADER}").into());
    }
    // A recorded version 1 run used immediate control and a 300 ms hold.
    // Keep that timing and speed rule instead of applying new live presets.
    if let Some(rule) = &mut config.options.rolling
        && rule.model_version == 1
        && let Some(model) = simgym::rolling_config::car(&rule.car_id)
    {
        rule.model_version = simgym::rolling_config::RollingOptions::for_car(model).model_version;
    }
    if config.options.profile_version == 0 {
        config.options.use_current_profile()?;
    }
    let mut session = Training::new(profile(&config)?, config.options, config.noise, 0.);
    let mut first = None;
    let mut previous = None;
    for (i, line) in lines.enumerate() {
        let line = line?;
        let mut fields = line.split(',');
        let mut field = || fields.next().ok_or("Неполная строка CSV");
        let us = field()?.parse::<u64>()?;
        let s = Sample {
            brake: field()?.parse()?,
            throttle: field()?.parse()?,
            wheel: field()?.parse()?,
        };
        if fields.next().is_some()
            || previous.is_some_and(|last| last >= us)
            || !(0.0..=1.).contains(&s.brake)
            || !(0.0..=1.).contains(&s.throttle)
            || !(-1260.0..=1260.).contains(&s.wheel)
        {
            return Err(format!("Некорректный отсчёт {}", i + 1).into());
        }
        let t = Duration::from_micros(us - *first.get_or_insert(us)).as_secs_f64();
        // Unlike live preparation, a recording cannot recover missing samples.
        if previous.is_some_and(|last| us - last > 50_000) {
            return Err(format!("Разрыв данных на {:.3} с", t).into());
        }
        session.tick(t, s);
        // Replay has no renderer. Its first Armed sample is the virtual cue.
        if session.stage == Stage::Armed && session.exercise.rolling() {
            session.green_shown(session.frame().run_id);
        }
        if session.stage == Stage::Paused {
            return Err(format!("Разрыв данных на {:.3} с", t).into());
        }
        previous = Some(us);
    }
    if previous.is_none() {
        return Err("Нет отсчётов".into());
    }
    Ok(session.summary)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, file] if cmd == "replay" => {
            let summary = replay(BufReader::new(File::open(file)?))?;
            println!("{}", serde_json::to_string_pretty(&summary)?);
            Ok(())
        }
        [cmd, file, settings, seconds] if cmd == "record" => {
            record(file, settings, seconds.parse()?)
        }
        _ => Err("trace replay FILE.csv | trace record FILE.csv settings.json SECONDS".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeatable_csv_attempt() {
        let bytes = include_bytes!("../tests/fixtures/brake.csv");
        let a = replay(&bytes[..]).unwrap();
        assert_eq!(a.passed, 1);
        assert!(a.mean > 0.99);
        let with_config = format!(
            "#{}\n{}",
            serde_json::to_string(&Config::default()).unwrap(),
            std::str::from_utf8(bytes).unwrap()
        );
        let b = replay(with_config.as_bytes()).unwrap();
        assert_eq!(
            serde_json::to_value(a).unwrap(),
            serde_json::to_value(b).unwrap()
        );
    }

    #[test]
    fn legacy_rolling_recording_keeps_its_original_cue() {
        let options = Options {
            simulator_id: "acc-gt3".into(),
            profile: "rolling-gas".into(),
            ..Default::default()
        };
        let mut header = serde_json::to_value(Config { options, noise: 0. }).unwrap();
        header["options"]["rolling"] = serde_json::json!({
            "car_id": "acc-gt3-aston-v12", "model_version": 1, "speed": 70,
            "tolerance": 2, "strict": true, "hold_min": 1, "hold_max": 1, "sprint": 3
        });
        let mut csv = format!("#{header}\n{HEADER}\n");
        for i in 0..=1100 {
            let time = i * 4000;
            let gas = if time >= 1_480_000 { 1. } else { 0.126 };
            csv.push_str(&format!("{time},0,{gas},0\n"));
        }
        let summary = replay(csv.as_bytes()).unwrap();
        assert_eq!(summary.passed, 1);
        assert!((summary.last.unwrap().reaction.unwrap() - 0.18).abs() <= 0.004001);
    }

    #[test]
    fn invalid_csv_does_not_create_scores() {
        for rows in [
            "",
            "0,0,0,0\n0,0,0,0",
            "0,NaN,0,0",
            "0,0,0",
            "0,0,1.3,0",
            "0,0,0,0\n50001,0,0,0",
            "0,0,0,0\n300000,0,0,0\n500000,0.2,0,0",
        ] {
            assert!(replay(format!("{HEADER}\n{rows}").as_bytes()).is_err());
        }
    }
}
