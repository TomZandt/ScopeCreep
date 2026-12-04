//! Drawing the Picture View: the latest Feed frame as an image, after Output Conversion.
//!
//! The frame is the 32-bit float texture at full resolution that `gpu_frame` uploads, or the converted one
//! `output_conversion` makes from it, drawn scaled to fit. Nothing else is done to it: the Output Colour Space
//! values go to the screen as they are (clamped to 0..1 by the display surface, which is not sRGB-encoded for
//! that reason).
use crate::display::ScaleText;
use crate::display::{Display, DisplayContext, LoupeDrawn, Pointer, PointerResult};
use crate::flat_rects::FlatRects;
use crate::gpu_frame::GpuFrame;
use crate::loupe::{self, Loupe};
use crate::output_conversion::Plan;
use crate::picture_stage::{PictureStage, Rule};
use crate::settings::SettingDef;
use crate::style;
use crate::toolbar::{
    CHANNEL_DEF, CHANNEL_SETTING, CHANNEL_TOOLBAR, LOUPE_DEF, LOUPE_TOOLBAR, ToolbarDef,
    WHITE_BALANCE_DEF, WHITE_BALANCE_SETTING, WHITE_BALANCE_TOOLBAR, channel_of,
};
use crate::white_balance::{self, Probe};
use crate::zoom::{PanelZoom, PictureZoom};
use std::sync::{Arc, Mutex};

/// The colour rule: the frame as it is.
/// With a channel chosen (`values.weights.w`: 1 Luma by the weights the waveform uses (ADR 0004), 2 red, 3 green,
/// 4 blue) that channel as grey.
const RULE: &str = r#"
struct Values { weights: vec4<f32> };   // luma weights for R, G, B; w: 0 colour, 1 Luma, 2 R, 3 G, 4 B
fn colour(uv: vec2<f32>) -> vec3<f32> {
    let rgb = sample_picture(uv);
    let c = values.weights.w;
    if c < 0.5 { return rgb; }
    if c < 1.5 { return vec3<f32>(dot(rgb, values.weights.xyz)); }
    if c < 2.5 { return vec3<f32>(rgb.r); }
    if c < 3.5 { return vec3<f32>(rgb.g); }
    return vec3<f32>(rgb.b);
}
"#;

/// The channel is Y R G B chips on the title bar, none lit (colour) by default; the Loupe is a chip after them, off
/// by default, with its size in the popover (#161); the White Balance chip follows the Loupe (#316).
pub static SETTINGS: [SettingDef; 5] = [
    CHANNEL_DEF,
    LOUPE_DEF,
    loupe::SIZE_SETTING,
    WHITE_BALANCE_DEF,
    white_balance::SIZE_SETTING,
];
pub static TOOLBAR: [ToolbarDef; 3] = [
    CHANNEL_TOOLBAR[0],
    LOUPE_TOOLBAR[0],
    WHITE_BALANCE_TOOLBAR[0],
];

/// What the last [`DisplayContext`] set for drawing.
#[derive(Clone, Copy)]
struct Look {
    weights: [f32; 3],
    /// 0 colour, 1 Luma, 2 red, 3 green, 4 blue: what the rule reads.
    channel: f32,
    /// The Loupe is on: it is drawn and takes the pointer.
    loupe: bool,
    /// The White Balance box and readout are on.
    white_balance: bool,
    /// How much the box averages.
    box_size: white_balance::BoxSize,
    /// The code scale of the project's Levels, for the readout.
    span: f64,
}

/// The Picture View's GPU state. Cheap to clone: the Feed thread uploads frames through one clone while the
/// window thread draws through another.
#[derive(Clone)]
pub struct PictureView {
    stage: PictureStage,
    loupe: Loupe,
    /// The White Balance box's reading, and the rectangles its readout is drawn with.
    probe: Probe,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// While the box is dragged: where the pointer took hold, relative to the box's middle (device pixels).
    grab: Arc<Mutex<Option<[f32; 2]>>>,
    flat: Arc<Mutex<FlatRects>>,
    /// The Colour Setup and conversion part of the label, from the last [`DisplayContext`].
    label_tail: Arc<Mutex<String>>,
    look: Arc<Mutex<Look>>,
    /// How much of the picture the Panel shows (spec #163): not a setting, so never saved; every session starts at Fit.
    zoom: PanelZoom,
}

