//! The Report a problem preview at the pure UI seam (#275, spec #264, ADR 0054): Help > Report a problem… opens
//! it, it shows the whole report and the plain line, the sentence box is the one text field, and the buttons
//! and scrolling are hit where they are drawn, at 1x and 2x and in the least Window.
use scopecreep::build_info::Build;
use scopecreep::commands::{Command, Hotkeys};
use scopecreep::components::*;
use scopecreep::menu_bar::{self, MenuAction, help_menu};
use scopecreep::report::Machine;
use scopecreep::report_preview::{
    self, ATTACHMENT_LINE, PLAIN_LINE, ReportHit, ReportPreview, TOO_LONG_LINE,
};

const SCALES: [f32; 2] = [1.0, 2.0];
/// The least Window (ADR 0044).
const LEAST: [f32; 2] = [1420.0, 833.0];

fn machine() -> Machine {
    Machine {
        os: "Linux".into(),
        os_version: "Arch Linux".into(),
        cpu: "A CPU".into(),
        gpu: "A GPU".into(),
        driver: "1.0".into(),
        backend: "Vulkan".into(),
        sender: "connected".into(),
        extra: Vec::new(),
        home: "/home/jane".into(),
        user: "jane".into(),
    }
}

fn preview(log: &str) -> ReportPreview {
    ReportPreview::new(Build::new("1.2.3", "1.2"), machine(), log.to_string())
}

