//! The app language (ADR-0019): English by default, German when the user's Windows is
//! German or the setting says so. Rust is the one authority — it resolves
//! `settings.language` to a [`Lang`], renders its own texts in it and sends it to the panel
//! in every snapshot.
//!
//! A text with both wordings is a [`Text`] constant; a text with values is built by
//! [`crate::tr!`]. Both read the process-wide current language, which
//! [`crate::service::Service`] sets when it opens and on every settings save — blocking work
//! runs on worker threads, so production keeps no per-thread language.
//!
//! Unit tests of this crate keep both the current and the system language per thread, and
//! both start as German: the wording most tests pin stays valid, and tests running in
//! parallel never share a language. English is tested explicitly through [`testing`].
use crate::models::Language;
use serde::{Deserialize, Serialize};

/// A language the app's texts exist in; the snapshot's `language`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// The contract id, as it appears in JSON and in the log's start line.
    pub fn id(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
        }
    }

    /// The language of a locale name (`de`, `de-AT`, `de_DE.UTF-8`): German for a `de`
    /// language subtag, English for everything else.
    pub fn from_locale(name: &str) -> Self {
        let language = name
            .trim()
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or_default();
        match language.eq_ignore_ascii_case("de") {
            true => Self::De,
            false => Self::En,
        }
    }

    /// The language of a Windows `LANGID` (`GetUserDefaultUILanguage`): its primary language
    /// id — the low ten bits — is `LANG_GERMAN` for every German sublanguage.
    pub fn from_langid(id: u16) -> Self {
        const PRIMARY: u16 = 0x03ff;
        const LANG_GERMAN: u16 = 0x07;
        match id & PRIMARY == LANG_GERMAN {
            true => Self::De,
            false => Self::En,
        }
    }
}

#[cfg(not(test))]
mod cell {
    use super::Lang;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// One flag per value: `true` = German.
    pub(super) struct Cell(AtomicBool);
    pub(super) static CURRENT: Cell = Cell(AtomicBool::new(false));
    pub(super) static SYSTEM: Cell = Cell(AtomicBool::new(false));

    impl Cell {
        pub(super) fn get(&self) -> Lang {
            match self.0.load(Ordering::Relaxed) {
                true => Lang::De,
                false => Lang::En,
            }
        }

        pub(super) fn set(&self, lang: Lang) {
            self.0.store(lang == Lang::De, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod cell {
    use super::Lang;
    use std::thread::LocalKey;

    /// Per test thread, German until a test says otherwise (module doc).
    pub(super) struct Cell(&'static LocalKey<std::cell::Cell<Lang>>);
    thread_local! {
        static CURRENT_LANG: std::cell::Cell<Lang> = const { std::cell::Cell::new(Lang::De) };
        static SYSTEM_LANG: std::cell::Cell<Lang> = const { std::cell::Cell::new(Lang::De) };
    }
    pub(super) static CURRENT: Cell = Cell(&CURRENT_LANG);
    pub(super) static SYSTEM: Cell = Cell(&SYSTEM_LANG);

    impl Cell {
        pub(super) fn get(&self) -> Lang {
            self.0.with(std::cell::Cell::get)
        }

        pub(super) fn set(&self, lang: Lang) {
            self.0.with(|cell| cell.set(lang));
        }
    }
}

/// The language every [`Text`] and [`crate::tr!`] renders in right now.
pub fn current() -> Lang {
    cell::CURRENT.get()
}

/// Switches the language of every text rendered from now on.
pub fn set_current(lang: Lang) {
    cell::CURRENT.set(lang);
}

/// The language the user's Windows reports; English until the shell said otherwise
/// ([`set_system`]) and on every other system.
pub fn system() -> Lang {
    cell::SYSTEM.get()
}

/// Told once by the desktop shell before the service opens (`desktop_lang.rs`).
pub fn set_system(lang: Lang) {
    cell::SYSTEM.set(lang);
}

/// The effective language of a `settings.language` value.
pub fn resolve(setting: Language) -> Lang {
    match setting {
        Language::System => system(),
        Language::En => Lang::En,
        Language::De => Lang::De,
    }
}

/// Resolves `setting` and makes it the current language.
pub fn apply(setting: Language) -> Lang {
    let lang = resolve(setting);
    set_current(lang);
    lang
}

/// A fixed text in both languages. Rendered in the current language wherever a `String` is
/// built from it (`Err(X.into())`, `.ok_or(X)?`, `format!("{X}")`, `X.to_string()`), so a
/// `const X: &str` becomes a `const X: Text` with its call sites unchanged; where a `&str`
/// is needed, [`Text::get`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Text {
    en: &'static str,
    de: &'static str,
}

impl Text {
    pub const fn new(en: &'static str, de: &'static str) -> Self {
        Self { en, de }
    }

    /// The wording in the current language.
    pub fn get(self) -> &'static str {
        self.in_lang(current())
    }

    /// The wording in `lang`, whatever the current language is.
    pub const fn in_lang(self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.en,
            Lang::De => self.de,
        }
    }

    /// Whether `rendered` is this text in either language. A rendered text keeps the
    /// language it was built in, and the language may change before it is compared: never
    /// compare against `get()`.
    pub fn matches(self, rendered: &str) -> bool {
        rendered == self.en || rendered == self.de
    }

    /// `rendered` again in the current language when it is one of `texts` (in either
    /// language); `None` for any other text.
    pub fn rerender(rendered: &str, texts: &[Text]) -> Option<&'static str> {
        texts
            .iter()
            .find(|text| text.matches(rendered))
            .map(|text| text.get())
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.get())
    }
}

