//! The agent-domain IPC commands: settings, detection, launching, recent sessions, folders.
//! Names and arguments are the contract with `src/lib/ipc.ts` (docs/SPEC.md → IPC contract).
use crate::desktop::{work, NativeState};
use crate::desktop_ipc::{logged, logged_own};
use crate::desktop_updates::EXIT_GATE;
use tauri::{AppHandle, Emitter, Manager};
use traygent_core::app_log;
use traygent_core::detect::{self, Host, RealFs, SystemRunner};
use traygent_core::i18n::Text;
use traygent_core::launch::{self, LaunchPlan};
use traygent_core::service::{self, DetectionEnd, Service};
use traygent_core::{
    spawn, AgentId, AppSettings, CloudStart, EnvId, LaunchOptions, LaunchOutcome, LaunchRequest,
    PerAgent, RecentSession,
};

/// Panel event carrying the snapshot of a finished detection.
pub const SNAPSHOT_EVENT: &str = "traygent:snapshot";
const FOLDER_MISSING: Text = Text::new("Folder not found.", "Ordner nicht gefunden.");
const PICK_TITLE: Text = Text::new("Choose a folder", "Ordner wählen");
const PICKED_UNUSABLE: Text = Text::new(
    "The chosen folder cannot be used.",
    "Der gewählte Ordner kann nicht verwendet werden.",
);
const PICK_FAILED: Text = Text::new("Folder selection failed.", "Ordnerauswahl fehlgeschlagen.");
const OPEN_FAILED: Text = Text::new(
    "The folder could not be opened.",
    "Ordner konnte nicht geöffnet werden.",
);

/// Starts a detection on its own thread unless one runs; the finished snapshot is emitted.
pub(crate) fn start_detection(app: &AppHandle, service: &mut Service) {
    if service.begin_detection() {
        run_detection(app, service);
    }
}

/// Runs the detection `service` already marked as begun. `detecting` is cleared on every
/// path: a panicking probe ends as a failed run, a thread that cannot start aborts it.
pub(crate) fn run_detection(app: &AppHandle, service: &mut Service) {
    let images = service.settings().docker.images.clone();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("traygent-detection".into())
        .spawn(move || detection_thread(&app, images));
    if spawned.is_err() {
        service.abort_detection();
    }
}

fn detection_thread(app: &AppHandle, mut images: PerAgent<String>) {
    loop {
        let detection = std::panic::catch_unwind(|| {
            let runner = SystemRunner::probe();
            detect::detect(
                &Host::current(),
                &RealFs,
                &runner,
                &images,
                chrono::Utc::now(),
            )
        })
        .ok();
        let line = app_log::lines::detection(detection.as_ref());
        let state = app.state::<NativeState>();
        crate::desktop_profiles::read_or_sync(&state);
        let mut service = state.lock();
        match service.finish_detection(detection) {
            DetectionEnd::Finished(snapshot) => {
                drop(service);
                app_log::info(&line);
                if let Err(error) = app.emit(SNAPSHOT_EVENT, &snapshot) {
                    eprintln!("Traygent: {error}");
                }
                return;
            }
            // Settings changed the images meanwhile: probe again, still `detecting`.
            DetectionEnd::Rerun => images = service.settings().docker.images.clone(),
        }
    }
}

/// Spawns the plan; a failed wt.exe start falls back to a console window. Returns the plan
/// that ran.
pub(crate) fn start<'a>(
    plan: &'a LaunchPlan,
    fallback: Option<&'a LaunchPlan>,
) -> Result<&'a LaunchPlan, String> {
    match (spawn::spawn(plan), fallback) {
        (Ok(()), _) => Ok(plan),
        (Err(_), Some(console)) => spawn::spawn(console).map(|()| console),
        (Err(error), None) => Err(error),
    }
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    settings: AppSettings,
) -> Result<traygent_core::Snapshot, String> {
    let handle = app.clone();
    let saved = async move {
        // Settings are saved whatever the app update does; only their sync needs the gate,
        // and the start after the update syncs every profile anyway.
        let pass = EXIT_GATE.enter().ok();
        let (plan, changed, line, language_changed) = work(app.clone(), move |service| {
            let saved = service.save_settings(settings)?;
            if saved.start_detection {
                run_detection(&handle, service);
            }
            Ok((
                service.profile_plan(),
                saved.profiles_changed,
                saved.changed,
                saved.language_changed,
            ))
        })
        .await?;
        app_log::info(&line);
        if language_changed {
            crate::desktop_lang::refresh_tray(&app);
        }
        // A changed profile list is synced at once; the statuses are read anew either way.
        // Without the service lock: the settings are saved, whatever the sync does.
        let outcome = crate::desktop_profiles::run_plan(plan, changed && pass.is_some()).await;
        work(app, move |service| {
            if let Ok(outcome) = outcome {
                service.apply_profiles(outcome);
            }
            Ok(service.snapshot())
        })
        .await
    };
    logged("save_settings", saved).await
}

