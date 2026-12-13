//! The local log from the shell (#109): the `open_log_folder` command (Settings → App
//! „Protokoll“ → „Ordner öffnen“) and the tray's „Log-Ordner öffnen“. The log itself is
//! `traygent_core::app_log`; its level is a setting, saved through `save_settings`.
use traygent_core::app_log;
use traygent_core::i18n::Text;

const OPEN_FAILED: Text = Text::new(
    "The log folder could not be opened.",
    "Log-Ordner konnte nicht geöffnet werden.",
);

/// Creates the log folder if it is missing and shows it in Explorer.
#[tauri::command]
pub async fn open_log_folder(app: tauri::AppHandle) -> Result<(), String> {
    let opened = async move {
        tauri::async_runtime::spawn_blocking(move || open_folder(&app))
            .await
            .map_err(|_| OPEN_FAILED.to_string())?
    };
    crate::desktop_ipc::logged_own("open_log_folder", opened).await
}

/// The folder's opening for the command and the tray; a failure is logged too.
pub(crate) fn open_folder(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let opened = app_log::dir()
        .filter(|dir| std::fs::create_dir_all(dir).is_ok())
        .is_some_and(|dir| {
            app.opener()
                .open_path(dir.to_string_lossy().into_owned(), None::<&str>)
                .is_ok()
        });
    if opened {
        return Ok(());
    }
    app_log::info(&format!("log folder: {OPEN_FAILED}"));
    Err(OPEN_FAILED.to_string())
}

/// A popup that could not be shown or hidden: stderr for a development run, the log too.
pub(crate) fn popup_failed(error: &str) {
    eprintln!("Traygent popup: {error}");
    app_log::info(&format!("popup failed: reason={error}"));
}

/// The panel shown or hidden at `debug`, with its cause (#193).
pub(crate) fn popup(shown: bool, cause: &str) {
    app_log::debug(|| app_log::lines::popup(shown, cause));
}

/// The Windows build and release for the start line (#193), from the registry key every
/// Windows 10/11 has; `None` when it cannot be read or off Windows.
#[cfg(windows)]
pub(crate) fn os_version() -> Option<app_log::lines::OsVersion> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let build: String = key.get_value("CurrentBuild").ok()?;
    let build = match key.get_value::<u32, _>("UBR") {
        Ok(revision) => format!("{build}.{revision}"),
        Err(_) => build,
    };
    Some(app_log::lines::OsVersion {
        build,
        release: key.get_value("DisplayVersion").unwrap_or_default(),
    })
}

#[cfg(not(windows))]
pub(crate) fn os_version() -> Option<app_log::lines::OsVersion> {
    None
}