fn centre(r: [f32; 4]) -> [f32; 2] {
    [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
}

fn texts(prims: &[Prim]) -> Vec<String> {
    prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn help_report_a_problem_opens_the_preview() {
    let menu = help_menu(&Hotkeys::default());
    let entry = menu
        .drop
        .entries
        .iter()
        .position(|e| matches!(e, MenuEntry::Item(i) if i.label == "Report a problem…"))
        .expect("the Help menu has Report a problem…");
    let Some(MenuAction::Run(command)) = menu.action(entry) else {
        panic!("the entry runs a Command");
    };
    assert_eq!(command, Command::ReportProblem);
    let opened = report_preview::open_for(
        command,
        Build::new("1.2.3", "1.2"),
        machine(),
        String::new(),
    );
    let preview = opened.expect("it opens the preview");
    let said = texts(&preview.draw(LEAST, [0.0, 0.0], 1.0));
    assert!(said.iter().any(|t| t == "Report a problem"));
    assert!(
        report_preview::open_for(
            Command::About,
            Build::new("1", "1"),
            machine(),
            String::new()
        )
        .is_none(),
        "no other Command opens it"
    );
    let _ = menu_bar::bar();
}

#[test]
fn it_shows_the_diagnostics_and_the_plain_line_about_what_they_are_for() {
    let p = preview("2026-11-27T10:00:00.000000Z ERROR scopecreep: device lost\n");
    let said = texts(&p.draw(LEAST, [0.0, 0.0], 1.0)).join("\n");
    assert!(said.contains("Diagnostics"));
    assert!(said.contains("| OS | Linux |"));
    let mut scrolled = p.clone();
    scrolled.scroll_by(100, LEAST, 1.0);
    let end = texts(&scrolled.draw(LEAST, [0.0, 0.0], 1.0)).join("\n");
    assert!(
        end.contains("device lost"),
        "the end of the report is there to read"
    );
    assert!(said.contains("What happened (optional)"));
    assert!(
        PLAIN_LINE.contains("public GitHub issue") && PLAIN_LINE.contains("only to fix bugs"),
        "the line says what it is for"
    );
    let plain: Vec<String> = p
        .layout(LEAST, 1.0)
        .plain
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert_eq!(plain.join(" "), PLAIN_LINE);
}

#[test]
fn typing_goes_into_the_sentence_and_into_the_report() {
    let mut p = preview("");
    p.type_text("It froze");
    p.type_text(" twice\nreally");
    assert_eq!(p.sentence(), "It froze twice really");
    assert!(p.report().text.contains("It froze twice really"));
    p.backspace();
    assert_eq!(p.sentence(), "It froze twice reall");
    let shown = texts(&p.draw(LEAST, [0.0, 0.0], 1.0));
    assert!(shown.iter().any(|t| t == "It froze twice reall|"));
}

#[test]
fn the_sentence_has_a_limit() {
    let mut p = preview("");
    p.type_text(&"a".repeat(5_000));
    assert_eq!(p.sentence().chars().count(), 280);
}

#[test]
fn escape_closes_it_and_other_keys_do_not() {
    let p = preview("");
    assert!(p.key(true));
    assert!(!p.key(false));
}

#[test]
fn the_buttons_are_hit_where_drawn_and_a_click_off_it_closes_it() {
    let p = preview("");
    for scale in SCALES {
        let window = [LEAST[0] * scale, LEAST[1] * scale];
        let l = p.layout(window, scale);
        assert_eq!(
            p.hit(window, centre(l.open), scale),
            ReportHit::OpenOnGithub
        );
        assert_eq!(p.hit(window, centre(l.copy), scale), ReportHit::CopyText);
        assert_eq!(p.hit(window, centre(l.close), scale), ReportHit::Close);
        assert_eq!(p.hit(window, centre(l.field), scale), ReportHit::Inside);
        assert_eq!(p.hit(window, [1.0, 1.0], scale), ReportHit::Outside);
    }
}

#[test]
fn it_fits_the_least_window_at_1x_and_2x() {
    let long: String = (0..60)
        .map(|i| format!("2026-11-27T10:00:00.000000Z ERROR scopecreep: failure number {i}\n"))
        .collect();
    for log in ["", long.as_str()] {
        let p = preview(log);
        for scale in SCALES {
            let window = [LEAST[0] * scale, LEAST[1] * scale];
            let l = p.layout(window, scale);
            assert!(l.area[0] >= 0.0 && l.area[0] + l.area[2] <= window[0] + 0.01);
            assert!(l.area[1] >= 0.0 && l.area[1] + l.area[3] <= window[1] + 0.01);
            for r in [l.open, l.copy, l.close, l.field, l.text_box] {
                assert!(
                    contains(l.area, [r[0], r[1]])
                        && contains(l.area, [r[0] + r[2] - 0.5, r[1] + r[3] - 0.5])
                );
            }
            for (_, r) in &l.lines {
                assert!(
                    r[1] + r[3] <= l.text_box[1] + l.text_box[3] + 0.01,
                    "inside the box"
                );
            }
        }
    }
}

#[test]
fn a_long_report_scrolls_within_what_there_is() {
    let long: String = (0..60)
        .map(|i| format!("2026-11-27T10:00:00.000000Z ERROR scopecreep: failure number {i}\n"))
        .collect();
    let mut p = preview(&long);
    let window = LEAST;
    let first = p.layout(window, 1.0).lines[0].0.clone();
    p.scroll_by(5, window, 1.0);
    assert_ne!(p.layout(window, 1.0).lines[0].0, first);
    p.scroll_by(-1000, window, 1.0);
    assert_eq!(p.layout(window, 1.0).lines[0].0, first, "not above the top");
    p.scroll_by(100_000, window, 1.0);
    let last_shown = p.layout(window, 1.0).lines.last().unwrap().0.clone();
    assert!(
        last_shown.is_empty()
            || last_shown.contains("```")
            || last_shown.contains("failure number 59")
            || last_shown.contains("The Sender has not logged anything")
    );
    assert!(p.over_text(window, centre(p.layout(window, 1.0).text_box), 1.0));
}

#[test]
fn a_report_too_long_for_a_link_says_so_under_the_text() {
    let long: String = (0..400)
        .map(|i| format!("2026-11-27T10:00:00.000000Z ERROR scopecreep: failure number {i}\n"))
        .collect();
    let p = preview(&long);
    assert!(p.report().too_long);
    let said = texts(&p.draw(LEAST, [0.0, 0.0], 1.0)).join("\n");
    assert!(said.contains("Too long for a link"));
    assert!(TOO_LONG_LINE.contains("clipboard") && TOO_LONG_LINE.contains("Paste"));
    assert!(
        !texts(&preview("").draw(LEAST, [0.0, 0.0], 1.0))
            .join("\n")
            .contains("Too long")
    );
}

#[test]
fn what_an_action_did_shows_under_the_text_until_the_next_edit() {
    let mut p = preview("");
    p.notice = Some("Copied to the clipboard.".into());
    assert!(
        texts(&p.draw(LEAST, [0.0, 0.0], 1.0))
            .join("\n")
            .contains("Copied to the clipboard.")
    );
    p.type_text("x");
    assert!(
        !texts(&p.draw(LEAST, [0.0, 0.0], 1.0))
            .join("\n")
            .contains("Copied")
    );
}

#[test]
fn save_a_frame_and_show_log_folder_are_buttons_hit_where_drawn() {
    let p = preview("");
    for scale in SCALES {
        let window = [LEAST[0] * scale, LEAST[1] * scale];
        let l = p.layout(window, scale);
        assert_eq!(
            p.hit(window, centre(l.save_frame), scale),
            ReportHit::SaveFrame
        );
        assert_eq!(
            p.hit(window, centre(l.log_folder), scale),
            ReportHit::ShowLogFolder
        );
        for r in [l.save_frame, l.log_folder] {
            assert!(
                contains(l.area, [r[0], r[1]])
                    && contains(l.area, [r[0] + r[2] - 0.5, r[1] + r[3] - 0.5])
            );
        }
    }
    let said = texts(&p.draw(LEAST, [0.0, 0.0], 1.0));
    assert!(said.iter().any(|t| t == "Save a frame"));
    assert!(said.iter().any(|t| t == "Show log folder"));
}

#[test]
fn the_public_issue_warning_sits_with_both_buttons_and_nothing_is_attached() {
    assert!(
        ATTACHMENT_LINE.contains("public") && ATTACHMENT_LINE.contains("client footage"),
        "the warning says issues are public and client footage must not be attached"
    );
    assert!(
        ATTACHMENT_LINE.contains("drag"),
        "the user attaches it themselves"
    );
    for scale in SCALES {
        let window = [LEAST[0] * scale, LEAST[1] * scale];
        let p = preview("");
        let l = p.layout(window, scale);
        let said: Vec<String> = l.attachment.iter().map(|(t, _)| t.clone()).collect();
        assert_eq!(said.join(" "), ATTACHMENT_LINE);
        let last = l.attachment.last().unwrap().1;
        let first = l.attachment[0].1;
        // Directly above the two buttons, which share a row.
        assert!(last[1] + last[3] <= l.save_frame[1] + 0.01);
        assert!(first[1] > l.text_box[1] + l.text_box[3]);
        assert_eq!(l.save_frame[1], l.log_folder[1]);
        assert!(l.save_frame[0] + l.save_frame[2] <= l.log_folder[0]);
    }
}

#[test]
fn a_frame_is_saved_as_a_png_that_reads_back_the_pixels() {
    use scopecreep::still;
    // 2 x 2: red, green / blue, white, as RGBA.
    let rgba = [
        255, 0, 0, 255, 0, 255, 0, 255, //
        0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let png = still::png(2, 2, &rgba);
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(still::read_size(&png), Some((2, 2)));
    assert_eq!(still::decode_stored(&png), Some(rgba.to_vec()));
    // Bgra from the surface is swapped to Rgba on the way.
    assert_eq!(still::bgra_to_rgba(&[0, 0, 255, 255]), vec![255, 0, 0, 255]);
    let dir = std::env::temp_dir().join(format!("scopecreep-still-{}", std::process::id()));
    let path = still::save(&dir, 2, 2, &rgba, 1_700_000_000).expect("it saves");
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("png"));
    assert_eq!(std::fs::read(&path).unwrap(), png);
    let _ = std::fs::remove_dir_all(&dir);
}
