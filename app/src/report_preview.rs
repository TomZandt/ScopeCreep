//! The Report a problem preview (#275, spec #264, ADR 0054): a window centred over the app that shows the whole
//! report that would be sent, a box for what happened (the one text field), the plain line about what the report
//! is for, and three buttons. It is ordinary chrome through the style tokens (ADR 0026) and holds no state beyond
//! what is typed and how far the preview is scrolled; the Report seam builds the text.
use crate::build_info::Build;
use crate::components::*;
use crate::report::{self, Input, Machine, Report};
use crate::style;

/// The plain line about what the report is for. Because the user reads all of it before it is public, this is the
/// consent (ADR 0054).
pub const PLAIN_LINE: &str = "This fills in a public GitHub issue for the developer to fix the problem. The details are used only to fix bugs, nothing else.";
/// What the user is told when the report is too long for a link.
pub const TOO_LONG_LINE: &str = "Too long for a link: Open on GitHub puts the whole text on the clipboard. Paste it into the issue.";
/// What sits with the two optional attachment buttons: issues are public, the app attaches nothing.
pub const ATTACHMENT_LINE: &str = "Optional. GitHub issues are public: never attach client footage. The app attaches nothing, so drag the file into the issue yourself.";
const SENTENCE_LABEL: &str = "What happened (optional)";

/// What a click on the preview lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportHit {
    /// Open the GitHub issue (with the whole text on the clipboard first when it is too long for the link).
    OpenOnGithub,
    /// Copy the whole report text, for pasting from another machine.
    CopyText,
    Close,
    /// Write a still of what the scopes show and reveal it (optional, only on this click).
    SaveFrame,
    /// Reveal the log folder (optional).
    ShowLogFolder,
    /// On the preview but on nothing: the click stays in it.
    Inside,
    /// Off the preview: it closes.
    Outside,
}

/// Where the preview's parts are in a Window (device pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct ReportLayout {
    pub area: [f32; 4],
    pub title: [f32; 4],
    /// The plain line, wrapped to the preview's width, one rectangle per line.
    pub plain: Vec<(String, [f32; 4])>,
    pub label: [f32; 4],
    pub field: [f32; 4],
    /// The box the report text shows in.
    pub text_box: [f32; 4],
    /// The visible lines of the report, one rectangle per line.
    pub lines: Vec<(String, [f32; 4])>,
    /// The line under the box: the too-long note or what the last action did.
    pub note: Option<(String, [f32; 4])>,
    /// The public-issue warning, wrapped, one rectangle per line, directly above the two attachment buttons.
    pub attachment: Vec<(String, [f32; 4])>,
    pub save_frame: [f32; 4],
    pub log_folder: [f32; 4],
    pub open: [f32; 4],
    pub copy: [f32; 4],
    pub close: [f32; 4],
}

/// What a Command opens: the preview for Report a problem, nothing for any other.
pub fn open_for(
    command: crate::commands::Command,
    build: Build,
    machine: Machine,
    log: String,
) -> Option<ReportPreview> {
    (command == crate::commands::Command::ReportProblem)
        .then(|| ReportPreview::new(build, machine, log))
}

/// The Report a problem preview, open.
#[derive(Clone, Debug)]
pub struct ReportPreview {
    build: Build,
    machine: Machine,
    log: String,
    sentence: String,
    /// A crash's backtrace, when the preview was opened from the strip after a crash (#278).
    backtrace: Option<String>,
    /// The first report line shown.
    scroll: usize,
    /// What the last action did ("Copied to the clipboard."), until the next edit.
    pub notice: Option<String>,
}

impl ReportPreview {
    pub fn new(build: Build, machine: Machine, log: String) -> ReportPreview {
        ReportPreview {
            build,
            machine,
            log,
            sentence: String::new(),
            backtrace: None,
            scroll: 0,
            notice: None,
        }
    }

    /// The preview for the strip after a crash: the same preview, with the crash's backtrace filled in (#278).
    pub fn for_crash(
        build: Build,
        machine: Machine,
        log: String,
        crash: &crate::crash::Crash,
    ) -> ReportPreview {
        let mut preview = ReportPreview::new(build, machine, log);
        preview.backtrace = Some(crash.backtrace.clone());
        preview
    }

    /// The report as it stands, with what has been typed.
    pub fn report(&self) -> Report {
        let input = Input {
            build: &self.build,
            machine: &self.machine,
            log: &self.log,
            sentence: &self.sentence,
        };
        match &self.backtrace {
            Some(trace) => report::report_with_backtrace(&input, trace),
            None => report::report(&input),
        }
    }

    pub fn sentence(&self) -> &str {
        &self.sentence
    }

    /// Typed text goes into the sentence box (the one text field), up to its limit; a line break becomes a space.
    pub fn type_text(&mut self, typed: &str) {
        for c in typed.chars() {
            if self.sentence.chars().count() >= style::REPORT_SENTENCE_LIMIT {
                break;
            }
            if c == '\n' || c == '\r' || c == '\t' {
                self.sentence.push(' ');
            } else if !c.is_control() {
                self.sentence.push(c);
            }
        }
        self.notice = None;
    }

