//! The two implementations of the Feed protocol, tested against each other: the C header the Sender uses
//! (`feed/include/scopecreep_feed.h`, driven through `feed/c/feed_c_tool.c`) and this Rust crate. The C tool is
//! built with `cc` on Linux and macOS (the header's two POSIX layouts) and with MSVC's `cl.exe`, found by the `cc`
//! crate, on Windows.
mod common;
use common::temp_feed;
use scopecreep_feed::{
    FeedReader, FeedWriter, FrameMeta, OpenError, Provenance, SentColourSetup, now_ns, synthetic,
};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Build the C tool once per test run.
fn c_tool() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let out = tmp.join(format!("feed_c_tool{}", std::env::consts::EXE_SUFFIX));
        #[cfg(unix)]
        let status = Command::new("cc")
            .args([
                "-std=c11",
                "-D_GNU_SOURCE",
                "-O1",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-I",
            ])
            .arg(dir.join("include"))
            .arg(dir.join("c/feed_c_tool.c"))
            .arg("-o")
            .arg(&out)
            .status()
            .expect("a C compiler (cc) is needed for the interop tests");
        #[cfg(windows)]
        let status = msvc()
            .args(["/std:c11", "/O1"])
            .arg(format!("/I{}", dir.join("include").display()))
            .arg(dir.join("c/feed_c_tool.c"))
            .arg(format!("/Fe{}", out.display()))
            .arg(format!("/Fo{}\\", tmp.display()))
            .status()
            .unwrap();
        assert!(status.success(), "feed_c_tool.c did not compile");
        out
    })
}

/// MSVC's compiler with the Sender's flags (`sender/CMakeLists.txt`), every warning at level 4 an error.
#[cfg(windows)]
fn msvc() -> Command {
    let mut command = cc::windows_registry::find("x86_64-pc-windows-msvc", "cl.exe")
        .expect("MSVC (Visual Studio's C++ build tools) is needed for the interop tests");
    command.args([
        "/nologo",
        "/W4",
        "/WX",
        "/utf-8",
        "/D_CRT_SECURE_NO_WARNINGS",
    ]);
    command
}

