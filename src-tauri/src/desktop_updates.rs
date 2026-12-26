//! In-app updates. Standard unsigned builds install
//! the release's NSIS EXE after verifying its published size and SHA-256; builds with a
//! compiled-in updater key install Tauri-signed packages instead. Either way one
//! `install_update` call downloads, verifies and starts the installer, then Traygent exits.
use crate::desktop_dev_drive::DevDriveState;
use serde::Serialize;
use std::{
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use traygent_core::app_log;
use traygent_core::i18n::Text;
use traygent_core::updates::exit_gate::{Closing, ExitGate};
use traygent_core::updates::{self, installer, Installer, UpdateInfo, CHECK_FAILED};

/// Closed while an installer starts and Traygent exits for it (#203): the entry points whose
/// work the exit would cut short hold a pass while they run and are refused once it closed.
pub(crate) static EXIT_GATE: ExitGate = ExitGate::new();

/// What the last successful check found; `install_update` installs only this.
#[derive(Clone)]
pub(crate) enum Candidate {
    Signed(Box<Update>),
    Release(Installer),
}

#[derive(Default)]
pub struct UpdateState {
    pending: Mutex<Option<Candidate>>,
    busy: AtomicBool,
    /// The version whose automatic install failed in this session; never retried by itself
    /// before the next start (ADR-0020).
    auto_failed: Mutex<Option<String>>,
}

pub(crate) struct Busy<'a>(&'a AtomicBool);
impl UpdateState {
    pub(crate) fn begin(&self) -> Result<Busy<'_>, String> {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| BUSY)?;
        Ok(Busy(&self.busy))
    }
    fn set(&self, candidate: Option<Candidate>) -> Result<(), String> {
        *self.pending.lock().map_err(|_| SERVICE_UNAVAILABLE)? = candidate;
        Ok(())
    }
    /// The checked candidate, if any.
    pub(crate) fn candidate(&self) -> Result<Option<Candidate>, String> {
        Ok(self
            .pending
            .lock()
            .map_err(|_| SERVICE_UNAVAILABLE)?
            .clone())
    }
    pub(crate) fn auto_failed(&self, version: &str) -> bool {
        self.auto_failed
            .lock()
            .is_ok_and(|failed| failed.as_deref() == Some(version))
    }
    pub(crate) fn fail_auto(&self, version: &str) {
        if let Ok(mut failed) = self.auto_failed.lock() {
            *failed = Some(version.to_string());
        }
    }
}
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    downloaded: u64,
    total: Option<u64>,
    stage: &'static str,
}
impl DownloadProgress {
    fn stage(stage: &'static str) -> Self {
        Self {
            downloaded: 0,
            total: None,
            stage,
        }
    }
}

const BUSY: Text = Text::new(
    "An update task is already running.",
    "Eine Update-Aufgabe läuft bereits.",
);
const SERVICE_UNAVAILABLE: Text = Text::new(
    "Update service not available.",
    "Update-Dienst nicht verfügbar.",
);
const START_FAILED: Text = Text::new(
    "The installation could not be started.",
    "Installation konnte nicht gestartet werden.",
);
const UNSUPPORTED: Text = Text::new(
    "App updates are available for the Windows x64 version.",
    "App-Updates stehen für die Windows-x64-Version bereit.",
);
const BAD_ADDRESS: Text = Text::new("Update address invalid.", "Update-Adresse ungültig.");
const NO_SIGNATURE: Text = Text::new(
    "Signature missing – the update is not installed.",
    "Signatur fehlt – Update wird nicht installiert.",
);
const NOT_CHECKED: Text = Text::new("Check for updates first.", "Prüfe zuerst auf Updates.");
const DOWNLOAD_FAILED: Text = Text::new(
    "Download or signature check failed – nothing installed.",
    "Download oder Signaturprüfung fehlgeschlagen – nichts installiert.",
);

pub(crate) fn supported() -> Result<(), String> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Ok(())
    } else {
        Err(UNSUPPORTED.into())
    }
}

