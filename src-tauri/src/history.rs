//! One SQLite owner. The input thread only queues completed attempts.
//! Keep one row per session, including the last and best decimated traces.
use crate::{scoring::Summary, settings::Options};
use rusqlite::{Connection, params};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{self, Sender},
    },
    thread::{self, JoinHandle},
};

#[derive(Serialize)]
pub struct Row {
    id: i64,
    stamp: i64,
    pub(crate) options: Options,
    seconds: f64,
    attempts: u32,
    completed: u32,
    passed: u32,
    deviation: Option<f64>,
    top_streak: u32,
    mean: f64,
    best: f64,
    last: Option<f64>,
}
struct Update {
    serial: u64,
    options: Options,
    seconds: f64,
    summary: Summary,
}
type Reply<T> = Sender<Result<T, String>>;
enum Job {
    Write(Box<Update>),
    List(Reply<Vec<Row>>),
    Read(i64, Reply<Summary>),
    Close,
}
pub struct History {
    tx: Sender<Job>,
    join: Mutex<Option<JoinHandle<()>>>,
}

fn open(path: PathBuf) -> Result<Connection, String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let db = Connection::open(path).map_err(|e| e.to_string())?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS sessions (
        id INTEGER PRIMARY KEY, stamp INTEGER NOT NULL DEFAULT (unixepoch()),
        options TEXT NOT NULL, seconds REAL NOT NULL, attempts INTEGER NOT NULL,
        completed INTEGER NOT NULL, passed INTEGER NOT NULL, deviation REAL,
        top_streak INTEGER NOT NULL, mean REAL NOT NULL, best REAL NOT NULL,
        last REAL, summary TEXT NOT NULL
    )",
    )
    .map_err(|e| e.to_string())?;
    Ok(db)
}

