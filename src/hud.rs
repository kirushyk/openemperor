//! Layout of the battlefield's overlay: a sidebar on the right and a chat at the top left.
//!
//! Sizes are authored for a 1080-pixel-tall screen. The sidebar's blocks all share one
//! width, that of the minimap plus the energy gauge wrapped around its left side.

use crate::game::{Action, BuildTab, Button};
use crate::menu::ui_scale;

const MARGIN: f32 = 24.0;
const PANEL_W: f32 = 300.0;
const GAP: f32 = 8.0;
const MINIMAP: f32 = 237.0;
/// The gauge clears the minimap's square corners, and its outer edge reaches the panel's.
const GAUGE_OUTER: f32 = PANEL_W - MINIMAP / 2.0;
const GAUGE_INNER: f32 = GAUGE_OUTER - 12.0;
const SMALL_ROW_Y: f32 = 372.0;
const SMALL_COUNT: usize = 5;
const WIDE_H: f32 = 44.0;
const WIDE_COUNT: usize = 2;
const TAB_W: f32 = 84.0;
/// The two wide buttons, as the original's tabs of those names: the first opens the Upgrades
/// menu, the second the Starport's.
pub const UPGRADE_BUTTON: usize = 0;
pub const STARPORT_BUTTON: usize = 1;
/// The small buttons, the original's five: repairing and selling buildings, laying a route
/// of waypoints, retreating from the battle, and guard mode.
pub const REPAIR_BUTTON: usize = 0;
pub const SELL_BUTTON: usize = 1;
pub const WAYPOINT_BUTTON: usize = 2;
pub const RETREAT_BUTTON: usize = 3;
pub const GUARD_BUTTON: usize = 4;

pub const GRID_COLUMNS: usize = 3;
pub const GRID_ROWS: usize = 5;
/// How many cells a page of a build menu has, as GAME.EXE's (0x4cda07).
pub const GRID_CELLS: usize = GRID_COLUMNS * GRID_ROWS;
/// How tall the row of the build menu's page arrows under its grid is.
const PAGE_H: f32 = 40.0;

const SMALL_SIZE: f32 = (PANEL_W - GAP * (SMALL_COUNT - 1) as f32) / SMALL_COUNT as f32;
const GRID_TOP: f32 = SMALL_ROW_Y + SMALL_SIZE + GAP + WIDE_H + GAP;
const CELL_SIZE: f32 = (PANEL_W - GAP * (GRID_COLUMNS - 1) as f32) / GRID_COLUMNS as f32;

/// The gauge runs clockwise from 7 o'clock to 12 o'clock, in degrees from 12 o'clock.
pub const GAUGE_START_DEGREES: f32 = 210.0;
pub const GAUGE_END_DEGREES: f32 = 360.0;

pub const CHAT_LINES: usize = 5;

fn panel_x(width: f32, height: f32) -> f32 {
    width - (MARGIN + PANEL_W) * ui_scale(height)
}

/// The battlefield minimap as (x, y, size).
pub fn minimap_rect(width: f32, height: f32) -> (f32, f32, f32) {
    let s = ui_scale(height);
    let top = MARGIN + GAUGE_OUTER - MINIMAP / 2.0;
    (width - (MARGIN + MINIMAP) * s, top * s, MINIMAP * s)
}

/// The picture-in-picture's box (x, y, w, h), as GAME.EXE lays it (0x5148e0): from 404/800 of
/// the way across and 3 pixels down, 176/800 of the screen wide and 132/600 of it high, each
/// size rounded up to a multiple of 4.
pub fn pip_rect(width: f32, height: f32) -> (f32, f32, f32, f32) {
    let up_to_four = |size: f32| (size.floor() / 4.0).ceil() * 4.0;
    (
        (width * 404.0 / 800.0).floor(),
        3.0,
        up_to_four(width * 176.0 / 800.0),
        up_to_four(height * 132.0 / 600.0),
    )
}

