//! The app language at the shell (ADR-0019): what Windows reports for the user, told to the
//! core once before the service opens, and the tray menu, whose texts the shell renders
//! itself and rebuilds when a save changes the language.
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Runtime};
use traygent_core::i18n::{Lang, Text};

/// The tray icon's id; its menu events are matched by the item ids below.
pub(crate) const TRAY_ID: &str = "traygent";
pub(crate) const TOGGLE: &str = "toggle";
pub(crate) const LOG_FOLDER: &str = "log-folder";
pub(crate) const QUIT: &str = "quit";

const TOGGLE_TEXT: Text = Text::new("Open / hide Traygent", "Traygent öffnen / ausblenden");
const LOG_FOLDER_TEXT: Text = Text::new("Open log folder", "Log-Ordner öffnen");
const QUIT_TEXT: Text = Text::new("Quit Traygent", "Traygent beenden");

/// The user's Windows display language: German for every German sublanguage, English for
/// any other and on every other system.
pub(crate) fn system() -> Lang {
    #[cfg(windows)]
    {
        // SAFETY: no arguments, no pointers; the call only reads the user's settings.
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        Lang::from_langid(id)
    }
    #[cfg(not(windows))]
    Lang::En
}

/// The tray menu in the current language.
pub(crate) fn tray_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let item = |id: &str, text: Text| MenuItem::with_id(app, id, text.get(), true, None::<&str>);
    Menu::with_items(
        app,
        &[
            &item(TOGGLE, TOGGLE_TEXT)?,
            &item(LOG_FOLDER, LOG_FOLDER_TEXT)?,
            &item(QUIT, QUIT_TEXT)?,
        ],
    )
}

/// After a save that changed the language. The tray has no surface of its own: a failure
/// is logged and the menu keeps its previous texts.
pub(crate) fn refresh_tray<R: Runtime>(app: &AppHandle<R>) {
    let rebuilt = tray_menu(app).and_then(|menu| match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_menu(Some(menu)),
        None => Ok(()),
    });
    if let Err(error) = rebuilt {
        traygent_core::app_log::info(&format!("tray menu: rebuild failed reason={error}"));
    }
}
