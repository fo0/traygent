//! Main-window lifecycle. Hiding never destroys the webview or cancels a form
//! or a running operation.
use std::sync::{Mutex, PoisonError};
#[cfg(not(windows))]
use tauri::PhysicalPosition;
use tauri::{tray::TrayIconEvent, Manager, WindowEvent};
use traygent_core::i18n::Text;
use traygent_core::popup::{self, DismissAction, Dismissal, Rect, TrayGesture};

#[cfg(windows)]
mod windows;

#[derive(Default)]
struct State {
    dismissal: Dismissal,
    anchor: Option<Rect>,
    gesture: TrayGesture,
    /// How often the panel came on screen or got the focus since the app started.
    openings: u64,
    #[cfg(windows)]
    preferred_size: Option<(f64, f64)>,
    #[cfg(windows)]
    applied_size: Option<(u32, u32)>,
}

#[derive(Default)]
pub struct Popup(Mutex<State>);

fn invalidate(app: &tauri::AppHandle) -> Option<u64> {
    let popup = app.try_state::<Popup>()?;
    let mut state = popup.0.lock().ok()?;
    Some(state.dismissal.invalidate())
}

fn count_opening(app: &tauri::AppHandle) {
    if let Ok(mut state) = app.state::<Popup>().0.lock() {
        state.openings = state.openings.wrapping_add(1);
    }
}

/// Changes whenever the panel is shown or gets the focus (it may come back from minimized
/// without [`show`]), so two equal readings mean nobody used it in between.
pub fn openings(app: &tauri::AppHandle) -> u64 {
    let popup = app.state::<Popup>();
    let state = popup.0.lock().unwrap_or_else(PoisonError::into_inner);
    state.openings
}

fn physical_rect(rect: tauri::Rect) -> Rect {
    // Windows tray-icon returns physical coordinates from Shell_NotifyIconGetRect.
    let position = rect.position.to_physical::<i32>(1.0);
    let size = rect.size.to_physical::<u32>(1.0);
    Rect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    }
}

fn anchor(app: &tauri::AppHandle) -> Option<Rect> {
    app.tray_by_id("traygent")
        .and_then(|tray| tray.rect().ok().flatten())
        .map(physical_rect)
        .filter(|rect| rect.width > 0 && rect.height > 0)
}

const PANEL_MISSING: Text = Text::new("Panel missing.", "Panel fehlt.");
const HIDE_FAILED: Text = Text::new(
    "The panel could not be hidden.",
    "Panel konnte nicht ausgeblendet werden.",
);

pub fn hide(app: &tauri::AppHandle) -> Result<(), String> {
    invalidate(app);
    app.get_webview_window("main")
        .ok_or(PANEL_MISSING)?
        .hide()
        .map_err(|_| HIDE_FAILED.into())
}

fn position(window: &tauri::WebviewWindow, icon: Option<Rect>) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let hwnd = window.hwnd()?.0 as _;
        // Temporarily relax the minimum so a high-DPI/small work area can fit the
        // panel. The frontend already scrolls; keeping 560 logical px would clip it.
        window.set_min_size(None::<tauri::LogicalSize<f64>>)?;
        let preferred = window
            .app_handle()
            .state::<Popup>()
            .0
            .lock()
            .ok()
            .and_then(|state| state.preferred_size);
        let placement = windows::position(hwnd, icon, preferred).map_err(tauri::Error::Io)?;
        if let Ok(mut state) = window.app_handle().state::<Popup>().0.lock() {
            state.preferred_size = Some(placement.logical_size);
            state.applied_size = Some((placement.frame.width, placement.frame.height));
        }
        window.set_min_size(Some(tauri::LogicalSize::new(
            360.0_f64.min(f64::from(placement.work.width) / placement.scale),
            560.0_f64.min(f64::from(placement.work.height) / placement.scale),
        )))?;
    }
    #[cfg(not(windows))]
    {
        if let Some(icon) = icon {
            let point = PhysicalPosition::new(icon.x, icon.y);
            if let Some(monitor) =
                window.monitor_from_point(f64::from(point.x), f64::from(point.y))?
            {
                let work = monitor.work_area();
                let bounds = Rect {
                    x: monitor.position().x,
                    y: monitor.position().y,
                    width: monitor.size().width,
                    height: monitor.size().height,
                };
                let work = Rect {
                    x: work.position.x,
                    y: work.position.y,
                    width: work.size.width,
                    height: work.size.height,
                };
                let size = window.outer_size()?;
                let frame =
                    traygent_core::popup::place(icon, bounds, work, (size.width, size.height), 6);
                window.set_position(PhysicalPosition::new(frame.x, frame.y))?;
            }
        }
    }
    Ok(())
}

pub fn show(app: &tauri::AppHandle) -> Result<(), String> {
    show_at(app, anchor(app))
}

fn show_at(app: &tauri::AppHandle, icon: Option<Rect>) -> Result<(), String> {
    invalidate(app);
    count_opening(app);
    let window = app.get_webview_window("main").ok_or(PANEL_MISSING)?;
    // Position while hidden, before restoring focus. Every open re-queries the
    // icon and its monitor; a remembered desktop position is never authoritative.
    if window.is_minimized().unwrap_or(false) {
        window.unminimize().map_err(|e| e.to_string())?;
    }
    position(&window, icon).map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    // Also covers an OS-denied focus request (there may be no Focused(false)).
    schedule_dismiss(app);
    Ok(())
}

