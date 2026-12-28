use crate::{
    history::History,
    input::{Device, Input, Reading, Timer},
    scoring::Summary,
    settings::{Filters, Options, Rig, Settings},
    simulator,
    training::{Frame, Stage, Training},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

#[derive(Default, Serialize, Clone)]
pub struct Snapshot {
    session_id: u64,
    profile: String,
    values: [Option<f64>; 3],
    pub raw: Vec<Reading>,
    frame: Option<Frame>,
    error: Option<String>,
    seq: u64,
    devices_seq: u32,
    poll_ms: f64,
    work_us: f64,
}

pub enum Command {
    Focus(bool),
    Start(Box<Options>, Sender<Result<u64, String>>),
    GreenShown { session_id: u64, run_id: u32 },
    Configure(Box<Settings>),
    Action(String),
    Inspect(bool),
    Learning(bool),
    Quit,
}

pub struct Bridge {
    pub sender: Sender<Command>,
    pub view: Mutex<Snapshot>,
    pub devices: Mutex<Vec<Device>>,
    pub summary: Mutex<Summary>,
    pub history: History,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl Bridge {
    pub fn spawn(
        app: AppHandle,
        window: usize,
        settings: Settings,
        focused: bool,
        warning: Option<String>,
        history: History,
    ) -> Arc<Self> {
        let (sender, rx) = mpsc::channel();
        let bridge = Arc::new(Self {
            sender,
            view: Mutex::new(Snapshot::default()),
            devices: Mutex::new(Vec::new()),
            summary: Mutex::new(Summary::default()),
            history,
            join: Mutex::new(None),
        });
        let handle = bridge.clone();
        let join = thread::Builder::new()
            .name("simgym-input".into())
            .spawn(move || {
                let input = match Input::new(window) {
                    Ok(i) => i,
                    Err(e) => {
                        handle.view.lock().unwrap().error = Some(format!("directInput|{e}"));
                        return;
                    }
                };
                let mut worker = Worker {
                    input,
                    app,
                    bridge: handle,
                    settings,
                    devices_seq: 0,
                    focused,
                    inspect: false,
                    learning: false,
                    readings: Vec::new(),
                    filters: Filters::default(),
                    values: [None; 3],
                    session: None,
                    session_id: 0,
                    error: warning,
                    buttons: Buttons::default(),
                };
                worker.run(rx);
            })
            .expect("input thread");
        *bridge.join.lock().unwrap() = Some(join);
        bridge
    }
    pub fn send(&self, c: Command) -> Result<(), String> {
        self.sender.send(c).map_err(|_| "workerStopped".into())
    }
    pub fn close(&self) {
        if let Some(t) = self.join.lock().unwrap().take() {
            let _ = self.sender.send(Command::Quit);
            if t.join().is_err() {
                eprintln!("Input worker stopped unexpectedly")
            }
            self.history.close();
        }
    }
}

#[derive(Default)]
struct Buttons {
    held: HashMap<String, f64>,
    connected: Vec<String>,
}
impl Buttons {
    fn events(&mut self, rig: &Rig, data: &[Reading], now: f64) -> Vec<String> {
        let mut actions = Vec::new();
        for (action, button) in &rig.buttons {
            if !button.down(data) {
                self.held.remove(action);
                continue;
            }
            if let Some(at) = self.held.get_mut(action) {
                if now >= *at {
                    actions.push(action.clone());
                    *at = if action == "stop" {
                        f64::INFINITY
                    } else {
                        now + 0.16
                    };
                }
            } else {
                let repeat = matches!(action.as_str(), "up" | "down" | "left" | "right");
                let initialized = self.connected.contains(&button.id);
                if initialized && action != "stop" {
                    actions.push(action.clone());
                }
                let at = if !initialized {
                    f64::INFINITY
                } else if action == "stop" {
                    now + 0.9
                } else if repeat {
                    now + 0.45
                } else {
                    f64::INFINITY
                };
                self.held.insert(action.clone(), at);
            }
        }
        self.connected
            .retain(|id| data.iter().any(|r| r.valid && r.id == *id));
        for r in data {
            if r.valid && !self.connected.contains(&r.id) {
                self.connected.push(r.id.clone());
            }
        }
        // Never allow a simultaneous repeat/start to undo a stop in the same poll.
        if actions.len() > 1 {
            for key in ["stop", "back", "pause"] {
                if actions.iter().any(|a| a == key) {
                    return vec![key.to_owned()];
                }
            }
        }
        actions
    }
}

fn session_button(stage: Stage, auto_repeat: bool, key: &str) -> Option<&str> {
    match (stage, key) {
        (Stage::Paused, "pause" | "start") => Some("resume"),
        (Stage::Feedback, "start") if !auto_repeat => Some("repeat"),
        (_, "start") => None,
        (_, "back") => Some("pause"),
        _ => Some(key),
    }
}

fn stale_input(dt: f64, poll_age: Duration) -> bool {
    dt > 0.05 || poll_age > Duration::from_millis(50)
}

// Only report a finished attempt to history after a fresh, complete sample.
fn tick_input(
    session: &mut Training,
    values: [Option<f64>; 3],
    rotation: f64,
    t: f64,
    stale: bool,
) -> Result<bool, String> {
    let sample = session
        .exercise
        .sample(values, rotation, session.options.angle)
        .inspect_err(|_| session.pause("lostDevice"))?;
    if stale {
        return Ok(false);
    }
    let before = session.summary.attempts;
    session.tick(t, sample);
    Ok(session.summary.attempts != before)
}

fn history_options(session: &Training) -> Options {
    let mut options = session.options.clone();
    if options.mode == "race" {
        options.angle = 135.;
    }
    // At finish, side still describes the attempt that just ended.
    if options.alternate
        && session.exercise.steering()
        && session.summary.attempts > 0
        && session.summary.attempts.is_multiple_of(2)
    {
        options.side *= -1;
    }
    options
}

struct Worker {
    input: Input,
    app: AppHandle,
    bridge: Arc<Bridge>,
    settings: Settings,
    devices_seq: u32,
    focused: bool,
    inspect: bool,
    learning: bool,
    readings: Vec<Reading>,
    filters: Filters,
    values: [Option<f64>; 3],
    session: Option<Training>,
    session_id: u64,
    error: Option<String>,
    buttons: Buttons,
}

impl Worker {
    fn session_active(&self) -> bool {
        self.session.as_ref().is_some_and(|s| {
            !matches!(s.stage, Stage::Paused | Stage::Results)
                && (s.stage != Stage::Feedback || s.options.auto_repeat)
        })
    }
    fn refresh(&mut self) {
        if let Err(e) = self.input.refresh() {
            self.error = Some(format!("directInput|{e}"));
            return;
        }
        self.input.acquire();
        self.input.poll();
        *self.bridge.devices.lock().unwrap() = self.input.devices().cloned().collect();
        self.devices_seq += 1;
    }
    fn halt(&mut self, reason: &'static str) {
        self.buttons = Buttons::default();
        if let Some(s) = &mut self.session {
            s.pause(reason);
        }
    }
    fn start(&mut self, options: Options, t: f64) -> Result<u64, String> {
        if !self.focused || self.inspect {
            return Err("returnTraining".into());
        }
        options.validate()?;
        let ex = simulator::pedal_exercise(&options.simulator_id, &options.profile)?
            .for_options(&options)?;
        let rig = self.settings.rig().clone();
        rig.check_exercise(&ex)?;
        ex.sample(self.values, rig.rotation, options.angle)?;
        self.halt("switchExercise");
        let noise = rig.pedal_noise(&ex);
        self.session_id += 1;
        self.error = None;
        self.session = Some(Training::new(ex, options, noise, t));
        *self.bridge.summary.lock().unwrap() = Summary::default();
        Ok(self.session_id)
    }
    fn action(&mut self, action: &str, t: f64) -> Result<(), String> {
        self.error = None;
        match action {
            "resume" | "repeat" => {
                if !self.focused || self.inspect {
                    return Err("returnTraining".into());
                }
                let session = self
                    .session
                    .as_ref()
                    .filter(|s| s.stage != Stage::Results)
                    .ok_or("noSession")?;
                if action == "resume" && session.stage != Stage::Paused {
                    return Err("notPaused".into());
                }
                if action == "repeat" && session.options.mode == "race" {
                    return Ok(());
                }
                let rig = self.settings.rig().clone();
                rig.check_exercise(&session.exercise)?;
                session
                    .exercise
                    .sample(self.values, rig.rotation, session.options.angle)?;
                if let Some(s) = &mut self.session {
                    s.restart(t);
                }
            }
            "pause" => self.halt("paused"),
            "stop" => {
                if let Some(s) = &mut self.session {
                    s.stop();
                }
            }
            "home" => {
                self.halt("exit");
                self.session = None;
            }
            "clear_error" => {}
            _ => return Err("unknownCommand".into()),
        }
        Ok(())
    }
    fn command(&mut self, command: Command, t: f64) -> Result<bool, String> {
        match command {
            Command::Start(options, reply) => {
                if reply.send(self.start(*options, t)).is_err() {
                    self.halt("startCanceled");
                    self.session = None;
                }
            }
            Command::GreenShown { session_id, run_id } => {
                if self.session_id == session_id
                    && let Some(session) = &mut self.session
                {
                    session.green_shown(run_id);
                }
            }
            Command::Quit => {
                self.input.release();
                return Ok(false);
            }
            Command::Focus(focused) => {
                if self.focused == focused {
                    return Ok(true);
                }
                self.focused = focused;
                self.buttons = Buttons::default();
                self.filters = Filters::default();
                if focused {
                    self.refresh();
                } else {
                    self.halt("focusLost");
                    self.input.release();
                }
            }
            Command::Inspect(on) => {
                self.inspect = on;
                self.learning = false;
                self.buttons = Buttons::default();
                self.halt("configuring");
                if on && self.focused {
                    self.refresh();
                }
            }
            Command::Learning(on) => {
                self.learning = self.inspect && on;
                self.buttons = Buttons::default();
            }
            Command::Configure(settings) => {
                self.halt("profileChanged");
                self.error = None;
                self.filters = Filters::default();
                self.settings = *settings;
                self.values = self.filters.update(self.settings.rig(), &self.readings, 0.);
                self.buttons = Buttons::default();
            }
            Command::Action(a) => self.action(&a, t)?,
        }
        Ok(true)
    }
    fn run(&mut self, rx: Receiver<Command>) {
        let origin = Instant::now();
        let timer = Timer::default();
        let mut next = origin;
        let mut last = origin;
        let mut published = origin;
        let mut refresh = origin;
        let mut seq = 0;
        if self.focused {
            self.refresh();
        }
        loop {
            let start = Instant::now();
            let dt = start.duration_since(last).as_secs_f64();
            last = start;
            let t = start.duration_since(origin).as_secs_f64();
            let mut changed = false;
            for cmd in rx.try_iter() {
                changed = true;
                match self.command(cmd, t) {
                    Ok(false) => return,
                    Ok(true) => (),
                    Err(e) => {
                        self.error = Some(e);
                    }
                }
            }
            if self.focused {
                if !self.session_active() && start.duration_since(refresh).as_secs_f64() >= 1.5 {
                    refresh = start;
                    self.refresh();
                }
                self.input.poll();
                if self
                    .input
                    .readings()
                    .zip(&self.readings)
                    .any(|(new, old)| new.valid != old.valid)
                {
                    *self.bridge.devices.lock().unwrap() = self.input.devices().cloned().collect();
                    self.devices_seq += 1;
                }
                self.input.copy_readings(&mut self.readings);
                self.values = self.filters.update(self.settings.rig(), &self.readings, dt);
                // Do not score a stale sample using the timestamp from before Poll.
                let after_poll = Instant::now();
                let stale = stale_input(dt, after_poll.duration_since(start));
                if stale && self.session_active() {
                    self.buttons = Buttons::default();
                    self.session.as_mut().unwrap().input_gap(t);
                }
                if !stale && !self.learning {
                    let actions = self.buttons.events(self.settings.rig(), &self.readings, t);
                    for action in actions {
                        if let Some(s) = &self.session
                            && s.stage != Stage::Results
                            && matches!(
                                action.as_str(),
                                "start" | "pause" | "repeat" | "stop" | "back"
                            )
                        {
                            let Some(a) = session_button(s.stage, s.options.auto_repeat, &action)
                            else {
                                continue;
                            };
                            if let Err(e) = self.action(a, t) {
                                self.error = Some(e);
                            }
                        } else if let Err(e) = self.app.emit("control", &action) {
                            self.error = Some(e.to_string());
                        }
                    }
                }
                if self.session_active() {
                    let session = self.session.as_mut().unwrap();
                    match tick_input(session, self.values, self.settings.rig().rotation, t, stale) {
                        Err(e) => {
                            self.buttons = Buttons::default();
                            self.error = Some(e);
                        }
                        Ok(false) => {}
                        Ok(true) => {
                            *self.bridge.summary.lock().unwrap() = session.summary.clone();
                            if let Err(e) = self.bridge.history.store(
                                self.session_id,
                                &history_options(session),
                                session.frame().session_time,
                                &session.summary,
                            ) {
                                self.error = Some(e);
                            }
                        }
                    }
                }
            } else {
                self.values = [None; 3];
            }
            if (changed || start.duration_since(published).as_millis() >= 8)
                && let Ok(mut view) = self.bridge.view.try_lock()
            {
                seq += 1;
                view.seq = seq;
                view.session_id = self.session_id;
                view.devices_seq = self.devices_seq;
                if let Some(session) = &self.session {
                    view.profile.clone_from(&session.exercise.id);
                } else {
                    view.profile.clear();
                }
                view.values = self.values;
                if self.inspect && self.focused {
                    view.raw.clone_from(&self.readings)
                } else {
                    view.raw.clear()
                }
                view.frame = self.session.as_ref().map(Training::frame);
                view.error.clone_from(&self.error);
                view.poll_ms = dt * 1000.;
                view.work_us = start.elapsed().as_secs_f64() * 1e6;
                published = start;
            }
            let hz = if !self.focused {
                10
            } else if self.session_active() {
                self.settings.rig().hz
            } else if self.inspect {
                60
            } else {
                40
            };
            let step = Duration::from_secs_f64(1. / f64::from(hz));
            next += step;
            if next <= Instant::now() {
                next = Instant::now() + step
            }
            timer.until(next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::catalog;
    use crate::settings::Button;
    #[test]
    fn pause_does_not_restart_a_manual_feedback_screen() {
        for key in ["pause", "start"] {
            assert_eq!(session_button(Stage::Paused, false, key), Some("resume"));
        }
        assert_eq!(
            session_button(Stage::Feedback, false, "start"),
            Some("repeat")
        );
        assert_eq!(
            session_button(Stage::Feedback, false, "repeat"),
            Some("repeat")
        );
        assert_eq!(
            session_button(Stage::Feedback, false, "pause"),
            Some("pause")
        );
        assert_eq!(session_button(Stage::Feedback, true, "start"), None);
        assert_eq!(session_button(Stage::Active, true, "start"), None);
        assert_eq!(session_button(Stage::Active, true, "pause"), Some("pause"));
    }

    #[test]
    fn blocked_poll_is_rejected_even_with_a_short_step() {
        assert!(!stale_input(0.05, Duration::from_millis(50)));
        assert!(stale_input(0.004, Duration::from_millis(51)));
        assert!(stale_input(0.051, Duration::from_millis(1)));
    }

    #[test]
    fn stored_side_is_the_initial_direction_in_alternating_sessions() {
        for id in ["trail-linear", "brake-linear"] {
            let ex = catalog().into_iter().find(|e| e.id == id).unwrap();
            let options = Options {
                profile: id.into(),
                alternate: true,
                side: -1,
                ..Default::default()
            };
            let mut s = Training::new(ex, options, 0., 0.);
            for n in 1..=4 {
                s.summary.attempts = n;
                s.options.side = if n % 2 == 0 && id == "trail-linear" {
                    1
                } else {
                    -1
                };
                assert_eq!(history_options(&s).side, -1);
            }
            s.options.alternate = false;
            assert_eq!(history_options(&s).side, s.options.side);
        }
    }

    #[test]
    fn lost_device_and_missing_axis_do_not_score_zero() {
        let ex = catalog().into_iter().find(|e| e.group == "corner").unwrap();
        assert!(ex.sample([Some(0.), None, Some(0.)], 900., 90.).is_err());
    }

    #[test]
    fn pedal_disconnect_pauses_only_when_a_required_channel_is_lost() {
        let ex = simulator::pedal_exercise("universal", "gas-open").unwrap();
        let options = Options {
            profile: ex.id.clone(),
            signal: false,
            delay: 0,
            ..Default::default()
        };
        let mut session = Training::new(ex, options, 0., 0.);
        let gas = |value| [None, Some(value), None];
        for i in 1..=100 {
            let value = if i < 90 { 0. } else { 0.2 };
            assert!(!tick_input(&mut session, gas(value), 900., i as f64 / 250., false).unwrap());
        }
        assert_eq!(session.stage, Stage::Active);
        assert_eq!(
            tick_input(&mut session, [None; 3], 900., 0.404, false).unwrap_err(),
            "needThrottle"
        );
        assert_eq!(session.stage, Stage::Paused);
        assert_eq!(session.frame().reason, Some("lostDevice"));
        assert!(!tick_input(&mut session, gas(0.), 900., 0.408, false).unwrap());
        assert_eq!(session.stage, Stage::Paused);
        assert_eq!(session.summary.attempts, 0);
        session.restart(1.);
        assert!(!tick_input(&mut session, gas(0.), 900., 1.004, false).unwrap());
        assert_eq!(session.stage, Stage::Prepare);
    }

    #[test]
    fn held_stop_overrides_simultaneous_start_and_pause() {
        let mut rig = Rig::default();
        for (code, key) in ["stop", "pause", "start"].into_iter().enumerate() {
            rig.buttons.insert(
                key.into(),
                Button {
                    id: "a".into(),
                    code,
                },
            );
        }
        let mut r = Reading {
            id: "a".into(),
            valid: true,
            ..Reading::default()
        };
        let mut b = Buttons::default();
        b.events(&rig, std::slice::from_ref(&r), 0.);
        r.down.push(0);
        b.events(&rig, std::slice::from_ref(&r), 1.);
        r.down.extend([1, 2]);
        assert_eq!(b.events(&rig, &[r], 2.), ["stop"]);
    }

    #[test]
    fn held_button_on_reconnected_controller_is_ignored_until_release() {
        let mut rig = Rig::default();
        rig.buttons.insert(
            "start".into(),
            Button {
                id: "pad".into(),
                code: 4,
            },
        );
        let mut b = Buttons::default();
        let mut input = [Reading {
            id: "pad".into(),
            valid: true,
            down: vec![4],
            ..Default::default()
        }];
        assert!(b.events(&rig, &input, 0.).is_empty());
        assert!(b.events(&rig, &[], 1.).is_empty());
        assert!(b.events(&rig, &input, 2.).is_empty());
        input[0].down.clear();
        b.events(&rig, &input, 2.1);
        input[0].down.push(4);
        assert_eq!(b.events(&rig, &input, 2.2), ["start"]);
    }
    #[test]
    fn edge_and_hold() {
        let mut rig = Rig::default();
        rig.buttons.insert(
            "stop".into(),
            Button {
                id: "a".into(),
                code: 1,
            },
        );
        let mut r = Reading {
            id: "a".into(),
            valid: true,
            ..Reading::default()
        };
        let mut b = Buttons::default();
        b.events(&rig, &[r.clone()], 0.);
        r.down.push(1);
        assert!(b.events(&rig, &[r.clone()], 1.).is_empty());
        assert_eq!(b.events(&rig, &[r.clone()], 2.), ["stop"]);
        assert!(b.events(&rig, &[r], 3.).is_empty());
    }
}
