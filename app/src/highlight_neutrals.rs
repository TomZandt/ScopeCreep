//! Highlight Neutrals (spec #49 stories 79-80): the Output picture in grey, with the pixels whose red, green and
//! blue are nearly equal shown in green, for checking that whites and greys are balanced.
//!
//! The grey is Luma with the weights the luma waveform uses by default (ADR 0004), so a grey here lines up with
//! its trace. A pixel is neutral when its largest and smallest channel differ by no more than the tolerance, a
//! share of the full signal range (the Output Colour Space's encoded values, 0 to 1). The tolerance is a slider
//! (#88, ADR 0013), 3 % by default.
//!
//! Cast mode (#325, spec #323) is a second way to colour the near-neutral pixels: not green but towards the colour
//! they are off by, so the colourist sees which way the darks, mids and highlights lean. The tint's hue is the
//! pixel's Cb/Cr angle on the Vectorscope (the same weights and formula as [`crate::vectorscope::chroma`]), its
//! strength the offset from neutral times the amplification, held to [`CAST_CAP`]; a truly neutral pixel stays grey.
use crate::display::{Display, DisplayContext};
use crate::gpu_frame::GpuFrame;
use crate::output_conversion::{Plan, measurement};
use crate::picture_stage::{PictureStage, Rule};
use crate::settings::{Amount, Choice, SettingDef};
use crate::toolbar::{TOGGLE_OFF, ToolbarChip, ToolbarDef};
use std::sync::{Arc, Mutex};

pub const TOLERANCE_SETTING: &str = "tolerance";
/// Cast mode (#325): off (the green rule, the default) or on; a chip on the title bar.
pub const CAST_SETTING: &str = "cast";
/// The Cast amplification slider: how many times the pixel's Cb/Cr is multiplied before it tints the grey.
pub const CAST_GAIN_SETTING: &str = "cast_gain";

/// The most Cb/Cr a tint reaches, so a cast the amplification overshoots still reads as a tint on a grey picture
/// rather than a saturated colour (the Vectorscope's 100 % ring is 0.6).
pub const CAST_CAP: f32 = 0.25;

/// The Cast amplification (#325): 1 to 100 times, in steps of 1. The default is chosen from real footage
/// (docs/findings/325-neutrals-cast.md).
pub const CAST_GAIN_AMOUNT: Amount = Amount {
    min: 1.0,
    max: 100.0,
    step: 1.0,
    default: 30.0,
    unit: "×",
    decimals: 0,
    legacy: &[],
};

/// The tolerance slider (#88): the largest difference between channels still neutral, in percent of the signal
/// range, 3 % as before the slider. At most 10 %, past which nearly every picture would be neutral. The lists
/// earlier versions saved (0.5 to 10) are the percentages they name.
pub const TOLERANCE_AMOUNT: Amount = Amount {
    min: 0.5,
    max: 10.0,
    step: 0.5,
    default: 3.0,
    unit: " %",
    decimals: 1,
    legacy: &[],
};

const SETTINGS: [SettingDef; 3] = [
    SettingDef {
        key: TOLERANCE_SETTING,
        label: "Neutral tolerance",
        amount: Some(TOLERANCE_AMOUNT),
        choices: &[],
    },
    SettingDef {
        key: CAST_SETTING,
        label: "Cast",
        amount: None,
        choices: &[
            Choice {
                value: TOGGLE_OFF,
                text: "Off",
            },
            Choice {
                value: "on",
                text: "On",
            },
        ],
    },
    SettingDef {
        key: CAST_GAIN_SETTING,
        label: "Cast amplification",
        amount: Some(CAST_GAIN_AMOUNT),
        choices: &[],
    },
];

static TOOLBAR: [ToolbarDef; 1] = [ToolbarDef {
    key: CAST_SETTING,
    mode: crate::components::ChipMode::Toggle,
    chips: &[ToolbarChip {
        value: "on",
        text: "Cast",
        tooltip: "Tint the near-neutral pixels towards the colour they are off by",
        channel: None,
    }],
}];

