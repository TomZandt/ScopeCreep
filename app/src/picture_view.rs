//! Drawing the Picture View: the latest Feed frame as an image, after Output Conversion.
//!
//! The frame is the 32-bit float texture at full resolution that `gpu_frame` uploads, or the converted one
//! `output_conversion` makes from it, drawn scaled to fit. Nothing else is done to it: the Output Colour Space
//! values go to the screen as they are (clamped to 0..1 by the display surface, which is not sRGB-encoded for
//! that reason).
use crate::chart_mode::ChartMode;
use crate::chart_overlay::{self, CellDrawn, ChartDrawn, ChartEditor, Mapping, PatchShown};
use crate::colour_setup::ColourSetup;
use crate::display::{
    Display, DisplayContext, LoupeDrawn, PanelId, Pointer, PointerResult, ScaleText,
};
use crate::flat_rects::FlatRects;
use crate::gpu_frame::GpuFrame;
use crate::loupe::{self, Loupe};
use crate::output_conversion::Plan;
use crate::picture_stage::{PictureStage, Rule};
use crate::settings::SettingDef;
use crate::toolbar::{
    CHANNEL_DEF, CHANNEL_SETTING, CHANNEL_TOOLBAR, LOUPE_DEF, LOUPE_TOOLBAR, ToolbarDef, channel_of,
};
use crate::vectorscope_chart::{Cache, ChartConfig, ChartState, Inputs};
use crate::white_balance::{self, PickerHub};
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
/// by default, with its size in the popover (#161). The Chart chip after the Loupe is Chart mode's one shared
/// switch (#331), the same chip as on the Vectorscope and the Waveform.
pub static SETTINGS: [SettingDef; 4] = [
    CHANNEL_DEF,
    LOUPE_DEF,
    loupe::SIZE_SETTING,
    crate::vectorscope_chart::MODE_DEF,
];
pub static TOOLBAR: [ToolbarDef; 3] = [
    CHANNEL_TOOLBAR[0],
    LOUPE_TOOLBAR[0],
    crate::vectorscope_chart::MODE_TOOLBAR,
];

/// What the last [`DisplayContext`] set for drawing.
#[derive(Clone, Copy)]
struct Look {
    weights: [f32; 3],
    /// 0 colour, 1 Luma, 2 red, 3 green, 4 blue: what the rule reads.
    channel: f32,
    /// The Loupe is on: it is drawn and takes the pointer.
    loupe: bool,
}

