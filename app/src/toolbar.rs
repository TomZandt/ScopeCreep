//! The Panel toolbar (spec #113, #116): the settings a display marks to show on its title bar as chips, instead of
//! in the popover. Pure: no GPU, no window.
//!
//! A display lists its title-bar settings as [`ToolbarDef`]s. Each is one of its ordinary settings (ADR 0013, the
//! choices are stored and remembered as ever), shown as a row of chips, one per choice, one at a time. The
//! popover holds every other setting ([`popover_defs`]).
use crate::components::{Channel, Chip, ChipMode};
use crate::settings::{Choice, SettingDef, Settings};

/// The value a toggle setting has when off; its chip's `value` is what it has when on.
pub const TOGGLE_OFF: &str = "off";

/// The B/W toggle (#118): the setting and its chip, for the Panels that draw their unpainted picture in Luma grey
/// or in colour. The setting's first choice is its default, so each Panel picks the one that suits it.
pub const BW_SETTING: &str = "bw";
pub const BW_DEFAULT_COLOUR: SettingDef = SettingDef {
    key: BW_SETTING,
    label: "Black and white",
    amount: None,
    choices: &[
        Choice {
            value: TOGGLE_OFF,
            text: "Colour",
        },
        Choice {
            value: "on",
            text: "Black and white",
        },
    ],
};
pub const BW_DEFAULT_GREY: SettingDef = SettingDef {
    key: BW_SETTING,
    label: "Black and white",
    amount: None,
    choices: &[
        Choice {
            value: "on",
            text: "Black and white",
        },
        Choice {
            value: TOGGLE_OFF,
            text: "Colour",
        },
    ],
};
pub static BW_TOOLBAR: [ToolbarDef; 1] = [ToolbarDef {
    key: BW_SETTING,
    mode: ChipMode::Toggle,
    chips: &[ToolbarChip {
        value: "on",
        text: "B/W",
        tooltip: "Unpainted picture in black and white (Luma grey)",
        channel: None,
    }],
}];

/// The clean picture's channel (#160): colour (off), or one of Y R G B as grey, one or none lit. Colour is the
/// first choice, so the default.
pub const CHANNEL_SETTING: &str = "channel";
pub const CHANNEL_DEF: SettingDef = SettingDef {
    key: CHANNEL_SETTING,
    label: "Channel",
    amount: None,
    choices: &[
        Choice {
            value: TOGGLE_OFF,
            text: "Colour",
        },
        Choice {
            value: "luma",
            text: "Luma (Y)",
        },
        Choice {
            value: "red",
            text: "Red",
        },
        Choice {
            value: "green",
            text: "Green",
        },
        Choice {
            value: "blue",
            text: "Blue",
        },
    ],
};

/// One channel the clean picture can show as grey: the single table the chips, the shader and the title tag read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelChoice {
    /// The stored setting value.
    pub value: &'static str,
    /// The letter on its chip and its chip colour.
    pub letter: &'static str,
    pub colour: Channel,
    pub tooltip: &'static str,
    /// The name in the Panel's title tag.
    pub tag: &'static str,
    /// What the colour rule's `channel` reads (0 is colour, so these start at 1).
    pub shader: f32,
}

/// The channels in chip order.
pub const CHANNELS: [ChannelChoice; 4] = [
    ChannelChoice {
        value: "luma",
        letter: "Y",
        colour: Channel::Y,
        tooltip: "Luma (Y)",
        tag: "Luma",
        shader: 1.0,
    },
    ChannelChoice {
        value: "red",
        letter: "R",
        colour: Channel::R,
        tooltip: "Red",
        tag: "Red",
        shader: 2.0,
    },
    ChannelChoice {
        value: "green",
        letter: "G",
        colour: Channel::G,
        tooltip: "Green",
        tag: "Green",
        shader: 3.0,
    },
    ChannelChoice {
        value: "blue",
        letter: "B",
        colour: Channel::B,
        tooltip: "Blue",
        tag: "Blue",
        shader: 4.0,
    },
];