impl From<Text> for String {
    fn from(text: Text) -> Self {
        text.get().to_string()
    }
}

// A rendered error compares with its constant: `assert_eq!(error, X)`.
impl PartialEq<Text> for String {
    fn eq(&self, other: &Text) -> bool {
        self == other.get()
    }
}

impl PartialEq<Text> for str {
    fn eq(&self, other: &Text) -> bool {
        self == other.get()
    }
}

impl PartialEq<Text> for &str {
    fn eq(&self, other: &Text) -> bool {
        *self == other.get()
    }
}

impl PartialEq<String> for Text {
    fn eq(&self, other: &String) -> bool {
        self.get() == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.get() == *other
    }
}

/// A text with values in both languages: `tr!(en: "{} cannot start.", de: "{} kann nicht
/// starten.", label)`. Both wordings take the same arguments, as `format!` does; only the
/// current language's one is built.
#[macro_export]
macro_rules! tr {
    (en: $en:literal, de: $de:literal $(, $($args:tt)*)?) => {
        match $crate::i18n::current() {
            $crate::i18n::Lang::En => format!($en $(, $($args)*)?),
            $crate::i18n::Lang::De => format!($de $(, $($args)*)?),
        }
    };
}

/// Language switches for this crate's unit tests; each lasts for its closure and only on the
/// calling thread.
#[cfg(test)]
pub(crate) mod testing {
    use super::{cell, Lang};

    /// Puts both values back, also when the closure panics.
    struct Restore(Lang, Lang);

    impl Drop for Restore {
        fn drop(&mut self) {
            cell::CURRENT.set(self.0);
            cell::SYSTEM.set(self.1);
        }
    }

    /// Runs `test` with texts rendered in `lang`. A [`crate::service::Service`] opened or
    /// saved inside applies its own setting again — for that, [`on_system`].
    pub(crate) fn with_lang<T>(lang: Lang, test: impl FnOnce() -> T) -> T {
        let _restore = Restore(cell::CURRENT.get(), cell::SYSTEM.get());
        cell::CURRENT.set(lang);
        test()
    }

    /// Runs `test` on a system that reports `lang`, texts rendered in it too: what a fresh
    /// install on such a Windows sees.
    pub(crate) fn on_system<T>(lang: Lang, test: impl FnOnce() -> T) -> T {
        let _restore = Restore(cell::CURRENT.get(), cell::SYSTEM.get());
        cell::CURRENT.set(lang);
        cell::SYSTEM.set(lang);
        test()
    }

    /// [`on_system`] for English — the default everywhere outside the tests.
    pub(crate) fn english<T>(test: impl FnOnce() -> T) -> T {
        on_system(Lang::En, test)
    }
}

#[cfg(test)]
mod tests;
