//! „Environments abrufen“ (ADR-0018): the Codex Cloud environments, read on a click.
use crate::desktop::{NativeState, FAILED};
use tauri::{AppHandle, Manager};
use traygent_core::{cloud_envs, CodexCloudEnvironment};

/// Reads with the saved settings, off the UI thread and without holding the service lock
/// across the request; writes nothing.
#[tauri::command]
pub async fn codex_cloud_environments(
    app: AppHandle,
) -> Result<Vec<CodexCloudEnvironment>, String> {
    let read = tauri::async_runtime::spawn_blocking(move || {
        let settings = app.state::<NativeState>().lock().settings().clone();
        cloud_envs::read(&settings)
    });
    let read = async move { read.await.map_err(|_| FAILED.to_string())? };
    crate::desktop_ipc::logged("codex_cloud_environments", read).await
}