/// The folder on another machine this start would look at first, which the panel asks about
/// (#23); looks at none itself.
#[tauri::command]
pub async fn network_folder(
    app: AppHandle,
    request: LaunchRequest,
) -> Result<Option<String>, String> {
    let asked = work(app, move |service| {
        Ok(service.network_folder(&request, &RealFs))
    });
    logged("network_folder", asked).await
}

/// The user agreed to start in that folder.
#[tauri::command]
pub async fn confirm_network_folder(app: AppHandle, folder: String) -> Result<(), String> {
    let confirmed = work(app, move |service| service.confirm_network_folder(&folder));
    logged("confirm_network_folder", confirmed).await
}

/// Starts a session; its outcome is one log line (#109, #193): its shape as ids, booleans and
/// counts (`app_log::lines::session_start`), then `ok` or the error in the app language —
/// never the folder, the prompt, the repository or an argument's value.
#[tauri::command]
pub async fn launch_session(
    app: AppHandle,
    request: LaunchRequest,
) -> Result<LaunchOutcome, String> {
    let mut shape = request.clone();
    let mut plan = None;
    // An automatic app update waits for the start and its start script (ADR-0020); once it is
    // about to exit, the start is refused before anything runs.
    let started = async {
        let _pass = EXIT_GATE.enter()?;
        let activity = app.state::<crate::desktop_auto_update::ActivityState>();
        // Dropped before the pass, so an update that finds none sees the start's end time.
        let _launching = activity.launch();
        launch(app.clone(), request, &mut plan).await
    };
    let outcome = logged_own("launch_session", started).await;
    let result = outcome.as_ref().map(drop).map_err(String::as_str);
    // Once built, the line describes the request that was launched (its `repo` filled from
    // the folder's origin) and the terminal that ran (the console after a wt.exe fallback).
    let plan = plan.map(|(launched, plan)| {
        shape = launched;
        plan
    });
    app_log::info(&app_log::lines::session_start(
        &shape,
        plan.as_ref(),
        result,
    ));
    outcome
}

/// A cloud start in an existing folder first reads the folder's `origin` (ADR-0018): the
/// validated repository becomes the request's `repo`, which the launch then requires; a
/// request that already names one (▶ of a stored row, the repository form) must name the
/// folder's own, else it is refused. A folder still to be cloned is not read. The Git call
/// runs on a blocking worker without the service lock.
async fn with_cloud_origin(
    app: &AppHandle,
    request: LaunchRequest,
) -> Result<LaunchRequest, String> {
    let probe = request.clone();
    let read = work(app.clone(), move |service| {
        service.cloud_origin_read(&probe, &Host::current(), &RealFs)
    })
    .await?;
    let Some(read) = read else {
        return Ok(request);
    };
    let repo = tauri::async_runtime::spawn_blocking(move || {
        read.run(&traygent_core::repo::origin::GitRunner::default())
    })
    .await
    .map_err(|_| launch::cloud::NEEDS_GITHUB_REPO.to_string())??;
    Ok(LaunchRequest {
        repo: Some(repo),
        ..request
    })
}