/// The check, with its result in the log (#109): current, the newer version or the reason.
#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    let checked = crate::desktop_ipc::logged_own("check_update", check(app)).await;
    app_log::info(&match &checked {
        Ok(None) => format!("update check: current {}", env!("CARGO_PKG_VERSION")),
        Ok(Some(info)) => format!("update check: newer version {}", info.version),
        Err(error) => format!("update check failed: reason={error}"),
    });
    checked
}

async fn check(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    supported()?;
    let state = app.state::<UpdateState>();
    let _busy = state.begin()?;
    // A failed check never leaves an older candidate installable.
    state.set(None)?;
    let (info, candidate) = match updater_key() {
        Some(key) => check_signed(&app, key).await?,
        None => {
            let release = tauri::async_runtime::spawn_blocking(|| {
                updates::fetch_latest_release(env!("CARGO_PKG_VERSION"))
            })
            .await
            .map_err(|_| CHECK_FAILED.to_string())??;
            match release {
                Some(release) => (
                    Some(release.info),
                    Some(Candidate::Release(release.installer)),
                ),
                None => (None, None),
            }
        }
    };
    state.set(candidate)?;
    Ok(info)
}

fn updater_key() -> Option<&'static str> {
    option_env!("TRAYGENT_UPDATER_PUBLIC_KEY").filter(|key| !key.trim().is_empty())
}

/// Signed feed of builds with a compiled-in updater key.
async fn check_signed(
    app: &tauri::AppHandle,
    key: &str,
) -> Result<(Option<UpdateInfo>, Option<Candidate>), String> {
    let updater = app
        .updater_builder()
        .pubkey(key)
        .endpoints(vec![updates::ENDPOINT.parse().map_err(|_| BAD_ADDRESS)?])
        .map_err(|_| BAD_ADDRESS)?
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| SERVICE_UNAVAILABLE)?;
    let update = updater.check().await.map_err(|error| match error {
        // A missing manifest (404) is a publishing gap, not a connection problem.
        tauri_plugin_updater::Error::ReleaseNotFound => updates::NO_SIGNED_FEED.to_string(),
        _ => CHECK_FAILED.to_string(),
    })?;
    let Some(mut update) = update else {
        return Ok((None, None));
    };
    updates::validate_update(
        update.download_url.as_str(),
        &update.version,
        env!("CARGO_PKG_VERSION"),
    )?;
    if update.signature.trim().is_empty() {
        return Err(NO_SIGNATURE.into());
    }
    update.timeout = Some(Duration::from_secs(300));
    let info = UpdateInfo {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
        date: update
            .date
            .and_then(|date| updates::format_date(date.unix_timestamp())),
    };
    Ok((Some(info), Some(Candidate::Signed(Box::new(update)))))
}

/// Downloads and verifies the checked update, starts its installer and exits Traygent so
/// the installer can replace the EXE; the installer relaunches the app.
/// Logs the start and a failure (#109); a success ends in the installer, which restarts
/// Traygent, so its line is written right before the installer starts.
#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), String> {
    let installing = install(app, on_progress);
    let installed = crate::desktop_ipc::logged_own("install_update", installing).await;
    if let Err(error) = &installed {
        app_log::info(&format!("update install failed: reason={error}"));
    }
    installed
}

async fn install(
    app: tauri::AppHandle,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), String> {
    supported()?;
    let state = app.state::<UpdateState>();
    let _busy = state.begin()?;
    let candidate = state.candidate()?.ok_or(NOT_CHECKED)?;
    app.state::<DevDriveState>().refuse_while_moving()?;
    match candidate {
        Candidate::Release(asset) => {
            app_log::info(&format!("update install: start version {}", asset.version));
            install_release(&app, asset, on_progress).await
        }
        Candidate::Signed(update) => {
            app_log::info(&format!("update install: start version {}", update.version));
            install_signed(&app, *update, on_progress).await
        }
    }
}