impl PictureView {
    /// `filterable`: the device can smooth 32-bit float textures (else the picture is drawn nearest-neighbour).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
        filterable: bool,
    ) -> PictureView {
        let stage = PictureStage::new::<[f32; 4]>(
            device,
            queue,
            target,
            filterable,
            Rule {
                label: "picture view",
                wgsl: RULE.into(),
                has_legend: false,
            },
        );
        let loupe = Loupe::new::<[f32; 4]>(device, queue, target, RULE);
        let view = PictureView {
            stage,
            loupe,
            probe: Probe::new(device),
            device: device.clone(),
            queue: queue.clone(),
            grab: Arc::new(Mutex::new(None)),
            flat: Arc::new(Mutex::new(FlatRects::new(device, queue, target))),
            label_tail: Arc::new(Mutex::new(String::new())),
            zoom: PanelZoom::default(),
            look: Arc::new(Mutex::new(Look {
                weights: crate::measurement::REC709_LUMA.map(|v| v as f32),
                channel: 0.0,
                loupe: false,
                white_balance: false,
                box_size: white_balance::BoxSize::default(),
                span: white_balance::span(crate::colour_setup::Levels::Video),
            })),
        };
        // Only the label's tail: the Loupe takes its remembered state from the first real `configure`.
        *view.label_tail.lock().unwrap() = Self::label_tail(&DisplayContext::default());
        view
    }

    /// Show the Feed frame [`FrameUploader`](scopecreep::gpu_frame::FrameUploader) put on the GPU. Called on
    /// the Feed thread.
    pub fn show(&self, encoder: &mut wgpu::CommandEncoder, frame: &GpuFrame) {
        self.stage.show(encoder, frame);
        let look = *self.look.lock().unwrap();
        if look.white_balance {
            self.probe.record(encoder, frame, look.span, look.box_size);
        }
    }

    /// What was done to the picture, and how far it can be trusted (ticket #17): never more than is proven.
    fn label_tail(context: &DisplayContext) -> String {
        let conversion = Plan::for_setup(context.colour_setup.as_ref().map(|c| &c.setup));
        format!("{}  ·  {}", context.colour_label, conversion.label())
    }

    fn label_with(size: Option<[u32; 2]>, tail: &str) -> String {
        match size {
            Some([w, h]) => format!("Channel Viewer  ·  {w} × {h}  ·  {tail}"),
            None => "Channel Viewer".to_string(),
        }
    }

    /// The label the Picture View shows for a frame of `size` under `context`: the one source of that text, which
    /// [`Display::label`] gives too (for tests and tools that have no GPU to make a Picture View on).
    pub fn label_for(size: Option<[u32; 2]>, context: &DisplayContext) -> String {
        Self::label_with(size, &Self::label_tail(context))
    }

    /// For tests: what the Loupe reports it drew, `None` while it is off or before the first draw.
    pub fn drawn(&self) -> Option<LoupeDrawn> {
        if self.look.lock().unwrap().loupe {
            self.loupe.drawn()
        } else {
            None
        }
    }

    /// The readout under `area` at `scale`, while White Balance is on, a frame has arrived and the box has a reading.
    fn readout(&self, area: [f32; 4], scale: f32) -> Option<white_balance::Layout> {
        if !self.look.lock().unwrap().white_balance || !self.stage.has_picture() {
            return None;
        }
        white_balance::layout(area, scale, &self.probe.reading()?)
    }

    /// The box and the readout over the picture (nothing while White Balance is off or before a frame).
    fn draw_white_balance(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        area: [f32; 4],
        surface: [f32; 2],
        scale: f32,
    ) {
        let look = *self.look.lock().unwrap();
        if !look.white_balance || area[2] < 1.0 || area[3] < 1.0 {
            return;
        }
        let Some(size) = self.stage.size() else {
            return;
        };
        let mut rects: Vec<([f32; 4], [f32; 4])> = Vec::new();
        let region = white_balance::region(size, look.box_size, self.probe.centre());
        let view = self
            .zoom
            .model()
            .view(crate::zoom::Geometry::new(area, size, 0.0));
        if let Some(b) = view.and_then(|v| white_balance::screen_box(&v, size, region)) {
            // A light outline with a dark one inside it, so the box shows on any picture.
            let weight = (style::LINE_WEIGHT * scale).round().max(1.0);
            for (ring, colour) in [(0.0, style::STATE_ON), (weight, style::SURFACE_WINDOW)] {
                let (l, t, w, h) = (
                    b[0] - weight + ring,
                    b[1] - weight + ring,
                    b[2] + 2.0 * (weight - ring),
                    b[3] + 2.0 * (weight - ring),
                );
                for edge in [
                    [l, t, w, weight],
                    [l, t + h - weight, w, weight],
                    [l, t + weight, weight, h - 2.0 * weight],
                    [l + w - weight, t + weight, weight, h - 2.0 * weight],
                ] {
                    rects.push((edge, style::rgba(colour)));
                }
            }
        }
        if let Some(layout) = self.readout(area, scale) {
            let mut backdrop = style::rgba(style::SURFACE_MENU);
            backdrop[3] = style::WB_BACKDROP_ALPHA;
            rects.push((layout.backdrop, backdrop));
            rects.push((layout.zero, style::rgba(style::LINE_RULE)));
            for (bar, colour) in &layout.bars {
                rects.push((*bar, style::rgba(*colour)));
            }
        }
        let mut flat = self.flat.lock().unwrap();
        flat.set(surface, &rects);
        flat.draw(pass);
    }

    /// The box size the Panel is set to.
    fn box_size(&self) -> white_balance::BoxSize {
        self.look.lock().unwrap().box_size
    }

    /// Where the box's middle is on screen, `None` when it is not drawn.
    fn box_middle(&self, view: &crate::zoom::View, size: [u32; 2]) -> Option<[f32; 2]> {
        let region = white_balance::region(size, self.box_size(), self.probe.centre());
        let b = white_balance::screen_box(view, size, region)?;
        Some([b[0] + b[2] / 2.0, b[1] + b[3] / 2.0])
    }

    /// Put the box's middle under `point` (device pixels) and read the patch there now, from the picture on show:
    /// the box moves with no new frame, so the readout does not wait for one.
    fn move_box(&self, view: &crate::zoom::View, size: [u32; 2], point: [f32; 2]) {
        let p = view.placement;
        let centre = [(point[0] - p.x) / p.w, (point[1] - p.y) / p.h];
        self.probe
            .set_centre(white_balance::clamp_centre(size, self.box_size(), centre));
        let Some(shown) = self.stage.shown() else {
            return;
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("white balance box"),
            });
        let (span, box_size) = {
            let look = self.look.lock().unwrap();
            (look.span, look.box_size)
        };
        self.probe.record_texture(
            &mut encoder,
            &shown.texture,
            shown.size,
            shown.bottom_up,
            span,
            box_size,
        );
        self.queue.submit([encoder.finish()]);
    }

    /// The White Balance box's share of the pointer: a press on the picture puts the box there (carrying it if it
    /// is already under the pointer) and a drag moves it; nothing is saved. `None` for anything it does not use.
    fn box_pointer(&self, area: [f32; 4], scale: f32, event: Pointer) -> Option<PointerResult> {
        let used = || {
            Some(PointerResult {
                used: true,
                remember: Vec::new(),
            })
        };
        let size = self.stage.size()?;
        let view = self.zoom.model().view(self.geometry(area, scale)?)?;
        match event {
            Pointer::Down(at) => {
                let [l, t, w, h] = view.visible;
                if at[0] < l || at[1] < t || at[0] >= l + w || at[1] >= t + h {
                    return None;
                }
                let region = white_balance::region(size, self.box_size(), self.probe.centre());
                let on_box = white_balance::screen_box(&view, size, region).filter(|b| {
                    at[0] >= b[0] && at[0] < b[0] + b[2] && at[1] >= b[1] && at[1] < b[1] + b[3]
                });
                let grab = match (on_box, self.box_middle(&view, size)) {
                    (Some(_), Some(m)) => [at[0] - m[0], at[1] - m[1]],
                    _ => {
                        self.move_box(&view, size, at);
                        [0.0, 0.0]
                    }
                };
                *self.grab.lock().unwrap() = Some(grab);
                used()
            }
            Pointer::Move(at) => {
                let grab = (*self.grab.lock().unwrap())?;
                self.move_box(&view, size, [at[0] - grab[0], at[1] - grab[1]]);
                used()
            }
            Pointer::Up => self.grab.lock().unwrap().take().and_then(|_| used()),
            _ => None,
        }
    }

    /// For tests: what the box reads now, in codes (R, G, B), `None` while it is off or has no reading.
    pub fn white_balance_reading(&self) -> Option<[f64; 3]> {
        if self.look.lock().unwrap().white_balance {
            self.probe.reading().map(|r| r.offset)
        } else {
            None
        }
    }

    /// For tests: the numbers and words of the readout as the Panel says them, none while it is not drawn.
    pub fn readout_words(&self, area: [f32; 4], scale: f32) -> Vec<String> {
        self.readout(area, scale)
            .map(|l| l.texts.into_iter().map(|t| t.text).collect())
            .unwrap_or_default()
    }

    /// The size of the frame on screen (width, height), once one has arrived: the window lays the panels out in
    /// its shape, so they follow a change of timeline resolution.
    pub fn frame_size(&self) -> Option<[u32; 2]> {
        self.stage.size()
    }
}