/// The channel `value` (a stored setting) names; `None` for colour or anything else.
pub fn channel_of(value: Option<&str>) -> Option<&'static ChannelChoice> {
    CHANNELS.iter().find(|c| Some(c.value) == value)
}

const fn channel_chip(i: usize) -> ToolbarChip {
    let c = &CHANNELS[i];
    ToolbarChip {
        value: c.value,
        text: c.letter,
        tooltip: c.tooltip,
        channel: Some(c.colour),
    }
}

pub static CHANNEL_TOOLBAR: [ToolbarDef; 1] = [ToolbarDef {
    key: CHANNEL_SETTING,
    mode: ChipMode::OneOrNone,
    chips: &[
        channel_chip(0),
        channel_chip(1),
        channel_chip(2),
        channel_chip(3),
    ],
}];

/// The clean picture's Loupe toggle (#161): off by default; its size is the popover's `size` choice.
pub const LOUPE_SETTING: &str = "loupe";
pub const LOUPE_DEF: SettingDef = SettingDef {
    key: LOUPE_SETTING,
    label: "Loupe",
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
};
pub static LOUPE_TOOLBAR: [ToolbarDef; 1] = [ToolbarDef {
    key: LOUPE_SETTING,
    mode: ChipMode::Toggle,
    chips: &[ToolbarChip {
        value: "on",
        text: "Loupe",
        tooltip: "Loupe: drag it, scroll over it to zoom",
        channel: None,
    }],
}];

/// The Channel Viewer's White Balance toggle (#316): off by default; a box at the picture's centre and a readout of
/// how far each channel is from the patch's average.
pub const WHITE_BALANCE_SETTING: &str = "white_balance";
pub const WHITE_BALANCE_DEF: SettingDef = SettingDef {
    key: WHITE_BALANCE_SETTING,
    label: "White Balance",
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
};
pub static WHITE_BALANCE_TOOLBAR: [ToolbarDef; 1] = [ToolbarDef {
    key: WHITE_BALANCE_SETTING,
    mode: ChipMode::Toggle,
    chips: &[ToolbarChip {
        value: "on",
        text: "WB",
        tooltip: "White Balance: how far each channel is from the patch's average",
        channel: None,
    }],
}];

/// One chip: the setting's choice it selects, the letter on it, what hovering it says, and the colour it takes
/// when on (neutral accent when `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarChip {
    pub value: &'static str,
    pub text: &'static str,
    pub tooltip: &'static str,
    pub channel: Option<Channel>,
}

/// A setting shown as chips on the title bar. Single choice (the Channel view) stores the chip's `value`; any
/// combination (the luma waveform) stores the `value`s of the chips that are on, in chip order ("yrb"); a toggle (B/W)
/// stores its chip's `value` when on and [`TOGGLE_OFF`] when off. The other
/// modes of [`ChipMode`] arrive with the displays that use them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarDef {
    /// The setting's key, one of the display's [`SettingDef`]s.
    pub key: &'static str,
    pub mode: ChipMode,
    pub chips: &'static [ToolbarChip],
}

/// A Panel's toolbar as the title bar draws it, under the Panel's current settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Toolbar {
    pub chips: Vec<Chip>,
    /// The group of each chip: the chips of one setting are a group, set apart from the next by a wider gap.
    pub groups: Vec<usize>,
    pub on: Vec<bool>,
    pub tooltips: Vec<String>,
    /// What a click on chip `i` does.
    pub picks: Vec<ChipAction>,
    /// The settings whose chips did not fit the title bar ([`Toolbar::fit_to`]), in bar order, by
    /// [`ChipAction::key`]: the popover offers them instead ([`popover_with`]).
    pub collapsed: Vec<&'static str>,
    /// How many chips gave way: the "+N" chip at the bar's end says so, and a click on it opens the Panel's settings,
    /// where they now are (ADR 0044).
    pub hidden: usize,
}