/// GAME.EXE's progress popup, `progress.xbf`, laid flat on the screen by its `#screen`, which
/// reaches this far up and down from its middle; and its parts in its units once it has opened,
/// as (left, bottom, right, top) up from the screen's middle: its title's box, its list's, its
/// bar's frame and the briefing's box in its middle.
const PROGRESS_SCREEN: f32 = 309.45;
const PROGRESS_TITLE: [f32; 4] = [-384.0, -228.0, -252.0, -202.0];
const PROGRESS_LIST: [f32; 4] = [-384.0, -139.0, -252.0, 171.0];
const PROGRESS_BRIEFING: [f32; 4] = [-200.0, -236.0, 201.0, 148.0];
/// How large its list's letters and its briefing's are, as `ProgressBar.txt` has their `Size`:
/// in the popup's units for each pixel of the font's picture.
const PROGRESS_LIST_SIZE: f32 = 0.6;
const PROGRESS_BRIEFING_SIZE: f32 = 0.8;
/// How far apart rows of the original's standard font are in letters of size 1, as GAME.EXE
/// has it.
const FONT_ROW: f32 = 30.0;

/// A box of rows of text as the original's `ListBox`, on the screen.
pub struct TextBox {
    /// Its (x, y, w, h).
    pub rect: (f32, f32, f32, f32),
    /// How large its letters are, for each pixel of the font's picture.
    pub letters: f32,
    /// How tall each row is.
    pub row: f32,
    /// How many rows it shows: GAME.EXE leaves out those below that do not fit.
    pub rows: usize,
}

/// Where the progress popup's parts stand on a screen this wide and tall, as (x, y, w, h).
pub struct ProgressLayout {
    pub title: (f32, f32, f32, f32),
    pub list: TextBox,
    pub briefing: TextBox,
}

pub fn progress_layout(width: f32, height: f32) -> ProgressLayout {
    let scale = height / 2.0 / PROGRESS_SCREEN;
    let rect = |[left, bottom, right, top]: [f32; 4]| {
        (
            width / 2.0 + left * scale,
            height / 2.0 - top * scale,
            (right - left) * scale,
            (top - bottom) * scale,
        )
    };
    let text = |bounds: [f32; 4], size: f32| TextBox {
        rect: rect(bounds),
        letters: size * scale,
        row: FONT_ROW * size * scale,
        rows: ((bounds[3] - bounds[1]) / (FONT_ROW * size)) as usize,
    };
    ProgressLayout {
        title: rect(PROGRESS_TITLE),
        list: text(PROGRESS_LIST, PROGRESS_LIST_SIZE),
        briefing: text(PROGRESS_BRIEFING, PROGRESS_BRIEFING_SIZE),
    }
}

/// The gauge's center, inner radius and outer radius.
pub fn gauge(width: f32, height: f32) -> (f32, f32, f32, f32) {
    let s = ui_scale(height);
    let (x, y, size) = minimap_rect(width, height);
    (
        x + size / 2.0,
        y + size / 2.0,
        GAUGE_INNER * s,
        GAUGE_OUTER * s,
    )
}

/// A point on a circle, by degrees clockwise from 12 o'clock.
pub fn clock_point(cx: f32, cy: f32, radius: f32, degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (cx + radius * sin, cy - radius * cos)
}

/// Where the gauge's reading is printed: in the gap between it and the minimap, at 9 o'clock.
pub fn energy_label_center(width: f32, height: f32) -> (f32, f32) {
    let s = ui_scale(height);
    let (cx, cy, _, _) = gauge(width, height);
    (cx - (GAUGE_INNER + MINIMAP / 2.0) / 2.0 * s, cy)
}

/// The money text's right end and vertical center: above the minimap, right of the gauge's
/// end at 12 o'clock.
pub fn money_anchor(width: f32, height: f32) -> (f32, f32) {
    let s = ui_scale(height);
    (
        width - MARGIN * s,
        (MARGIN + (GAUGE_OUTER - MINIMAP / 2.0) / 2.0) * s,
    )
}

