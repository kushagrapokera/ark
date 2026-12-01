//! Welcome surface for the `--welcome` window (W1–W3): an "ark" header and
//! exactly four functional actions — New File, New Folder, Open File, Open
//! Folder. No Recent list, no Walkthroughs.

use cosmic_text::Weight;

use super::chrome;
use super::AppLayout;
use crate::icons::{self, Icon};
use crate::render::{Canvas, Theme};
use crate::text::{TextSystem, TextStyle};
use crate::ui::{Pointer, Rect};

const TILE_W: f64 = 300.0;
const TILE_H: f64 = 78.0;
const TILE_GAP: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeAction {
    NewFile,
    NewFolder,
    OpenFile,
    OpenFolder,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WelcomeEffects {
    pub new_file: bool,
    pub new_folder: bool,
    pub open_file: bool,
    pub open_folder: bool,
}

impl WelcomeEffects {
    pub fn action(&self) -> Option<WelcomeAction> {
        if self.new_file {
            Some(WelcomeAction::NewFile)
        } else if self.new_folder {
            Some(WelcomeAction::NewFolder)
        } else if self.open_file {
            Some(WelcomeAction::OpenFile)
        } else if self.open_folder {
            Some(WelcomeAction::OpenFolder)
        } else {
            None
        }
    }
}

/// The four Start actions, in display order. This is the whole page: no
/// Recent and no Walkthroughs exist.
pub const WELCOME_ACTIONS: [(WelcomeAction, &str, &str, Icon); 4] = [
    (
        WelcomeAction::NewFile,
        "New File",
        "Create a file in a folder you pick",
        Icon::NewFile,
    ),
    (
        WelcomeAction::NewFolder,
        "New Folder",
        "Create a folder in a folder you pick",
        Icon::NewFolder,
    ),
    (
        WelcomeAction::OpenFile,
        "Open File",
        "Open a file from disk",
        Icon::File,
    ),
    (
        WelcomeAction::OpenFolder,
        "Open Folder",
        "Open a folder as the workspace",
        Icon::Folder,
    ),
];

/// Tile grid, centered in the workbench area (two columns).
pub fn tile_rects(layout: &AppLayout) -> Vec<(Rect, WelcomeAction)> {
    let area = layout.workbench;
    if area.w <= 0.0 || area.h <= 0.0 {
        return Vec::new();
    }
    let columns = if area.w >= TILE_W * 2.0 + TILE_GAP * 3.0 { 2 } else { 1 };
    let rows = 2;
    let used_w = columns as f64 * TILE_W + (columns - 1) as f64 * TILE_GAP;
    let start_x = area.x + (area.w - used_w) / 2.0;
    let used_h = rows as f64 * TILE_H + TILE_GAP;
    // Below the header text, vertically centered in the remaining space.
    let header_h = 132.0;
    let start_y = area.y + header_h + ((area.h - header_h - used_h) / 2.0).max(0.0);
    WELCOME_ACTIONS
        .iter()
        .enumerate()
        .map(|(index, (_, _, _, _))| {
            let column = index % columns;
            let row = index / columns;
            (
                Rect {
                    x: start_x + column as f64 * (TILE_W + TILE_GAP),
                    y: start_y + row as f64 * (TILE_H + TILE_GAP),
                    w: TILE_W.min(area.w),
                    h: TILE_H,
                },
                WELCOME_ACTIONS[index].0,
            )
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    canvas: &mut Canvas,
    text: &mut TextSystem,
    theme: &Theme,
    scale: f64,
    ui_scale: f64,
    layout: &AppLayout,
    pointer: Pointer,
    click: bool,
) -> WelcomeEffects {
    let mut effects = WelcomeEffects::default();
    if !(scale > 0.0 && scale.is_finite()) {
        return effects;
    }
    canvas.fill(theme.surface_chrome);
    // Minimal title bar: logo + the shared File button (no layout toggles —
    // there is no workbench to toggle).
    let bar = layout.title_bar;
    canvas.fill_rect(bar.x, bar.y, bar.w, bar.h, theme.surface_chrome, scale);
    icons::draw(
        canvas.pixmap_mut(),
        Icon::Code,
        20.0,
        18.0,
        24.0,
        theme.accent,
        scale,
    );
    draw_label(
        text,
        canvas,
        "ark",
        42.0,
        12.0,
        super::ui_size(13.0, ui_scale),
        theme.fg,
        scale,
        true,
    );
    let file = chrome::file_button_rect(layout);
    if file.w > 0.0 {
        let hovered = file.contains(pointer.x, pointer.y);
        if hovered {
            canvas.fill_round_rect(
                file.x,
                file.y,
                file.w,
                file.h,
                4.0,
                theme.surface_hover,
                scale,
            );
        }
        draw_label(
            text,
            canvas,
            "File",
            file.x + 12.0,
            file.y + (file.h - super::ui_size(10.0, ui_scale)) / 2.0,
            super::ui_size(10.0, ui_scale),
            if hovered { theme.fg } else { theme.text_muted },
            scale,
            false,
        );
    }

    let area = layout.workbench;
    // Header: product name + version, centered.
    let title = "ark";
    let subtitle = format!(
        "ultra-lightweight, agent-first code editor · v{}",
        env!("CARGO_PKG_VERSION")
    );
    let title_size = super::ui_size(30.0, ui_scale);
    let title_m = text.mono_metrics((title_size * scale) as f32, (title_size * 1.35 * scale) as f32);
    let title_x = area.x + (area.w - title.chars().count() as f64 * f64::from(title_m.advance) / scale) / 2.0;
    draw_label(
        text,
        canvas,
        title,
        title_x,
        area.y + 28.0,
        title_size,
        theme.fg,
        scale,
        true,
    );
    let sub_size = super::ui_size(10.0, ui_scale);
    let sub_m = text.mono_metrics((sub_size * scale) as f32, (sub_size * 1.35 * scale) as f32);
    let sub_x = area.x + (area.w - subtitle.chars().count() as f64 * f64::from(sub_m.advance) / scale) / 2.0;
    draw_label(
        text,
        canvas,
        &subtitle,
        sub_x,
        area.y + 28.0 + title_size + 10.0,
        sub_size,
        theme.text_muted,
        scale,
        false,
    );
    let label_size = super::ui_size(8.5, ui_scale);
    let start_y = tile_rects(layout)
        .first()
        .map(|(rect, _)| rect.y)
        .unwrap_or(area.y + 132.0);
    let start_label = "Start";
    draw_label(
        text,
        canvas,
        start_label,
        tile_rects(layout)
            .first()
            .map(|(rect, _)| rect.x)
            .unwrap_or(area.x + 24.0),
        start_y - label_size - 8.0,
        label_size,
        theme.text_muted,
        scale,
        true,
    );

    for (rect, action) in tile_rects(layout) {
        let hovered = rect.contains(pointer.x, pointer.y);
        canvas.fill_round_rect(rect.x, rect.y, rect.w, rect.h, 6.0, theme.border_subtle, scale);
        canvas.fill_round_rect(
            rect.x + 1.0,
            rect.y + 1.0,
            rect.w - 2.0,
            rect.h - 2.0,
            5.0,
            if hovered { theme.surface_hover } else { theme.surface },
            scale,
        );
        let entry = WELCOME_ACTIONS
            .iter()
            .find(|(kind, _, _, _)| *kind == action)
            .copied();
        let Some((_, label, description, icon)) = entry else {
            continue;
        };
        icons::draw(
            canvas.pixmap_mut(),
            icon,
            (rect.x + 26.0) as f32,
            (rect.y + rect.h / 2.0) as f32,
            (20.0 * ui_scale) as f32,
            theme.accent,
            scale,
        );
        draw_label(
            text,
            canvas,
            label,
            rect.x + 50.0,
            rect.y + 18.0,
            super::ui_size(12.0, ui_scale),
            theme.fg,
            scale,
            true,
        );
        draw_label(
            text,
            canvas,
            description,
            rect.x + 50.0,
            rect.y + 40.0,
            super::ui_size(9.0, ui_scale),
            theme.text_muted,
            scale,
            false,
        );
        if click && hovered {
            match action {
                WelcomeAction::NewFile => effects.new_file = true,
                WelcomeAction::NewFolder => effects.new_folder = true,
                WelcomeAction::OpenFile => effects.open_file = true,
                WelcomeAction::OpenFolder => effects.open_folder = true,
            }
        }
    }
    effects
}

#[allow(clippy::too_many_arguments)]
fn draw_label(
    text: &mut TextSystem,
    canvas: &mut Canvas,
    label: &str,
    x: f64,
    y: f64,
    size: f64,
    color: crate::render::ColorRgb,
    scale: f64,
    bold: bool,
) {
    let font_size = (size * scale) as f32;
    let m = text.mono_metrics(font_size, font_size * 1.35);
    let baseline = (y + size / 2.0) * scale + f64::from(m.ascent - m.descent) / 2.0;
    text.draw_line(
        canvas,
        label,
        (x * scale) as f32,
        baseline as f32,
        TextStyle {
            color,
            font_size,
            weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Theme;

    #[test]
    fn welcome_page_has_exactly_four_start_actions() {
        assert_eq!(WELCOME_ACTIONS.len(), 4);
        let labels: Vec<_> = WELCOME_ACTIONS.iter().map(|(_, label, _, _)| *label).collect();
        assert_eq!(labels, vec!["New File", "New Folder", "Open File", "Open Folder"]);
        // No Recent / Walkthrough actions exist at all.
        let kinds: Vec<_> = WELCOME_ACTIONS.iter().map(|(kind, _, _, _)| *kind).collect();
        assert_eq!(
            kinds,
            vec![
                WelcomeAction::NewFile,
                WelcomeAction::NewFolder,
                WelcomeAction::OpenFile,
                WelcomeAction::OpenFolder,
            ]
        );
    }

    #[test]
    fn tiles_are_inside_the_workbench() {
        let layout = super::super::app_layout(1024.0, 768.0, 304.0);
        let tiles = tile_rects(&layout);
        assert_eq!(tiles.len(), 4);
        for (rect, _) in tiles {
            assert!(rect.x >= layout.workbench.x);
            assert!(rect.x + rect.w <= layout.workbench.x + layout.workbench.w + 0.5);
            assert!(rect.y + rect.h <= layout.workbench.y + layout.workbench.h + 0.5);
        }
    }

    #[test]
    fn each_tile_reports_its_action() {
        let layout = super::super::app_layout(1024.0, 768.0, 304.0);
        let theme = Theme::DARK_PLUS;
        let mut canvas = Canvas::new(1024, 768);
        let mut text = TextSystem::new();
        for (rect, action) in tile_rects(&layout) {
            let effects = draw(
                &mut canvas,
                &mut text,
                &theme,
                1.0,
                layout.ui_scale,
                &layout,
                Pointer {
                    x: rect.x + rect.w / 2.0,
                    y: rect.y + rect.h / 2.0,
                    down: false,
                    click: true,
                },
                true,
            );
            assert_eq!(effects.action(), Some(action));
        }
    }

    #[test]
    fn clicking_empty_space_does_nothing() {
        let layout = super::super::app_layout(1024.0, 768.0, 304.0);
        let theme = Theme::DARK_PLUS;
        let mut canvas = Canvas::new(1024, 768);
        let mut text = TextSystem::new();
        let effects = draw(
            &mut canvas,
            &mut text,
            &theme,
            1.0,
            layout.ui_scale,
            &layout,
            Pointer {
                x: layout.workbench.x + 2.0,
                y: layout.workbench.y + 2.0,
                down: false,
                click: true,
            },
            true,
        );
        assert_eq!(effects.action(), None);
    }
}