/// The widest the "+N" overflow chip is laid out at (a Panel has fewer than ten chips).
pub const OVERFLOW_WIDEST: &str = "+9";

/// What the overflow chip says for `hidden` chips.
pub fn overflow_text(hidden: usize) -> String {
    format!("+{hidden}")
}

/// What a click on a title-bar chip does.
#[derive(Clone, Debug, PartialEq)]
pub enum ChipAction {
    /// Set a Panel setting: its key and the value it takes.
    Set(&'static str, String),
    /// The "+N" chip: open the Panel's settings, where the chips that gave way now are.
    More,
}

impl ChipAction {
    /// The setting the chip belongs to: the chips of one setting leave the bar together.
    pub fn key(&self) -> &'static str {
        match self {
            ChipAction::Set(key, _) => key,
            ChipAction::More => "",
        }
    }
}

impl Toolbar {
    /// Fit the chips on a title bar `bar_width` wide (device pixels) beside the settings button, never past it
    /// (#171, ADR 0040): only the chips give way. Whole settings leave the bar from the right, the least used first
    /// by the toolbar's own order, into [`Toolbar::collapsed`] for the popover to offer. Once any has left the
    /// settings button is counted, as the popover now holds them.
    pub fn fit_to(&mut self, bar_width: f32, settings_button: bool, scale: f32) {
        self.fit_to_reserving(bar_width, settings_button, 0.0, scale);
    }

    /// [`Toolbar::fit_to`] on a title bar that also holds the view block (ADR 0042): `reserve` device pixels at its
    /// right end ([`crate::components::TitleBar::view_reserve`]) are not the chips'.
    pub fn fit_to_reserving(
        &mut self,
        bar_width: f32,
        settings_button: bool,
        reserve: f32,
        scale: f32,
    ) {
        self.fit_to_reserving_floor(bar_width, settings_button, reserve, reserve, scale);
    }

    /// [`Toolbar::fit_to_reserving`] where `reserve` is what the name and tags want at their full width (the chips
    /// give way before they are cut) and `floor` what is left of it once they have given way (ADR 0044): the "+N"
    /// chip keeps its place ahead of the tags and the name, so it is shown whenever it fits beside `floor`. Where
    /// not even that fits the chips are in the Panel's settings and the bar shows none.
    pub fn fit_to_reserving_floor(
        &mut self,
        bar_width: f32,
        settings_button: bool,
        reserve: f32,
        floor: f32,
        scale: f32,
    ) {
        let needed = |chips: &[Chip], groups: &[usize], button: bool, extra: f32, reserve: f32| {
            let button = if button {
                crate::components::TitleBar::settings_room(scale)
            } else {
                0.0
            };
            crate::components::chip_row_width_grouped(chips, groups, scale)
                + button
                + reserve
                + extra
                + 2.0 * crate::style::SPACE_BAR_PAD * scale
        };
        if needed(&self.chips, &self.groups, settings_button, 0.0, reserve) <= bar_width {
            return;
        }
        // Some chips will give way: the "+N" chip that stands for them takes its room, after a group gap.
        let overflow =
            Chip::new(OVERFLOW_WIDEST).size(scale)[0] + crate::style::SPACE_CHIP_GROUP_GAP * scale;
        let mut hidden = 0;
        while !self.chips.is_empty()
            && needed(&self.chips, &self.groups, true, overflow, reserve) > bar_width
        {
            let key = self.picks.last().map(ChipAction::key);
            while self.picks.last().map(ChipAction::key) == key {
                self.chips.pop();
                self.groups.pop();
                self.on.pop();
                self.tooltips.pop();
                self.picks.pop();
                hidden += 1;
            }
            self.collapsed.splice(0..0, key);
        }
        let room = needed(&self.chips, &self.groups, true, overflow, reserve) <= bar_width
            || (self.chips.is_empty()
                && needed(&self.chips, &self.groups, true, overflow, floor) <= bar_width);
        if hidden > 0 {
            self.hidden = hidden;
        }
        if hidden > 0 && room {
            self.groups.push(self.groups.last().map_or(0, |g| g + 1));
            self.chips.push(Chip::new(&overflow_text(hidden)));
            self.on.push(false);
            self.tooltips
                .push(format!("{hidden} more in this Panel's settings"));
            self.picks.push(ChipAction::More);
        }
    }

