mod acc;
pub mod exercise;
mod history;
pub mod input;
mod runtime;
pub mod scoring;
pub mod settings;
pub mod simulator;
pub mod training;

use runtime::{Bridge, Command, Snapshot};
use settings::{Rig, Settings};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{Manager, State, WindowEvent};

struct App {
    bridge: Arc<Bridge>,
    settings: Mutex<Settings>,
    file: PathBuf,
}

#[tauri::command]
fn get_settings(state: State<'_, App>) -> Settings {
    state.settings.lock().unwrap().clone()
}
#[tauri::command]
fn save_settings(state: State<'_, App>, mut settings: Settings) -> Result<(), String> {
    let mut stored = state.settings.lock().unwrap();
    simulator::pedal_exercise(&settings.options.simulator_id, &settings.options.profile)?;
    settings.prepare_pedal_catalog();
    settings.save(&state.file)?;
    // A language change or favorite does not require restarting the input filters.
    if stored.rig() != settings.rig() {
        state
            .bridge
            .send(Command::Configure(Box::new(settings.clone())))?;
    }
    *stored = settings;
    Ok(())
}
#[tauri::command]
fn get_snapshot(state: State<'_, App>) -> Snapshot {
    state.bridge.view.lock().unwrap().clone()
}
#[tauri::command]
fn get_summary(state: State<'_, App>) -> scoring::Summary {
    state.bridge.summary.lock().unwrap().clone()
}
#[tauri::command]
async fn start_training(state: State<'_, App>, options: settings::Options) -> Result<u64, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    state.bridge.send(Command::Start(options, tx))?;
    rx.recv().map_err(|_| "workerStopped")?
}
#[tauri::command]
async fn history_list(state: State<'_, App>) -> Result<Vec<history::Row>, String> {
    let mut rows = state.bridge.history.rows()?;
    rows.retain(|row| simulator::is_pedal(&row.options.profile));
    Ok(rows)
}
#[tauri::command]
async fn history_detail(state: State<'_, App>, id: i64) -> Result<scoring::Summary, String> {
    state.bridge.history.detail(id)
}
#[tauri::command]
fn list_devices(state: State<'_, App>) -> Vec<input::Device> {
    state.bridge.devices.lock().unwrap().clone()
}
#[tauri::command]
fn preview_axes(state: State<'_, App>, rig: Rig) -> [Option<f64>; 3] {
    let view = state.bridge.view.lock().unwrap();
    let read = |b: &settings::Binding| {
        b.validate(false).ok()?;
        b.read(&view.raw, false)
    };
    [
        rig.brake.as_ref().and_then(read),
        rig.throttle.as_ref().and_then(read),
        None,
    ]
}
#[tauri::command]
fn get_exercises(simulator_id: String) -> Result<Vec<exercise::Exercise>, String> {
    simulator::pedal_catalog(&simulator_id)
}
#[tauri::command]
fn get_simulators() -> &'static [simulator::SimulatorProfile] {
    &simulator::PROFILES
}

#[tauri::command]
fn open_source(simulator_id: String) -> Result<(), String> {
    // Only the embedded URLs can be opened. The webview never supplies a URL.
    let url = simulator::profile(&simulator_id)?
        .url
        .as_deref()
        .filter(|url| url.starts_with("https://"))
        .ok_or("linkUnavailable")?;
    std::process::Command::new("explorer.exe")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("sourceFailed|{e}"))
}
#[tauri::command]
fn inspect_devices(state: State<'_, App>, enabled: bool) -> Result<(), String> {
    state.bridge.send(Command::Inspect(enabled))
}
#[tauri::command]
fn learn_input(state: State<'_, App>, enabled: bool) -> Result<(), String> {
    state.bridge.send(Command::Learning(enabled))
}
#[tauri::command]
fn training_action(state: State<'_, App>, action: String) -> Result<(), String> {
    state.bridge.send(Command::Action(action))
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let file = app.path().app_config_dir()?.join("settings.json");
            let (mut settings, warning) = match Settings::load(&file) {
                Ok(s) => (s, None),
                Err(e) => (Settings::default(), Some(format!("settingsReset|{e}"))),
            };
            settings.prepare_pedal_catalog();
            let window = app.get_webview_window("main").unwrap();
            let bridge = Bridge::spawn(
                app.handle().clone(),
                window.hwnd()?.0 as usize,
                settings.clone(),
                window.is_focused()?,
                warning,
                history::History::spawn(file.with_file_name("history.sqlite3")),
            );
            app.manage(App {
                bridge,
                settings: Mutex::new(settings),
                file,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let Some(state) = window.try_state::<App>() else {
                return;
            };
            match event {
                WindowEvent::Focused(f) => {
                    let _ = state.bridge.send(Command::Focus(*f));
                }
                WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => state.bridge.close(),
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_snapshot,
            list_devices,
            get_exercises,
            get_simulators,
            open_source,
            inspect_devices,
            learn_input,
            preview_axes,
            get_summary,
            history_list,
            history_detail,
            start_training,
            training_action
        ])
        .build(tauri::generate_context!())
        .expect("SimGym initialization failed")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<App>().bridge.close()
            }
        });
}