/// The colour rule: Luma in grey, with the near-neutral pixels green.
const RULE: &str = r#"
struct Values {
    weights: vec4<f32>,   // luma weights for R, G, B
    tolerance: vec4<f32>, // x: the largest channel difference still neutral; y: 1 for Cast mode; z: its amplification; w: its cap
};

// Cast mode: the grey with the pixel's own Cb/Cr (the Vectorscope's, amplified) laid on it. The offset is
// scaled down, never turned, where it would leave 0 to 1, so the hue stays the Vectorscope's angle.
fn tint_cast(rgb: vec3<f32>, grey: f32) -> vec3<f32> {
    let w = values.weights.xyz;
    let y = dot(rgb, w);
    var c = vec2<f32>((rgb.b - y) / (2.0 * (1.0 - w.z)), (rgb.r - y) / (2.0 * (1.0 - w.x))) * values.tolerance.z;
    let reach = length(c);
    if (reach > values.tolerance.w) { c = c * (values.tolerance.w / reach); }
    let dr = 2.0 * (1.0 - w.x) * c.y;
    let db = 2.0 * (1.0 - w.z) * c.x;
    let d = vec3<f32>(dr, -(w.x * dr + w.z * db) / w.y, db);
    var t = 1.0;
    for (var i = 0; i < 3; i = i + 1) {
        if (d[i] > 0.0) { t = min(t, (1.0 - grey) / d[i]); }
        if (d[i] < 0.0) { t = min(t, grey / -d[i]); }
    }
    return vec3<f32>(grey) + d * t;
}

// The colour around `uv` with the grain taken out: the mean of a 5 x 5 grid of texels two apart (a 9 pixel square),
// counting only the texels that are like the middle one in brightness and in colour (within twice the tolerance, at
// least 2 %), so a patch's border, a stripe or a saturated neighbour is never averaged in. The middle texel is always
// counted. Film grain and compression noise average out; an edge stays as sharp as the gate is, a few pixels.
fn smoothed(uv: vec2<f32>, centre: vec3<f32>) -> vec3<f32> {
    let w = values.weights.xyz;
    let size = stage.info.xy;
    let luma = dot(centre, w);
    let gate = max(2.0 * values.tolerance.x, 0.02);
    var sum = vec3<f32>(0.0);
    var count = 0.0;
    for (var j = -2; j <= 2; j = j + 1) {
        for (var i = -2; i <= 2; i = i + 1) {
            let tap = load_picture(uv + vec2<f32>(f32(i), f32(j)) * 2.0 / size);
            let l = dot(tap, w);
            let off = (tap - vec3<f32>(l)) - (centre - vec3<f32>(luma));
            let like = abs(l - luma) <= 0.08 && max(max(abs(off.r), abs(off.g)), abs(off.b)) <= gate;
            if (like || (i == 0 && j == 0)) {
                sum = sum + tap;
                count = count + 1.0;
            }
        }
    }
    return sum / count;
}

fn colour(uv: vec2<f32>) -> vec3<f32> {
    let own = load_picture(uv);
    let rgb = smoothed(uv, own);
    // The picture itself stays as sharp as it was: the grey is the pixel's own Luma.
    let grey = clamp(dot(own, values.weights.xyz), 0.0, 1.0);
    let spread = max(max(rgb.r, rgb.g), rgb.b) - min(min(rgb.r, rgb.g), rgb.b);
    if (spread <= values.tolerance.x) {
        if (values.tolerance.y > 0.5) { return tint_cast(rgb, grey); }
        // Neutral: green, keeping the grey's lightness so the shape of the picture stays readable.
        return vec3<f32>(0.25 * grey, 0.4 + 0.6 * grey, 0.25 * grey);
    }
    return vec3<f32>(grey);
}
"#;

/// What the last [`DisplayContext`] set, for drawing and for the label.
#[derive(Clone)]
struct Config {
    weights: [f32; 3],
    /// The tolerance in percent.
    percent: f32,
    /// Cast mode, and its amplification.
    cast: bool,
    gain: f32,
    /// How the picture was made, for the label (ADR 0007).
    source: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            weights: crate::measurement::REC709_LUMA.map(|v| v as f32),
            percent: TOLERANCE_AMOUNT.default,
            cast: false,
            gain: CAST_GAIN_AMOUNT.default,
            source: String::new(),
        }
    }
}

