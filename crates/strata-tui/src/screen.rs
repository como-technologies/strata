//! The screens of the UI. `:` and the name of a screen opens it.

/// A screen of the UI. Each screen holds the document of a command of strata, and draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// One row for each record of the glob, with the answer of `verify`.
    Records,
    /// One row for each profile version in the scope, with the answer of `list`.
    Profiles,
    /// One row for each cluster of the scope and for each saved tag filter of the tenant, with the
    /// answer of `list`.
    Clusters,
    /// The packs that the records and the profile versions of the scope name, and the versions
    /// of one pack with the answer of `packs`.
    Packs,
    /// One row for each registry in the scope, with the answer of `list registries`.
    Registries,
}

strata::impl_texts!(pub Screen {
    Records => "records",
    Profiles => "profiles",
    Clusters => "clusters",
    Packs => "packs",
    Registries => "registries",
});

impl Screen {
    /// The screen that `text` names, as a person types it after `:`. The colon is optional, so
    /// `records` and `:records` name the same screen.
    pub fn named(text: &str) -> Option<Screen> {
        let text = text.trim();
        Screen::from_text(text.strip_prefix(':').unwrap_or(text))
    }

    /// The name with its colon, as the book and the status line write it: `:records`.
    pub fn command(self) -> String {
        format!(":{}", self.as_str())
    }

    /// Each screen with its colon, for a message that lists them.
    pub fn listed() -> String {
        let names: Vec<String> = Screen::ALL.iter().map(|s| s.command()).collect();
        names.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_is_named_with_or_without_its_colon_and_another_name_is_no_screen() {
        assert_eq!(
            Screen::named(Screen::Records.as_str()),
            Some(Screen::Records)
        );
        assert_eq!(Screen::named(" :records "), Some(Screen::Records));
        assert_eq!(
            Screen::named(&Screen::Profiles.command()),
            Some(Screen::Profiles)
        );
        assert_eq!(Screen::named(":packs"), Some(Screen::Packs));
        assert_eq!(Screen::named(":profile"), None);
        assert_eq!(Screen::named(":nodes"), None);
        assert_eq!(Screen::named(""), None);
        assert_eq!(Screen::Records.command(), ":records");
    }
}
