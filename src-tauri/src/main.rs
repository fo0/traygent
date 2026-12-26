#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod desktop_agent_updates;
mod desktop_agents;
mod desktop_auto_update;
mod desktop_cloud;
mod desktop_dev_drive;
mod desktop_github;
mod desktop_ipc;
mod desktop_lang;
mod desktop_log;
mod desktop_move;
mod desktop_profiles;
mod desktop_quota;
mod desktop_startup;
mod desktop_updates;
#[cfg(windows)]
mod docker_credential;
mod tray_popup;

fn main() {
    #[cfg(windows)]
    if let Some(code) = docker_credential::handle() {
        std::process::exit(code);
    }
    // Before Tauri's single-instance handler, which would hand the call to a running tray.
    let config = traygent_core::launch::docker::claude_config::handle(
        std::env::args_os().skip(1),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr(),
    );
    if let Some(code) = config {
        std::process::exit(code);
    }
    let ports = traygent_core::launch::docker::publish::handle(
        std::env::args_os().skip(1),
        &mut std::io::stdout().lock(),
    );
    if let Some(code) = ports {
        std::process::exit(code);
    }
    // The elevated half of „Neues Dev Drive“ (ADR-0023): it does this one thing and exits.
    if let Some(code) = traygent_core::dev_drive::create::handle(std::env::args_os().skip(1)) {
        std::process::exit(code);
    }
    desktop::run();
}
