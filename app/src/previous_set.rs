//! Keep a copy first (spec #350, ADR 0041 addendum): before Reset all (#349) or Load all pages (#354) replaces the
//! user's pages and Panel settings, the set as it is now is written to the settings folder, over the copy kept the
//! last time. One function does it for both, so there is one safety mechanism; only where the copy goes differs.
use std::path::Path;

use crate::settings::PanelSettings;

/// What Load all pages keeps the previous set as: an ordinary ScopeCreep file of all pages, so restoring it is
/// the ordinary Load all pages on this file.
pub const PREVIOUS_PAGES: &str = "previous-pages.scopecreep";
/// What Reset all keeps the pages as (#349), next to [`BEFORE_RESET_SETTINGS`]; copied back by hand.
pub const BEFORE_RESET_PAGES: &str = "pages.before-reset";
/// What Reset all keeps the Panel settings as (#349).
pub const BEFORE_RESET_SETTINGS: &str = "panel-settings.before-reset";

/// What is about to replace the user's set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replacing {
    /// Layout > Reset all: the shipped set.
    ResetAll,
    /// Layout > Load all pages: a ScopeCreep file of all pages.
    LoadAllPages,
}

/// Keep the user's set as it is now (`pages`, as [`crate::pages::Pages::to_text`] writes it, and `settings`) in
/// settings folder `folder`, before `replacing` replaces it, over the copy kept the last time. Reset all keeps the
/// two files the app keeps, as they are (`pages.before-reset`, `panel-settings.before-reset`); Load all pages keeps
/// one ScopeCreep file ([`PREVIOUS_PAGES`]).
pub fn keep_copy_first(
    folder: &Path,
    replacing: Replacing,
    pages: &str,
    settings: &PanelSettings,
) -> std::io::Result<()> {
    let copies = match replacing {
        Replacing::ResetAll => vec![
            (BEFORE_RESET_PAGES, pages.to_string()),
            (BEFORE_RESET_SETTINGS, settings.to_text()),
        ],
        Replacing::LoadAllPages => vec![(
            PREVIOUS_PAGES,
            crate::scopecreep_file::save_all_pages(pages, settings),
        )],
    };
    for (name, text) in copies {
        crate::settings::save(&folder.join(name), &text)?;
    }
    Ok(())
}
