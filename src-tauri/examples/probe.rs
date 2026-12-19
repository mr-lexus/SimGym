//! Read-only DirectInput diagnostic. Does not acquire exclusive access or create force effects.
use simgym::input::{Input, Timer};
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = Input::new(0)?;
    input.acquire();
    input.poll();
    for device in input.devices() {
        println!(
            "{}: {} buttons, {} POV, error={:?}",
            device.name, device.buttons, device.pov, device.error
        );
        for axis in &device.axes {
            println!("  {} {} [{}..{}]", axis.slot, axis.name, axis.min, axis.max);
        }
    }
    if input.devices().next().is_none() {
        return Err("Нет игровых контроллеров".into());
    }
    let timer = Timer::default();
    for hz in [250, 500, 1000] {
        let interval = Duration::from_secs_f64(1.0 / hz as f64);
        let mut intervals = Vec::new();
        let mut last = Instant::now();
        let mut next = last + interval;
        let mut previous: Vec<_> = input.readings().map(|r| r.axes).collect();
        let mut changes = vec![[0u32; 8]; previous.len()];
        for _ in 0..hz * 2 {
            timer.until(next);
            if !input.poll() {
                return Err("Не удалось прочитать состояние контроллера".into());
            }
            let now = Instant::now();
            intervals.push((now - last).as_micros());
            last = now;
            next += interval;
            if next <= now {
                next = now + interval
            }
            for (i, r) in input.readings().enumerate() {
                for (j, a) in r.axes.iter().enumerate() {
                    changes[i][j] += u32::from(*a != previous[i][j]);
                }
                previous[i] = r.axes;
            }
        }
        intervals.sort_unstable();
        let n = intervals.len();
        println!(
            "{hz} Hz, read interval (us) p50={} p95={} max={}, last={previous:?}, changes={changes:?}",
            intervals[n / 2],
            intervals[n * 95 / 100],
            intervals[n - 1]
        );
    }
    Ok(())
}