    pub fn backspace(&mut self) {
        self.sentence.pop();
        self.notice = None;
    }

    /// What a key does while the preview is open: it takes every key, so nothing behind it changes, and Escape
    /// closes it. Returns whether it closes.
    pub fn key(&self, escape: bool) -> bool {
        escape
    }

    /// Scroll the report text by `lines` (positive is down), within what there is.
    pub fn scroll_by(&mut self, lines: isize, window: [f32; 2], scale: f32) {
        let total = self.wrapped(window, scale).len();
        let most = total.saturating_sub(style::REPORT_VISIBLE_LINES);
        self.scroll = self.scroll.saturating_add_signed(lines).min(most);
    }

    fn buttons() -> [Chip; 3] {
        [
            Chip::new("Open on GitHub"),
            Chip::new("Copy text"),
            Chip::new("Close"),
        ]
    }

    fn attach_buttons() -> [Chip; 2] {
        [Chip::new("Save a frame"), Chip::new("Show log folder")]
    }

    fn inner_width(scale: f32) -> f32 {
        (style::SPACE_REPORT_WIDTH - 2.0 * style::SPACE_REPORT_PAD) * scale
    }

    fn fit(scale: f32) -> usize {
        ((Self::inner_width(scale) / (style::SPACE_CHAR_WIDTH * scale)) as usize).max(1)
    }

    /// Every line of the report as it shows, wrapped to the box.
    fn wrapped(&self, _window: [f32; 2], scale: f32) -> Vec<String> {
        let fit = Self::fit(scale).saturating_sub(2).max(1);
        self.report()
            .text
            .lines()
            .flat_map(|line| wrap_hard(line, fit))
            .collect()
    }

    pub fn layout(&self, window: [f32; 2], scale: f32) -> ReportLayout {
        let pad = style::SPACE_REPORT_PAD * scale;
        let gap = style::SPACE_REPORT_GAP * scale;
        let width = style::SPACE_REPORT_WIDTH * scale;
        let inner = width - 2.0 * pad;
        let (size, line) = Face::Label.metrics();
        let row = size * line * scale;
        let chip_h = style::SPACE_CHIP_HEIGHT * scale;
        let fit = Self::fit(scale);
        let plain = wrap_hard(PLAIN_LINE, fit);
        let shown = self.wrapped(window, scale);
        let visible = style::REPORT_VISIBLE_LINES;
        let box_pad = style::SPACE_CHIP_GAP * 2.0 * scale;
        let box_h = row * visible as f32 + 2.0 * box_pad;
        let note_text = self.notice.clone().or_else(|| {
            let r = self.report();
            r.too_long.then(|| TOO_LONG_LINE.to_string())
        });
        let note_lines = note_text
            .as_deref()
            .map(|t| wrap_hard(t, fit))
            .unwrap_or_default();
        let attachment = wrap_hard(ATTACHMENT_LINE, fit);
        let height = pad
            + row
            + gap
            + row * plain.len() as f32
            + gap
            + row
            + chip_h
            + gap
            + box_h
            + if note_lines.is_empty() {
                0.0
            } else {
                gap + row * note_lines.len() as f32
            }
            + gap
            + row * attachment.len() as f32
            + chip_h
            + gap
            + chip_h
            + pad;
        let left = ((window[0] - width) / 2.0).max(0.0);
        let top = ((window[1] - height) / 2.0).max(0.0);
        let x = left + pad;
        let mut y = top + pad;
        let title = [x, y, inner, row];
        y += row + gap;
        let plain = plain
            .into_iter()
            .map(|l| {
                let r = [x, y, inner, row];
                y += row;
                (l, r)
            })
            .collect();
        y += gap;
        let label = [x, y, inner, row];
        y += row;
        let field = [x, y, inner, chip_h];
        y += chip_h + gap;
        let text_box = [x, y, inner, box_h];
        let lines = shown
            .into_iter()
            .skip(self.scroll)
            .take(visible)
            .enumerate()
            .map(|(i, l)| {
                (
                    l,
                    [
                        x + box_pad,
                        y + box_pad + row * i as f32,
                        inner - 2.0 * box_pad,
                        row,
                    ],
                )
            })
            .collect();
        y += box_h;
        let note = note_text.map(|t| {
            y += gap;
            let r = [x, y, inner, row * note_lines.len() as f32];
            y += r[3];
            (t, r)
        });
        y += gap;
        let attachment: Vec<(String, [f32; 4])> = attachment
            .into_iter()
            .map(|l| {
                let r = [x, y, inner, row];
                y += row;
                (l, r)
            })
            .collect();
        let attach = Self::attach_buttons();
        let attach_rects = chip_row(&attach, [x, y], scale);
        y += chip_h + gap;
        let chips = Self::buttons();
        let row_width = chip_row_width(&chips, scale);
        let rects = chip_row(&chips, [x + inner - row_width, y], scale);
        ReportLayout {
            area: [left, top, width, height],
            title,
            plain,
            label,
            field,
            text_box,
            lines,
            note,
            attachment,
            save_frame: attach_rects[0],
            log_folder: attach_rects[1],
            open: rects[0],
            copy: rects[1],
            close: rects[2],
        }
    }