/// The Picture View's GPU state. Cheap to clone: the Feed thread uploads frames through one clone while the
/// window thread draws through another.
#[derive(Clone)]
pub struct PictureView {
    stage: PictureStage,
    loupe: Loupe,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The chart overlay's lines and handles (#328).
    flat: Arc<Mutex<FlatRects>>,
    /// The Window's Chart mode and this Panel's id, once the display set has registered it.
    seat: Arc<Mutex<Option<(ChartMode, PanelId)>>>,
    /// The pointer's hold on the chart while a drag is going.
    editor: Arc<Mutex<ChartEditor>>,
    /// The Window's colour picker and this Panel's id, once the display set has registered it (#335).
    picker: Arc<Mutex<Option<(PickerHub, PanelId)>>>,
    /// The picker box's lines, apart from the chart's so both can draw in one pass.
    picker_flat: Arc<Mutex<FlatRects>>,
    /// While the picker box is dragged: where the pointer took hold, relative to the box's middle (device pixels).
    grab: Arc<Mutex<Option<[f32; 2]>>>,
    /// The project's Colour Setup (the chart's targets are made in it) and the targets last made.
    setup: Arc<Mutex<Option<ColourSetup>>>,
    chart_cache: Arc<Mutex<Cache>>,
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
            device: device.clone(),
            queue: queue.clone(),
            flat: Arc::new(Mutex::new(FlatRects::new(device, queue, target))),
            seat: Arc::new(Mutex::new(None)),
            editor: Arc::new(Mutex::new(ChartEditor::default())),
            picker: Arc::new(Mutex::new(None)),
            picker_flat: Arc::new(Mutex::new(FlatRects::new(device, queue, target))),
            grab: Arc::new(Mutex::new(None)),
            setup: Arc::new(Mutex::new(None)),
            chart_cache: Arc::new(Mutex::new(Cache::default())),
            label_tail: Arc::new(Mutex::new(String::new())),
            zoom: PanelZoom::default(),
            look: Arc::new(Mutex::new(Look {
                weights: crate::measurement::REC709_LUMA.map(|v| v as f32),
                channel: 0.0,
                loupe: false,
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
        self.read_picker(
            encoder,
            &frame.texture,
            [frame.width, frame.height],
            frame.bottom_up,
        );
    }

    /// The picker box's size while a Vectorscope - White Balance Panel plots it from this Channel Viewer.
    fn picker_size(&self) -> Option<white_balance::BoxSize> {
        let (hub, id) = self.picker.lock().unwrap().clone()?;
        hub.picker(id)
    }

    /// Read the picker box's pixels out of the converted picture, as the cloud its Panel plots; when the GPU has
    /// finished (no waiting here). Nothing, and the cloud let go, while no Panel plots the picker.
    fn read_picker(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        size: [u32; 2],
        bottom_up: bool,
    ) {
        let Some((hub, id)) = self.picker.lock().unwrap().clone() else {
            return;
        };
        let Some(box_size) = hub.picker(id) else {
            hub.clear(id);
            return;
        };
        let weights = self.look.lock().unwrap().weights.map(f64::from);
        hub.set_picture_width(id, size[0]);
        let region = white_balance::region(size, box_size, hub.centre(id));
        let epoch = hub.epoch(id);
        white_balance::read_region(
            &self.device,
            encoder,
            texture,
            size,
            bottom_up,
            region,
            move |floats, row_floats| {
                white_balance::box_reading(floats, row_floats, region[2], region[3], weights)
            },
            move |cloud| hub.deliver(id, epoch, cloud),
        );
    }

    /// The picker box on screen (`[x, y, w, h]`, device pixels) in a Panel of content `area`, `None` while no Panel
    /// plots it, before a frame, or when it is not wholly on the part of the picture the Panel shows.
    pub fn picker_box(&self, area: [f32; 4], scale: f32) -> Option<[f32; 4]> {
        let box_size = self.picker_size()?;
        let (hub, id) = self.picker.lock().unwrap().clone()?;
        let size = self.stage.size()?;
        let mapping = self.chart_mapping(area, scale)?;
        let [x, y, w, h] = white_balance::region(size, box_size, hub.centre(id));
        let (a, b) = (
            mapping.to_screen([x as f64, y as f64]),
            mapping.to_screen([(x + w) as f64, (y + h) as f64]),
        );
        let slack = 0.01;
        let [vl, vt, vw, vh] = mapping.visible();
        (a[0] >= vl - slack
            && a[1] >= vt - slack
            && b[0] <= vl + vw + slack
            && b[1] <= vt + vh + slack
            && b[0] > a[0]
            && b[1] > a[1])
            .then_some([a[0], a[1], b[0] - a[0], b[1] - a[1]])
    }

    /// Put the box's middle under `point` (device pixels) and read it now, from the picture on show: the box moves
    /// with no new frame, so the cloud does not wait for one.
    fn move_picker(&self, mapping: &Mapping, size: [u32; 2], point: [f32; 2]) {
        let Some((hub, id)) = self.picker.lock().unwrap().clone() else {
            return;
        };
        let Some(box_size) = hub.picker(id) else {
            return;
        };
        let at = mapping.to_source(point);
        let centre = [at[0] as f32 / size[0] as f32, at[1] as f32 / size[1] as f32];
        hub.set_centre(id, white_balance::clamp_centre(size, box_size, centre));
        let Some(shown) = self.stage.shown() else {
            return;
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("picker box"),
            });
        self.read_picker(&mut encoder, &shown.texture, shown.size, shown.bottom_up);
        self.queue.submit([encoder.finish()]);
    }

    /// The picker box's share of the pointer: a press on the box takes hold of it (a press elsewhere on the picture
    /// puts it there, unless this Channel Viewer carries the chart, which takes that press), a drag moves it, a
    /// release lets go. Nothing is saved. `None` for anything it does not use, and always while no Panel plots the
    /// picker.
    fn picker_pointer(&self, area: [f32; 4], scale: f32, event: Pointer) -> Option<PointerResult> {
        if self.picker_size().is_none() {
            self.grab.lock().unwrap().take();
            return None;
        }
        let used = || {
            Some(PointerResult {
                used: true,
                remember: Vec::new(),
            })
        };
        let size = self.stage.size()?;
        let mapping = self.chart_mapping(area, scale)?;
        match event {
            Pointer::Down(at) => {
                if !mapping.shows(at) {
                    return None;
                }
                let on_box = self.picker_box(area, scale).filter(|b| {
                    at[0] >= b[0] && at[0] < b[0] + b[2] && at[1] >= b[1] && at[1] < b[1] + b[3]
                });
                let grab = match on_box {
                    Some(b) => [at[0] - (b[0] + b[2] / 2.0), at[1] - (b[1] + b[3] / 2.0)],
                    None if self.chart().is_some() => return None,
                    None => {
                        self.move_picker(&mapping, size, at);
                        [0.0, 0.0]
                    }
                };
                *self.grab.lock().unwrap() = Some(grab);
                used()
            }
            Pointer::Move(at) => {
                let grab = (*self.grab.lock().unwrap())?;
                self.move_picker(&mapping, size, [at[0] - grab[0], at[1] - grab[1]]);
                used()
            }
            Pointer::Up => self.grab.lock().unwrap().take().and_then(|_| used()),
            _ => None,
        }
    }

    /// The picker box over the picture: a light outline with a dark one inside it, so it shows on any picture,
    /// clipped to the part of the picture the Panel shows.
    fn draw_picker(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        area: [f32; 4],
        surface: [f32; 2],
        scale: f32,
    ) {
        let Some(b) = self.picker_box(area, scale) else {
            return;
        };
        let weight = (crate::style::LINE_WEIGHT * scale).round().max(1.0);
        let mut rects: Vec<([f32; 4], [f32; 4])> = Vec::new();
        for (ring, colour) in [
            (0.0, crate::style::STATE_ON),
            (weight, crate::style::SURFACE_WINDOW),
        ] {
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
                rects.push((edge, crate::style::rgba(colour)));
            }
        }
        let mut flat = self.picker_flat.lock().unwrap();
        flat.set(surface, &rects);
        flat.draw(pass);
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

    /// The Chart mode and probe this Panel carries the chart overlay for right now (it is on and this Channel Viewer
    /// is the chosen one).
    fn chart(&self) -> Option<(ChartMode, crate::chart_quad::ChartProbe)> {
        let (mode, id) = self.seat.lock().unwrap().clone()?;
        mode.carries(id)
            .then(|| (mode.clone(), mode.probe(&self.device)))
    }

    /// Where the picture sits on screen in a Panel of content `area`, for the chart; `None` before a frame.
    fn chart_mapping(&self, area: [f32; 4], scale: f32) -> Option<Mapping> {
        let size = self.stage.size()?;
        let view = self.zoom.model().view(self.geometry(area, scale)?)?;
        Some(Mapping::new(&view, size))
    }

    /// For tests and the window: what the chart overlay draws in a Panel of content `area`, `None` while Chart mode
    /// is off, this is not the chosen Channel Viewer, no chart is placed or there is no picture.
    pub fn chart_drawn(&self, area: [f32; 4], scale: f32) -> Option<ChartDrawn> {
        let (_, probe) = self.chart()?;
        let quad = probe.quad()?;
        let mapping = self.chart_mapping(area, scale)?;
        Some(chart_overlay::drawn(&quad, probe.window_share(), &mapping))
    }

    /// The 24 patches as the Vectorscope's Chart mode reads them (the targets of the chosen edition in the Colour
    /// Setup, what each window measured, delta E and the flagged worst), `None` until they are ready.
    fn chart_ready(&self) -> Option<Box<crate::vectorscope_chart::Ready>> {
        let (mode, probe) = self.chart()?;
        let config = ChartConfig {
            on: true,
            edition: mode.edition(),
            stops: mode.stops(),
            share: probe.window_share(),
            setup: self.setup.lock().unwrap().clone(),
        };
        let inputs = Inputs {
            config: &config,
            mode: Some(&mode),
            probe: Some(&probe),
            weights: self.look.lock().unwrap().weights.map(f64::from),
        };
        let ChartState::Ready(ready) =
            ChartState::read(&inputs, &mut self.chart_cache.lock().unwrap())
        else {
            return None;
        };
        Some(ready)
    }

    fn chart_shown(&self) -> Option<Vec<PatchShown>> {
        let ready = self.chart_ready()?;
        Some(
            (0..crate::chart_quad::PATCHES)
                .map(|i| PatchShown {
                    reference: ready.targets.patches[i].output,
                    measured: ready.measured[i],
                    delta_e: ready.delta_e[i],
                    stops: ready.stops[i],
                    flagged: ready.flagged[i],
                })
                .collect(),
        )
    }

    /// For tests and the window: the swatch and delta E number inside each sample window of the chart, in a Panel of
    /// content `area`; none while there is no chart, no readout yet, or Chart mode is off here.
    pub fn chart_cells(&self, area: [f32; 4], scale: f32) -> Vec<CellDrawn> {
        let (Some(chart), Some(mapping), Some(shown)) = (
            self.chart_drawn(area, scale),
            self.chart_mapping(area, scale),
            self.chart_shown(),
        ) else {
            return Vec::new();
        };
        let share = self.chart().map_or(0.5, |(_, probe)| probe.window_share());
        chart_overlay::cells(&chart, &shown, &mapping, share, scale)
    }

    /// The overall readout on the chart: the median exposure of the greys, the median colour delta E of the
    /// colours and the median grey cast, in one line. `None` while there is no chart, no reading, or Chart mode is
    /// off here.
    pub fn chart_overall(&self) -> Option<String> {
        self.chart_ready()?.overall_text()
    }

    /// Chart mode is on here and no chart is drawn yet: the Panel says to draw one.
    pub fn awaiting_chart(&self) -> bool {
        self.chart()
            .is_some_and(|(_, probe)| probe.quad().is_none())
    }

    /// The prompt's band, while there is no chart to draw.
    fn draw_prompt(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        area: [f32; 4],
        surface: [f32; 2],
        scale: f32,
    ) {
        let [l, t, w, h] = chart_overlay::prompt_band(area, scale);
        let dark = crate::style::rgba(crate::style::SURFACE_WINDOW);
        let shape = ([[l, t], [l + w, t], [l + w, t + h], [l, t + h]], dark);
        let mut flat = self.flat.lock().unwrap();
        flat.set_shapes(surface, &[shape]);
        flat.draw(pass);
    }

    /// The chart's lines and handles over the picture, clipped to the part of the picture the Panel shows.
    fn draw_chart(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        area: [f32; 4],
        surface: [f32; 2],
        scale: f32,
    ) {
        if area[2] < 1.0 || area[3] < 1.0 {
            return;
        }
        if self.awaiting_chart() {
            self.draw_prompt(pass, area, surface, scale);
            return;
        }
        let Some(chart) = self.chart_drawn(area, scale) else {
            return;
        };
        let Some(mapping) = self.chart_mapping(area, scale) else {
            return;
        };
        let mut flat = self.flat.lock().unwrap();
        // The swatches go under the chart's lines, so the boxes stay clear on top of them.
        let mut shapes = chart_overlay::cell_shapes(&self.chart_cells(area, scale), scale);
        if self.chart_overall().is_some() {
            let [l, t, w, h] = chart_overlay::readout_band(area, scale);
            shapes.insert(
                0,
                (
                    [[l, t], [l + w, t], [l + w, t + h], [l, t + h]],
                    crate::style::rgba(crate::style::SURFACE_WINDOW),
                ),
            );
        }
        shapes.extend(chart_overlay::shapes(&chart, scale));
        flat.set_shapes(surface, &shapes);
        let [l, t, w, h] = mapping.visible();
        let (x, y) = (l.max(0.0) as u32, t.max(0.0) as u32);
        let (w, h) = (
            (w as u32).min((surface[0] as u32).saturating_sub(x)),
            (h as u32).min((surface[1] as u32).saturating_sub(y)),
        );
        if w == 0 || h == 0 {
            return;
        }
        pass.set_scissor_rect(x, y, w, h);
        flat.draw(pass);
        pass.set_scissor_rect(0, 0, surface[0] as u32, surface[1] as u32);
    }

    /// Read the chart's windows now, from the picture on show: a chart that moves with no new frame does not wait
    /// for one.
    fn read_chart_now(&self, probe: &crate::chart_quad::ChartProbe) {
        let Some(shown) = self.stage.shown() else {
            return;
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("chart windows"),
            });
        probe.record_texture(&mut encoder, &shown.texture, shown.size, shown.bottom_up);
        self.queue.submit([encoder.finish()]);
    }