    /// The toolbar of `defs` showing `current`. A setting with no chip matching its value shows none on.
    pub fn new(defs: &[ToolbarDef], current: &Settings) -> Toolbar {
        let mut toolbar = Toolbar::default();
        for def in defs {
            let stored = current.get(def.key).map(String::as_str);
            let first = toolbar.on.len();
            let group = toolbar.groups.last().map_or(0, |g| g + 1);
            for chip in def.chips {
                toolbar.groups.push(group);
                toolbar.chips.push(match chip.channel {
                    Some(channel) => Chip::channel(chip.text, channel),
                    None => Chip::new(chip.text),
                });
                toolbar.on.push(match def.mode {
                    ChipMode::Multiple => stored.is_some_and(|v| v.contains(chip.value)),
                    _ => stored == Some(chip.value),
                });
                toolbar.tooltips.push(chip.tooltip.to_string());
                toolbar
                    .picks
                    .push(ChipAction::Set(def.key, chip.value.to_string()));
            }
            if matches!(def.mode, ChipMode::Toggle | ChipMode::OneOrNone) {
                // A click on a toggle (or a one-or-none chip) that is on turns it off.
                for i in first..toolbar.on.len() {
                    if toolbar.on[i] {
                        toolbar.picks[i] = ChipAction::Set(def.key, TOGGLE_OFF.to_string());
                    }
                }
            }
            if def.mode == ChipMode::Multiple {
                // A click on chip `i` sets the letters of the chips that would then be on.
                let on = toolbar.on[first..].to_vec();
                for i in 0..def.chips.len() {
                    let next = crate::components::clicked(def.mode, &on, i);
                    let value: String = def
                        .chips
                        .iter()
                        .zip(&next)
                        .filter(|(_, on)| **on)
                        .map(|(c, _)| c.value)
                        .collect();
                    toolbar.picks[first + i] = ChipAction::Set(def.key, value);
                }
            }
        }
        toolbar
    }

    /// What clicking chip `index` sets: the setting and its new value. Clicking the chip already on keeps it on
    /// (a single choice is never empty), and the last chip on of a combination stays on.
    pub fn click(&self, index: usize) -> Option<(&'static str, &str)> {
        self.picks.get(index).and_then(|action| match action {
            ChipAction::Set(key, value) => Some((*key, value.as_str())),
            ChipAction::More => None,
        })
    }

    /// What clicking chip `index` does, for the Window to act on.
    pub fn action(&self, index: usize) -> Option<&ChipAction> {
        self.picks.get(index)
    }
}

/// The settings left for the popover: those the toolbar does not show.
pub fn popover_defs(defs: &[SettingDef], toolbar: &[ToolbarDef]) -> Vec<SettingDef> {
    defs.iter()
        .filter(|d| !toolbar.iter().any(|t| t.key == d.key))
        .copied()
        .collect()
}

/// The popover of a Panel whose title bar is `toolbar`: the settings of the chips that did not fit
/// ([`Toolbar::collapsed`]) first, in bar order, then those that are never chips.
pub fn popover_with(
    defs: &[SettingDef],
    toolbar_defs: &[ToolbarDef],
    collapsed: &[&str],
) -> Vec<SettingDef> {
    collapsed
        .iter()
        .filter_map(|key| defs.iter().find(|d| d.key == *key).copied())
        .chain(popover_defs(defs, toolbar_defs))
        .collect()
}
