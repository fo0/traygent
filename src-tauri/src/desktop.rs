//! The desktop shell: tray icon, popup window, IPC commands and the plugins they use.
use crate::desktop_ipc::logged;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{tray::TrayIconBuilder, Manager};
use traygent_core::app_log;
use traygent_core::i18n::Text;
use traygent_core::service::Service;
use traygent_core::Snapshot;

/// The native service state: settings, recent sessions, detection results and the GitHub
/// account. Commands reach it only off the UI thread, through `work` or a short lock that is
/// never held across network or process calls.
pub(crate) struct NativeState {
    pub(crate) service: Mutex<Service>,
}

impl NativeState {
    /// A panic in an earlier operation poisons the lock; every `Service` change is committed
    /// only after it succeeded, so the state behind it is still whole and stays usable.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Service> {
        self.service.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A worker thread that panicked or was cancelled.
pub(crate) const FAILED: Text = Text::new(
    "The task could not be completed.",
    "Aufgabe konnte nicht abgeschlossen werden.",
);

/// Runs `operation` on a blocking worker thread with exclusive access to the native state.
pub(crate) async fn work<T: Send + 'static>(
    app: tauri::AppHandle,
    operation: impl FnOnce(&mut Service) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<NativeState>();
        let mut service = state.lock();
        operation(&mut service)
    })
    .await
    .map_err(|_| FAILED.to_string())?
}

#[tauri::command]
async fn snapshot(app: tauri::AppHandle) -> Result<Snapshot, String> {
    logged("snapshot", work(app, |service| Ok(service.snapshot()))).await
}

/// Returns at once with `detecting: true`; the finished snapshot follows as an event.
#[tauri::command]
async fn refresh_detection(app: tauri::AppHandle) -> Result<Snapshot, String> {
    let handle = app.clone();
    let refreshed = work(app, move |service| {
        crate::desktop_agents::start_detection(&handle, service);
        Ok(service.snapshot())
    });
    logged("refresh_detection", refreshed).await
}

#[tauri::command]
fn hide_panel(app: tauri::AppHandle) -> Result<(), String> {
    crate::desktop_ipc::logged_sync("hide_panel", || {
        crate::desktop_log::popup(false, "panel");
        crate::tray_popup::hide(&app)
    })
}

/// A failed setup or build: under `windows_subsystem` a panic shows nothing, so the reason
/// goes to the local log (#109) — when setup got that far — and stderr, then the app exits.
fn startup_failed(error: &tauri::Error) -> ! {
    eprintln!(
        "{}",
        traygent_core::tr!(
            en: "Traygent could not be started: {error}",
            de: "Traygent konnte nicht gestartet werden: {error}"
        )
    );
    app_log::info(&format!("startup failed: reason={error}"));
    std::process::exit(1);
}