fn write(db: &Connection, u: &Update, id: Option<i64>) -> Result<i64, String> {
    let s = &u.summary;
    let last = s
        .last
        .as_ref()
        .filter(|a| a.completed())
        .map(|a| a.accuracy);
    db.execute(
        "INSERT OR REPLACE INTO sessions
        (id,options,seconds,attempts,completed,passed,deviation,top_streak,mean,best,last,summary)
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            id,
            serde_json::to_string(&u.options).map_err(|e| e.to_string())?,
            u.seconds,
            s.attempts,
            s.completed,
            s.passed,
            s.deviation,
            s.top_streak,
            s.mean,
            s.best,
            last,
            serde_json::to_string(s).map_err(|e| e.to_string())?
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(db.last_insert_rowid())
}
fn list(db: &Connection) -> Result<Vec<Row>, String> {
    let mut stmt = db
        .prepare(
            "SELECT id,stamp,options,seconds,attempts,completed,passed,
        deviation,top_streak,mean,best,last FROM sessions ORDER BY id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let options: String = r.get(2)?;
            let mut options: Options = serde_json::from_str(&options).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            options.identify_legacy();
            Ok(Row {
                id: r.get(0)?,
                stamp: r.get(1)?,
                options,
                seconds: r.get(3)?,
                attempts: r.get(4)?,
                completed: r.get(5)?,
                passed: r.get(6)?,
                deviation: r.get(7)?,
                top_streak: r.get(8)?,
                mean: r.get(9)?,
                best: r.get(10)?,
                last: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}
fn read(db: &Connection, id: i64) -> Result<Summary, String> {
    let data: String = db
        .query_row("SELECT summary FROM sessions WHERE id=?", [id], |r| {
            r.get(0)
        })
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&data).map_err(|e| e.to_string())
}

impl History {
    pub fn spawn(path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let join = thread::Builder::new()
            .name("simgym-history".into())
            .spawn(move || {
                let storage = open(path);
                let mut last = None;
                let mut error = None;
                while let Ok(job) = rx.recv() {
                    let db = storage.as_ref().map_err(|e| format!("historyOffline|{e}"));
                    match job {
                        Job::Write(u) => {
                            let id = last
                                .filter(|(serial, _)| *serial == u.serial)
                                .map(|(_, id)| id);
                            match db.and_then(|db| write(db, &u, id)) {
                                Ok(id) => last = Some((u.serial, id)),
                                Err(e) => error = Some(format!("sessionFailed|{e}")),
                            }
                        }
                        Job::List(reply) => {
                            let result = if let Some(e) = error.take() {
                                Err(e)
                            } else {
                                db.and_then(list)
                            };
                            let _ = reply.send(result);
                        }
                        Job::Read(id, reply) => {
                            let _ = reply.send(db.and_then(|db| read(db, id)));
                        }
                        Job::Close => break,
                    }
                }
            })
            .expect("history thread");
        Self {
            tx,
            join: Mutex::new(Some(join)),
        }
    }
    pub fn store(
        &self,
        serial: u64,
        options: &Options,
        seconds: f64,
        summary: &Summary,
    ) -> Result<(), String> {
        self.tx
            .send(Job::Write(Box::new(Update {
                serial,
                options: options.clone(),
                seconds,
                summary: summary.clone(),
            })))
            .map_err(|_| "historyStopped".into())
    }
    fn request<T>(&self, job: impl FnOnce(Reply<T>) -> Job) -> Result<T, String> {
        let (tx, rx) = mpsc::channel();
        self.tx.send(job(tx)).map_err(|_| "historyStopped")?;
        rx.recv().map_err(|_| "storageSilent")?
    }
    pub fn rows(&self) -> Result<Vec<Row>, String> {
        self.request(Job::List)
    }
    pub fn detail(&self, id: i64) -> Result<Summary, String> {
        self.request(|tx| Job::Read(id, tx))
    }
    pub fn close(&self) {
        if let Some(join) = self.join.lock().unwrap().take() {
            let _ = self.tx.send(Job::Close);
            if join.join().is_err() {
                eprintln!("History worker stopped unexpectedly");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archived_attempt_keeps_actual_curves_and_phase_diagnostics() {
        use crate::{
            exercise::{Sample, catalog},
            scoring::Issue,
            training::{Stage, Training},
        };
        let ex = catalog()
            .into_iter()
            .find(|p| p.id == "brake-linear")
            .unwrap();
        let mut run = Training::new(ex, Options::default(), 0., 0.);
        for i in 0..800 {
            let t = i as f64 / 250.;
            run.tick(
                t,
                Sample {
                    brake: if t < 0.5 { 0. } else { 0.8 },
                    ..Default::default()
                },
            );
            if run.stage == Stage::Feedback {
                break;
            }
        }
        let store = History::spawn(":memory:".into());
        store
            .store(1, &run.options, run.frame().session_time, &run.summary)
            .unwrap();
        let row = store.rows().unwrap().remove(0);
        assert_eq!(row.completed, 1);
        let saved = store.detail(row.id).unwrap();
        assert_eq!(saved.phase_issues[2][&Issue::Outside], 1);
        assert_eq!(saved.phase_means.len(), 3);
        let last = saved.last.unwrap();
        assert_eq!(last.trace, saved.best_attempt.unwrap().trace);
        assert_eq!(last.trace.last().unwrap()[2], 0.8);
        assert_eq!(last.trace.last().unwrap()[0], 2.);
        store.close();
    }
    #[test]
    fn archived_acc_trail_keeps_the_goal_wheel_and_checkpoints_after_reopening() {
        use crate::{
            exercise::{Sample, catalog},
            training::Training,
        };
        let ex = catalog()
            .into_iter()
            .find(|p| p.id == "acc-trail-classic")
            .unwrap();
        let options = Options {
            profile: ex.id.clone(),
            side: -1,
            angle: 105.,
            ..Default::default()
        };
        let mut run = Training::new(ex.clone(), options, 0., 0.);
        let phase = &ex.phases[0];
        for i in 0..700 {
            let t = f64::from(i) / 250.;
            let u = ((t - 1.3) / phase.seconds).clamp(0., 1.);
            run.tick(
                t,
                Sample {
                    brake: phase.target(u),
                    wheel: -105. * u,
                    ..Default::default()
                },
            );
        }
        assert_eq!(run.summary.passed, 1);
        let file = std::env::temp_dir().join(format!("simgym-acc-{}.db", std::process::id()));
        let db = History::spawn(file.clone());
        db.store(1, &run.options, run.frame().session_time, &run.summary)
            .unwrap();
        db.close();
        let db = History::spawn(file.clone());
        let row = db.rows().unwrap().remove(0);
        let summary = db.detail(row.id).unwrap();
        db.close();
        std::fs::remove_file(file).unwrap();
        let last = summary.last.unwrap();
        let a = last.acc.unwrap();
        assert_eq!(a.profile.id, ex.id);
        assert_eq!((a.side, a.angle), (-1, 105.));
        assert_eq!(a.wheel.len(), last.trace.len());
        assert_eq!(a.wheel.last(), Some(&-105.));
        assert_eq!(summary.best_attempt.unwrap().acc.unwrap().wheel, a.wheel);
        for (u, brake) in [0.25, 0.5, 0.75]
            .into_iter()
            .zip(summary.acc.unwrap().checkpoints)
        {
            assert!((brake.unwrap() - phase.target(u)).abs() < 0.001);
        }
    }

    #[test]
    fn rolling_attempts_and_conditions_survive_reopening() {
        use crate::{
            exercise::Sample,
            rolling_config::{RollingOptions, car},
            simulator::pedal_exercise,
            training::{Stage, Training},
        };
        let file = std::env::temp_dir().join(format!("simgym-start-{}.db", std::process::id()));
        let store = History::spawn(file.clone());
        let mut rule = RollingOptions::for_car(car("acc-gt4-porsche-718").unwrap());
        rule.approach = 0.;
        rule.hold_min = 1.;
        rule.hold_max = 1.;
        rule.sprint = 2.5;
        for (i, id) in ["rolling-gas", "rolling-brake"].into_iter().enumerate() {
            let options = Options {
                profile: id.into(),
                rolling: Some(rule.clone()),
                ..Default::default()
            };
            let ex = pedal_exercise("universal", id).unwrap();
            let mut run = Training::new(ex, options, 0., 0.);
            let target = run.frame().rolling.unwrap().target_pedal;
            for step in 0..1000 {
                let t = f64::from(step) / 250.;
                let s = if t >= 1.48 {
                    Sample {
                        throttle: 1.,
                        ..Default::default()
                    }
                } else if i == 0 {
                    Sample {
                        throttle: target,
                        ..Default::default()
                    }
                } else {
                    Sample {
                        throttle: 1.,
                        brake: target,
                        wheel: 0.,
                    }
                };
                run.tick(t, s);
                if run.stage == Stage::Armed {
                    run.green_shown(0);
                }
            }
            assert_eq!(run.summary.passed, 1);
            store
                .store(
                    i as u64,
                    &run.options,
                    run.frame().session_time,
                    &run.summary,
                )
                .unwrap();
        }
        store.close();
        let db = History::spawn(file.clone());
        let rows = db.rows().unwrap();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0].options.profile, rows[1].options.profile);
        for row in rows {
            assert_eq!(row.options.rolling.as_ref(), Some(&rule));
            let saved = db.detail(row.id).unwrap();
            let last = saved.last.unwrap();
            let start = last.rolling.unwrap();
            assert!(start.end_speed > start.green_speed);
            assert!((last.reaction.unwrap() - 0.18).abs() <= 0.004001);
            assert_eq!(
                start.end_speed,
                saved.best_attempt.unwrap().rolling.unwrap().end_speed
            );
        }
        db.close();
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn legacy_rows_are_readable_but_versioned_separately() {
        let db = open(":memory:".into()).unwrap();
        for (profile, sim) in [("acc-medium", "acc-gt3"), ("brake-linear", "universal")] {
            let options = serde_json::json!({"profile":profile}).to_string();
            db.execute("INSERT INTO sessions(options,seconds,attempts,completed,passed,top_streak,mean,best,summary)
                VALUES (?,1,1,1,1,1,1,1,'{}')",[&options]).unwrap();
            let row = list(&db).unwrap().remove(0);
            assert_eq!(row.options.simulator_id, sim);
            assert_eq!(row.options.profile_version, 0);
            assert_eq!(row.options.profile, profile);
            assert_eq!(
                db.query_row("SELECT options FROM sessions WHERE id=?", [row.id], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
                options
            );
        }
    }

    #[test]
    fn history_updates_one_session_and_drains_on_close() {
        let file = std::env::temp_dir().join(format!("simgym-history-{}.db", std::process::id()));
        let history = History::spawn(file.clone());
        let mut s = Summary::default();
        for n in 1..=3 {
            s.attempts = n;
            history.store(1, &Options::default(), n as f64, &s).unwrap();
        }
        let rows = history.rows().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(history.detail(rows[0].id).unwrap().attempts, 3);
        history.store(2, &Options::default(), 10., &s).unwrap();
        history.close();
        let reloaded = History::spawn(file.clone());
        let rows = reloaded.rows().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].seconds, 10.);
        reloaded.close();
        std::fs::remove_file(file).unwrap();
    }
}
