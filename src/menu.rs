//! Layout of the menus' screens: their buttons, sliders, lists and panels, where each goes for
//! a screen of a size.
//!
//! Sizes are authored for a 1080-pixel-tall screen.

use crate::campaign::{self, Next, Side};
use crate::game::{
    Action, Anchor, Button, Difficulty, Faction, Screen, SliderId, TABS, Tab, TeamColor, Toggle,
    UPDATES_PER_SECOND,
};
use crate::maps;

const MAIN_MENU: &[(Action, &str, Anchor)] = &[
    (Action::SinglePlayer, "Single Player", Anchor::Center),
    (Action::Multiplayer, "Multiplayer", Anchor::Center),
    (Action::Exit, "Exit", Anchor::BottomLeft),
    (Action::Options, "Options", Anchor::BottomRight),
];

const SINGLE_PLAYER_MENU: &[(Action, &str, Anchor)] = &[
    (Action::StartCampaign, "Start Campaign", Anchor::Center),
    (Action::Tutorial, "Tutorial", Anchor::Center),
    (
        Action::SkirmishBattle,
        "Single Skirmish Battle",
        Anchor::Center,
    ),
    (Action::LoadGame, "Load Game", Anchor::Center),
    (Action::Back, "Back", Anchor::BottomLeft),
];

/// How far down the screen the middle of each centered button of the main menu and of the
/// single player menu is, as a share of its height: where the original's `main.xbf` has its
/// `single` and `Mplayer`, and its `Campaign`, `Tutorial`, `Skirmish` and `Load`.
const MAIN_MENU_ROWS: [f32; 2] = [0.684, 0.792];
const SINGLE_PLAYER_ROWS: [f32; 4] = [0.576, 0.684, 0.792, 0.919];

const BACK_ONLY: &[(Action, &str, Anchor)] = &[(Action::Back, "Back", Anchor::BottomLeft)];

const BATTLE_STATS: &[(Action, &str, Anchor)] =
    &[(Action::LeaveBattleStats, "Continue", Anchor::BottomRight)];

const CAMPAIGN_MAP: &[(Action, &str, Anchor)] = &[
    (Action::CampaignMenu, "Main Menu", Anchor::BottomLeft),
    (Action::CampaignAttack, "Attack", Anchor::BottomRight),
];

const BRIEFING: &[(Action, &str, Anchor)] = &[
    (Action::Back, "Back", Anchor::BottomLeft),
    (Action::AcceptBriefing, "Accept", Anchor::BottomRight),
];

const ESCAPE_MENU: &[(Action, &str, Anchor)] = &[
    (Action::LoadGame, "Load Game", Anchor::Center),
    (Action::SaveGame, "Save Game", Anchor::Center),
    (Action::Options, "Options", Anchor::Center),
    (Action::ExitGame, "Exit Game", Anchor::Center),
    (Action::ReturnToGame, "Return to Game", Anchor::Center),
];

/// Layout is authored for a 1080-pixel-tall screen and scaled to the real height.
pub fn ui_scale(height: f32) -> f32 {
    height / 1080.0
}

/// Where the first-run screen's parts are: its rows of discs, as many as fit, the field a path
/// is typed in, the bar of the import's progress, and its two buttons.
pub struct FirstRunLayout {
    pub left: f32,
    pub title_y: f32,
    pub text_y: f32,
    pub rows: Vec<Rect>,
    pub field: Rect,
    pub told_y: f32,
    pub progress: Rect,
    pub import: Rect,
    pub quit: Rect,
}

/// The first-run screen's layout for this many discs listed, authored for a 1080-pixel-tall
/// screen as the rest are.
pub fn first_run_layout(width: f32, height: f32, discs: usize) -> FirstRunLayout {
    const WIDE: f32 = 1100.0;
    const MOST_ROWS: usize = 8;
    const ROW_H: f32 = 44.0;
    const ROW_GAP: f32 = 8.0;
    const BUTTON_W: f32 = 240.0;
    let s = ui_scale(height);
    let wide = WIDE * s;
    let left = (width - wide) / 2.0;
    let rows = (0..discs.min(MOST_ROWS))
        .map(|i| {
            (
                left,
                (360.0 + i as f32 * (ROW_H + ROW_GAP)) * s,
                wide,
                ROW_H * s,
            )
        })
        .collect();
    FirstRunLayout {
        left,
        title_y: 130.0 * s,
        text_y: 210.0 * s,
        rows,
        field: (left, 790.0 * s, wide, 48.0 * s),
        told_y: 870.0 * s,
        progress: (left, 900.0 * s, wide, 24.0 * s),
        import: (
            left + wide - BUTTON_W * s,
            960.0 * s,
            BUTTON_W * s,
            56.0 * s,
        ),
        quit: (left, 960.0 * s, BUTTON_W * s, 56.0 * s),
    }
}

/// Font pixel size for tabs and option rows. Rounds down so text never outgrows its slot.
pub fn small_text_px(height: f32) -> f32 {
    (3.0 * ui_scale(height) + 0.01).floor().max(1.0)
}

