//! The Dev Drive commands (docs/SPEC.md → Dev Drive, ADR-0023), and that only one creation
//! or move (`desktop_move.rs`) runs at a time. Each runs only because the user chose it in the
//! panel: reading is free, creating asks Windows for administrator rights.
use crate::desktop::FAILED;
use crate::desktop_ipc::{logged, logged_own};
use crate::desktop_updates::EXIT_GATE;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use traygent_core::app_log;
use traygent_core::detect::Host;
use traygent_core::dev_drive::{
    self,
    create::{self, NewDevDrive},
    DevDrives,
};
use traygent_core::i18n::Text;

const BUSY: Text = Text::new(
    "A Dev Drive is being created or a project moved already.",
    "Es wird bereits ein Dev Drive angelegt oder ein Projekt verschoben.",
);

const UPDATE_WAITS: Text = Text::new(
    "A Dev Drive is being created or a project moved. Install the update after that.",
    "Es wird gerade ein Dev Drive angelegt oder ein Projekt verschoben. Bitte das Update danach installieren.",
);
/// How long an exit waits for a move to take itself back: the file it copies and the names,
/// for WSL also the answers of the distribution.
const EXIT_WAIT: Duration = Duration::from_secs(30);

/// One creation or move at a time.
#[derive(Default)]
pub struct DevDriveState {
    busy: AtomicBool,
    pub(crate) cancel: AtomicBool,
    /// Between the first look at the project and the last file of its old folder.
    moving: AtomicBool,
}

pub(crate) struct Busy<'a>(&'a DevDriveState);

impl DevDriveState {
    pub(crate) fn begin(&self) -> Result<Busy<'_>, String> {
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
pub(crate) struct Moving<'a>(&'a AtomicBool);

impl<'a> Moving<'a> {
    pub(crate) fn begin(state: &'a DevDriveState) -> Self {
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

pub(crate) async fn blocking<T: Send + 'static>(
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
    log(
        "dev drive create",
        created.as_ref().map(|_| String::new()),
        started,
    );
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

pub(crate) fn log(action: &str, outcome: Result<String, &String>, started: Instant) {
    let outcome = match &outcome {
        Ok(facts) => Ok(facts.as_str()),
        Err(error) => Err(error.as_str()),
    };
    app_log::info(&app_log::lines::storage(action, outcome, started.elapsed()));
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