/// Whether the panel is on screen: shown and not minimized.
pub fn visible(app: &tauri::AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
    })
}

pub fn toggle(app: &tauri::AppHandle) {
    toggle_at(app, anchor(app), "menu");
}

/// `cause` names the gesture in the debug log (#193).
fn toggle_at(app: &tauri::AppHandle, icon: Option<Rect>, cause: &str) {
    let visible = visible(app);
    crate::desktop_log::popup(!visible, cause);
    let result = if visible {
        hide(app)
    } else {
        show_at(app, icon)
    };
    if let Err(error) = result {
        crate::desktop_log::popup_failed(&error);
    }
}

pub fn tray_event(app: &tauri::AppHandle, event: TrayIconEvent) {
    use tauri::tray::{MouseButton, MouseButtonState};
    let (rect, state, double) = match event {
        TrayIconEvent::Click {
            rect,
            button: MouseButton::Left,
            button_state,
            ..
        } => (rect, button_state, false),
        TrayIconEvent::DoubleClick {
            rect,
            button: MouseButton::Left,
            ..
        } => (rect, MouseButtonState::Down, true),
        _ => return,
    };
    let popup = app.state::<Popup>();
    let Ok(mut popup) = popup.0.lock() else {
        return;
    };
    popup.anchor = Some(physical_rect(rect));
    popup.dismissal.invalidate();
    if state == MouseButtonState::Down {
        popup.gesture.press(double);
    }
    let toggle_now = state == MouseButtonState::Up && popup.gesture.release_toggles();
    let double_up = state == MouseButtonState::Up && !toggle_now;
    let clicked_anchor = popup.anchor;
    drop(popup);
    if toggle_now {
        toggle_at(app, clicked_anchor, "tray");
    } else if double_up
        && app
            .get_webview_window("main")
            .is_some_and(|window| window.is_visible().unwrap_or(false))
    {
        // Explorer takes focus for the second click too. Keep the first click's
        // open state and restore focus instead of immediately dismissing it.
        crate::desktop_log::popup(true, "double-click");
        if let Err(error) = show_at(app, clicked_anchor) {
            crate::desktop_log::popup_failed(&error);
        }
    } else {
        schedule_dismiss(app);
    }
}

fn schedule_dismiss(app: &tauri::AppHandle) {
    if let Some(token) = invalidate(app) {
        check_later(app.clone(), token);
    }
}

/// One thread per job, also while the answer stays „not yet“: it ends with any other answer,
/// with a newer generation and with the app.
fn check_later(app: tauri::AppHandle, token: u64) {
    std::thread::spawn(move || {
        for wait in popup::check_waits() {
            std::thread::sleep(wait);
            let (answer, again) = std::sync::mpsc::channel();
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = answer.send(dismiss_or_defer(&handle, token));
            });
            if !again.recv().unwrap_or(false) {
                return;
            }
        }
    });
}

/// Hides the panel unless it is in use again; true when that has to be asked once more.
fn dismiss_or_defer(app: &tauri::AppHandle, token: u64) -> bool {
    let Some(popup) = app.try_state::<Popup>() else {
        return false;
    };
    let Ok(popup) = popup.0.lock() else {
        return false;
    };
    if !popup.dismissal.is_current(token) {
        return false;
    }
    drop(popup);
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    if !window.is_visible().unwrap_or(false) {
        return false;
    }
    #[cfg(windows)]
    let action = match window.hwnd() {
        Ok(hwnd) => windows::dismiss_action(hwnd.0 as _, anchor(app)),
        Err(_) => return false,
    };
    #[cfg(not(windows))]
    let action = if window.is_focused().unwrap_or(true) {
        DismissAction::Focused
    } else {
        DismissAction::Hide
    };
    match action {
        // Keep checking an owned native dialog or in-progress tray press:
        // main may not emit another blur when focus leaves that dialog.
        DismissAction::Defer => return true,
        DismissAction::Hide => {
            crate::desktop_log::popup(false, "blur");
            if let Err(error) = hide(app) {
                crate::desktop_log::popup_failed(&error);
            }
        }
        DismissAction::Focused => {}
    }
    false
}

pub fn window_event(window: &tauri::Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    match event {
        #[cfg(windows)]
        WindowEvent::Resized(_) => {
            // Read the current frame, not a queued pre-DPI resize event. Preserve
            // the user's preferred logical size across temporary work-area caps.
            if let (Ok(size), Ok(scale)) = (window.outer_size(), window.scale_factor()) {
                if let Ok(mut state) = window.app_handle().state::<Popup>().0.lock() {
                    let actual = (size.width, size.height);
                    if state.applied_size.is_some_and(|applied| applied != actual)
                        && window.is_visible().unwrap_or(false)
                        && !window.is_minimized().unwrap_or(false)
                        // Aero Snap / Win+Up may still maximize the popup; never keep that frame.
                        && !window.is_maximized().unwrap_or(true)
                    {
                        state.preferred_size = Some((
                            f64::from(size.width) / scale,
                            f64::from(size.height) / scale,
                        ));
                        state.applied_size = Some(actual);
                    }
                }
            }
        }
        WindowEvent::Focused(true) => {
            invalidate(window.app_handle());
            count_opening(window.app_handle());
        }
        WindowEvent::Focused(false) => schedule_dismiss(window.app_handle()),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            crate::desktop_log::popup(false, "close");
            if let Err(error) = hide(window.app_handle()) {
                crate::desktop_log::popup_failed(&error);
            }
        }
        _ => {}
    }
}
