//! ScopeCreep files (spec #350, ADR 0068): a Panel's settings, or the whole set of pages (#354), kept as plain text
//! that can be saved, sent and loaded back. Pure: no GPU, no window, no disk.
//!
//! The text is line 1 the format and its version, line 2 the kind (here a Panel, with its display's name), then the
//! panel-settings text as [`PanelSettings::to_text`] writes it, every line under the display's name (fields apart
//! by a tab, shown here as `->`):
//!
//! ```text
//! ScopeCreep file 1.0
//! Panel->Vectorscope
//! Vectorscope->plots->200
//! ```
//!
//! A newer major version is refused; a newer minor version, or a key this version does not know, loads what it
//! understands and names what it skipped. Nothing in it says where it came from: no path, user name or machine, no
//! Chart chip (it belongs to the page), no zoom or pan (they are the view, not settings).
use crate::settings::{PanelSettings, SettingDef};

/// What a ScopeCreep file is saved as and filtered on (`Vectorscope.scopecreep`).
pub const EXTENSION: &str = "scopecreep";
/// Line 1 of every ScopeCreep file, before the version.
const FORMAT: &str = "ScopeCreep file";
/// The format version this build writes: a major change cannot be read by an older build, a minor one can.
const MAJOR: u32 = 1;
const MINOR: u32 = 0;
/// Line 2's word for a Panel's settings.
const PANEL_KIND: &str = "Panel";
/// Line 2 of a file of the whole set of pages (#354).
const ALL_PAGES_KIND: &str = "All pages";
/// How remembered state is marked in the panel-settings text.
const STATE: &str = crate::settings::STATE_PREFIX;

/// What the Panel a file is saved from or loaded onto is.
pub struct PanelTarget<'a> {
    /// What its settings are kept under ("Vectorscope 2").
    pub key: &'a str,
    /// Its display's name ("Vectorscope").
    pub display: &'a str,
    /// The settings its display offers.
    pub defs: &'a [SettingDef],
}

/// Why a file was not loaded. Nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Line 1 is not a ScopeCreep file's.
    NotScopeCreep,
    /// A ScopeCreep file this build cannot make sense of.
    Damaged,
    /// Made by a ScopeCreep with a newer major format version.
    Newer,
    /// Saved from a Panel of another display (`file`) than the one it was loaded onto (`panel`).
    WrongKind { file: String, panel: String },
    /// Given to Load all pages but holding something else: what it holds, when this build knows ("Vectorscope
    /// settings").
    NotAllPages(Option<String>),
}

impl Refused {
    /// What the notice says.
    pub fn message(&self) -> String {
        let what = match self {
            Refused::NotScopeCreep => "This file is not a ScopeCreep file".to_string(),
            Refused::Damaged => "This ScopeCreep file is damaged".to_string(),
            Refused::Newer => "This file was made by a newer ScopeCreep".to_string(),
            Refused::WrongKind { file, panel } => {
                format!("This file is for a {file}; this Panel is a {panel}")
            }
            Refused::NotAllPages(Some(holds)) => {
                format!("This file holds {holds}, not a whole set of pages")
            }
            Refused::NotAllPages(None) => "This file is not a whole set of pages".to_string(),
        };
        format!("{what}. Nothing changed")
    }
}

/// A file that was loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    /// The display it was for ("Vectorscope").
    pub display: String,
    /// The file's name, as the notice gives it.
    pub file: String,
    /// The settings it held that this version does not have, in file order.
    pub skipped: Vec<String>,
}

impl Loaded {
    /// What the notice says.
    pub fn notice(&self) -> String {
        let mut words = format!(
            "Loaded {} settings from {}. Reset this Panel undoes it",
            self.display, self.file
        );
        if !self.skipped.is_empty() {
            let names: Vec<String> = self.skipped.iter().map(|k| format!("'{k}'")).collect();
            let them = if self.skipped.len() == 1 {
                "it"
            } else {
                "them"
            };
            words += &format!(
                ". Skipped {}: this version doesn't have {them}",
                names.join(", ")
            );
        }
        words
    }
}

/// Panel `panel`'s settings as a ScopeCreep file.
pub fn save_panel(settings: &PanelSettings, panel: &PanelTarget) -> String {
    let mut text = format!(
        "{FORMAT} {MAJOR}.{MINOR}\n{PANEL_KIND}\t{}\n",
        panel.display
    );
    for (k, v) in own(settings, panel.key) {
        if !page_wide(&k) {
            text += &format!("{}\t{k}\t{v}\n", panel.display);
        }
    }
    text
}