/// The start itself; `built` receives the prepared request and its plan once it is built,
/// for the log line — after a fallback, with the console as its terminal.
async fn launch(
    app: AppHandle,
    request: LaunchRequest,
    built: &mut Option<(LaunchRequest, LaunchPlan)>,
) -> Result<LaunchOutcome, String> {
    let request = with_cloud_origin(&app, request).await?;
    let (prepared, plan) = work(app.clone(), move |service| {
        let host = Host::current();
        let prepared = service.prepare_launch(&request, &host, &RealFs, &service::nonce())?;
        let plan = service.launch_sync_plan(&prepared.request);
        Ok((prepared, plan))
    })
    .await?;
    let (agent, env) = (prepared.request.agent, prepared.request.env);
    app_log::debug(|| app_log::lines::session_argv(agent, env, &prepared.plan));
    *built = Some((prepared.request.clone(), prepared.plan.clone()));
    // Every profile of the agent is brought in line before its session starts — without
    // the service lock, so the panel stays responsive during a long first adoption.
    // A sync that broke down (its worker panicked) is a warning like any other sync
    // problem: the session still starts.
    let synced = match plan {
        Some(plan) => Some(crate::desktop_profiles::run_plan(plan, true).await),
        None => None,
    };
    let outcome = work(app.clone(), move |service| {
        // The lock was free meanwhile: the agent may be updating now, the profile gone.
        service.confirm_launch(&prepared.request)?;
        let warning = match synced {
            Some(Ok(synced)) => service.finish_launch_sync(&prepared.request, synced)?,
            Some(Err(_)) => Some(service::SYNC_WARNING.to_string()),
            None => None,
        };
        let warnings: Vec<String> = warning.into_iter().chain(prepared.warning).collect();
        let warning = (!warnings.is_empty()).then(|| warnings.join(" "));
        let ran = start(&prepared.plan, prepared.fallback.as_ref())?.terminal;
        let recent = service.record_launch(&prepared.request, chrono::Utc::now());
        let outcome = LaunchOutcome {
            recent,
            snapshot: service.snapshot(),
            warning,
        };
        Ok((outcome, ran))
    })
    .await?;
    let (outcome, ran) = outcome;
    if let Some((_, plan)) = built.as_mut() {
        plan.terminal = ran;
    }
    // The new terminal should get the focus, not the popup.
    crate::desktop_log::popup(false, "session-start");
    if let Err(error) = crate::tray_popup::hide(&app) {
        crate::desktop_log::popup_failed(&error);
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn remove_recent(app: AppHandle, id: String) -> Result<traygent_core::Snapshot, String> {
    let removed = work(app, move |service| service.remove_recent(&id));
    row_edit("remove", logged_own("remove_recent", removed).await)
}

/// A row edit's outcome in the log (#193): action and `ok` or the reason in the app language.
fn row_edit<T>(action: &str, result: Result<T, String>) -> Result<T, String> {
    let outcome = result.as_ref().map(drop).map_err(String::as_str);
    app_log::info(&app_log::lines::recent_edit(action, outcome));
    result
}

#[tauri::command]
pub async fn restore_recent(
    app: AppHandle,
    recent: RecentSession,
) -> Result<traygent_core::Snapshot, String> {
    let restored = work(app, move |service| service.restore_recent(recent));
    row_edit("restore", logged_own("restore_recent", restored).await)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn update_recent(
    app: AppHandle,
    id: String,
    agent: AgentId,
    env: EnvId,
    options: LaunchOptions,
    ports: Vec<String>,
    profile: Option<String>,
    keep_agent_model: bool,
    docker_socket: bool,
    cloud: Option<CloudStart>,
) -> Result<traygent_core::Snapshot, String> {
    let updated = work(app, move |service| {
        service.update_recent(
            &id,
            agent,
            env,
            options,
            ports,
            profile,
            keep_agent_model,
            docker_socket,
            cloud,
        )
    });
    row_edit("update", logged_own("update_recent", updated).await)
}

/// The native folder dialog, owned by the panel so the popup stays open while it shows.
#[tauri::command]
pub async fn pick_folder(
    app: AppHandle,
    initial: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let activity = app.state::<crate::desktop_auto_update::ActivityState>();
    let _dialog = activity.dialog();
    let handle = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let app = handle;
        let mut dialog = app.dialog().file().set_title(PICK_TITLE.get());
        if let Some(dir) = initial.and_then(|dir| launch::dialog_folder(&dir, &RealFs)) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        dialog
            .blocking_pick_folder()
            .map(|picked| {
                picked
                    .simplified()
                    .into_path()
                    .map(|path| path.to_string_lossy().into_owned())
                    .map_err(|_| PICKED_UNUSABLE.to_string())
            })
            .transpose()
    });
    let picked = async move { picked.await.map_err(|_| PICK_FAILED.to_string())? };
    logged("pick_folder", picked).await
}

/// Opens a terminal running the catalog install command; only ever on an explicit click.
#[tauri::command]
pub async fn install_agent(app: AppHandle, agent: AgentId) -> Result<(), String> {
    let installing = work(app, move |service| {
        let (plan, fallback) = service.prepare_install(agent, &Host::current(), &RealFs)?;
        start(&plan, fallback.as_ref()).map(drop)
    });
    logged("install_agent", installing).await
}

/// Shows an existing folder in Explorer; `normalize_folder` refuses device, stream and
/// reserved-name forms before the path reaches the file system.
#[tauri::command]
pub async fn open_folder(app: AppHandle, path: String) -> Result<(), String> {
    let opened = tauri::async_runtime::spawn_blocking(move || open(&app, &path));
    let opened = async move { opened.await.map_err(|_| OPEN_FAILED.to_string())? };
    logged("open_folder", opened).await
}

/// Off the UI thread: a folder in WSL may start its distribution.
pub(crate) fn open(app: &AppHandle, path: &str) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let folder = launch::normalize_folder(path)?;
    if !std::path::Path::new(&folder).is_dir() {
        return Err(FOLDER_MISSING.to_string());
    }
    app.opener()
        .open_path(folder, None::<&str>)
        .map_err(|_| OPEN_FAILED.to_string())
}