/// The display's GPU state. Cheap to clone: the Feed thread takes frames through one clone while the window
/// thread draws through another.
#[derive(Clone)]
pub struct HighlightNeutrals {
    stage: PictureStage,
    config: Arc<Mutex<Config>>,
    zoom: crate::zoom::PanelZoom,
}

impl HighlightNeutrals {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
        _filterable: bool,
    ) -> HighlightNeutrals {
        let stage = PictureStage::new::<[f32; 8]>(
            device,
            queue,
            target,
            false,
            Rule {
                label: "highlight neutrals",
                wgsl: RULE.into(),
                has_legend: false,
            },
        );
        HighlightNeutrals {
            stage,
            config: Arc::new(Mutex::new(Config::default())),
            zoom: Default::default(),
        }
    }
}

impl crate::zoom::PictureZoom for HighlightNeutrals {
    fn panel_zoom(&self) -> &crate::zoom::PanelZoom {
        &self.zoom
    }

    fn picture_size(&self) -> Option<[u32; 2]> {
        self.stage.size()
    }
}

impl Display for HighlightNeutrals {
    fn name(&self) -> &'static str {
        "Neutrals"
    }

    fn on_frame(&self, encoder: &mut wgpu::CommandEncoder, frame: &GpuFrame) {
        self.stage.show(encoder, frame);
    }

    fn configure(&self, context: &DisplayContext) {
        let setup = context.colour_setup.as_ref().map(|c| &c.setup);
        let plan = Plan::for_setup(setup);
        let [r, g, b] = measurement(context.colour_setup.clone(), context.luma).weights();
        let percent =
            TOLERANCE_AMOUNT.read(context.settings.get(TOLERANCE_SETTING).map(String::as_str));
        // The picture is the Output picture only once it has been converted (ADR 0007).
        let what = if plan.method().is_some() || plan.measured_space(setup).is_some() {
            "Output picture"
        } else {
            "Picture as sent"
        };
        let source = format!("{what}  ·  {}  ·  {}", context.colour_label, plan.label());
        *self.config.lock().unwrap() = Config {
            weights: [r as f32, g as f32, b as f32],
            percent,
            cast: context
                .settings
                .get(CAST_SETTING)
                .is_some_and(|v| v == "on"),
            gain: CAST_GAIN_AMOUNT
                .read(context.settings.get(CAST_GAIN_SETTING).map(String::as_str)),
            source,
        };
    }

    fn setting_defs(&self) -> &'static [SettingDef] {
        &SETTINGS
    }

    fn toolbar_defs(&self) -> &'static [ToolbarDef] {
        &TOOLBAR
    }

    fn picture_zoom(&self) -> Option<&dyn crate::zoom::PictureZoom> {
        Some(self)
    }

    fn label(&self) -> String {
        if !self.stage.has_picture() {
            return "Neutrals".to_string();
        }
        let config = self.config.lock().unwrap();
        if config.cast {
            return format!(
                "Neutrals  ·  Cast {}  ·  tinted towards the colour they are off by where R, G and B are within {} of each other, the rest in Luma grey  ·  {}",
                CAST_GAIN_AMOUNT.text(config.gain),
                TOLERANCE_AMOUNT.text(config.percent),
                config.source
            );
        }
        format!(
            "Neutrals  ·  green where R, G and B are within {} of each other, the rest in Luma grey  ·  {}",
            TOLERANCE_AMOUNT.text(config.percent),
            config.source
        )
    }

    /// Draw the picture as the Panel's zoom places it (Fit keeps its shape inside `area`).
    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        area: [f32; 4],
        surface: [f32; 2],
        _scale: f32,
    ) {
        let config = self.config.lock().unwrap().clone();
        let [r, g, b] = config.weights;
        self.stage.draw_zoomed(
            pass,
            area,
            surface,
            &[
                r,
                g,
                b,
                0.0,
                config.percent / 100.0,
                config.cast as u32 as f32,
                config.gain,
                CAST_CAP,
            ],
            None,
            &self.zoom.model(),
        );
    }
}