/// The row of small square buttons under the minimap, then the row of two wide ones.
pub fn command_buttons(width: f32, height: f32) -> Vec<Button> {
    const SMALL_LABELS: [&str; SMALL_COUNT] = ["Fix", "$", "Way", "Out", "Grd"];
    const WIDE_LABELS: [&str; WIDE_COUNT] = ["Upgrade", "Starport"];
    let s = ui_scale(height);
    let left = panel_x(width, height);
    let small = SMALL_SIZE;
    let wide = (PANEL_W - GAP * (WIDE_COUNT - 1) as f32) / WIDE_COUNT as f32;
    let wide_y = SMALL_ROW_Y + small + GAP;
    let mut all = Vec::new();
    for (i, &label) in SMALL_LABELS.iter().enumerate() {
        all.push(Button {
            action: Action::HudSmall(i),
            label,
            x: left + i as f32 * (small + GAP) * s,
            y: SMALL_ROW_Y * s,
            w: small * s,
            h: small * s,
        });
    }
    for (i, &label) in WIDE_LABELS.iter().enumerate() {
        all.push(Button {
            action: Action::HudWide(i),
            label,
            x: left + i as f32 * (wide + GAP) * s,
            y: wide_y * s,
            w: wide * s,
            h: WIDE_H * s,
        });
    }
    all
}

/// The active tab's grid of square buttons: 5 rows of 3, numbered left to right, top down.
pub fn grid_cells(width: f32, height: f32) -> Vec<Button> {
    let s = ui_scale(height);
    let left = panel_x(width, height);
    let cell = CELL_SIZE;
    let mut all = Vec::new();
    for row in 0..GRID_ROWS {
        for col in 0..GRID_COLUMNS {
            all.push(Button {
                action: Action::BuildCell(row * GRID_COLUMNS + col),
                label: "",
                x: left + col as f32 * (cell + GAP) * s,
                y: (GRID_TOP + row as f32 * (cell + GAP)) * s,
                w: cell * s,
                h: cell * s,
            });
        }
    }
    all
}

/// The build menu's page arrows, in a row under its grid: the previous page's on the left,
/// the next's on the right, as the original's `LArrow` and `RArrow`.
pub fn page_arrows(width: f32, height: f32) -> [Button; 2] {
    let s = ui_scale(height);
    let left = panel_x(width, height);
    let half = (PANEL_W - GAP) / 2.0;
    let y = GRID_TOP + GRID_ROWS as f32 * (CELL_SIZE + GAP);
    [(false, "<"), (true, ">")].map(|(next, label)| Button {
        action: Action::BuildPage(next),
        label,
        x: left + if next { (half + GAP) * s } else { 0.0 },
        y: y * s,
        w: half * s,
        h: PAGE_H * s,
    })
}

/// The three tabs, standing out to the left of the grid: the Upgrades and Starport menus open
/// from the wide buttons.
pub fn build_tabs(width: f32, height: f32) -> Vec<Button> {
    const TABS: [(BuildTab, &str); 3] = [
        (BuildTab::Infantry, "Infantry"),
        (BuildTab::Vehicles, "Vehicles"),
        (BuildTab::Buildings, "Buildings"),
    ];
    let s = ui_scale(height);
    let x = panel_x(width, height) - (GAP + TAB_W) * s;
    let cell = CELL_SIZE;
    TABS.iter()
        .enumerate()
        .map(|(i, &(tab, label))| Button {
            action: Action::BuildTab(tab),
            label,
            x,
            y: (GRID_TOP + i as f32 * (cell + GAP)) * s,
            w: TAB_W * s,
            h: cell * s,
        })
        .collect()
}

/// Whether a screen point is on the sidebar, gaps included, rather than on the battlefield.
pub fn covers(x: f32, y: f32, width: f32, height: f32) -> bool {
    let s = ui_scale(height);
    let arrows = page_arrows(width, height);
    let bottom = arrows[0].y + arrows[0].h;
    let tabs = build_tabs(width, height);
    let tabs_bottom = tabs.last().map_or(0.0, |t| t.y + t.h);
    let in_panel = x >= panel_x(width, height) && x <= width - MARGIN * s && y <= bottom;
    let in_tabs = tabs
        .first()
        .is_some_and(|t| x >= t.x && x < t.x + t.w && y >= t.y && y <= tabs_bottom);
    in_panel || in_tabs
}

/// Everything clickable in the sidebar.
pub fn all_buttons(width: f32, height: f32) -> Vec<Button> {
    let mut all = command_buttons(width, height);
    all.extend(grid_cells(width, height));
    all.extend(page_arrows(width, height));
    all.extend(build_tabs(width, height));
    all
}

/// The chat's font pixel size: smaller than the rest of the interface.
pub fn chat_text_px(height: f32) -> f32 {
    (2.0 * ui_scale(height)).round().max(1.0)
}

