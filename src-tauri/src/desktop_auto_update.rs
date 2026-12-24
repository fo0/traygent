//! Automatic app updates (ADR-0020): a newer release that a background check found installs
//! by itself — the same download, size and SHA-256 check as „Installieren“, then the NSIS
//! installer runs silently and relaunches Traygent in the tray — but only while the app is
//! idle ([`auto::idle`]) and never twice for one version ([`auto::may_attempt`]).
use crate::desktop::work;
use crate::desktop_updates::{self, Candidate, DownloadProgress, UpdateState, EXIT_GATE};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex, PoisonError,
};
use std::time::Instant;
use tauri::{ipc::Channel, Manager};
use traygent_core::app_log;
use traygent_core::profiles::{login, sync};
use traygent_core::updates::auto::{self, Activity, AutoInstall};
use traygent_core::updates::installer;

/// What the shell does that an automatic install must not cut short.
#[derive(Default)]
pub struct ActivityState {
    launches: AtomicUsize,
    last_launch: Mutex<Option<Instant>>,
    dialogs: AtomicUsize,
}

/// Counts one running session start or native dialog while it lives.
pub(crate) struct InFlight<'a> {
    state: &'a ActivityState,
    launch: bool,
}

impl ActivityState {
    pub(crate) fn launch(&self) -> InFlight<'_> {
        self.launches.fetch_add(1, Ordering::SeqCst);
        InFlight {
            state: self,
            launch: true,
        }
    }
    pub(crate) fn dialog(&self) -> InFlight<'_> {
        self.dialogs.fetch_add(1, Ordering::SeqCst);
        InFlight {
            state: self,
            launch: false,
        }
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        if self.launch {
            // The start script runs from here on; `auto::LAUNCH_GRACE` counts from now.
            *self
                .state
                .last_launch
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
            self.state.launches.fetch_sub(1, Ordering::SeqCst);
        } else {
            self.state.dialogs.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Installs the checked update by itself when the setting is on, the version was never
/// attempted and Traygent is idle; `dialog_open` is the panel's own dialog state when it
/// asked. Answers `deferred` while not idle or once the panel was shown meanwhile, and
/// `declined` when it will not install this candidate; a failed download or check is the
/// error, as for „Installieren“, and is not retried this session.
#[tauri::command]
pub async fn auto_install_update(
    app: tauri::AppHandle,
    dialog_open: bool,
    on_progress: Channel<DownloadProgress>,
) -> Result<AutoInstall, String> {
    let running = install(app, dialog_open, on_progress);
    let outcome = crate::desktop_ipc::logged_own("auto_install_update", running).await;
    if let Err(error) = &outcome {
        app_log::info(&format!("update auto-install failed: reason={error}"));
    }
    outcome
}

async fn install(
    app: tauri::AppHandle,
    dialog_open: bool,
    on_progress: Channel<DownloadProgress>,
) -> Result<AutoInstall, String> {
    let asked = Asked {
        dialog_open,
        openings: crate::tray_popup::openings(&app),
    };
    if desktop_updates::supported().is_err() {
        return Ok(AutoInstall::Declined);
    }
    let state = app.state::<UpdateState>();
    // A manual check or install runs: ask again later.
    let Ok(_busy) = state.begin() else {
        return Ok(AutoInstall::Deferred);
    };
    // Signed builds keep the plugin's passive install, by click only.
    let Some(Candidate::Release(asset)) = state.candidate()? else {
        return Ok(AutoInstall::Declined);
    };
    let version = asset.version.clone();
    if state.auto_failed(&version) {
        return Ok(AutoInstall::Declined);
    }
    let (on, attempted) = work(app.clone(), |service| {
        let attempted = service.app_update_attempt().map(str::to_string);
        Ok((service.settings().auto_install_updates, attempted))
    })
    .await?;
    if !on {
        return Ok(AutoInstall::Declined);
    }
    if !auto::may_attempt(&version, attempted.as_deref()) {
        app_log::info(&format!(
            "update auto-install: skipped version {version}, attempted before"
        ));
        return Ok(AutoInstall::Declined);
    }
    if !auto::idle(&activity(&app, &asked).await?) {
        return Ok(AutoInstall::Deferred);
    }
    app_log::info(&format!("update auto-install: start version {version}"));
    let bytes = match desktop_updates::download_release(&asset, on_progress.clone()).await {
        Ok(bytes) => bytes,
        Err(error) => {
            state.fail_auto(&version);
            return Err(error);
        }
    };
    // The download took a while: someone may have opened the panel meanwhile, and closed it
    // again over a dialog with staged changes. The panel then asks anew on its next tick;
    // with that dialog still open the check above defers before another download.
    // The gate closes before the activity is read (#203): whatever begins from here on is
    // refused, and every return but the installer's start opens it again.
    let closing = match EXIT_GATE.try_close() {
        Some(closing) => closing.if_idle(&activity(&app, &asked).await?),
        None => None,
    };
    let Some(closing) = closing else {
        app_log::info("update auto-install: deferred after the download");
        return Ok(AutoInstall::Deferred);
    };
    let record = version.clone();
    let recorded = work(app.clone(), move |service| {
        service.record_app_update_attempt(&record)
    })
    .await;
    if let Err(error) = recorded {
        state.fail_auto(&version);
        app_log::info(&format!(
            "update auto-install: not started, no attempt record reason={error}"
        ));
        return Ok(AutoInstall::Declined);
    }
    let args = &installer::NSIS_SILENT_UPDATE_ARGS;
    let started =
        desktop_updates::start_release(&app, closing, asset, bytes, args, &on_progress).await;
    if let Err(error) = started {
        state.fail_auto(&version);
        return Err(error);
    }
    Ok(AutoInstall::Started)
}

/// The panel as it was when it asked for the automatic install.
struct Asked {
    dialog_open: bool,
    openings: u64,
}

/// The inputs of [`auto::idle`] as they are right now.
async fn activity(app: &tauri::AppHandle, asked: &Asked) -> Result<Activity, String> {
    let (agent_updates, chrome) = work(app.clone(), |service| {
        Ok((service.agent_updates_running(), service.chrome_in_use()))
    })
    .await?;
    let own = app.state::<ActivityState>();
    // The count first: a start that ends in between has written its time before it left
    // the count (`InFlight::drop`), so it is seen either running or just ended.
    let launching = own.launches.load(Ordering::SeqCst) > 0;
    let since_launch = own
        .last_launch
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .map(|at| at.elapsed());
    Ok(Activity {
        popup_visible: crate::tray_popup::visible(app),
        // After `visible`: a panel shown between the two readings counts as opened.
        popup_opened: crate::tray_popup::openings(app) != asked.openings,
        dialog_open: asked.dialog_open || own.dialogs.load(Ordering::SeqCst) > 0,
        launching,
        since_launch,
        agent_updates,
        profile_sync: sync::busy(),
        sign_in: login::any_running(),
        chrome,
    })
}