fn run(args: &[&str]) -> String {
    let out = Command::new(c_tool()).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "feed_c_tool {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The C tool after a command that publishes a Feed, still running so the Feed stays while the test reads it: on
/// Windows a Feed goes when the last process holding it ends. Let go when dropped, or by [`Held::release`].
struct Held {
    child: Child,
    out: BufReader<ChildStdout>,
    /// What the command printed before it held its Feed.
    printed: String,
}

/// Run `args` under the C tool's `hold`, returning once its Feed is published and complete.
fn hold(args: &[&str]) -> Held {
    let mut child = Command::new(c_tool())
        .arg("hold")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut printed = String::new();
    loop {
        let mut line = String::new();
        assert!(
            out.read_line(&mut line).unwrap() > 0,
            "feed_c_tool {args:?} ended before it held its Feed, after {printed:?}"
        );
        if line == "held\n" {
            break;
        }
        printed += &line;
    }
    Held {
        child,
        out,
        printed,
    }
}

impl Held {
    /// Let the Feed go and wait for the tool to end. Returns what it printed then: `retired=<0|1>`, its Feed's flag.
    fn release(mut self) -> String {
        drop(self.child.stdin.take());
        let mut rest = String::new();
        self.out.read_to_string(&mut rest).unwrap();
        assert!(self.child.wait().unwrap().success());
        rest
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_header_compiles_as_cpp_for_the_sender() {
    let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("include/scopecreep_feed.h");
    #[cfg(unix)]
    let status = Command::new("c++")
        .args([
            "-std=c++17",
            "-Wall",
            "-Wextra",
            "-Werror",
            // clang flags every unused static inline function when a header is the main file; the Sender includes it
            "-Wno-unused-function",
            "-fsyntax-only",
            "-x",
            "c++",
        ])
        .arg(header)
        .status()
        .unwrap();
    #[cfg(windows)]
    let status = msvc()
        .args(["/std:c++17", "/permissive-", "/DNOMINMAX", "/Zs", "/TP"])
        .arg(header)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn frames_written_by_the_c_writer_are_read_by_the_rust_reader() {
    let path = temp_feed("c-to-rust");
    // 3 frames of 16x9: the C tool fills pixel i of frame f with f * 1000 + i * 0.25 - 2
    let _c = hold(&["write", path.to_str().unwrap(), "4", "16", "9", "3"]);
    let mut reader = FeedReader::open(&path).unwrap();
    let sender = reader.sender();
    assert_eq!(sender.name, "ScopeCreep");
    assert_eq!(sender.version, "c-tool");
    assert_eq!(sender.host, "feed_c_tool");
    for f in 0..3u64 {
        let frame = reader
            .next_frame()
            .unwrap_or_else(|| panic!("frame {f} missing"));
        assert_eq!(frame.sequence(), f + 1);
        assert_eq!(
            (frame.width(), frame.height(), frame.row_floats()),
            (16, 9, 64)
        );
        assert!(frame.bottom_up());
        assert_eq!(frame.frame_time(), 100.0 + f as f64);
        assert_eq!(frame.frame_rate(), 25.0);
        assert_eq!(frame.sender_instance(), 7);
        assert!(frame.render_ns() > 0 && frame.publish_ns() >= frame.render_ns());
        let want: Vec<f32> = (0..16 * 9 * 4)
            .map(|i| f as f32 * 1000.0 + i as f32 * 0.25 - 2.0)
            .collect();
        assert_eq!(frame.pixels(), &want[..]);
    }
    assert!(reader.next_frame().is_none());
    let stats = reader.stats();
    assert_eq!(
        (stats.slot_count, stats.frames_published, stats.dropped()),
        (4, 3, 0)
    );
}

#[test]
fn the_c_writer_overwrites_the_oldest_unread_frame_and_counts_drops() {
    let path = temp_feed("c-overwrite");
    let _c = hold(&["write", path.to_str().unwrap(), "4", "8", "8", "10"]);
    let mut reader = FeedReader::open(&path).unwrap();
    let times: Vec<f64> =
        std::iter::from_fn(|| reader.next_frame().map(|f| f.frame_time())).collect();
    assert_eq!(times, [106.0, 107.0, 108.0, 109.0]);
    assert_eq!(reader.stats().drops_overwritten, 6);
}

#[test]
fn frames_written_by_the_rust_writer_are_read_by_the_c_reader() {
    let path = temp_feed("rust-to-c");
    let mut writer = FeedWriter::create(&path, 4, 16 * 9 * 16).unwrap();
    let t = now_ns();
    for f in 0..2u32 {
        let pixels: Vec<f32> = (0..16 * 9 * 4).map(|i| f as f32 + i as f32).collect();
        let meta = FrameMeta {
            width: 16,
            height: 9,
            frame_time: 50.0 + f as f64,
            frame_rate: 23.976,
            render_ns: t + f as u64,
            sender_instance: 2,
        };
        writer.write_frame(&meta, &pixels).unwrap();
    }
    // per frame: seq width height row_bytes row_order frame_time frame_rate instance first last sum
    let sum = |f: f64| (0..16 * 9 * 4).map(|i| f + i as f64).sum::<f64>();
    let want = format!(
        "sender=ScopeCreep slots=4\n1 16 9 256 0 50.000 23.976 2 0.0 575.0 {:.1}\n2 16 9 256 0 51.000 23.976 2 1.0 576.0 {:.1}\nframes=2\n",
        sum(0.0),
        sum(1.0)
    );
    assert_eq!(run(&["read", path.to_str().unwrap()]), want);
}

#[test]
fn a_colour_setup_written_by_the_c_writer_is_read_by_the_rust_reader() {
    let path = temp_feed("c-colour");
    let text = "timeline=DaVinci WG/Intermediate\noutput=P3-D65\nlevels=full\n";
    let _c = hold(&["write-colour", path.to_str().unwrap(), "2", text]);
    let mut reader = FeedReader::open(&path).unwrap();
    assert_eq!(
        reader.sender().protocol,
        (1, 2),
        "the C header speaks the same version (1.2)"
    );
    let none = reader.next_frame().unwrap();
    assert_eq!(none.colour_setup(), None, "frame 1 has no Colour Setup");
    drop(none);
    let sent = reader
        .next_frame()
        .unwrap()
        .colour_setup()
        .expect("frame 2 carries the Colour Setup");
    assert_eq!(sent.provenance, Provenance::Manual);
    assert_eq!(sent.text, text);
}

#[test]
fn a_colour_setup_too_long_for_the_block_is_cut_at_a_line_end_by_the_c_writer() {
    let path = temp_feed("c-colour-long");
    let line = "note=".to_string() + &"x".repeat(1000) + "\n";
    let text = line.repeat(4); // 4024 bytes: only three whole lines fit in 3064
    let _c = hold(&["write-colour", path.to_str().unwrap(), "1", &text]);
    let mut reader = FeedReader::open(&path).unwrap();
    drop(reader.next_frame());
    let sent = reader.next_frame().unwrap().colour_setup().unwrap();
    assert_eq!(sent.provenance, Provenance::Project);
    assert_eq!(sent.text, line.repeat(3));
}

#[test]
fn a_colour_setup_written_by_the_rust_writer_is_read_by_the_c_reader() {
    let path = temp_feed("rust-colour-to-c");
    let mut writer = FeedWriter::create(&path, 4, 16 * 9 * 16).unwrap();
    writer.set_colour_setup(Some(SentColourSetup::new(
        Provenance::Manual,
        "timeline=ACEScct\noutput=P3-D65\n",
    )));
    let meta = FrameMeta {
        width: 16,
        height: 9,
        frame_time: 1.0,
        frame_rate: 24.0,
        render_ns: now_ns(),
        sender_instance: 1,
    };
    writer
        .write_frame(&meta, &synthetic::solid(16, 9, [0.5; 4]))
        .unwrap();
    assert_eq!(
        run(&["read-colour", path.to_str().unwrap()]),
        "provenance=2 bytes=31\ntimeline=ACEScct\noutput=P3-D65\n"
    );
}

#[test]
fn the_c_reader_reports_a_version_mismatch_and_a_missing_feed() {
    let path = temp_feed("c-version");
    assert_eq!(run(&["read", path.to_str().unwrap()]), "no feed\n");
    let _writer = FeedWriter::create_with_version(&path, 1, 4096, 2, 3).unwrap();
    assert_eq!(
        run(&["read", path.to_str().unwrap()]),
        "version mismatch: found 2.3\n"
    );
}

#[test]
fn the_rust_reader_reports_a_c_feed_of_another_version() {
    let path = temp_feed("c-version2");
    let _c = hold(&["write-version", path.to_str().unwrap(), "3", "1"]);
    assert!(matches!(
        FeedReader::open(&path),
        Err(OpenError::VersionMismatch { found: (3, 1), .. })
    ));
}

#[test]
fn the_c_sender_works_only_while_the_rust_reader_is_attached() {
    let path = temp_feed("c-presence");
    // `serve`: publish a Feed, then for every 5 ms tick behave as the Sender does: no reader, no copy.
    // It prints how many frames it copied and how many ticks it idled, and stops after 1.5 s.
    let mut child = Command::new(c_tool())
        .args(["serve", path.to_str().unwrap(), "8", "8", "1500"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "serving\n", "the C tool published its Feed");
    std::thread::sleep(Duration::from_millis(100)); // no reader yet: these ticks must be idle
    {
        let mut reader = FeedReader::open(&path).unwrap();
        let mut seen = 0;
        wait_for("frames from the C tool", || {
            reader.heartbeat(now_ns());
            seen += std::iter::from_fn(|| reader.next_frame()).count();
            seen >= 5
        });
        let idle_before = reader.stats().renders_idle;
        assert!(
            idle_before >= 5,
            "the Sender idled while no reader was attached ({idle_before} idle renders)"
        );
    } // reader dropped: detached
    let detached_at = published(&path);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        published(&path),
        detached_at,
        "no frames are copied once the reader has detached"
    );
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
}

/// The Feed's `frames_published`, read by the C tool without attaching (attaching would start the Sender copying).
fn published(path: &Path) -> u64 {
    run(&["published", path.to_str().unwrap()])
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn a_synthetic_test_card_reaches_the_c_reader() {
    let path = temp_feed("card");
    let mut writer = FeedWriter::create(&path, 1, 32 * 18 * 16).unwrap();
    let meta = FrameMeta {
        width: 32,
        height: 18,
        frame_time: 0.0,
        frame_rate: 24.0,
        render_ns: now_ns(),
        sender_instance: 1,
    };
    writer
        .write_frame(&meta, &synthetic::test_card(32, 18, 0))
        .unwrap();
    assert!(run(&["read", path.to_str().unwrap()]).contains("\n1 32 18 512 0 0.000 24.000 1 "));
}

// ------------------------------------------------------------------ the Sender registry (protocol 1.2)

#[test]
fn instances_the_c_writer_registers_are_listed_by_the_rust_reader() {
    let path = temp_feed("c-registry");
    // `write` registers instance 7 at 25 fps and records each frame's render against it.
    let _c = hold(&["write", path.to_str().unwrap(), "4", "8", "8", "3"]);
    let reader = FeedReader::open(&path).unwrap();
    let reg = reader.registry();
    assert_eq!(reg.len(), 1);
    let e = &reg[0];
    assert_eq!(
        (
            e.instance,
            e.frame_rate,
            e.renders,
            e.last_frame_time,
            e.host.as_str()
        ),
        (7, 25.0, 3, 102.0, "feed_c_tool")
    );
    assert!(e.last_render_ns > 0 && e.pid > 0);
}

#[test]
fn a_c_sender_started_while_another_resolve_owns_the_feed_joins_as_a_guest() {
    let path = temp_feed("c-guest");
    let mut owner = FeedWriter::create(&path, 4, 8 * 8 * 16).unwrap(); // this test process is the first Resolve
    owner.register(1, 24.0);
    let mut reader = FeedReader::open(&path).unwrap();
    // `guest`: start as a Sender does; print the role, then record 10 renders of instance 3 without sending.
    assert_eq!(run(&["guest", path.to_str().unwrap(), "10"]), "guest\n");
    assert_eq!(
        reader.sender().pid,
        std::process::id() as u64,
        "the Feed was not replaced"
    );
    assert!(!reader.retired());
    assert!(reader.next_frame().is_none());
    let guest = reader
        .registry()
        .into_iter()
        .find(|e| e.pid != std::process::id() as u64)
        .expect("the guest registered");
    assert_eq!(
        (
            guest.instance,
            guest.frame_rate,
            guest.renders,
            guest.host.as_str()
        ),
        (3, 25.0, 10, "feed_c_tool")
    );
    assert_eq!(
        reader.stats().renders_total,
        0,
        "the guest's renders are not counted as the owner's"
    );
}

#[test]
fn a_c_sender_replaces_a_feed_whose_resolve_has_quit() {
    let path = temp_feed("c-stale");
    let mut gone = common::short_process();
    let dead = gone.id() as u64;
    gone.wait().unwrap();
    let mut owner = FeedWriter::start(
        &path,
        scopecreep_feed::SenderIdentity {
            pid: dead,
            host: "gone".into(),
        },
    )
    .unwrap();
    owner.register(1, 24.0);
    let c = hold(&["guest", path.to_str().unwrap(), "2"]);
    assert_eq!(c.printed, "owner\n");
    let reader = FeedReader::open(&path).unwrap();
    assert_eq!(reader.sender().host, "feed_c_tool");
    assert_eq!(
        reader
            .registry()
            .iter()
            .map(|e| e.instance)
            .collect::<Vec<_>>(),
        [3]
    );
}

// ------------------------------------------------------------------ a replaced Feed (the Windows locator, ADR 0049)

#[test]
fn a_feed_the_c_writer_publishes_replaces_the_rust_feed_a_rust_reader_holds() {
    let path = temp_feed("c-replaces-rust");
    let _rust = FeedWriter::create(&path, 4, 8 * 8 * 16).unwrap();
    let reader = FeedReader::open(&path).unwrap();
    assert!(!reader.replaced());
    let _c = hold(&["write", path.to_str().unwrap(), "4", "16", "9", "3"]);
    assert!(reader.retired(), "the C writer retired the Rust Feed");
    assert!(reader.replaced(), "the location now names the C Feed");
    let mut reopened = FeedReader::open(&path).unwrap();
    assert_eq!(reopened.sender().host, "feed_c_tool");
    let frame = reopened.next_frame().expect("the C Feed's first frame");
    assert_eq!((frame.sequence(), frame.width()), (1, 16));
}

#[test]
fn a_feed_the_rust_writer_publishes_replaces_the_c_feed_for_the_c_reader() {
    let path = temp_feed("rust-replaces-c");
    let c = hold(&["write", path.to_str().unwrap(), "4", "16", "9", "3"]);
    let mut writer = FeedWriter::create(&path, 2, 8 * 8 * 16).unwrap();
    let meta = FrameMeta {
        width: 8,
        height: 8,
        frame_time: 7.0,
        frame_rate: 24.0,
        render_ns: now_ns(),
        sender_instance: 1,
    };
    writer
        .write_frame(&meta, &synthetic::solid(8, 8, [0.25; 4]))
        .unwrap();
    let read = run(&["read", path.to_str().unwrap()]);
    assert!(
        read.starts_with("sender=ScopeCreep slots=2\n1 8 8 128 0 7.000 24.000 1 ")
            && read.ends_with("\nframes=1\n"),
        "the C reader opened the Rust Feed: {read:?}"
    );
    assert_eq!(
        c.release(),
        "retired=1\n",
        "the Rust writer retired the C Feed"
    );
}

#[test]
fn the_c_and_rust_registries_have_the_same_layout() {
    let path = temp_feed("c-layout");
    let mut w = FeedWriter::create(&path, 0, 0).unwrap();
    w.register(5, 59.94);
    w.note_render(5, 1234.0, 42);
    // `registry`: print every live entry as the C header reads it
    assert_eq!(
        run(&["registry", path.to_str().unwrap()]),
        format!(
            "{} 5 59.940 42 1234.000 1 synthetic frame writer\n",
            std::process::id()
        )
    );
}