/// How wide a chat line may run: from its left end to short of the build tabs.
pub fn chat_width(width: f32, height: f32) -> f32 {
    let s = ui_scale(height);
    panel_x(width, height) - (GAP + TAB_W + 2.0 * MARGIN) * s
}

/// The left end and vertical center of a chat line.
pub fn chat_line(line: usize, height: f32) -> (f32, f32) {
    let s = ui_scale(height);
    (MARGIN * s, (MARGIN + 12.0 + line as f32 * 26.0) * s)
}

/// Where the time to the next reinforcements stands, its middle and its foot: halfway across
/// the stretch of the screen GAME.EXE writes it in, from 26% of its width to 86%, and eight
/// pixels up from its foot (0x4b7d84).
pub fn reinforcement_timer(width: f32, height: f32) -> (f32, f32) {
    ((0.26 + 0.86) / 2.0 * width, height - 8.0 * ui_scale(height))
}

/// How far down the screen the open console reaches: its upper half.
pub fn console_bottom(height: f32) -> f32 {
    height / 2.0
}

/// The left end and vertical center of a console line, counting up from the one being typed
/// at the bottom, 0.
pub fn console_line(up: usize, height: f32) -> (f32, f32) {
    let s = ui_scale(height);
    (
        MARGIN * s,
        console_bottom(height) - (MARGIN + up as f32 * 26.0) * s,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::text_width;
    use crate::menu::small_text_px;

    const SCREENS: [(f32, f32); 6] = [
        (1280.0, 720.0),
        (1440.0, 900.0),
        (1920.0, 1080.0),
        (2880.0, 1800.0),
        (1024.0, 768.0),
        (5120.0, 1440.0),
    ];

    #[test]
    fn the_loading_screens_boxes_hold_as_many_rows_as_the_originals_and_no_more() {
        for (width, height) in SCREENS {
            let layout = progress_layout(width, height);
            assert_eq!((layout.list.rows, layout.briefing.rows), (17, 16));
            for text in [layout.list, layout.briefing] {
                assert!(text.rows as f32 * text.row <= text.rect.3 + 0.01);
            }
        }
    }
    const W: f32 = 2880.0;
    const H: f32 = 1800.0;

    #[test]
    fn the_pip_is_where_the_original_puts_it() {
        assert_eq!(pip_rect(800.0, 600.0), (404.0, 3.0, 176.0, 132.0));
        assert_eq!(pip_rect(1024.0, 768.0), (517.0, 3.0, 228.0, 168.0));
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.1
    }

    #[test]
    fn every_block_is_as_wide_as_the_minimap_with_its_gauge() {
        for (w, h) in SCREENS {
            let (mx, _, size) = minimap_rect(w, h);
            let (cx, _, _, outer) = gauge(w, h);
            let (left, right) = (cx - outer, mx + size);

            let buttons = command_buttons(w, h);
            let (small, wide) = buttons.split_at(SMALL_COUNT);
            let cells = grid_cells(w, h);
            for (name, row) in [
                ("small", small),
                ("wide", wide),
                ("grid", &cells[..GRID_COLUMNS]),
            ] {
                let last = row.last().unwrap();
                assert!(
                    close(row[0].x, left),
                    "{name} starts with the gauge at {w}x{h}"
                );
                assert!(
                    close(last.x + last.w, right),
                    "{name} ends with the minimap at {w}x{h}"
                );
            }
        }
    }

    #[test]
    fn the_blocks_are_stacked_in_the_requested_order_and_fit_the_screen() {
        for (w, h) in SCREENS {
            let (mx, my, size) = minimap_rect(w, h);
            let (cx, cy, _, outer) = gauge(w, h);
            let gauge_bottom = clock_point(cx, cy, outer, GAUGE_START_DEGREES).1;
            let buttons = command_buttons(w, h);
            let cells = grid_cells(w, h);
            assert!(my + size <= buttons[0].y, "minimap above the small row");
            assert!(
                gauge_bottom <= buttons[0].y,
                "gauge above the small row at {w}x{h}"
            );
            assert!(
                buttons[0].y + buttons[0].h <= buttons[SMALL_COUNT].y,
                "small row above wide row"
            );
            assert!(
                buttons[SMALL_COUNT].y + buttons[SMALL_COUNT].h <= cells[0].y,
                "wide row above grid"
            );
            let last = cells.last().unwrap();
            assert!(last.y + last.h <= h, "grid ends on screen at {w}x{h}");
            assert!(mx + size <= w);
        }
    }

    #[test]
    fn five_small_squares_two_wide_buttons_and_a_grid_of_five_rows_by_three() {
        let buttons = command_buttons(W, H);
        assert_eq!(buttons.len(), 7);
        assert!(close(buttons[0].w, buttons[0].h), "small ones are square");
        assert!(
            buttons[SMALL_COUNT].w > buttons[SMALL_COUNT].h,
            "the other two are wide"
        );

        let cells = grid_cells(W, H);
        assert_eq!(cells.len(), 15);
        assert!(close(cells[0].w, cells[0].h), "cells are square");
        assert_eq!(cells[0].y, cells[2].y, "three in a row");
        assert_ne!(cells[0].y, cells[3].y);
        assert_eq!(cells[0].x, cells[12].x, "five in a column");
    }

    #[test]
    fn tabs_stand_to_the_left_of_the_grid() {
        let cells = grid_cells(W, H);
        let tabs = build_tabs(W, H);
        assert_eq!(tabs.len(), 3);
        for tab in &tabs {
            assert!(tab.x + tab.w <= cells[0].x);
            assert!(tab.y >= cells[0].y);
        }
    }

    #[test]
    fn the_gauge_clears_the_minimap_corners_and_runs_from_7_to_12_oclock() {
        let (cx, cy, inner, _) = gauge(W, H);
        let (x, y, _) = minimap_rect(W, H);
        assert!(
            (x - cx).hypot(y - cy) <= inner,
            "top left corner stays inside the gauge"
        );

        let start = clock_point(cx, cy, inner, GAUGE_START_DEGREES);
        assert!(start.0 < cx && start.1 > cy, "7 o'clock is lower left");
        let end = clock_point(cx, cy, inner, GAUGE_END_DEGREES);
        assert!(close(end.0, cx) && end.1 < cy, "12 o'clock is straight up");
    }

    #[test]
    fn money_and_energy_text_fit_their_places() {
        for (w, h) in SCREENS {
            let px = small_text_px(h);
            let (cx, _, inner, _) = gauge(w, h);
            let (right, y) = money_anchor(w, h);
            let (_, my, size) = minimap_rect(w, h);
            assert!(
                right - text_width("$30000") * px > cx,
                "money clears the gauge at {w}x{h}"
            );
            assert!(y < my, "money is above the minimap");
            let (lx, _) = energy_label_center(w, h);
            let half = text_width("65") * px / 2.0;
            assert!(
                lx - half > cx - inner && lx + half < cx - size / 2.0,
                "energy fits at {w}x{h}"
            );
        }
    }

    #[test]
    fn labels_fit_their_buttons() {
        for (w, h) in SCREENS {
            let px = small_text_px(h);
            for b in command_buttons(w, h) {
                assert!(text_width(b.label) * px < b.w, "{} at {w}x{h}", b.label);
            }
        }
    }

    #[test]
    fn nothing_in_the_sidebar_overlaps() {
        for (w, h) in SCREENS {
            let all = all_buttons(w, h);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let apart = a.x + a.w <= b.x + 0.01
                        || b.x + b.w <= a.x + 0.01
                        || a.y + a.h <= b.y + 0.01
                        || b.y + b.h <= a.y + 0.01;
                    assert!(apart, "{:?} overlaps {:?} at {w}x{h}", a.action, b.action);
                }
            }
        }
    }

    #[test]
    fn the_chat_stays_clear_of_the_tabs_and_is_small() {
        for (w, h) in SCREENS {
            let px = chat_text_px(h);
            assert!(px <= small_text_px(h));
            // The longest line there can be: a name of the longest length, defeated.
            let widest = text_width("Sixteen letters! defeated") * px;
            let (x, y) = chat_line(CHAT_LINES - 1, h);
            assert!(x + widest < build_tabs(w, h)[0].x, "at {w}x{h}");
            assert!(y < h / 2.0);
        }
    }
}