    /// What a click at `point` lands on.
    pub fn hit(&self, window: [f32; 2], point: [f32; 2], scale: f32) -> ReportHit {
        let l = self.layout(window, scale);
        if !contains(l.area, point) {
            ReportHit::Outside
        } else if contains(l.save_frame, point) {
            ReportHit::SaveFrame
        } else if contains(l.log_folder, point) {
            ReportHit::ShowLogFolder
        } else if contains(l.open, point) {
            ReportHit::OpenOnGithub
        } else if contains(l.copy, point) {
            ReportHit::CopyText
        } else if contains(l.close, point) {
            ReportHit::Close
        } else {
            ReportHit::Inside
        }
    }

    /// Whether `point` is over the report text (the mouse wheel scrolls it there).
    pub fn over_text(&self, window: [f32; 2], point: [f32; 2], scale: f32) -> bool {
        contains(self.layout(window, scale).text_box, point)
    }

    /// Draw it in `window`, with the button under `cursor` lit.
    pub fn draw(&self, window: [f32; 2], cursor: [f32; 2], scale: f32) -> Vec<Prim> {
        let l = self.layout(window, scale);
        let w = style::LINE_WEIGHT * scale;
        let mut prims: Vec<Prim> =
            framed(l.area, style::LINE_BORDER, style::SURFACE_MENU, scale).into();
        prims.push(text(
            "Report a problem",
            l.title,
            Face::Strong,
            style::TEXT_HIGH,
            Align::Left,
        ));
        for (line, r) in &l.plain {
            prims.push(text(
                line,
                *r,
                Face::Label,
                style::TEXT_PRIMARY,
                Align::Left,
            ));
        }
        prims.push(text(
            SENTENCE_LABEL,
            l.label,
            Face::Label,
            style::TEXT_SECONDARY,
            Align::Left,
        ));
        // The sentence box: the accent frame, as a value box being typed into, with the end of what is typed in view.
        prims.push(rect(l.field, style::accent()));
        prims.push(rect(
            [
                l.field[0] + w,
                l.field[1] + w,
                l.field[2] - 2.0 * w,
                l.field[3] - 2.0 * w,
            ],
            style::SURFACE_PANEL,
        ));
        let pad = style::SPACE_CHIP_GAP * 2.0 * scale;
        let room = (((l.field[2] - 2.0 * pad) / (style::SPACE_CHAR_WIDTH * scale)) as usize)
            .saturating_sub(1)
            .max(1);
        let typed: Vec<char> = self.sentence.chars().collect();
        let tail: String = typed[typed.len().saturating_sub(room)..].iter().collect();
        prims.push(text(
            &format!("{tail}|"),
            [
                l.field[0] + pad,
                l.field[1],
                l.field[2] - 2.0 * pad,
                l.field[3],
            ],
            Face::Label,
            style::TEXT_HIGH,
            Align::Left,
        ));
        prims.extend(framed(
            l.text_box,
            style::LINE_BORDER,
            style::SURFACE_PANEL,
            scale,
        ));
        for (line, r) in &l.lines {
            prims.push(text(
                line,
                *r,
                Face::Label,
                style::TEXT_SECONDARY,
                Align::Left,
            ));
        }
        if let Some((note, r)) = &l.note {
            prims.push(text(
                note,
                *r,
                Face::Label,
                style::TEXT_PRIMARY,
                Align::Left,
            ));
        }
        for (line, r) in &l.attachment {
            prims.push(text(
                line,
                *r,
                Face::Label,
                style::TEXT_SECONDARY,
                Align::Left,
            ));
        }
        for (chip, r) in Self::attach_buttons()
            .iter()
            .zip([l.save_frame, l.log_folder])
        {
            let state = if contains(r, cursor) {
                State::Hover
            } else {
                State::Normal
            };
            prims.extend(chip.draw([r[0], r[1]], false, state, scale));
        }
        for (chip, r) in Self::buttons().iter().zip([l.open, l.copy, l.close]) {
            let state = if contains(r, cursor) {
                State::Hover
            } else {
                State::Normal
            };
            prims.extend(chip.draw([r[0], r[1]], false, state, scale));
        }
        prims
    }
}

/// `text` wrapped on spaces to `fit` characters, with a word longer than that broken; an empty line stays a line.
fn wrap_hard(text: &str, fit: usize) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    wrap_words(text, fit)
        .into_iter()
        .flat_map(|line| {
            let chars: Vec<char> = line.chars().collect();
            chars
                .chunks(fit)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
        })
        .collect()
}
