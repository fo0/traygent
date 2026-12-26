//! The Dev Drive commands (docs/SPEC.md → Dev Drive, ADR-0023). Each runs only because the
//! user chose it in the panel: reading is free, creating asks Windows for administrator
//! rights, moving follows the panel's own question.
use crate::desktop::{work, NativeState, FAILED};
use crate::desktop_ipc::{logged, logged_own};
use crate::desktop_updates::EXIT_GATE;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{ipc::Channel, AppHandle, Manager};
use traygent_core::app_log;
use traygent_core::detect::{Host, RealFs};
use traygent_core::dev_drive::{
    self,
    create::{self, NewDevDrive},
    relocate::{self, Move, Progress},
    DevDrives,
};
use traygent_core::i18n::Text;
use traygent_core::service::{self, DevDrivePlan, DevDriveTarget};
use traygent_core::Snapshot;

const BUSY: Text = Text::new(
    "A Dev Drive task is already running.",
    "Eine Dev-Drive-Aufgabe läuft bereits.",
);

const UPDATE_WAITS: Text = Text::new(
    "A Dev Drive task is running. Install the update after that.",
    "Eine Dev-Drive-Aufgabe läuft gerade. Bitte das Update danach installieren.",
);
/// How long an exit waits for a move to take itself back: the file it copies and the names.
const EXIT_WAIT: Duration = Duration::from_secs(10);

/// One creation or move at a time.
#[derive(Default)]
pub struct DevDriveState {
    busy: AtomicBool,
    cancel: AtomicBool,
    /// Between the first look at the project and the last file of its old folder.
    moving: AtomicBool,
}

struct Busy<'a>(&'a DevDriveState);

impl DevDriveState {
    fn begin(&self) -> Result<Busy<'_>, String> {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| BUSY)?;
        self.cancel.store(false, Ordering::SeqCst);
        Ok(Busy(self))
    }

    /// For „Installieren“, whose installer ends Traygent. Asked after the exit gate closed,
    /// so nothing begins behind its back.
    pub(crate) fn refuse_while_busy(&self) -> Result<(), String> {
        match self.busy.load(Ordering::SeqCst) {
            true => Err(UPDATE_WAITS.into()),
            false => Ok(()),
        }
    }

    /// „Traygent beenden“: nothing begins any more, and a move that has not switched over yet
    /// takes itself back.
    pub(crate) fn end(&self) {
        EXIT_GATE.close().stay_closed();
        self.stop_move(EXIT_WAIT);
    }

    /// Cancels again and again: a move that is just beginning clears the mark first.
    fn stop_move(&self, patience: Duration) {
        let deadline = Instant::now() + patience;
        while self.moving.load(Ordering::SeqCst) && Instant::now() < deadline {
            self.cancel.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Marks a move from begin to end, on every way out.
struct Moving<'a>(&'a AtomicBool);

impl<'a> Moving<'a> {
    fn begin(state: &'a DevDriveState) -> Self {
        state.moving.store(true, Ordering::SeqCst);
        Self(&state.moving)
    }
}

impl Drop for Moving<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::SeqCst);
    }
}

/// A moved project: where it is now and the rows that follow it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevDriveMoved {
    folder: String,
    snapshot: Snapshot,
    /// The project moved, but something of the old folder is left.
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|_| FAILED.to_string())?
}

async fn overview(location: Option<String>) -> Result<DevDrives, String> {
    blocking(move || {
        let profile = Host::current().user_profile;
        dev_drive::overview(location.as_deref(), profile.as_deref())
    })
    .await
}

/// The Dev Drives of this PC and what a new one could be; `location` is the folder chosen for
/// its file.
#[tauri::command]
pub async fn dev_drives(location: Option<String>) -> Result<DevDrives, String> {
    logged("dev_drives", overview(location)).await
}

/// Creates a Dev Drive after Windows asked for administrator rights; answers with the new
/// overview.
#[tauri::command]
pub async fn create_dev_drive(app: AppHandle, request: NewDevDrive) -> Result<DevDrives, String> {
    let started = Instant::now();
    let created = async {
        let state = app.state::<DevDriveState>();
        // In this order: whoever closes the gate then sees the task, or the task the gate.
        let _busy = state.begin()?;
        let _pass = EXIT_GATE.enter()?;
        let activity = app.state::<crate::desktop_auto_update::ActivityState>();
        let _dialog = activity.dialog();
        let owner = owner(&app);
        let created = blocking(move || create::run(&request, owner)).await;
        // The Windows prompt took the focus, and with it the popup: its answer shows here.
        crate::desktop_log::popup(true, "dev-drive");
        if let Err(error) = crate::tray_popup::show(&app) {
            crate::desktop_log::popup_failed(&error);
        }
        created?;
        overview(None).await
    };
    let created = logged_own("create_dev_drive", created).await;
    log("create", created.as_ref().map(|_| String::new()), started);
    created
}

/// The panel's window handle, so the Windows prompt opens in front of it.
fn owner(app: &AppHandle) -> isize {
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        return window.hwnd().map_or(0, |handle| handle.0 as isize);
    }
    let _ = app;
    0
}

