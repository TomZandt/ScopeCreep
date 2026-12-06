//! Load all pages against the real display set (#354, spec #350): a colleague's file replaces a changed set as Reset
//! all puts the shipped set in place, page 1 shown, nothing to undo, every Panel the file names made fresh; the set
//! it replaced, kept as an all-pages file, loads back the same way. Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::display::DisplaySet;
use scopecreep::pages::{self, Saved};
use scopecreep::scopecreep_file::{read_all_pages, save_all_pages};

/// A colleague's set: two pages, the second shown when saved, each with a Waveform of its own.
const COLLEAGUE: &str = "ScopeCreep file 1.0\nAll pages\npages 1\ncurrent 2\npage Grade\nlayout 2\nsplit row 0.5\nleaf 0 Waveform\nleaf 0 Vectorscope\npage Check\nlayout 2\nsplit col 0.5\nleaf 0 Waveform 2\nleaf 0 Channel Viewer\nWaveform 2\tmode\tParade\n";

#[test]
fn load_all_pages_over_a_changed_set_gives_the_files_pages_on_page_1_and_the_kept_set_restores() {
    let rig = Rig::new("load_all_pages");
    let set = DisplaySet::standard(&rig.device, &rig.queue, TARGET, false);
    let (mut mine, mut settings) = pages::open(&set, &Saved::default());

    // The colourist's own set, changed: a page deleted, a copy made, a Panel closed (one undo step).
    assert!(mine.delete(6));
    assert!(mine.copy_page(1, |panel| set.duplicate(panel).unwrap_or(panel)));
    let first = mine.tree().panels()[0];
    mine.change(|tree| tree.close(first));
    settings.set("Waveform", "mode", "Overlay");
    mine.sweep(&set, &mut settings);
    mine.bind_scopes(&set, &mut settings);
    let keys = set.keys();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let kept = save_all_pages(&mine.to_text(&key_refs), &settings);

    let file = read_all_pages(COLLEAGUE).expect("loads");
    let (mut pages, loaded) = pages::replace_all(&set, &file.saved());
    let keys = set.keys();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    assert_eq!(pages.names(), ["Grade", "Check"]);
    assert_eq!(pages.current(), 0, "page 1 shown");
    assert_eq!(
        loaded.to_text(),
        "Waveform 2\tmode\tParade\n",
        "the file's settings only: none of the old set's is left"
    );
    for page in 0..pages.names().len() {
        assert!(pages.go(page));
        assert!(!pages.can_undo(), "nothing to undo on page {}", page + 1);
    }
    assert!(
        keys.iter()
            .all(|k| COLLEAGUE.contains(k.as_str()) || !k.ends_with(char::is_numeric)),
        "no copy of the old set is left: {key_refs:?}"
    );

    // Restoring is the ordinary Load all pages on the kept file.
    let previous = read_all_pages(&kept).expect("the kept set loads");
    let (restored, _) = pages::replace_all(&set, &previous.saved());
    let mut expected = mine.names();
    expected.truncate(pages::MAX_PAGES);
    assert_eq!(restored.names(), expected);
    assert_eq!(restored.current(), 0);
}