impl PictureZoom for PictureView {
    fn panel_zoom(&self) -> &PanelZoom {
        &self.zoom
    }

    fn picture_size(&self) -> Option<[u32; 2]> {
        self.frame_size()
    }
}

impl Display for PictureView {
    fn name(&self) -> &'static str {
        "Channel Viewer"
    }

    fn on_frame(&self, encoder: &mut wgpu::CommandEncoder, frame: &GpuFrame) {
        self.show(encoder, frame);
    }

    fn configure(&self, context: &DisplayContext) {
        *self.label_tail.lock().unwrap() = Self::label_tail(context);
        let measurement =
            crate::output_conversion::measurement(context.colour_setup.clone(), context.luma);
        let [r, g, b] = measurement.weights();
        let channel = channel_of(context.settings.get(CHANNEL_SETTING).map(String::as_str))
            .map_or(0.0, |c| c.shader);
        let white_balance = context
            .settings
            .get(WHITE_BALANCE_SETTING)
            .is_some_and(|v| v == "on");
        if !white_balance {
            self.probe.clear();
        }
        *self.look.lock().unwrap() = Look {
            weights: [r as f32, g as f32, b as f32],
            channel,
            loupe: loupe::is_on(&context.settings),
            white_balance,
            box_size: white_balance::BoxSize::of(&context.settings),
            span: white_balance::span(measurement.levels),
        };
        self.loupe.configure(&context.settings);
    }

    fn setting_defs(&self) -> &'static [SettingDef] {
        &SETTINGS
    }

    fn toolbar_defs(&self) -> &'static [ToolbarDef] {
        &TOOLBAR
    }

    fn state_keys(&self) -> &'static [&'static str] {
        loupe::STATE_KEYS
    }

    /// The scroll wheel zooms the picture toward the pointer (while the Loupe is on, over the Loupe it is the Loupe's
    /// zoom); every other event is the Loupe's, and with it off the Panel takes none.
    fn pointer(&self, area: [f32; 4], scale: f32, event: Pointer) -> PointerResult {
        let (loupe, box_on) = {
            let look = self.look.lock().unwrap();
            (look.loupe, look.white_balance)
        };
        if let Pointer::Wheel { .. } = event {
            if loupe {
                let result = self.loupe.pointer(area, scale, event);
                if result.used {
                    return result;
                }
            }
            return self
                .zoom
                .pointer(self.geometry(area, scale), event)
                .unwrap_or_default();
        }
        // The middle button pans the zoomed picture; its movement is the pan's, whatever the Loupe is doing.
        if let Some(result) = self.zoom.pointer(self.geometry(area, scale), event) {
            return result;
        }
        // The Loupe keeps its own drag: it takes a press on itself (and the moves and release that follow), the box
        // takes any other press on the picture.
        if loupe {
            let result = self.loupe.pointer(area, scale, event);
            if result.used {
                return result;
            }
        }
        if box_on {
            return self.box_pointer(area, scale, event).unwrap_or_default();
        }
        PointerResult::default()
    }

    fn picture_zoom(&self) -> Option<&dyn crate::zoom::PictureZoom> {
        Some(self)
    }

    fn scale_texts(&self, area: [f32; 4], scale: f32) -> Vec<ScaleText> {
        self.readout(area, scale).map_or(Vec::new(), |l| l.texts)
    }

    fn label(&self) -> String {
        Self::label_with(self.frame_size(), &self.label_tail.lock().unwrap())
    }

    /// Draw the picture, scaled to fit inside `area` with its shape kept.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, area: [f32; 4], surface: [f32; 2], scale: f32) {
        let look = *self.look.lock().unwrap();
        let values = [
            look.weights[0],
            look.weights[1],
            look.weights[2],
            look.channel,
        ];
        self.stage
            .draw_zoomed(pass, area, surface, &values, None, &self.zoom.model());
        self.draw_white_balance(pass, area, surface, scale);
        if look.loupe
            && area[2] >= 1.0
            && area[3] >= 1.0
            && let Some(shown) = self.stage.shown()
        {
            self.loupe.draw(pass, &shown, area, surface, scale, &values);
        }
    }
}