/// Put the settings in `text` (a ScopeCreep file called `file`) on Panel `panel`, in place of its own: the Panel
/// then has the settings the file was saved with. Its Chart chip and remembered state (zoom, pan) stay. Refused,
/// changing nothing, when the file is not a ScopeCreep file, is damaged, is from a newer major version or is for
/// another display.
pub fn load_panel(
    text: &str,
    settings: &mut PanelSettings,
    panel: &PanelTarget,
    file: &str,
) -> Result<Loaded, Refused> {
    let mut lines = text.lines();
    let display = panel_header(&mut lines)?;
    let mut values = Vec::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        match line.split('\t').collect::<Vec<_>>()[..] {
            [owner, key, value]
                if crate::settings::modern_key(owner) == display
                    && !key.is_empty()
                    && !value.is_empty() =>
            {
                values.push((key, value));
            }
            _ => return Err(Refused::Damaged),
        }
    }
    if display != panel.display {
        return Err(Refused::WrongKind {
            file: display,
            panel: panel.display.to_string(),
        });
    }
    let kept: Vec<(String, String)> = own(settings, panel.key)
        .into_iter()
        .filter(|(k, _)| page_wide(k))
        .collect();
    settings.reset_settings(panel.key);
    for (k, v) in &kept {
        settings.set(panel.key, k, v);
    }
    let mut skipped = Vec::new();
    for (key, value) in values {
        if page_wide(key) {
            continue;
        }
        if offers(panel.defs, key, value) {
            settings.set(panel.key, key, value);
        } else {
            skipped.push(key.to_string());
        }
    }
    Ok(Loaded {
        display,
        file: file.to_string(),
        skipped,
    })
}

/// Lines 1 and 2 of a Panel file, taken from `lines`: the display it was saved from (by its current name).
fn panel_header<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Result<String, Refused> {
    match header(lines)?[..] {
        [PANEL_KIND, display] if !display.is_empty() => Ok(crate::settings::modern_key(display)),
        _ => Err(Refused::Damaged),
    }
}

/// Lines 1 and 2 of any ScopeCreep file, taken from `lines`: line 2's fields (the kind, then what it names).
fn header<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Result<Vec<&'a str>, Refused> {
    let version = lines
        .next()
        .and_then(|l| l.strip_prefix(FORMAT))
        .and_then(|v| v.strip_prefix(' '))
        .ok_or(Refused::NotScopeCreep)?;
    let (major, _minor) = version
        .split_once('.')
        .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
        .ok_or(Refused::Damaged)?;
    if major > MAJOR {
        return Err(Refused::Newer);
    }
    lines
        .next()
        .map(|l| l.split('\t').collect())
        .ok_or(Refused::Damaged)
}

/// The whole set of pages as a ScopeCreep file (#354): line 2 says all pages, then the pages as
/// [`crate::pages::Pages::to_text`] writes them (`pages`), then every Panel's settings as
/// [`PanelSettings::to_text`] writes them, with each page's Link (kept with its picture Panels, #334) and its
/// Chart chip. No other remembered state: a picture Panel's Loupe spot is the view, not settings. A page line never
/// holds a tab and a settings line always does, so the two parts need no marker between them.
pub fn save_all_pages(pages: &str, settings: &PanelSettings) -> String {
    let mut text = format!("{FORMAT} {MAJOR}.{MINOR}\n{ALL_PAGES_KIND}\n{pages}");
    for line in settings.to_text().lines() {
        let state = line.split('\t').nth(1).and_then(|k| k.strip_prefix(STATE));
        if state.is_none_or(|key| key == crate::zoom::LINK_KEY) {
            text += line;
            text += "\n";
        }
    }
    text
}

/// An all-pages file that can be loaded: its pages and settings, as the start-up function takes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllPages {
    pages: String,
    settings: String,
}

impl AllPages {
    /// The file's pages and settings as the files the app starts from: give them to
    /// [`crate::pages::start_up`] (or `pages::replace_all`), as Load all pages does.
    pub fn saved(&self) -> crate::pages::Saved<'_> {
        crate::pages::Saved {
            pages: Some(&self.pages),
            settings: Some(&self.settings),
            ..Default::default()
        }
    }

    /// The names of the file's pages, in tab order.
    pub fn names(&self) -> Vec<String> {
        crate::pages::names_in(&self.pages).unwrap_or_default()
    }

    /// What the file holds, in a line ("2 pages: Default, Colour").
    pub fn summary(&self) -> String {
        let names = self.names();
        format!("{}: {}", pages_count(names.len()), name_list(&names))
    }

    /// The displays the file's pages hold that are not among the Panels `keys` there are once its further
    /// instances are made: what this version does not have, by display name, each once, in file order.
    pub fn missing(&self, keys: &[&str]) -> Vec<String> {
        let mut missing: Vec<String> = Vec::new();
        for line in self.pages.lines() {
            let Some((_, list)) = line.strip_prefix("leaf ").and_then(|r| r.split_once(' ')) else {
                continue;
            };
            for key in list.split('|').map(crate::settings::modern_key) {
                if key.is_empty() || keys.contains(&key.as_str()) {
                    continue;
                }
                let display = match key.rsplit_once(' ') {
                    Some((base, n)) if n.parse::<usize>().is_ok() => base.to_string(),
                    _ => key,
                };
                if !missing.contains(&display) {
                    missing.push(display);
                }
            }
        }
        missing
    }

    /// What the notice says once the file called `file` is loaded with the Panels `keys` there are: how many
    /// pages, where the previous set is kept, and any display this version does not have.
    pub fn notice(&self, file: &str, keys: &[&str]) -> String {
        let mut words = format!(
            "Loaded {} from {file}. Your previous pages are kept as {}",
            pages_count(self.names().len()),
            crate::previous_set::PREVIOUS_PAGES
        );
        let missing = self.missing(keys);
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|k| format!("'{k}'")).collect();
            let them = if missing.len() == 1 { "it" } else { "them" };
            words += &format!(
                ". Skipped {}: this version doesn't have {them}",
                names.join(", ")
            );
        }
        words
    }
}

