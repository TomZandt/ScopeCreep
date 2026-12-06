//! The saved list (spec #350, ADR 0068 addendum): the user's own ScopeCreep files, kept in a folder in the settings
//! folder with one sub-list per kind, so a saved file is one click away in a Load list.
use std::path::{Path, PathBuf};

/// One sub-list: the files of one kind.
pub struct SavedList {
    dir: PathBuf,
    holds: Holds,
}

/// What kind of file a sub-list holds.
enum Holds {
    /// The settings of the display called `.0`.
    Panel(String),
    /// Pages (#353).
    Pages,
    /// Whole sets of pages (#354).
    AllPages,
}

/// The saved list's folder, in the settings folder.
const FOLDER: &str = "saved";
/// The sub-folder of Panel settings, which holds a folder per display.
const PANELS: &str = "panels";
/// The sub-folder of saved pages (#353).
const PAGES: &str = "pages";
/// The sub-folder of whole sets of pages (#354).
const ALL_PAGES: &str = "all-pages";

/// The most characters a name in the list has, as a page's name (#336).
pub const NAME_LENGTH: usize = crate::layouts::NAME_LENGTH;

/// Why a save or a rename wrote nothing.
#[derive(Debug)]
pub enum SaveRefused {
    /// A file of that name is in the list: a save asks Replace? first, a rename keeps the old name.
    Exists,
    /// No name was left once cleaned.
    Empty,
    /// The disk said no.
    Io(std::io::Error),
}

/// A file added to the list from elsewhere.
#[derive(Debug, PartialEq, Eq)]
pub struct Added {
    pub name: String,
    pub new: bool,
}

impl SavedList {
    /// The sub-list of Panel settings for the display called `display`, in settings folder `settings`.
    pub fn panel(settings: &Path, display: &str) -> SavedList {
        SavedList {
            dir: settings.join(FOLDER).join(PANELS).join(display),
            holds: Holds::Panel(display.to_string()),
        }
    }

    /// The sub-list of saved pages, in settings folder `settings` (#353).
    pub fn pages(settings: &Path) -> SavedList {
        SavedList {
            dir: settings.join(FOLDER).join(PAGES),
            holds: Holds::Pages,
        }
    }

    /// The sub-list of whole sets of pages (#354), in settings folder `settings`.
    pub fn all_pages(settings: &Path) -> SavedList {
        SavedList {
            dir: settings.join(FOLDER).join(ALL_PAGES),
            holds: Holds::AllPages,
        }
    }