async fn install_release(
    app: &tauri::AppHandle,
    asset: Installer,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), String> {
    let bytes = download_release(&asset, on_progress.clone()).await?;
    // The user's click does not wait for what runs, but nothing new begins from here on.
    let closing = EXIT_GATE.close();
    app.state::<DevDriveState>().refuse_while_moving()?;
    start_release(
        app,
        closing,
        asset,
        bytes,
        &installer::NSIS_UPDATE_ARGS,
        &on_progress,
    )
    .await
}

/// Downloads `asset` with progress; only bytes whose size and SHA-256 match come back.
/// The manual and the automatic install share it (ADR-0020).
pub(crate) async fn download_release(
    asset: &Installer,
    on_progress: Channel<DownloadProgress>,
) -> Result<Vec<u8>, String> {
    let total = asset.size;
    let asset = asset.clone();
    tauri::async_runtime::spawn_blocking(move || {
        installer::download(&asset, |downloaded| {
            let _ = on_progress.send(DownloadProgress {
                downloaded,
                total: Some(total),
                stage: "downloading",
            });
            // The last chunk is in; size and SHA-256 are compared next.
            if downloaded == total {
                let _ = on_progress.send(DownloadProgress::stage("verifying"));
            }
        })
    })
    .await
    .map_err(|_| installer::download_failed())?
}

/// Writes verified bytes to the temp dir, starts the installer with `args` and exits
/// Traygent; the manual install passes [`installer::NSIS_UPDATE_ARGS`], the automatic one
/// [`installer::NSIS_SILENT_UPDATE_ARGS`]. `closing` opens the gate again when the installer
/// does not start.
pub(crate) async fn start_release(
    app: &tauri::AppHandle,
    closing: Closing<'static>,
    asset: Installer,
    bytes: Vec<u8>,
    args: &'static [&'static str],
    on_progress: &Channel<DownloadProgress>,
) -> Result<(), String> {
    // Only verified bytes reach the disk.
    let _ = on_progress.send(DownloadProgress::stage("installing"));
    tauri::async_runtime::spawn_blocking(move || {
        let path = installer::stage(&std::env::temp_dir(), &asset, &bytes)?;
        app_log::info("update install: verified, starting the installer");
        // Per-user NSIS install (`installMode: currentUser`): no elevation needed.
        Command::new(path)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|_| START_FAILED.to_string())
    })
    .await
    .map_err(|_| START_FAILED.to_string())??;
    closing.stay_closed();
    // Nothing prevents `ExitRequested`, so this ends the process and frees the EXE; the
    // installer would otherwise close the running app itself.
    app.exit(0);
    Ok(())
}

async fn install_signed(
    app: &tauri::AppHandle,
    update: Update,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), String> {
    let mut downloaded = 0;
    let mut last_event = Instant::now();
    let verify_channel = on_progress.clone();
    let bytes = update
        .download(
            |length, total| {
                downloaded += length as u64;
                if last_event.elapsed() >= Duration::from_millis(100) || total == Some(downloaded) {
                    let _ = on_progress.send(DownloadProgress {
                        downloaded,
                        total,
                        stage: "downloading",
                    });
                    last_event = Instant::now();
                }
            },
            || {
                let _ = verify_channel.send(DownloadProgress::stage("verifying"));
            },
        )
        .await
        .map_err(|_| DOWNLOAD_FAILED.to_string())?;
    // download() verifies the complete package before returning installable bytes.
    let _ = on_progress.send(DownloadProgress::stage("installing"));
    app_log::info("update install: verified, starting the installer");
    // Opens again when the installer does not start.
    let closing = EXIT_GATE.close();
    app.state::<DevDriveState>().refuse_while_moving()?;
    // On Windows the plugin starts the installer and exits the process itself.
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|_| START_FAILED)?
        .map_err(|_| START_FAILED.to_string())?;
    closing.stay_closed();
    Ok(())
}
