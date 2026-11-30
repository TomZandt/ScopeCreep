//! What the app knows about itself, as plain values for the log and for Report a problem (#277, spec #264,
//! ADR 0054): the Feed's size, rate, ring and drops, the Panels open and their settings, the Colour Setup in use,
//! and per-second Feed-loop timings for the last few minutes. Pure: the Feed loop fills it, the report reads it.
use crate::monitor::Status;
use crate::settings::PanelSettings;
use std::collections::VecDeque;

/// How many seconds of timings are kept: five minutes.
pub const KEEP_SECONDS: usize = 300;

/// One second of the Feed loop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Second {
    /// Frames put on the GPU and measured.
    pub frames: u32,
    /// The slowest frame's work (upload, Output Conversion and every display's measuring, as the CPU sees it),
    /// in milliseconds.
    pub work_ms_max: f32,
    pub work_ms_sum: f32,
    /// The slowest whole step, in milliseconds.
    pub step_ms_max: f32,
}

/// The last [`KEEP_SECONDS`] seconds, newest last, like a flight recorder that only keeps the final stretch.
#[derive(Debug, Default)]
pub struct Timings {
    current: Second,
    /// Which second `current` is (nanoseconds since the clock's start, divided by a second).
    at: Option<u64>,
    seconds: VecDeque<Second>,
}

impl Timings {
    /// Take in one Feed-loop step at `now_ns`: `frames` measured in it, the work they took and the step's time.
    /// Returns true when this step closed a second, so the caller can refresh what it shows.
    pub fn record_step(&mut self, now_ns: u64, frames: u32, work_ms: f32, step_ms: f32) -> bool {
        let second = now_ns / 1_000_000_000;
        let mut closed = false;
        match self.at {
            Some(at) if at == second => {}
            Some(_) => {
                if self.seconds.len() == KEEP_SECONDS {
                    self.seconds.pop_front();
                }
                self.seconds.push_back(self.current);
                self.current = Second::default();
                self.at = Some(second);
                closed = true;
            }
            None => self.at = Some(second),
        }
        let c = &mut self.current;
        c.frames += frames;
        c.work_ms_sum += work_ms;
        c.work_ms_max = c.work_ms_max.max(work_ms);
        c.step_ms_max = c.step_ms_max.max(step_ms);
        closed
    }

    /// The closed seconds, oldest first.
    pub fn seconds(&self) -> &VecDeque<Second> {
        &self.seconds
    }

    /// The timings in two lines for the report: what the whole stretch looked like, and the last ten seconds.
    pub fn rows(&self) -> Vec<(String, String)> {
        let n = self.seconds.len();
        if n == 0 {
            return vec![("Feed loop".to_string(), "no full second yet".to_string())];
        }
        let frames: u32 = self.seconds.iter().map(|s| s.frames).sum();
        let work: f32 = self.seconds.iter().map(|s| s.work_ms_sum).sum();
        let worst = self
            .seconds
            .iter()
            .map(|s| s.work_ms_max)
            .fold(0.0, f32::max);
        let worst_step = self
            .seconds
            .iter()
            .map(|s| s.step_ms_max)
            .fold(0.0, f32::max);
        let avg = if frames == 0 {
            0.0
        } else {
            work / frames as f32
        };
        let idle = self.seconds.iter().filter(|s| s.frames == 0).count();
        let overall = format!(
            "last {n} s: {:.1} frames per second, frame work {avg:.2} ms average, {worst:.2} ms worst, slowest step {worst_step:.2} ms, {idle} s with no frame",
            frames as f32 / n as f32
        );
        let recent = self
            .seconds
            .iter()
            .rev()
            .take(10)
            .rev()
            .map(|s| format!("{} frames {:.1} ms", s.frames, s.work_ms_max))
            .collect::<Vec<_>>()
            .join(", ");
        vec![
            ("Feed loop".to_string(), overall),
            (
                "Feed loop, last 10 s".to_string(),
                format!("frames and worst frame work, per second: {recent}"),
            ),
        ]
    }
}

/// The Feed as one line: frame size, rate, the ring's size and the drops. Empty with no frame.
pub fn feed_line(status: &Status) -> String {
    let Some(p) = &status.picture else {
        return String::new();
    };
    let ring = status.feed_stats.map_or(String::new(), |f| {
        format!(
            ", ring {} slots of {:.1} MB",
            f.slot_count,
            f.slot_capacity as f64 / 1_048_576.0
        )
    });
    format!(
        "{} x {}, {:.3} fps{ring}, dropped {} (app too slow {}, Sender busy {})",
        p.width,
        p.height,
        p.frame_rate,
        status.dropped,
        status.dropped_app_slow,
        status.dropped_sender_busy
    )
}

/// The Colour Setup in use as text, with where it came from.
pub fn colour_line(status: &Status) -> String {
    status
        .colour_setup()
        .map_or_else(|| "none yet".to_string(), |c| c.label())
}

/// The Panels open, in order.
pub fn panels_line(names: &[String]) -> String {
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}

/// Every Panel's chosen settings, one `Panel: key=value, ...` per Panel that has any.
pub fn settings_line(settings: &PanelSettings) -> String {
    let all = settings.chosen();
    if all.is_empty() {
        return "all defaults".to_string();
    }
    all.iter()
        .map(|(panel, values)| {
            let values = values
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{panel}: {values}")
        })
        .collect::<Vec<_>>()
        .join("; ")
}