    /// The file a name in the list is kept in.
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir
            .join(format!("{name}.{}", crate::scopecreep_file::EXTENSION))
    }

    /// Write `text` into the list as `name`. A name already in the list (in any case: on Windows and macOS it is
    /// the same file) is refused unless `replace`, which writes over that file and keeps its name.
    pub fn save(&self, name: &str, text: &str, replace: bool) -> Result<(), SaveRefused> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(SaveRefused::Empty);
        }
        let name = match self.existing(&name) {
            Some(_) if !replace => return Err(SaveRefused::Exists),
            Some(existing) => existing,
            None => name,
        };
        crate::settings::save(&self.path(&name), text).map_err(SaveRefused::Io)
    }

    /// Add a file loaded from elsewhere (Browse...) as `name`, its own file name: a file with the same text (line
    /// ends aside) already in the list is not added again; a name in the list gets " (2)", " (3)"...
    pub fn add(&self, name: &str, text: &str) -> std::io::Result<Added> {
        let same = |t: &str| t.replace("\r\n", "\n") == text.replace("\r\n", "\n");
        let mut kept: Vec<String> = self
            .files()
            .into_iter()
            .filter(|(_, t)| same(t))
            .map(|(n, _)| n)
            .collect();
        kept.sort_by_key(|n| n.to_lowercase());
        if let Some(name) = kept.into_iter().next() {
            return Ok(Added { name, new: false });
        }
        let free = std::iter::once(name.to_string())
            .chain((2..).map(|n| format!("{name} ({n})")))
            .find(|n| self.existing(n).is_none())
            .unwrap_or_else(|| name.to_string());
        crate::settings::save(&self.path(&free), text)?;
        Ok(Added {
            name: free,
            new: true,
        })
    }

    /// Rename `from` to `to` (cleaned as [`clean_name`]); the new name. Refused, changing nothing, when no name is
    /// left or another file has it; a change of case alone is a rename.
    pub fn rename(&self, from: &str, to: &str) -> Result<String, SaveRefused> {
        let to = clean_name(to);
        if to.is_empty() {
            return Err(SaveRefused::Empty);
        }
        if to.to_lowercase() != from.to_lowercase() && self.existing(&to).is_some() {
            return Err(SaveRefused::Exists);
        }
        std::fs::rename(self.path(from), self.path(&to)).map_err(SaveRefused::Io)?;
        Ok(to)
    }

    /// Delete the file called `name` for good (there is no trash: Delete asks first).
    pub fn delete(&self, name: &str) -> std::io::Result<()> {
        std::fs::remove_file(self.path(name))
    }

    /// The folder the list is kept in, for Show in folder (made if it is missing, so there is one to show).
    pub fn folder(&self) -> std::io::Result<&Path> {
        std::fs::create_dir_all(&self.dir)?;
        Ok(&self.dir)
    }

    /// The text of the file called `name`.
    pub fn read(&self, name: &str) -> std::io::Result<String> {
        String::from_utf8(std::fs::read(self.path(name))?)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// What the file called `name` holds, for its hover in the Load list, read with the display's `defs`.
    pub fn summary(&self, name: &str, defs: &[crate::settings::SettingDef]) -> String {
        self.read(name)
            .ok()
            .and_then(|text| crate::scopecreep_file::panel_summary(&text, defs))
            .unwrap_or_default()
    }

    /// What the all-pages file called `name` holds, for its row in the Load all pages list ("2 pages: Default,
    /// Colour").
    pub fn all_pages_summary(&self, name: &str) -> String {
        self.read(name)
            .ok()
            .and_then(|text| crate::scopecreep_file::read_all_pages(&text).ok())
            .map(|file| file.summary())
            .unwrap_or_default()
    }

    /// The name in the folder that `name` is, whatever its case.
    fn existing(&self, name: &str) -> Option<String> {
        let wanted = format!("{name}.{}", crate::scopecreep_file::EXTENSION).to_lowercase();
        std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase() == wanted)
            })
            .and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
    }

    /// The names in the list, A to Z whatever their case: every ScopeCreep file in its folder that is of its kind
    /// (a file copied in by hand is listed; one for another display, or not a ScopeCreep file, is not).
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.files().into_iter().map(|(name, _)| name).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    /// Every file of its kind in the folder, with its text, in no order.
    fn files(&self) -> Vec<(String, String)> {
        std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e == crate::scopecreep_file::EXTENSION)
            })
            .filter_map(|p| {
                let name = p.file_stem()?.to_string_lossy().into_owned();
                let text = String::from_utf8(std::fs::read(&p).ok()?).ok()?;
                let fits = match &self.holds {
                    Holds::Panel(display) => {
                        crate::scopecreep_file::panel_display(&text).as_ref() == Some(display)
                    }
                    Holds::Pages => crate::scopecreep_file::page_name(&text).is_some(),
                    Holds::AllPages => crate::scopecreep_file::read_all_pages(&text).is_ok(),
                };
                fits.then_some((name, text))
            })
            .collect()
    }
}

/// `typed` as a name a file can have on Linux, macOS and Windows alike: without the characters one of them refuses
/// (`/ \ : * ? " < > |` and control characters), without spaces and full stops at the ends (Windows drops them),
/// at most [`NAME_LENGTH`] characters.
pub fn clean_name(typed: &str) -> String {
    let kept: String = typed
        .chars()
        .filter(|c| name_char(*c))
        .take(NAME_LENGTH)
        .collect();
    kept.trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string()
}

/// Whether a name in the list can hold `c` on every system.
pub fn name_char(c: char) -> bool {
    !c.is_control() && !r#"/\:*?"<>|"#.contains(c)
}