const PANEL_W: f32 = 900.0;
const PANEL_H: f32 = 568.0;
const PANEL_Y: f32 = 280.0;
/// How far right of the screen center the panel's center sits.
const PANEL_OFFSET: f32 = 130.0;
const TAB_W: f32 = 320.0;
const TAB_H: f32 = 56.0;
const TAB_GAP: f32 = 8.0;
const ROW_TOP: f32 = 40.0;
const ROW_STEP: f32 = 80.0;
const ROW_H: f32 = 72.0;
const LABEL_X: f32 = 30.0;
const TRACK_X: f32 = 340.0;
const TRACK_W: f32 = 420.0;
const CHECKBOX_SIZE: f32 = 36.0;

/// The tabbed panel as (x, y, w, h).
pub fn options_panel(width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    let x = width / 2.0 + (PANEL_OFFSET - PANEL_W / 2.0) * s;
    (x, PANEL_Y * s, PANEL_W * s, PANEL_H * s)
}

pub const QUALITY_STOPS: &[&str] = &["Low", "Medium", "High"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    pub id: SliderId,
    pub label: &'static str,
    pub label_x: f32,
    pub cy: f32,
    pub track_x: f32,
    pub track_w: f32,
    pub min: i32,
    pub max: i32,
    /// Values snap to multiples of this, counted from `min`.
    pub step: i32,
    /// Named positions; when empty the number is shown instead.
    pub stops: &'static [&'static str],
    pub label_cy: f32,
    pub value_right: f32,
    pub handle_h: f32,
    hit_half_height: f32,
}

impl Slider {
    pub fn x_of(&self, value: i32) -> f32 {
        let t = (value - self.min) as f32 / (self.max - self.min) as f32;
        self.track_x + t * self.track_w
    }

    pub fn value_at(&self, x: f32) -> i32 {
        let t = ((x - self.track_x) / self.track_w).clamp(0.0, 1.0);
        let steps = (t * ((self.max - self.min) / self.step) as f32).round() as i32;
        self.min + steps * self.step
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let pad = self.hit_half_height;
        x >= self.track_x - pad
            && x <= self.track_x + self.track_w + pad
            && (y - self.cy).abs() <= pad
    }
}

