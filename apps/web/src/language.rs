//! The browser's own words and the language sites are asked for, chosen apart; either may follow the system.

use crate::Web;

/// The browser's words: the code kept (empty: the system's) and the name in the settings.
pub const BROWSER: [(&str, &str); 3] = [("", "System"), ("uk", "Українська"), ("en", "English")];
/// What sites are asked for: the code kept, the name, and the line the engine is told.
pub const SITES: [(&str, &str, &str); 5] = [("", "System", ""), ("uk", "Українська", "uk-UA uk en-US en"), ("en", "English", "en-US en"), ("pl", "Polski", "pl-PL pl en-US en"), ("de", "Deutsch", "de-DE de en-US en")];

/// The desktop's language; where that is left to the locale, the locale's ("uk_UA.UTF-8" is "uk-UA uk").
fn system() -> String {
    let desktop = chebrium::theme::Appearance::load().language;
    let code = if desktop.is_empty() || desktop == "auto" {
        ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default()
    } else {
        desktop
    };
    tags(&code)
}

fn tags(locale: &str) -> String {
    let tag = locale.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let short = tag.split('-').next().unwrap_or("");
    match short {
        "" | "C" | "POSIX" | "en" => "en-US en".into(),
        _ if tag != short => format!("{tag} {short} en-US en"),
        _ => format!("{short} en-US en"),
    }
}

impl Web {
    pub(crate) fn speak(&mut self) {
        let code = BROWSER.iter().find(|l| !l.0.is_empty() && l.0 == self.prefs.language).map(|l| l.0);
        chebrium::i18n::force_language(code);
        if code.is_none() {
            chebrium::i18n::set_language(&chebrium::theme::Appearance::load().language);
        }
    }

    pub(crate) fn tell_language(&mut self) {
        let chosen = SITES.iter().find(|l| !l.0.is_empty() && l.0 == self.prefs.page_language);
        let list = chosen.map_or_else(system, |l| l.2.to_string());
        self.tell(format_args!("lang {list}"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_locale_becomes_what_sites_are_asked_for() {
        assert_eq!(super::tags("uk_UA.UTF-8"), "uk-UA uk en-US en");
        assert_eq!(super::tags("uk"), "uk en-US en");
        assert_eq!(super::tags("en_US.UTF-8"), "en-US en");
        assert_eq!(super::tags("C"), "en-US en");
    }
}