/// Whether the project has to move before it can start on the drive; changes nothing.
#[tauri::command]
pub async fn dev_drive_plan(
    app: AppHandle,
    target: DevDriveTarget,
) -> Result<DevDrivePlan, String> {
    let plan = work(app, move |service| {
        service.dev_drive_plan(&target, &Host::current(), &RealFs)
    });
    logged("dev_drive_plan", plan).await
}

/// Moves the project of a [`dev_drive_plan`] the user agreed to; none when they cancelled it.
/// Sessions cannot start in it meanwhile; an app update waits.
#[tauri::command]
pub async fn move_to_dev_drive(
    app: AppHandle,
    target: DevDriveTarget,
    on_progress: Channel<Progress>,
) -> Result<Option<DevDriveMoved>, String> {
    let started = Instant::now();
    let mut facts = String::new();
    let moved = async {
        let state = app.state::<DevDriveState>();
        let _busy = state.begin()?;
        // The gate last, as above.
        let _moving = Moving::begin(&state);
        let _pass = EXIT_GATE.enter()?;
        run_move(&app, target, on_progress, &mut facts).await
    };
    let moved = logged_own("move_to_dev_drive", moved).await;
    log("move", moved.as_ref().map(|_| facts), started);
    moved
}

async fn run_move(
    app: &AppHandle,
    target: DevDriveTarget,
    on_progress: Channel<Progress>,
    facts: &mut String,
) -> Result<Option<DevDriveMoved>, String> {
    let drive = target.drive;
    let (from, to) = work(app.clone(), move |service| {
        service.begin_move(&target, &Host::current(), &RealFs)
    })
    .await?;
    let (source, place, handle) = (from.clone(), to.clone(), app.clone());
    // Without the service lock: the panel stays usable however long this takes.
    let copied = blocking(move || {
        let state = handle.state::<DevDriveState>();
        relocate::run(&Move {
            from: Path::new(&source),
            to: Path::new(&place),
            nonce: &service::nonce(),
            free: dev_drive::free(drive),
            cancel: &state.cancel,
            progress: &|progress| {
                let _ = on_progress.send(progress);
            },
        })
    })
    .await;
    let moved = match copied {
        Ok(moved) => moved,
        Err(error) => {
            app.state::<NativeState>().lock().end_move();
            if relocate::cancelled(&error) {
                *facts = " cancelled".into();
                return Ok(None);
            }
            return Err(error);
        }
    };
    *facts = format!(" files={} bytes={}", moved.files, moved.bytes);
    // The rows follow before the old folder goes: whatever happens now, they name the project.
    let folder = to.clone();
    let snapshot = work(app.clone(), move |service| {
        Ok(service.finish_move(&from, &to))
    })
    .await?;
    let left = blocking(move || Ok(moved.clean_up().err())).await?;
    let warning = left.map(|left| {
        let left = left.display();
        traygent_core::tr!(
            en: "The project moved. Something of the old folder could not be deleted: “{left}”.",
            de: "Das Projekt ist verschoben. Vom alten Ordner ließ sich etwas nicht löschen: „{left}“."
        )
    });
    Ok(Some(DevDriveMoved {
        folder,
        snapshot,
        warning,
    }))
}

/// Stops a move while it still copies; the project then stays where it is.
#[tauri::command]
pub fn cancel_dev_drive_move(state: tauri::State<'_, DevDriveState>) -> Result<(), String> {
    crate::desktop_ipc::logged_sync("cancel_dev_drive_move", || {
        state.cancel.store(true, Ordering::SeqCst);
        Ok(())
    })
}

fn log(action: &str, outcome: Result<String, &String>, started: Instant) {
    let outcome = match &outcome {
        Ok(facts) => Ok(facts.as_str()),
        Err(error) => Err(error.as_str()),
    };
    app_log::info(&app_log::lines::dev_drive(
        action,
        outcome,
        started.elapsed(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exit_waits_until_the_move_took_itself_back() {
        let state = DevDriveState::default();
        // Nothing moves: at once.
        state.stop_move(Duration::from_secs(60));
        let (began, begun) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let _busy = state.begin().unwrap();
                let _moving = Moving::begin(&state);
                began.send(()).unwrap();
                while !state.cancel.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
            });
            begun.recv().unwrap();
            state.stop_move(Duration::from_secs(60));
            assert!(!state.moving.load(Ordering::SeqCst));
        });
        assert!(state.begin().is_ok());
    }

    #[test]
    fn an_exit_does_not_wait_forever() {
        let state = DevDriveState::default();
        let _moving = Moving::begin(&state);
        state.stop_move(Duration::from_millis(50));
        assert!(state.moving.load(Ordering::SeqCst));
    }

    #[test]
    fn a_second_task_and_an_update_are_refused_while_one_runs() {
        let state = DevDriveState::default();
        let busy = state.begin().unwrap();
        assert_eq!(state.begin().err().unwrap(), BUSY.get());
        assert_eq!(state.refuse_while_busy().unwrap_err(), UPDATE_WAITS.get());
        drop(busy);
        assert!(state.refuse_while_busy().is_ok());
        assert!(state.begin().is_ok());
    }
}
