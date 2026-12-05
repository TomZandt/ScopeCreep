//! Chart mode's shared display state (#328, spec #322): whether it is on, which Channel Viewer carries the chart
//! overlay, and the one [`ChartProbe`] that holds the chart's place and its 24 readings.
//!
//! Think of a clip-on lamp for a bench of identical microscopes: one switch for the lamp, and a choice of which
//! microscope it is clipped to. Every Channel Viewer holds the same handle; only the one the lamp is clipped to
//! draws the chart and takes the pointer for it. The Vectorscope chip (#329) drives the switch, and reads the
//! probe the same way.
//!
//! It is state of the running app, in the way [`crate::zoom::Link`] is: never written to the saved settings (the
//! switch itself is kept as the Chart chip of the page's Panels). Each page has its own (#334): the window's
//! [`crate::display::DisplaySet`] holds one handle per page, hands it to the Panels the page holds and keeps the list of
//! that page's Channel Viewers that are shown up to date, so the chosen one that is closed or hidden hands the chart to
//! the first one shown. A page keeps its handle, and its chart, while another page is shown.
use crate::chart_quad::{ChartProbe, SourceKey};
use crate::chart_reference::{Edition, Stops};
use crate::display::PanelId;
use std::sync::{Arc, Mutex};

/// Cheap to clone (shared state): the window, the Feed thread and every Channel Viewer hold the same one.
#[derive(Clone, Default)]
pub struct ChartMode(Arc<Mutex<State>>);

struct State {
    on: bool,
    /// The Vectorscopes that want Chart mode on (#329): the mode is on while any does.
    wanted: Vec<PanelId>,
    /// The Channel Viewer the user chose; `None` until one is, which means the first one shown.
    chosen: Option<PanelId>,
    /// The Channel Viewers that are shown, in Panel order (kept by the display set).
    shown: Vec<PanelId>,
    probe: Option<ChartProbe>,
    /// The chart edition the Vectorscope chose, which the Channel Viewer reads the targets of.
    edition: Edition,
    /// What a grey's stops mean (the Vectorscope's choice, read by every Panel that shows them).
    stops: Stops,
}

impl Default for State {
    fn default() -> State {
        State {
            on: false,
            wanted: Vec::new(),
            chosen: None,
            shown: Vec::new(),
            probe: None,
            edition: Edition::Classic,
            stops: Stops::Scene,
        }
    }
}

impl State {
    fn carrier(&self) -> Option<PanelId> {
        self.chosen
            .filter(|id| self.shown.contains(id))
            .or_else(|| self.shown.first().copied())
    }
}

impl ChartMode {
    /// Whether Chart mode is on.
    pub fn on(&self) -> bool {
        self.0.lock().unwrap().on
    }

    /// Switch Chart mode. The chart's place is kept while it is off (it is cleared only by a new clip), so
    /// switching back on finds it where it was; the readings follow the next picture recorded.
    pub fn set_on(&self, on: bool) {
        let mut s = self.0.lock().unwrap();
        s.wanted.clear();
        s.on = on;
    }

    /// Vectorscope `who` wants Chart mode on or off (its chip). The mode is on while any Vectorscope wants it, so
    /// two Vectorscopes never switch each other off.
    pub fn want(&self, who: PanelId, on: bool) {
        let mut s = self.0.lock().unwrap();
        s.wanted.retain(|id| *id != who);
        if on {
            s.wanted.push(who);
        }
        s.on = !s.wanted.is_empty();
    }

    /// The chart edition the targets are made for (the Vectorscope's own choice).
    pub fn edition(&self) -> Edition {
        self.0.lock().unwrap().edition
    }

    pub fn set_edition(&self, edition: Edition) {
        self.0.lock().unwrap().edition = edition;
    }

    /// What a grey's stops mean (the Vectorscope's own choice).
    pub fn stops(&self) -> Stops {
        self.0.lock().unwrap().stops
    }

    pub fn set_stops(&self, stops: Stops) {
        self.0.lock().unwrap().stops = stops;
    }

    /// The Channel Viewer the user chose, if any.
    pub fn chosen(&self) -> Option<PanelId> {
        self.0.lock().unwrap().chosen
    }

    /// Choose the Channel Viewer that carries the chart (`None` for the first one shown again).
    pub fn choose(&self, viewer: Option<PanelId>) {
        self.0.lock().unwrap().chosen = viewer;
    }

    /// The Channel Viewer that carries the chart now: the chosen one while it is shown, else the first one shown.
    /// `None` with no Channel Viewer shown. Independent of whether the mode is on.
    pub fn carrier(&self) -> Option<PanelId> {
        self.0.lock().unwrap().carrier()
    }

    /// Whether Channel Viewer `viewer` draws the chart and takes the pointer for it: the mode is on and it is the
    /// carrier.
    pub fn carries(&self, viewer: PanelId) -> bool {
        let s = self.0.lock().unwrap();
        s.on && s.carrier() == Some(viewer)
    }

    /// The Channel Viewers shown now, in Panel order. Called by the display set whenever they change.
    pub(crate) fn set_shown(&self, shown: Vec<PanelId>) {
        self.0.lock().unwrap().shown = shown;
    }

    /// The one probe, made on first use for `device`.
    pub fn probe(&self, device: &wgpu::Device) -> ChartProbe {
        self.0
            .lock()
            .unwrap()
            .probe
            .get_or_insert_with(|| ChartProbe::new(device))
            .clone()
    }

    /// The probe if a Channel Viewer has made it (every registered one does).
    pub fn probe_if_made(&self) -> Option<ChartProbe> {
        self.0.lock().unwrap().probe.clone()
    }

    /// The Feed's source is `source`: a chart placed on another clip or timeline is cleared. Called before the
    /// frame of that source is recorded.
    pub fn follow(&self, source: &SourceKey) {
        if let Some(probe) = self.probe_if_made() {
            probe.follow(source);
        }
    }

    /// Record the chart's windows out of the converted `frame`, when the mode is on and a chart is placed. The
    /// readings follow when the GPU has finished the copy.
    pub fn record(&self, encoder: &mut wgpu::CommandEncoder, frame: &crate::gpu_frame::GpuFrame) {
        let probe = {
            let s = self.0.lock().unwrap();
            if !s.on {
                return;
            }
            s.probe.clone()
        };
        if let Some(probe) = probe {
            probe.record(encoder, frame);
        }
    }
}