/// "1 page", "5 pages".
pub fn pages_count(count: usize) -> String {
    format!("{count} {}", if count == 1 { "page" } else { "pages" })
}

/// Page names as a short line: the first three, then an ellipsis for the rest ("Default, Colour, Exposure, …"),
/// so a line naming nine long pages still fits its menu.
pub fn name_list(names: &[String]) -> String {
    const SHOWN: usize = 3;
    let mut list: Vec<&str> = names.iter().take(SHOWN).map(String::as_str).collect();
    if names.len() > SHOWN {
        list.push("\u{2026}");
    }
    list.join(", ")
}

/// The pages and settings an all-pages file holds. Refused, so nothing is changed, when it is not a ScopeCreep
/// file, is damaged, is from a newer major version or holds something other than all pages.
pub fn read_all_pages(text: &str) -> Result<AllPages, Refused> {
    let mut lines = text.lines();
    match header(&mut lines)?[..] {
        [ALL_PAGES_KIND] => {}
        [PANEL_KIND, display] => {
            return Err(Refused::NotAllPages(Some(format!(
                "{} settings",
                crate::settings::modern_key(display)
            ))));
        }
        _ => return Err(Refused::NotAllPages(None)),
    }
    let (mut pages, mut settings) = (String::new(), String::new());
    for line in lines {
        if line.contains('\t') {
            if line.split('\t').count() != 3 {
                return Err(Refused::Damaged);
            }
            settings += line;
            settings += "\n";
        } else if !settings.is_empty() && !line.trim().is_empty() {
            return Err(Refused::Damaged);
        } else {
            pages += line;
            pages += "\n";
        }
    }
    if crate::pages::names_in(&pages).is_none_or(|names| names.is_empty()) {
        return Err(Refused::Damaged);
    }
    Ok(AllPages { pages, settings })
}

/// The display a Panel file is for ("Vectorscope"), by its current name; `None` when `text` is not a Panel file
/// this build can read.
pub fn panel_display(text: &str) -> Option<String> {
    panel_header(&mut text.lines()).ok()
}

/// What a Panel file holds, in a line for its hover ("Vectorscope: 200 % only, Shadows"): its display, then each
/// setting it holds that `defs` offers, in the popover's order and words. `None` when it is not a Panel file.
pub fn panel_summary(text: &str, defs: &[SettingDef]) -> Option<String> {
    let mut lines = text.lines();
    let display = panel_header(&mut lines).ok()?;
    let values: Vec<(&str, &str)> = lines
        .filter_map(|l| match l.split('\t').collect::<Vec<_>>()[..] {
            [_, key, value] => Some((key, value)),
            _ => None,
        })
        .collect();
    let words: Vec<String> = defs
        .iter()
        .filter_map(|def| {
            let (_, value) = values.iter().find(|(k, _)| *k == def.key)?;
            match def.amount {
                Some(amount) => Some(format!(
                    "{} {}",
                    def.label,
                    amount.text(amount.read(Some(value)))
                )),
                None => def
                    .choices
                    .iter()
                    .find(|c| c.value == *value)
                    .map(|c| c.text.to_string()),
            }
        })
        .collect();
    Some(if words.is_empty() {
        format!("{display}: as it ships")
    } else {
        format!("{display}: {}", words.join(", "))
    })
}

/// Whether a display with `defs` offers setting `key` with `value`: a choice it lists, or a number for an amount.
fn offers(defs: &[SettingDef], key: &str, value: &str) -> bool {
    defs.iter().any(|def| {
        def.key == key
            && match def.amount {
                Some(amount) => {
                    value.parse::<f32>().is_ok_and(f32::is_finite)
                        || amount.legacy.iter().any(|(old, _)| *old == value)
                }
                None => def.choices.iter().any(|c| c.value == value),
            }
    })
}

/// Whether setting `key` belongs to the Panel's page, not to the Panel: the Chart chip is one switch per page (#334),
/// so it is neither saved with a Panel nor loaded onto one.
fn page_wide(key: &str) -> bool {
    key == crate::vectorscope_chart::MODE_SETTING
}

/// Panel `key`'s own chosen settings (not remembered state such as its zoom).
fn own(settings: &PanelSettings, key: &str) -> Vec<(String, String)> {
    settings
        .chosen()
        .into_iter()
        .find(|(panel, _)| panel == key)
        .map(|(_, own)| own)
        .unwrap_or_default()
}

/// `path` ending in `.scopecreep`: a name typed into the file dialog without it gets it.
pub fn with_extension(path: &std::path::Path) -> std::path::PathBuf {
    if path.extension().is_some_and(|e| e == EXTENSION) {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{EXTENSION}"));
        name.into()
    }
}

/// What the notice calls the file at `path`: its name, never the folder it is in.
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}