pub fn run() {
    let show_panel = traygent_core::startup::show_on_launch(std::env::args_os());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // A duplicate login launch must neither show nor hide the existing panel.
            if traygent_core::startup::show_on_launch(args) {
                crate::desktop_log::popup(true, "second-instance");
                if let Err(error) = crate::tray_popup::show(app) {
                    crate::desktop_log::popup_failed(&error);
                }
            }
        }))
        .manage(crate::desktop_startup::StartupState::default())
        .manage(crate::tray_popup::Popup::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(crate::desktop_updates::UpdateState::default())
        .manage(crate::desktop_auto_update::ActivityState::default())
        .manage(crate::desktop_dev_drive::DevDriveState::default())
        .setup(move |app| {
            // Before the service, which resolves the stored language against it (ADR-0019).
            traygent_core::i18n::set_system(crate::desktop_lang::system());
            // The log starts before the service, which applies the stored level (#109).
            let mut service = match app.path().app_data_dir() {
                Ok(dir) => {
                    app_log::init(&dir.join(app_log::DIR_NAME));
                    Service::open(dir)
                }
                Err(_) => Service::read_only(traygent_core::store::NO_APP_DATA),
            };
            app_log::info(&app_log::lines::started(
                &app.package_info().version.to_string(),
                app_log::level(),
                traygent_core::i18n::current(),
                crate::desktop_log::os_version().as_ref(),
                !show_panel,
            ));
            let host = traygent_core::detect::Host::current();
            service.set_default_clone_root(traygent_core::repo::default_clone_root(&host));
            service.set_profile_homes(traygent_core::profiles::Homes::of(&host));
            app.manage(NativeState {
                service: Mutex::new(service),
            });
            let state = app.state::<NativeState>();
            let mut service = state.lock();
            crate::desktop_agents::start_detection(app.handle(), &mut service);
            // A loaded account lists its repositories at startup.
            crate::desktop_github::start_listing(app.handle(), &mut service);
            drop(service);
            crate::desktop_agent_updates::start_schedule(app.handle());
            crate::desktop_profiles::start_schedule(app.handle());
            // In the language the service just applied; a save that changes it rebuilds it.
            let menu = crate::desktop_lang::tray_menu(app.handle())?;
            TrayIconBuilder::with_id(crate::desktop_lang::TRAY_ID)
                .icon(tauri::image::Image::from_bytes(include_bytes!(
                    "../icons/32x32.png"
                ))?)
                .tooltip("Traygent")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    crate::desktop_lang::TOGGLE => crate::tray_popup::toggle(app),
                    crate::desktop_lang::QUIT => app.exit(0),
                    // The tray has no surface of its own: a failure is logged only.
                    crate::desktop_lang::LOG_FOLDER => {
                        let _ = crate::desktop_log::open_folder(app);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    crate::tray_popup::tray_event(tray.app_handle(), event);
                })
                .build(app)?;
            // Keep visible:false throughout a login launch; there is no show/hide flash.
            if show_panel {
                crate::desktop_log::popup(true, "startup");
                crate::tray_popup::show(app.handle()).map_err(std::io::Error::other)?;
            }
            Ok(())
        })
        .on_window_event(crate::tray_popup::window_event)
        .invoke_handler(tauri::generate_handler![
            snapshot,
            refresh_detection,
            crate::desktop_agents::save_settings,
            crate::desktop_agents::launch_session,
            crate::desktop_agents::network_folder,
            crate::desktop_agents::confirm_network_folder,
            crate::desktop_agents::remove_recent,
            crate::desktop_agents::restore_recent,
            crate::desktop_agents::update_recent,
            crate::desktop_agents::pick_folder,
            crate::desktop_agents::install_agent,
            crate::desktop_agents::open_folder,
            crate::desktop_dev_drive::dev_drives,
            crate::desktop_dev_drive::create_dev_drive,
            crate::desktop_move::move_plan,
            crate::desktop_move::move_project,
            crate::desktop_move::cancel_move,
            crate::desktop_move::move_leftovers,
            crate::desktop_move::restore_leftover,
            crate::desktop_move::show_leftover,
            crate::desktop_agent_updates::update_agents,
            crate::desktop_quota::get_agent_quota,
            crate::desktop_cloud::codex_cloud_environments,
            crate::desktop_profiles::sync_profiles,
            crate::desktop_profiles::profile_login,
            crate::desktop_profiles::cancel_profile_login,
            crate::desktop_github::github_connect_token,
            crate::desktop_github::github_local_accounts,
            crate::desktop_github::github_import_local,
            crate::desktop_github::github_disconnect,
            crate::desktop_github::github_refresh_repos,
            crate::desktop_startup::autostart_status,
            crate::desktop_startup::set_autostart,
            crate::desktop_startup::open_startup_settings,
            crate::desktop_updates::check_update,
            crate::desktop_updates::install_update,
            crate::desktop_auto_update::auto_install_update,
            crate::desktop_log::open_log_folder,
            hide_panel
        ])
        .build(tauri::generate_context!())
        .unwrap_or_else(|error| startup_failed(&error))
        .run(|app, event| {
            // Every exit („Traygent beenden“, the updater's `app.exit`) passes here: neither a
            // hidden sign-in nor a quota read of the Claude Code CLI may outlive the app (best
            // effort, bounded; a read ends within a poll, so it goes first). A project on its
            // way to a Dev Drive goes back before anything else.
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                app.state::<crate::desktop_dev_drive::DevDriveState>().end();
                use traygent_core::profiles::login;
                traygent_core::quota::end_cli_reads(login::EXIT_WAIT);
                login::end_all(login::EXIT_WAIT);
            }
        });
}