type SliderRow = (SliderId, &'static str, i32, i32, &'static [&'static str]);

const GAME_SLIDERS: &[SliderRow] = &[
    (
        SliderId::GameSpeed,
        "Game Speed",
        1,
        UPDATES_PER_SECOND.len() as i32,
        &[],
    ),
    (SliderId::ScrollRate, "Scroll Rate", 1, 10, &[]),
    (SliderId::MouseSpeed, "Mouse Speed", 1, 10, &[]),
];
const GRAPHICS_SLIDERS: &[SliderRow] = &[(
    SliderId::GraphicsQuality,
    "Graphics Quality",
    0,
    2,
    QUALITY_STOPS,
)];
const SOUND_SLIDERS: &[SliderRow] = &[
    (SliderId::MusicVolume, "Music Volume", 0, 100, &[]),
    (SliderId::SoundVolume, "Sound Volume", 0, 100, &[]),
    (SliderId::VoiceVolume, "Voice Volume", 0, 100, &[]),
];
const GAME_TOGGLES: &[(Toggle, &str)] = &[
    (Toggle::ToolTips, "Tool Tips"),
    (Toggle::TargetLines, "Target Lines"),
    (Toggle::OriginalOpponent, "Original Computer"),
];

pub fn sliders(tab: Tab, width: f32, height: f32) -> Vec<Slider> {
    let rows = match tab {
        Tab::Game => GAME_SLIDERS,
        Tab::Graphics => GRAPHICS_SLIDERS,
        Tab::Sound => SOUND_SLIDERS,
        _ => &[],
    };
    let s = ui_scale(height);
    let (px, py, _, _) = options_panel(width, height);
    rows.iter()
        .enumerate()
        .map(|(i, &(id, label, min, max, stops))| {
            let cy = py + (ROW_TOP + i as f32 * ROW_STEP + ROW_H / 2.0) * s;
            Slider {
                id,
                label,
                label_x: px + LABEL_X * s,
                cy,
                track_x: px + TRACK_X * s,
                track_w: TRACK_W * s,
                min,
                max,
                step: 1,
                stops,
                label_cy: cy,
                value_right: px + (TRACK_X + TRACK_W + 110.0) * s,
                handle_h: 44.0 * s,
                hit_half_height: ROW_H / 2.0 * s,
            }
        })
        .collect()
}

/// Checkbox rows: the whole row is clickable and the box sits at its right end.
pub fn checkboxes(tab: Tab, width: f32, height: f32) -> Vec<Button> {
    let toggles = if tab == Tab::Game { GAME_TOGGLES } else { &[] };
    let first_row = sliders(tab, width, height).len();
    let s = ui_scale(height);
    let (px, py, _, _) = options_panel(width, height);
    toggles
        .iter()
        .enumerate()
        .map(|(i, &(toggle, label))| Button {
            action: Action::Toggle(toggle),
            label,
            x: px + LABEL_X * s,
            y: py + (ROW_TOP + (first_row + i) as f32 * ROW_STEP) * s,
            w: (TRACK_X - LABEL_X + CHECKBOX_SIZE) * s,
            h: ROW_H * s,
        })
        .collect()
}

pub fn checkbox_size(height: f32) -> f32 {
    CHECKBOX_SIZE * ui_scale(height)
}

/// The three factions form a triangle: A on top, H and O below.
pub fn faction_buttons(width: f32, height: f32) -> Vec<Button> {
    const RADIUS: f32 = 130.0;
    const SPREAD: f32 = 200.0;
    const TOP_Y: f32 = 370.0;
    const BOTTOM_Y: f32 = 716.0;
    let s = ui_scale(height);
    [
        (Faction::Atreides, 0.0, TOP_Y),
        (Faction::Harkonnen, -SPREAD, BOTTOM_Y),
        (Faction::Ordos, SPREAD, BOTTOM_Y),
    ]
    .into_iter()
    .map(|(faction, dx, cy)| Button {
        action: Action::Faction(faction),
        label: faction.label(),
        x: width / 2.0 + (dx - RADIUS) * s,
        y: (cy - RADIUS) * s,
        w: RADIUS * 2.0 * s,
        h: RADIUS * 2.0 * s,
    })
    .collect()
}

/// One of the setup screen's outer thirds, as (x, width), with margins.
pub fn setup_column(left: bool, width: f32, height: f32) -> (f32, f32) {
    let s = ui_scale(height);
    let w = (width / 3.0 - 48.0 * s).min(640.0 * s);
    let x = if left {
        24.0 * s
    } else {
        width * 2.0 / 3.0 + 24.0 * s
    };
    (x, w)
}

/// The minimap as (x, y, size).
pub fn minimap_rect(width: f32, height: f32) -> (f32, f32, f32) {
    const SIZE: f32 = 300.0;
    let s = ui_scale(height);
    let (x, w) = setup_column(false, width, height);
    (x + (w - SIZE * s) / 2.0, 40.0 * s, SIZE * s)
}

/// The player's color bar as (x, y, w, h), under the faction circle.
pub fn color_bar_rect(width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    let (x, w) = setup_column(true, width, height);
    (x, 590.0 * s, w, 44.0 * s)
}

/// The open color bar: one slot per color the player may pick.
pub fn color_slots(colors: &[TeamColor], width: f32, height: f32) -> Vec<Button> {
    let (x, y, w, h) = color_bar_rect(width, height);
    let slot_w = w / colors.len().max(1) as f32;
    colors
        .iter()
        .enumerate()
        .map(|(i, &color)| Button {
            action: Action::PickColor(color),
            label: "",
            x: x + i as f32 * slot_w,
            y,
            w: slot_w,
            h,
        })
        .collect()
}

const OPPONENT_ROW_W: f32 = 408.0;
const OPPONENT_TOP: f32 = 160.0;
const OPPONENT_STEP: f32 = 96.0;
const OPPONENT_ROW_H: f32 = 80.0;

/// One opponent row as (x, y, w, h), in the middle third. Empty slots draw here too.
pub fn opponent_row(slot: usize, width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    let x = (width - OPPONENT_ROW_W * s) / 2.0;
    let y = (OPPONENT_TOP + slot as f32 * OPPONENT_STEP) * s;
    (x, y, OPPONENT_ROW_W * s, OPPONENT_ROW_H * s)
}

/// Each row in use: a kind box in the opponent's color, a faction circle, two ally circles.
pub fn opponent_widgets(count: usize, width: f32, height: f32) -> Vec<Button> {
    const KIND_W: f32 = 180.0;
    const KIND_H: f32 = 64.0;
    const FACTION_R: f32 = 36.0;
    const ALLY_R: f32 = 28.0;
    const GAP: f32 = 16.0;
    const ALLY_GAP: f32 = 12.0;
    let s = ui_scale(height);
    let mut all = Vec::new();
    for slot in 0..count {
        let (x, y, _, h) = opponent_row(slot, width, height);
        let cy = y + h / 2.0;
        let circle = |action, label, left: f32, r: f32| Button {
            action,
            label,
            x: x + left * s,
            y: cy - r * s,
            w: r * 2.0 * s,
            h: r * 2.0 * s,
        };
        let faction_left = KIND_W + GAP;
        let ally_left = faction_left + FACTION_R * 2.0 + GAP;
        all.push(Button {
            action: Action::CycleOpponentKind(slot),
            label: "Kind",
            x,
            y: cy - KIND_H / 2.0 * s,
            w: KIND_W * s,
            h: KIND_H * s,
        });
        all.push(circle(
            Action::CycleOpponentFaction(slot),
            "Faction",
            faction_left,
            FACTION_R,
        ));
        all.push(circle(
            Action::CycleOpponentAlly(slot, 0),
            "Ally",
            ally_left,
            ALLY_R,
        ));
        all.push(circle(
            Action::CycleOpponentAlly(slot, 1),
            "Ally",
            ally_left + ALLY_R * 2.0 + ALLY_GAP,
            ALLY_R,
        ));
    }
    all
}

/// Name field, map dropdown, difficulty radios, faction and ally circles, color bar, Play.
pub fn setup_widgets(width: f32, height: f32) -> Vec<Button> {
    const FACTION_CY: f32 = 430.0;
    const FACTION_R: f32 = 100.0;
    const ALLY_R: f32 = 52.0;
    const ALLY_OFFSET: f32 = 164.0;
    let s = ui_scale(height);
    let (lx, lw) = setup_column(true, width, height);
    let (rx, rw) = setup_column(false, width, height);
    let center = lx + lw / 2.0;
    let circle = |action, label, dx: f32, r: f32| Button {
        action,
        label,
        x: center + (dx - r) * s,
        y: (FACTION_CY - r) * s,
        w: r * 2.0 * s,
        h: r * 2.0 * s,
    };
    let radio = |i: f32, action, label| Button {
        action,
        label,
        x: rx + i * rw / 3.0,
        y: 420.0 * s,
        w: rw / 3.0,
        h: 44.0 * s,
    };
    let (bar_x, bar_y, bar_w, bar_h) = color_bar_rect(width, height);
    vec![
        Button {
            action: Action::NameField,
            label: "Commander Name",
            x: lx,
            y: 84.0 * s,
            w: lw,
            h: 56.0 * s,
        },
        circle(Action::CycleFaction, "Faction", 0.0, FACTION_R),
        circle(Action::CycleAlly(0), "Ally", -ALLY_OFFSET, ALLY_R),
        circle(Action::CycleAlly(1), "Ally", ALLY_OFFSET, ALLY_R),
        Button {
            action: Action::ColorBar,
            label: "Color",
            x: bar_x,
            y: bar_y,
            w: bar_w,
            h: bar_h,
        },
        Button {
            action: Action::StartBattle,
            label: "Play",
            x: center - 120.0 * s,
            y: bar_y + bar_h + 16.0 * s,
            w: 240.0 * s,
            h: 72.0 * s,
        },
        Button {
            action: Action::MapDropdown,
            label: "Map",
            x: rx,
            y: 352.0 * s,
            w: rw,
            h: 52.0 * s,
        },
        radio(0.0, Action::SetDifficulty(Difficulty::Easy), "Easy"),
        radio(1.0, Action::SetDifficulty(Difficulty::Normal), "Normal"),
        radio(2.0, Action::SetDifficulty(Difficulty::Hard), "Hard"),
    ]
}

/// The maps of one kind, which the open dropdown shows together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapFolder {
    #[default]
    Skirmish,
    Campaign,
}

impl MapFolder {
    const ALL: [(MapFolder, &'static str); 2] = [
        (MapFolder::Skirmish, "Skirmish"),
        (MapFolder::Campaign, "Campaign"),
    ];

    pub fn of(map: &maps::Map) -> Self {
        if map.campaign {
            MapFolder::Campaign
        } else {
            MapFolder::Skirmish
        }
    }
}

/// The open dropdown's entries, directly below it: a tab for each folder if there is more
/// than one, then the maps of the folder shown, scrolled on by `scroll` columns.
pub fn map_items(folder: MapFolder, scroll: usize, width: f32, height: f32) -> Vec<Button> {
    let folders = maps::list().iter().any(|map| map.campaign && !map.hidden);
    let entries = folder_entries(folder);
    let mut items = Vec::new();
    if folders {
        let s = ui_scale(height);
        let (x, w) = setup_column(false, width, height);
        let wide = w / MapFolder::ALL.len() as f32;
        items.extend(
            MapFolder::ALL
                .iter()
                .enumerate()
                .map(|(n, &(folder, label))| Button {
                    action: Action::MapFolder(folder),
                    label,
                    x: x + n as f32 * wide,
                    y: LIST_TOP * s,
                    w: wide,
                    h: LIST_ROW * s,
                }),
        );
    }
    items.extend(list_items(entries, folders, scroll, width, height));
    items
}

/// The maps of a folder, each by its number and its name.
pub fn folder_entries(folder: MapFolder) -> impl Iterator<Item = (usize, &'static str)> + Clone {
    maps::list()
        .iter()
        .enumerate()
        .filter(move |(_, map)| !map.hidden && MapFolder::of(map) == folder)
        .map(|(i, map)| (i, map.name.as_str()))
}

/// What the map dropdown says beside a map's name: how many players it takes.
pub fn players_note(players: usize) -> String {
    format!("{players} players")
}

/// The longest of `players_note`, which every column leaves room for.
const WIDEST_PLAYERS_NOTE: &str = "8 players";

/// How far down the dropdown's list starts, and how tall each of its rows is, unscaled.
const LIST_TOP: f32 = 404.0;
const LIST_ROW: f32 = 52.0;

/// How the dropdown lays out this many entries: where its first column is and how wide each
/// is, how many rows it has from where, how many columns all of them take, and how many
/// show at once.
pub struct ListLayout {
    left: f32,
    wide: f32,
    top: f32,
    rows: usize,
    columns: usize,
    shown: usize,
}

impl ListLayout {
    /// Columns as tall as the screen leaves room for under the dropdown, and under its
    /// folders' tabs if it has them, each as wide as the widest label and its players need: from under the
    /// dropdown on, or as far to its left as keeps them on the screen. More columns than fit
    /// are scrolled to.
    pub fn new(
        labels: impl Iterator<Item = &'static str>,
        tabs: bool,
        width: f32,
        height: f32,
    ) -> Self {
        let s = ui_scale(height);
        let (x, w) = setup_column(false, width, height);
        let (tall, margin) = (LIST_ROW * s, 8.0 * s);
        let top = (LIST_TOP + if tabs { LIST_ROW } else { 0.0 }) * s;
        let rows = (((height - margin - top) / tall) as usize).max(1);
        let (count, widest) = labels.fold((0_usize, 0.0_f32), |(count, widest), label| {
            let width = crate::font::text_width(label) * small_text_px(height);
            (count + 1, widest.max(width))
        });
        let columns = count.div_ceil(rows).max(1);
        let note = crate::font::text_width(WIDEST_PLAYERS_NOTE) * small_text_px(height);
        let wide = (widest + note + 48.0 * s)
            .max(w / 2.0)
            .min(width - 2.0 * margin);
        let shown = columns.min((((width - 2.0 * margin) / wide) as usize).max(1));
        let left = x.min(width - margin - shown as f32 * wide).max(margin);
        ListLayout {
            left,
            wide,
            top,
            rows,
            columns,
            shown,
        }
    }

    /// How many columns the list can be scrolled on by.
    pub fn most_scroll(&self) -> usize {
        self.columns - self.shown
    }
}

/// Entries for these maps, each by its number and label, laid out as `ListLayout` says, those
/// of the columns scrolled to.
pub fn list_items(
    entries: impl Iterator<Item = (usize, &'static str)> + Clone,
    tabs: bool,
    scroll: usize,
    width: f32,
    height: f32,
) -> Vec<Button> {
    let layout = ListLayout::new(entries.clone().map(|(_, label)| label), tabs, width, height);
    let scroll = scroll.min(layout.most_scroll());
    let tall = LIST_ROW * ui_scale(height);
    entries
        .enumerate()
        .filter(|(n, _)| (scroll..scroll + layout.shown).contains(&(n / layout.rows)))
        .map(|(n, (map, label))| Button {
            action: Action::SelectMap(map),
            label,
            x: layout.left + (n / layout.rows - scroll) as f32 * layout.wide,
            y: layout.top + (n % layout.rows) as f32 * tall,
            w: layout.wide,
            h: tall,
        })
        .collect()
}

pub fn setup_sliders(width: f32, height: f32) -> Vec<Slider> {
    const ROWS: [(SliderId, &str, i32, i32, i32); 3] = [
        (SliderId::AiPlayers, "AI Players", 1, 7, 1),
        (SliderId::Money, "Money", 0, 30000, 500),
        (SliderId::Units, "Units", 0, 30, 1),
    ];
    let s = ui_scale(height);
    let (x, w) = setup_column(false, width, height);
    ROWS.iter()
        .enumerate()
        .map(|(i, &(id, label, min, max, step))| {
            let y = 476.0 + i as f32 * 64.0;
            Slider {
                id,
                label,
                label_x: x,
                cy: (y + 44.0) * s,
                track_x: x + 10.0 * s,
                track_w: w - 20.0 * s,
                min,
                max,
                step,
                stops: &[],
                label_cy: (y + 12.0) * s,
                value_right: x + w,
                handle_h: 28.0 * s,
                hit_half_height: 28.0 * s,
            }
        })
        .collect()
}

pub fn setup_checkboxes(width: f32, height: f32) -> Vec<Button> {
    const ROWS: [(Toggle, &str); 5] = [
        (Toggle::Superweapons, "Superweapons"),
        (Toggle::PrebuiltBase, "Prebuilt Base"),
        (Toggle::LivingWorld, "Living World"),
        (Toggle::Crates, "Crates"),
        (Toggle::FogOfWar, "Fog of War"),
    ];
    let s = ui_scale(height);
    let (x, w) = setup_column(false, width, height);
    ROWS.iter()
        .enumerate()
        .map(|(i, &(toggle, label))| Button {
            action: Action::Toggle(toggle),
            label,
            x,
            y: (676.0 + i as f32 * 46.0) * s,
            w,
            h: 44.0 * s,
        })
        .collect()
}

/// Where the diplomacy window's rows start, and their spacing, at 1080 pixels tall.
pub const STATS_ROW_TOP: f32 = 120.0;
pub const STATS_ROW_STEP: f32 = 76.0;

/// A rectangle of this size at 1080 pixels tall, centered on the screen, as (x, y, w, h).
fn centered_rect(w: f32, h: f32, width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    let (w, h) = (w * s, h * s);
    ((width - w) / 2.0, (height - h) / 2.0, w, h)
}

/// The diplomacy window as (x, y, w, h).
pub fn stats_rect(width: f32, height: f32) -> (f32, f32, f32, f32) {
    centered_rect(1000.0, 760.0, width, height)
}

pub const CONFIRM_MESSAGE: &str = "Are you sure you will play for those guys?";

/// The confirmation message box as (x, y, w, h).
pub fn modal_rect(width: f32, height: f32) -> (f32, f32, f32, f32) {
    centered_rect(900.0, 320.0, width, height)
}

pub fn modal_buttons(width: f32, height: f32) -> Vec<Button> {
    modal_pair(
        (Action::ConfirmFaction, "OK"),
        (Action::CancelFaction, "Cancel"),
        width,
        height,
    )
}

/// The answers to a question of the campaign's map, in the message box.
pub fn question_buttons(question: Next, width: f32, height: f32) -> Vec<Button> {
    match question {
        Next::Side => modal_pair(
            (Action::TakeSide(Side::Copec), "Copec"),
            (Action::TakeSide(Side::Gunseng), "Gunseng"),
            width,
            height,
        ),
        _ => modal_pair(
            (Action::Defend, "Defend"),
            (Action::GiveUp, "Give Up"),
            width,
            height,
        ),
    }
}

/// Two buttons side by side at the foot of the message box.
fn modal_pair(
    (first, first_label): (Action, &'static str),
    (second, second_label): (Action, &'static str),
    width: f32,
    height: f32,
) -> Vec<Button> {
    const W: f32 = 240.0;
    const H: f32 = 72.0;
    const GAP: f32 = 40.0;
    let s = ui_scale(height);
    let (_, my, _, mh) = modal_rect(width, height);
    let y = my + mh - (H + 40.0) * s;
    vec![
        Button {
            action: first,
            label: first_label,
            x: width / 2.0 - (W + GAP / 2.0) * s,
            y,
            w: W * s,
            h: H * s,
        },
        Button {
            action: second,
            label: second_label,
            x: width / 2.0 + GAP / 2.0 * s,
            y,
            w: W * s,
            h: H * s,
        },
    ]
}

pub fn tab_buttons(width: f32, height: f32) -> Vec<Button> {
    let s = ui_scale(height);
    let (px, py, _, _) = options_panel(width, height);
    TABS.iter()
        .enumerate()
        .map(|(i, &(tab, label))| Button {
            action: Action::Tab(tab),
            label,
            x: px - (TAB_GAP + TAB_W) * s,
            y: py + i as f32 * (TAB_H + TAB_GAP) * s,
            w: TAB_W * s,
            h: TAB_H * s,
        })
        .collect()
}

pub fn buttons(screen: Screen, width: f32, height: f32) -> Vec<Button> {
    const CENTER_W: f32 = 620.0;
    const CORNER_W: f32 = 240.0;
    const BUTTON_H: f32 = 72.0;
    const GAP: f32 = 20.0;
    const MARGIN: f32 = 48.0;

    let items = match screen {
        Screen::Intro
        | Screen::Loading
        | Screen::Movie(_)
        | Screen::Opening(_)
        | Screen::Interlude(_)
        | Screen::InGame => return Vec::new(),
        Screen::MainMenu => MAIN_MENU,
        Screen::SinglePlayerMenu => SINGLE_PLAYER_MENU,
        Screen::EscapeMenu => ESCAPE_MENU,
        Screen::BattleStats => BATTLE_STATS,
        Screen::CampaignMap => CAMPAIGN_MAP,
        Screen::Briefing => BRIEFING,
        Screen::NewUnits => return new_units_buttons(width, height),
        Screen::Options | Screen::Credits | Screen::FactionSelect | Screen::SkirmishSetup => {
            BACK_ONLY
        }
        Screen::LoadGame | Screen::SaveGame => return load_save_buttons(screen, width, height),
        Screen::Lobby => return lobby_buttons(width, height),
    };
    let s = ui_scale(height);
    let centered = items.iter().filter(|i| i.2 == Anchor::Center).count() as f32;
    let stack_h = centered * BUTTON_H + (centered - 1.0) * GAP;
    let mut y = (1080.0 - stack_h) / 2.0;
    // The main menus' stand where the original's scene has them, under its planet.
    let mut rows = match screen {
        Screen::MainMenu => MAIN_MENU_ROWS.iter(),
        Screen::SinglePlayerMenu => SINGLE_PLAYER_ROWS.iter(),
        _ => [].iter(),
    };

    let mut all: Vec<Button> = items
        .iter()
        .map(|&(action, label, anchor)| {
            let (px, py, w) = match anchor {
                Anchor::Center => {
                    let top = match rows.next() {
                        Some(middle) => middle * 1080.0 - BUTTON_H / 2.0,
                        None => y,
                    };
                    y += BUTTON_H + GAP;
                    ((width - CENTER_W * s) / 2.0, top * s, CENTER_W)
                }
                Anchor::BottomLeft => (MARGIN * s, (1080.0 - MARGIN - BUTTON_H) * s, CORNER_W),
                Anchor::BottomRight => (
                    width - (MARGIN + CORNER_W) * s,
                    (1080.0 - MARGIN - BUTTON_H) * s,
                    CORNER_W,
                ),
            };
            Button {
                action,
                label,
                x: px,
                y: py,
                w: w * s,
                h: BUTTON_H * s,
            }
        })
        .collect();
    if screen == Screen::Options {
        all.extend(tab_buttons(width, height));
    }
    if screen == Screen::FactionSelect {
        all.extend(faction_buttons(width, height));
    }
    if screen == Screen::CampaignMap {
        all.extend(territory_buttons(width, height));
    }
    // The campaign can be saved on its map, between battles, as the original's can.
    if screen == Screen::CampaignMap {
        let s = ui_scale(height);
        all.push(Button {
            action: Action::SaveGame,
            label: "Save Game",
            x: (width - CORNER_W * s) / 2.0,
            y: (1080.0 - MARGIN - BUTTON_H) * s,
            w: CORNER_W * s,
            h: BUTTON_H * s,
        });
    }
    if screen == Screen::Briefing {
        let s = ui_scale(height);
        all.push(Button {
            action: Action::ShowNewUnits,
            label: "New Units",
            x: (width - CORNER_W * s) / 2.0,
            y: (1080.0 - MARGIN - BUTTON_H) * s,
            w: CORNER_W * s,
            h: BUTTON_H * s,
        });
    }
    all
}

/// Where the campaign's map of Arrakis is drawn, as (x, y, w, h): on the left, with the
/// panel of what is picked on it to its right.
pub fn campaign_map_rect(width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    (width / 2.0 - 920.0 * s, 150.0 * s, 1220.0 * s, 780.0 * s)
}

pub fn campaign_panel(width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    (width / 2.0 + 360.0 * s, 150.0 * s, 560.0 * s, 780.0 * s)
}

/// Where a point of the original's map, up being up, lands on the screen: the whole map
/// fitted into its box, the same way across as down.
pub fn campaign_place(width: f32, height: f32) -> impl Fn((f32, f32)) -> (f32, f32) {
    let (x, y, w, h) = campaign_map_rect(width, height);
    let ((left, bottom), (right, top)) = campaign::data()
        .and_then(campaign::Data::bounds)
        .unwrap_or(((0.0, 0.0), (1.0, 1.0)));
    let (across, down) = ((right - left).max(1.0), (top - bottom).max(1.0));
    let scale = (w / across).min(h / down);
    let (from_x, from_y) = (x + (w - across * scale) / 2.0, y + (h - down * scale) / 2.0);
    move |(px, py)| (from_x + (px - left) * scale, from_y + (top - py) * scale)
}

/// How wide the mark in the middle of each territory is, unscaled, and how tall a row of
/// the panel's homeworlds.
const TOKEN: f32 = 44.0;
const HOMEWORLD_ROW: f32 = 64.0;
/// How far down the panel its homeworlds start.
const HOMEWORLDS_TOP: f32 = 500.0;

/// A mark in the middle of each territory of Arrakis, and a row in the panel for each
/// homeworld, off the map.
fn territory_buttons(width: f32, height: f32) -> Vec<Button> {
    let Some(data) = campaign::data() else {
        return Vec::new();
    };
    let s = ui_scale(height);
    let place = campaign_place(width, height);
    let (px, py, pw, _) = campaign_panel(width, height);
    let mut homeworlds = 0.0;
    data.territories
        .iter()
        .enumerate()
        .map(|(at, territory)| match territory.centre {
            Some(centre) => {
                let (cx, cy) = place(centre);
                Button {
                    action: Action::Territory(at),
                    label: "",
                    x: cx - TOKEN * s / 2.0,
                    y: cy - TOKEN * s / 2.0,
                    w: TOKEN * s,
                    h: TOKEN * s,
                }
            }
            None => {
                let y = py + (HOMEWORLDS_TOP + homeworlds * HOMEWORLD_ROW) * s;
                homeworlds += 1.0;
                Button {
                    action: Action::Territory(at),
                    label: &territory.name,
                    x: px,
                    y,
                    w: pw,
                    h: (HOMEWORLD_ROW - 8.0) * s,
                }
            }
        })
        .collect()
}

/// Where the parts of `NEWUNIT.XBF` stand, as shares of the screen's height: across from its
/// middle, and down from its top. Its Exit, `last` and Next; its title's middle, down the
/// screen; and its window, `text`, which what the unit is fills.
const NEW_UNITS_EXIT: [f32; 4] = [-0.691, 0.919, -0.327, 0.966];
const NEW_UNITS_PREVIOUS: [f32; 4] = [-0.344, 0.885, -0.003, 0.929];
const NEW_UNITS_NEXT: [f32; 4] = [0.000, 0.885, 0.341, 0.929];
pub const NEW_UNITS_TITLE: f32 = 0.060;
pub const NEW_UNITS_TEXT: [f32; 4] = [-0.320, 0.623, 0.331, 0.824];

/// The new units screen's buttons, on its scene's.
fn new_units_buttons(width: f32, height: f32) -> Vec<Button> {
    [
        (Action::Back, "Exit", NEW_UNITS_EXIT),
        (
            Action::BrowseNewUnits(false),
            "Previous",
            NEW_UNITS_PREVIOUS,
        ),
        (Action::BrowseNewUnits(true), "Next", NEW_UNITS_NEXT),
    ]
    .map(|(action, label, place)| {
        let (x, y, w, h) = load_save_rect(place, width, height);
        Button {
            action,
            label,
            x,
            y,
            w,
            h,
        }
    })
    .to_vec()
}

/// How many rows of saved games the list shows at once.
pub const SAVE_ROWS: usize = 10;

/// Where the parts of `loadsave.xbf` stand once it has opened, as shares of the screen's
/// height: across from its middle, and down from its top. Read off the scene's last frame.
const LOAD_SAVE_PANEL: [f32; 4] = [-0.107, 0.273, 0.298, 0.728];
const LOAD_SAVE_NAME: [f32; 4] = [-0.0781, 0.2852, 0.2364, 0.3182];
const LOAD_SAVE_LIST: [f32; 4] = [-0.099, 0.341, 0.262, 0.699];
/// The list's first row, as its highlight stands, and how tall each row is.
const LOAD_SAVE_ROW_TOP: f32 = 0.343;
const LOAD_SAVE_ROW: f32 = 0.033;
const LOAD_SAVE_UP: [f32; 4] = [0.266, 0.339, 0.297, 0.370];
const LOAD_SAVE_DOWN: [f32; 4] = [0.266, 0.676, 0.297, 0.706];
const LOAD_SAVE_BAR: [f32; 4] = [0.267, 0.371, 0.297, 0.675];
const LOAD_SAVE_LOAD: [f32; 4] = [-0.367, 0.364, -0.166, 0.411];
const LOAD_SAVE_SAVE: [f32; 4] = [-0.367, 0.451, -0.166, 0.497];
const LOAD_SAVE_DELETE: [f32; 4] = [-0.367, 0.537, -0.166, 0.583];
const LOAD_SAVE_BACK: [f32; 4] = [-0.671, 0.905, -0.347, 0.953];
/// The title's middle, down the screen.
pub const LOAD_SAVE_TITLE: f32 = 0.046;

/// A part of the load and save screen on a screen this wide and tall, as (x, y, w, h).
fn load_save_rect([left, top, right, bottom]: [f32; 4], width: f32, height: f32) -> Rect {
    (
        width / 2.0 + left * height,
        top * height,
        (right - left) * height,
        (bottom - top) * height,
    )
}

/// A box on the screen: (x, y, w, h).
pub type Rect = (f32, f32, f32, f32);

/// How tall a row of the load and save screen's list is on a screen this tall.
pub fn load_save_row_height(height: f32) -> f32 {
    LOAD_SAVE_ROW * height
}

/// Where the load and save screen draws what is not a button.
pub struct LoadSaveLayout {
    pub panel: Rect,
    pub name: Rect,
    pub list: Rect,
    pub bar: Rect,
}

pub fn load_save_layout(width: f32, height: f32) -> LoadSaveLayout {
    LoadSaveLayout {
        panel: load_save_rect(LOAD_SAVE_PANEL, width, height),
        name: load_save_rect(LOAD_SAVE_NAME, width, height),
        list: load_save_rect(LOAD_SAVE_LIST, width, height),
        bar: load_save_rect(LOAD_SAVE_BAR, width, height),
    }
}

/// The load and save screen's buttons: Load, over a game Save too, Delete and Back where the
/// original's stand, the arrows of its scroll bar, and a row of its list for each it shows.
fn load_save_buttons(screen: Screen, width: f32, height: f32) -> Vec<Button> {
    let button = |action, label, place| {
        let (x, y, w, h) = load_save_rect(place, width, height);
        Button {
            action,
            label,
            x,
            y,
            w,
            h,
        }
    };
    let mut all = vec![button(Action::ReadSave, "Load", LOAD_SAVE_LOAD)];
    if screen == Screen::SaveGame {
        all.push(button(Action::WriteSave, "Save", LOAD_SAVE_SAVE));
    }
    all.push(button(Action::DeleteSave, "Delete", LOAD_SAVE_DELETE));
    all.push(button(Action::Back, "Back", LOAD_SAVE_BACK));
    all.push(button(Action::ScrollSaves(true), "", LOAD_SAVE_UP));
    all.push(button(Action::ScrollSaves(false), "", LOAD_SAVE_DOWN));
    let [left, _, right, _] = LOAD_SAVE_LIST;
    all.extend((0..SAVE_ROWS).map(|row| {
        let top = LOAD_SAVE_ROW_TOP + row as f32 * LOAD_SAVE_ROW;
        button(
            Action::SavedGame(row),
            "",
            [left, top, right, top + LOAD_SAVE_ROW],
        )
    }));
    all
}

/// The lobby's buttons, on the load and save screen's scene: Join, Host and Back where its
/// Load, Save and Back stand, and a row of its list for each game it shows.
fn lobby_buttons(width: f32, height: f32) -> Vec<Button> {
    load_save_buttons(Screen::SaveGame, width, height)
        .into_iter()
        .filter_map(|button| {
            let (action, label) = match button.action {
                Action::ReadSave => (Action::JoinGame, "Join"),
                Action::WriteSave => (Action::HostGame, "Host"),
                Action::DeleteSave => (Action::HostCampaign, "Host Co-op"),
                Action::SavedGame(row) => (Action::PickGame(row), ""),
                Action::Back => (Action::Back, button.label),
                _ => return None,
            };
            Some(Button {
                action,
                label,
                ..button
            })
        })
        .collect()
}

/// The buttons of the load and save screen's message box: Yes and No to its question, OK to
/// its notice.
pub fn save_message_buttons(question: bool, width: f32, height: f32) -> Vec<Button> {
    if question {
        return modal_pair(
            (Action::Answer(true), "Yes"),
            (Action::Answer(false), "No"),
            width,
            height,
        );
    }
    let mut pair = modal_pair(
        (Action::Dismiss, "OK"),
        (Action::Dismiss, ""),
        width,
        height,
    );
    pair.truncate(1);
    let (mx, _, mw, _) = modal_rect(width, height);
    pair[0].x = mx + (mw - pair[0].w) / 2.0;
    pair
}