    /// The chart's share of the pointer: a press on a handle takes it, a press elsewhere on the picture starts a new
    /// chart, a drag moves it, a release lets go. Nothing is saved or remembered. `None` for what it does not use.
    fn chart_pointer(&self, area: [f32; 4], scale: f32, event: Pointer) -> Option<PointerResult> {
        let Some((_, probe)) = self.chart() else {
            // Chart mode went off (or the viewer was unchosen) mid-drag: let go.
            self.editor.lock().unwrap().release();
            return None;
        };
        let mapping = self.chart_mapping(area, scale)?;
        let mut editor = self.editor.lock().unwrap();
        let taken = match event {
            Pointer::Down(at) => editor.press(&probe, &mapping, scale, at),
            Pointer::Move(at) => {
                let taken = editor.drag(&probe, &mapping, scale, at);
                if taken {
                    self.read_chart_now(&probe);
                }
                taken
            }
            Pointer::Up => editor.release(),
            _ => false,
        };
        taken.then(|| PointerResult {
            used: true,
            remember: Vec::new(),
        })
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

    fn picker_to(&self, hub: &PickerHub, id: PanelId) {
        *self.picker.lock().unwrap() = Some((hub.clone(), id));
    }

    fn chart_to(&self, mode: &ChartMode, id: PanelId) {
        *self.seat.lock().unwrap() = Some((mode.clone(), id));
        // Every Channel Viewer holds the one probe, made here for the device the pictures are on.
        mode.probe(&self.device);
    }

    /// The chart's delta E numbers inside its sample windows, or the prompt to draw one.
    fn scale_texts(&self, area: [f32; 4], scale: f32) -> Vec<ScaleText> {
        if self.awaiting_chart() {
            return vec![chart_overlay::prompt_text(area, scale)];
        }
        let mut texts = Vec::new();
        let mut edition = None;
        if let Some([x, y, w, _]) = self.picker_box(area, scale) {
            // The picker's name just above its box, so the colourist knows what the square is.
            let line = crate::style::TYPE_SCALE * scale * crate::style::TYPE_SCALE_LINE;
            let width = crate::style::SPACE_PICKER_LABEL * scale;
            texts.push(ScaleText {
                text: "WB Picker".into(),
                left: x + w / 2.0 - width / 2.0,
                top: y - line / 2.0 - crate::style::SPACE_PICKER_LABEL_GAP * scale,
                width,
                right_aligned: false,
                centred: true,
                colour: Some(crate::style::TEXT_HIGH),
                small: false,
            });
        }
        if let Some(ready) = self.chart_ready() {
            let parts = ready.overall_parts();
            if !parts.is_empty() {
                let width = chart_overlay::prompt_band(area, scale)[2];
                let [overall, name] = chart_overlay::readout_texts(
                    area,
                    scale,
                    chart_overlay::fit_parts(&parts, width, scale),
                    crate::vectorscope_chart::edition_name(ready.targets.edition)
                        .trim_start_matches("Calibrite ColorChecker "),
                    ready.overall_out(),
                );
                texts.push(overall);
                edition = Some(name);
            }
        }
        texts.extend(chart_overlay::cell_texts(
            &self.chart_cells(area, scale),
            scale,
        ));
        // The chart's name, last, under the overall readout.
        texts.extend(edition);
        texts
    }

    fn configure(&self, context: &DisplayContext) {
        *self.setup.lock().unwrap() = context.colour_setup.as_ref().map(|k| k.setup.clone());
        *self.label_tail.lock().unwrap() = Self::label_tail(context);
        let [r, g, b] =
            crate::output_conversion::measurement(context.colour_setup.clone(), context.luma)
                .weights();
        let channel = channel_of(context.settings.get(CHANNEL_SETTING).map(String::as_str))
            .map_or(0.0, |c| c.shader);
        *self.look.lock().unwrap() = Look {
            weights: [r as f32, g as f32, b as f32],
            channel,
            loupe: loupe::is_on(&context.settings),
        };
        self.loupe.configure(&context.settings);
        // The Chart chip: this Panel wants Chart mode on or off (the mode is on while any Panel wants it).
        if let Some((mode, id)) = &*self.seat.lock().unwrap() {
            let on = context
                .settings
                .get(crate::vectorscope_chart::MODE_SETTING)
                .map(String::as_str)
                == Some("on");
            mode.want(*id, on);
        }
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
        let loupe = self.look.lock().unwrap().loupe;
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
        // The Loupe keeps its own drag: it takes a press on itself (and the moves and release that follow); the chart
        // takes any other press on the picture, only while Chart mode is on and this is the chosen Channel Viewer.
        if loupe {
            let result = self.loupe.pointer(area, scale, event);
            if result.used {
                return result;
            }
        }
        // The picker box takes a press on itself, and the moves and release that follow; with no chart carried here it
        // takes any other press on the picture too. The chart takes the rest.
        if let Some(result) = self.picker_pointer(area, scale, event) {
            return result;
        }
        self.chart_pointer(area, scale, event).unwrap_or_default()
    }

    fn picture_zoom(&self) -> Option<&dyn crate::zoom::PictureZoom> {
        Some(self)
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
        self.draw_chart(pass, area, surface, scale);
        self.draw_picker(pass, area, surface, scale);
        if look.loupe
            && area[2] >= 1.0
            && area[3] >= 1.0
            && let Some(shown) = self.stage.shown()
        {
            self.loupe.draw(pass, &shown, area, surface, scale, &values);
        }
    }
}
