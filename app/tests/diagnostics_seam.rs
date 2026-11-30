//! Logging across the app (#277, spec #264, ADR 0054), driven at the Feed: a stand-in Resolve plays frames, the
//! app's Feed loop takes them, and what the log and the report's Diagnostics say about the Feed, the Panels, the
//! Colour Setup and the timings is read back. A graphics error forced on the Rig's device lands in the log marked
//! as an error. Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::diagnostics::{KEEP_SECONDS, Timings};
use scopecreep::display::DisplaySet;
use scopecreep::feed_loop::FeedLoop;
use scopecreep::log::{self, CappedFile};
use scopecreep::output_conversion::OutputConversion;
use scopecreep::picture_view::PictureView;
use scopecreep::report;
use scopecreep::settings::PanelSettings;
use std::sync::{Arc, Mutex};

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scopecreep-diag-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_graphics_error_forced_on_the_device_reaches_the_log_marked_as_an_error() {
    let rig = Rig::new("diag-gpu-error");
    let dir = folder("gpu");
    let file = CappedFile::open(&dir, log::CAP_BYTES).unwrap();
    tracing::subscriber::with_default(log::subscriber(file, false), || {
        log::watch_device(&rig.device);
        // A buffer far bigger than any device allows: a validation error the device reports, not a panic.
        let _ = rig.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("too big"),
            size: u64::MAX / 2,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let _ = rig.device.poll(wgpu::PollType::wait_indefinitely());
    });
    let text = log::read(&dir);
    let problems = report::problems(&text);
    assert!(
        problems
            .iter()
            .any(|l| l.contains("ERROR") && l.contains("graphics error")),
        "the forced error should be marked in the log: {text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_feed_loop_logs_what_it_sees_and_keeps_rows_for_the_report() {
    let mut rig = Rig::with_colour_setup(
        "diag-feed",
        Some("timeline=DaVinci WG/Intermediate\noutput=Rec.709 Gamma 2.4\n"),
    );
    let mut set = DisplaySet::default();
    set.register(Arc::new(PictureView::new(
        &rig.device,
        &rig.queue,
        TARGET,
        false,
    )));
    let settings = Arc::new(Mutex::new(PanelSettings::default()));
    let mut feed = FeedLoop::new(
        set,
        settings,
        OutputConversion::new(&rig.device, &rig.queue),
    );
    let rows = feed.diagnostics();
    let dir = folder("feed");
    let file = CappedFile::open(&dir, log::CAP_BYTES).unwrap();
    tracing::subscriber::with_default(log::subscriber(file, false), || {
        let pixels = common::solid(16, 9, [0.2, 0.4, 0.6]);
        // Three seconds at about 20 frames a second.
        for _ in 0..60 {
            rig.write(16, 9, &pixels);
            let feed = &mut feed;
            rig.wait(50, |rig| {
                rig.step(feed);
            });
        }
    });
    let rows = rows.lock().unwrap().clone();
    let row = |item: &str| {
        rows.iter()
            .find(|(i, _)| i == item)
            .unwrap_or_else(|| panic!("no {item} row in {rows:?}"))
            .1
            .clone()
    };
    let feed_row = row("Feed");
    assert!(
        feed_row.contains("16 x 9")
            && feed_row.contains("ring 4 slots")
            && feed_row.contains("dropped"),
        "size, ring and drops: {feed_row}"
    );
    assert!(row("Colour Setup").contains("DaVinci WG"), "{rows:?}");
    assert!(
        row("Feed loop").contains("frames per second"),
        "timings for the seconds that passed: {rows:?}"
    );
    let text = log::read(&dir);
    assert!(text.contains("Feed: 16 x 9"), "{text}");
    assert!(text.contains("Colour Setup: "), "{text}");
    assert!(text.contains("Panels open: "), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn timings_keep_only_the_last_few_minutes_and_summarise_them() {
    let mut t = Timings::default();
    assert_eq!(t.rows()[0].1, "no full second yet");
    for second in 0..(KEEP_SECONDS as u64 + 50) {
        // Every second: 50 frames of 2 ms each, spread over steps.
        for step in 0..50u64 {
            t.record_step(second * 1_000_000_000 + step * 10_000_000, 1, 2.0, 2.5);
        }
    }
    assert_eq!(t.seconds().len(), KEEP_SECONDS);
    let rows = t.rows();
    assert!(
        rows[0].1.contains("50.0 frames per second"),
        "{}",
        rows[0].1
    );
    assert!(rows[0].1.contains("2.00 ms average"), "{}", rows[0].1);
    assert!(rows[1].1.contains("50 frames 2.0 ms"), "{}", rows[1].1);
}
