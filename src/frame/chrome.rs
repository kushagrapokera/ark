//! Card-workbench chrome from the supplied design. All placeholder controls
//! are drawn from static labels/fixed arrays; no chrome state or cache is
//! retained between frames.

use std::path::{Path, PathBuf};

use cosmic_text::Weight;
use tiny_skia::Pixmap;

use crate::icons::{self, Icon, IconTooltip};
use crate::render::{Canvas, ColorRgb, Theme};
use crate::term::{terminal_menu_options, TerminalMenuAction};
use crate::text::{TextStyle, TextSystem};
use crate::tree::{FileTree, CHEVRON_ZONE, INDENT_PX, ROW_H, TRACK_W};
use crate::ui::{Pointer, Rect};

use super::{
    ActivityPanel, AppLayout, EditorGroup, EditorGroupLayout, FileMenuAction, Frame, LayoutAction,
    CARD_RADIUS,
};

#[cfg(test)]
mod icon_tests;

/// Draw a chrome icon from logical coordinates/size. The renderer applies the
/// effective scale exactly once.
pub(super) fn draw_icon(
    pixmap: &mut Pixmap,
    icon: Icon,
    cx: f64,
    cy: f64,
    size: f64,
    color: ColorRgb,
    scale: f64,
) {
    icons::draw(
        pixmap,
        icon,
        cx as f32,
        cy as f32,
        size as f32,
        color,
        scale,
    );
}

pub(super) fn text(f: &mut Frame, label: &str, x: f64, y: f64, size: f64, color: ColorRgb, bold: bool) {
    let size = super::ui_size(size, f.ui_scale);
    let font_size = (size * f.scale) as f32;
    let m = f.text.mono_metrics(font_size, font_size * 1.35);
    let baseline = (y + size / 2.0) * f.scale + f64::from(m.ascent - m.descent) / 2.0;
    f.text.draw_line(
        f.canvas,
        label,
        (x * f.scale) as f32,
        baseline as f32,
        TextStyle {
            color,
            font_size,
            weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        },
    );
}

fn icon(f: &mut Frame, icon: Icon, cx: f64, cy: f64, size: f64, color: ColorRgb) {
    let size = super::ui_size(size, f.ui_scale);
    draw_icon(
        f.canvas.pixmap_mut(),
        icon,
        cx,
        cy,
        size,
        color,
        f.scale,
    );
    if let Some(tooltip) = icon.hovered_tooltip(f.pointer, cx, cy, size) {
        f.icon_tooltip = Some(tooltip);
    }
}

/// Paint the single hovered icon's name after all scene chrome. The tooltip
/// flips above near the bottom edge and stays inside the window.
pub(super) fn draw_icon_tooltip(f: &mut Frame) {
    let Some(tooltip) = f.icon_tooltip else {
        return;
    };
    let font_size = (super::ui_size(9.0, f.ui_scale) * f.scale) as f32;
    let m = f.text.mono_metrics(font_size, font_size * 1.35);
    let advance = f64::from(m.advance) / f.scale;
    let text_w = tooltip.label.chars().count() as f64 * advance;
    let width = text_w + 16.0;
    let height = super::ui_size(22.0, f.ui_scale);
    let window_w = f.canvas.width() as f64 / f.scale;
    let window_h = f.canvas.height() as f64 / f.scale;
    let max_x = (window_w - width - 4.0).max(4.0);
    let x = (tooltip.anchor.x + tooltip.anchor.w / 2.0 - width / 2.0)
        .clamp(4.0, max_x);
    let below = tooltip.anchor.y + tooltip.anchor.h + 4.0;
    let y = if below + height <= window_h - 4.0 {
        below
    } else {
        (tooltip.anchor.y - height - 4.0).max(4.0)
    };
    f.canvas.fill_round_rect(
        x,
        y,
        width,
        height,
        4.0,
        f.theme.border,
        f.scale,
    );
    f.canvas.fill_round_rect(
        x + 1.0,
        y + 1.0,
        width - 2.0,
        height - 2.0,
        3.0,
        f.theme.bg_elevated,
        f.scale,
    );
    text(
        f,
        tooltip.label,
        x + 8.0,
        y + (height - super::ui_size(9.0, f.ui_scale)) / 2.0,
        9.0,
        f.theme.fg,
        false,
    );
}

fn card(f: &mut Frame, rect: Rect) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    f.canvas.fill_round_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        CARD_RADIUS,
        f.theme.border_subtle,
        f.scale,
    );
    f.canvas.fill_round_rect(
        rect.x + 1.0,
        rect.y + 1.0,
        rect.w - 2.0,
        rect.h - 2.0,
        (CARD_RADIUS - 1.0).max(0.0),
        f.theme.surface,
        f.scale,
    );
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TitleBarActions {
    pub file: Rect,
    pub explorer: Rect,
    pub terminal: Rect,
    pub update: Rect,
}

impl Default for TitleBarActions {
    fn default() -> Self {
        let empty = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        Self {
            file: empty,
            explorer: empty,
            terminal: empty,
            update: empty,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct TitleBarEffects {
    pub action: Option<LayoutAction>,
    pub update_action: Option<crate::update_process::UpdateAction>,
    /// The "File" menu button was clicked.
    pub file_clicked: bool,
}

/// Title-bar "File" button. Hidden under the same 720 px responsive gate as
/// the layout toggles.
pub(crate) fn file_button_rect(layout: &AppLayout) -> Rect {
    let bar = layout.title_bar;
    if bar.w < 720.0 {
        return Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
    }
    // Left of the logo's text area: the title bar reads "ark  File".
    Rect {
        x: 40.0,
        y: 8.0,
        w: 50.0,
        h: 20.0,
    }
}

pub(super) fn title_bar_actions(layout: &AppLayout) -> TitleBarActions {
    let bar = layout.title_bar;
    if bar.w < 720.0 {
        return TitleBarActions::default();
    }
    let y = 8.0;
    TitleBarActions {
        file: file_button_rect(layout),
        explorer: Rect { x: bar.w - 66.0, y, w: 20.0, h: 20.0 },
        terminal: Rect { x: bar.w - 42.0, y, w: 20.0, h: 20.0 },
        update: super::update::title_rect(layout),
    }
}

pub(super) fn draw_title_bar(f: &mut Frame, layout: &AppLayout) -> TitleBarEffects {
    let mut effects = TitleBarEffects::default();
    let bar = layout.title_bar;
    f.canvas
        .fill_rect(bar.x, bar.y, bar.w, bar.h, f.theme.surface_chrome, f.scale);
    icon(f, Icon::Code, 20.0, 18.0, 24.0, f.theme.accent);

    let actions = title_bar_actions(layout);
    if actions.file.w > 0.0 {
        let hovered = actions.file.contains(f.pointer.x, f.pointer.y);
        if hovered {
            f.canvas.fill_round_rect(
                actions.file.x,
                actions.file.y,
                actions.file.w,
                actions.file.h,
                4.0,
                f.theme.surface_hover,
                f.scale,
            );
        }
        text(
            f,
            "File",
            actions.file.x + 12.0,
            actions.file.y + (actions.file.h - 10.0) / 2.0,
            10.0,
            if hovered { f.theme.fg } else { f.theme.text_muted },
            false,
        );
        if f.pointer.click && hovered {
            effects.file_clicked = true;
        }
    }
    for (glyph, rect, active) in [
        (Icon::PanelLeft, actions.explorer, f.layout_visibility.explorer),
        (Icon::PanelBottom, actions.terminal, f.layout_visibility.terminal),
    ] {
        if rect.w <= 0.0 {
            continue;
        }
        let hovered = rect.contains(f.pointer.x, f.pointer.y);
        if hovered {
            f.canvas.fill_round_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                4.0,
                f.theme.surface_hover,
                f.scale,
            );
        }
        icon(
            f,
            glyph,
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            14.0,
            if active { f.theme.accent } else { f.theme.text_muted },
        );
    }
    if let Some(controller) = f.update {
        let rect = actions.update;
        if rect.w > 0.0 && super::update::is_visible(controller) {
            // Blue pill with a white "Update" label (hidden entirely when no
            // update exists).
            let hovered = rect.contains(f.pointer.x, f.pointer.y);
            let radius = 5.0;
            if hovered {
                f.canvas.fill_round_rect(
                    rect.x - 1.0,
                    rect.y - 1.0,
                    rect.w + 2.0,
                    rect.h + 2.0,
                    radius + 1.0,
                    f.theme.on_accent,
                    f.scale,
                );
            }
            f.canvas.fill_round_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                radius,
                f.theme.accent,
                f.scale,
            );
            let label_size = super::ui_size(10.0, f.ui_scale);
            let font_size = (label_size * f.scale) as f32;
            let metrics = f.text.mono_metrics(font_size, font_size * 1.35);
            let label = "Update";
            let advance = f64::from(metrics.advance) / f.scale;
            let label_x = rect.x + (rect.w - label.chars().count() as f64 * advance) / 2.0;
            let baseline = (rect.y + rect.h / 2.0) * f.scale
                + f64::from(metrics.ascent - metrics.descent) / 2.0;
            f.text.draw_line(
                f.canvas,
                label,
                (label_x * f.scale) as f32,
                baseline as f32,
                TextStyle {
                    color: f.theme.on_accent,
                    font_size,
                    weight: cosmic_text::Weight::BOLD,
                },
            );
            if f.pointer.click && hovered {
                effects.update_action = controller.title_action();
            }
        }
    }
    if f.pointer.click {
        if actions.explorer.w > 0.0 && actions.explorer.contains(f.pointer.x, f.pointer.y) {
            effects.action = Some(LayoutAction::ToggleExplorer);
        } else if actions.terminal.w > 0.0 && actions.terminal.contains(f.pointer.x, f.pointer.y) {
            effects.action = Some(LayoutAction::ToggleTerminal);
        }
    }
    if let Some(controller) = f.update {
        effects.update_action = super::update::title_action(layout, f.pointer, controller);
    }
    effects
}

pub(super) fn draw_cards(f: &mut Frame, layout: &AppLayout) {
    f.canvas.fill(f.theme.surface_chrome);
    card(f, layout.activity_bar);
    card(f, layout.explorer_card);
    card(f, layout.editor_card);
    if layout.term_dock.h > 0.0 {
        card(f, layout.term_dock);
    }
}

pub(super) fn activity_bar_icons() -> &'static [Icon] {
    &[Icon::File, Icon::Search, Icon::SourceControl]
}

pub(super) fn activity_item_rect(layout: &AppLayout, index: usize) -> Option<Rect> {
    let bar = layout.activity_bar;
    let step = if bar.h >= 360.0 {
        40.0
    } else if bar.h >= 220.0 {
        32.0
    } else {
        28.0
    };
    if index >= activity_bar_icons().len() || bar.h <= 0.0 {
        return None;
    }
    Some(Rect {
        x: bar.x + 6.0,
        y: bar.y + 8.0 + index as f64 * step,
        w: bar.w - 12.0,
        h: step - 4.0,
    })
}

pub(super) fn draw_activity_bar(f: &mut Frame, layout: &AppLayout) -> Option<ActivityPanel> {
    let bar = layout.activity_bar;
    if bar.w <= 0.0 || bar.h <= 0.0 {
        return None;
    }
    let mut clicked = None;
    let step = if bar.h >= 360.0 {
        40.0
    } else if bar.h >= 220.0 {
        32.0
    } else {
        28.0
    };
    let visible = ((bar.h - 8.0) / step).floor().max(0.0) as usize;
    for (index, glyph) in activity_bar_icons().iter().copied().take(visible).enumerate() {
        let rect = activity_item_rect(layout, index).expect("visible activity item");
        let active = matches!(
            (index, f.activity),
            (0, ActivityPanel::Explorer)
                | (1, ActivityPanel::Search)
                | (2, ActivityPanel::SourceControl)
        );
        if active {
            f.canvas.fill_round_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                3.0,
                f.theme.surface_hover,
                f.scale,
            );
            f.canvas
                .fill_rect(rect.x, rect.y, 2.0, rect.h, f.theme.accent, f.scale);
        } else if rect.contains(f.pointer.x, f.pointer.y) {
            f.canvas.fill_round_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                3.0,
                f.theme.surface_hover,
                f.scale,
            );
        }
        let color = if active {
            f.theme.fg
        } else {
            f.theme.text_muted
        };
        icon(
            f,
            glyph,
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            18.0,
            color,
        );
        if index == 2 {
            let count = f.git.map(|git| git.changed_count()).unwrap_or(0);
            if count > 0 {
                let badge = Rect {
                    x: rect.x + rect.w - 16.0,
                    y: rect.y + rect.h - 12.0,
                    w: 14.0,
                    h: 12.0,
                };
                f.canvas.fill_round_rect(
                    badge.x,
                    badge.y,
                    badge.w,
                    badge.h,
                    6.0,
                    f.theme.accent,
                    f.scale,
                );
                text(
                    f,
                    &count.to_string(),
                    badge.x + 4.0,
                    badge.y + 1.0,
                    8.0,
                    f.theme.on_accent,
                    true,
                );
            }
        }
        if f.new_item.is_none() && f.pointer.click && rect.contains(f.pointer.x, f.pointer.y) {
            clicked = match index {
                0 => Some(ActivityPanel::Explorer),
                1 => Some(ActivityPanel::Search),
                2 => Some(ActivityPanel::SourceControl),
                _ => None,
            };
        }
    }

    clicked
}

#[derive(Default)]
pub(super) struct ExplorerEffects {
    pub new_file: bool,
    pub new_folder: bool,
    pub refresh: bool,
    pub collapse: bool,
}

pub(super) fn explorer_action_rects(layout: &AppLayout) -> [Rect; 4] {
    let root = layout.explorer_root;
    let step = super::ui_size(18.0, layout.ui_scale);
    let hit_h = (root.h - 4.0).max(0.0).min(super::ui_size(20.0, layout.ui_scale));
    let first = root.x + root.w - 8.0 - 4.0 * step;
    std::array::from_fn(|index| Rect {
        x: first + index as f64 * step,
        y: root.y + (root.h - hit_h) / 2.0,
        w: step,
        h: hit_h,
    })
}

pub(super) fn draw_explorer_chrome(f: &mut Frame, layout: &AppLayout) -> ExplorerEffects {
    let mut effects = ExplorerEffects::default();
    if layout.explorer_card.w <= 0.0 {
        return effects;
    }
    let header = layout.explorer_header;
    f.canvas.fill_rect(
        header.x + 1.0,
        header.y + 1.0,
        header.w - 2.0,
        header.h - 1.0,
        f.theme.bg_elevated,
        f.scale,
    );
    text(
        f,
        if f.activity == ActivityPanel::SourceControl {
            "SOURCE CONTROL"
        } else {
            "EXPLORER"
        },
        header.x + 12.0,
        header.y + 10.0,
        10.0,
        f.theme.fg,
        true,
    );
    if f.activity == ActivityPanel::SourceControl {
        return effects;
    }

    let root = layout.explorer_root;
    icon(
        f,
        Icon::ChevronDown,
        root.x + 14.0,
        root.y + root.h / 2.0,
        12.0,
        f.theme.fg,
    );
    let action_rects = explorer_action_rects(layout);
    let title_font_size = (super::ui_size(11.0, f.ui_scale) * f.scale) as f32;
    let title_metrics = f.text.mono_metrics(title_font_size, title_font_size * 1.35);
    let title_advance = f64::from(title_metrics.advance) / f.scale;
    let title_right = action_rects[0].x - 8.0;
    let title_chars = ((title_right - (root.x + 28.0)).max(0.0) / title_advance).floor() as usize;
    text(
        f,
        &super::truncate_chars(f.title, title_chars),
        root.x + 28.0,
        root.y + 7.0,
        11.0,
        f.theme.fg,
        true,
    );
    let actions = [
        Icon::NewFile,
        Icon::NewFolder,
        Icon::Refresh,
        Icon::Collapse,
    ];
    for (index, (glyph, rect)) in actions.into_iter().zip(action_rects).enumerate() {
        let hovered = rect.contains(f.pointer.x, f.pointer.y);
        if hovered {
            f.canvas.fill_round_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                3.0,
                f.theme.surface_hover,
                f.scale,
            );
        }
        icon(
            f,
            glyph,
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            12.0,
            if hovered {
                f.theme.fg
            } else {
                f.theme.text_muted
            },
        );
        if f.new_item.is_none() && f.pointer.click && hovered {
            match index {
                0 => effects.new_file = true,
                1 => effects.new_folder = true,
                2 => effects.refresh = true,
                3 => effects.collapse = true,
                _ => {}
            }
        }
    }

    effects
}

pub(super) struct NewItemLayout {
    pub(super) handle: Rect,
    pub(super) input: Rect,
}

pub(super) fn new_item_row(tree: &FileTree, parent: &Path) -> Option<(usize, usize)> {
    if parent == tree.root {
        return Some((0, 0));
    }
    let rows = tree.visible_rows();
    let (index, row) = rows
        .iter()
        .enumerate()
        .find(|(_, row)| row.path == parent)?;
    Some((index + 1, row.depth + 1))
}

pub(super) fn new_item_layout(
    layout: &AppLayout,
    tree: &FileTree,
    parent: &Path,
) -> Option<NewItemLayout> {
    let panel = layout.tree_panel;
    if panel.w <= TRACK_W + 48.0 || panel.h < ROW_H {
        return None;
    }
    let (row_index, depth) = new_item_row(tree, parent)?;
    let row_y = panel.y + row_index as f64 * ROW_H - tree.offset;
    if row_y < panel.y || row_y + ROW_H > panel.y + panel.h {
        return None;
    }
    let input_x = panel.x + depth as f64 * INDENT_PX + CHEVRON_ZONE + 4.0;
    let input_w = (panel.x + panel.w - TRACK_W - 4.0 - input_x).max(0.0);
    if input_w < 40.0 {
        return None;
    }
    Some(NewItemLayout {
        handle: Rect {
            x: input_x - CHEVRON_ZONE,
            y: row_y + 1.0,
            w: CHEVRON_ZONE,
            h: ROW_H - 2.0,
        },
        input: Rect {
            x: input_x,
            y: row_y + 1.0,
            w: input_w,
            h: ROW_H - 2.0,
        },
    })
}

pub(super) fn draw_new_item_prompt(f: &mut Frame, layout: &AppLayout, tree: &FileTree) {
    let Some(prompt) = f.new_item.take() else {
        return;
    };
    let Some(l) = new_item_layout(layout, tree, &prompt.parent) else {
        f.new_item = Some(prompt);
        return;
    };
    icon(
        f,
        Icon::DragHandle,
        l.handle.x + l.handle.w / 2.0,
        l.handle.y + l.handle.h / 2.0,
        12.0,
        f.theme.text_muted,
    );
    prompt
        .input
        .draw_rounded(f.canvas, l.input, f.theme, f.text, f.scale, 4.0);
    if let Some(error) = &prompt.error {
        let error_y = l.input.y + l.input.h + 2.0;
        if error_y + 12.0 <= layout.tree_panel.y + layout.tree_panel.h {
            let max_chars = (l.input.w / 6.0).floor().max(1.0) as usize;
            text(
                f,
                &super::truncate_chars(error, max_chars),
                l.input.x,
                error_y,
                9.0,
                f.theme.git_deleted,
                false,
            );
        }
    }
    f.new_item = Some(prompt);
}

pub(super) fn draw_source_control_breadcrumb(f: &mut Frame, pane: Rect) {
    if pane.w <= 0.0 || pane.h <= 0.0 {
        return;
    }
    f.canvas
        .fill_rect(pane.x, pane.y, pane.w, pane.h, f.theme.bg, f.scale);
    text(
        f,
        "SOURCE CONTROL",
        pane.x + 12.0,
        pane.y + (pane.h - 11.0) / 2.0,
        11.0,
        f.theme.fg,
        true,
    );
    if pane.w >= 260.0 {
        text(
            f,
            f.title,
            pane.x + 132.0,
            pane.y + (pane.h - 11.0) / 2.0,
            11.0,
            f.theme.text_muted,
            false,
        );
    }
}

#[derive(Default)]
pub(super) struct EditorGroupEffects {
    pub select: Option<PathBuf>,
    pub close: Option<PathBuf>,
    pub close_group: bool,
    pub toggle_split: bool,
    pub toggle_markdown: bool,
    pub focus: bool,
}

const EDITOR_ACTION_SLOT_W: f64 = 24.0;
const EDITOR_ACTION_HIT_W: f64 = 20.0;
const EDITOR_ACTION_RIGHT_PAD: f64 = 8.0;
const EDITOR_ACTION_PANE_GAP: f64 = 6.0;

pub(super) fn editor_action_icons(
    width: f64,
    is_split: bool,
    markdown: bool,
    close_group: bool,
) -> Vec<Icon> {
    let mut actions = Vec::with_capacity(3);
    if close_group {
        actions.push(Icon::Close);
    }
    if markdown {
        actions.push(Icon::Markdown);
    }
    if (is_split && width >= 240.0) || (!is_split && width >= 640.0) {
        actions.push(Icon::Split);
    }
    actions
}

pub(super) fn editor_action_reserve(count: usize) -> f64 {
    if count == 0 {
        0.0
    } else {
        count as f64 * EDITOR_ACTION_SLOT_W + EDITOR_ACTION_RIGHT_PAD + EDITOR_ACTION_PANE_GAP
    }
}

pub(super) fn editor_action_rects(tabs: Rect, count: usize) -> Vec<Rect> {
    let total = count as f64 * EDITOR_ACTION_SLOT_W;
    let start = tabs.x + tabs.w - EDITOR_ACTION_RIGHT_PAD - total;
    (0..count)
        .map(|index| Rect {
            x: start + index as f64 * EDITOR_ACTION_SLOT_W
                + (EDITOR_ACTION_SLOT_W - EDITOR_ACTION_HIT_W) / 2.0,
            y: tabs.y + (tabs.h - EDITOR_ACTION_HIT_W) / 2.0,
            w: EDITOR_ACTION_HIT_W,
            h: EDITOR_ACTION_HIT_W,
        })
        .collect()
}

pub(super) fn draw_editor_group_chrome(
    f: &mut Frame,
    layout: EditorGroupLayout,
    group: &EditorGroup,
    index: usize,
    active_group: usize,
    is_split: bool,
    source_control_body: bool,
) -> EditorGroupEffects {
    let mut effects = EditorGroupEffects::default();
    let tabs = layout.tabs;
    if tabs.w <= 0.0 || tabs.h <= 0.0 {
        return effects;
    }
    f.canvas.fill_rect(
        tabs.x + 1.0,
        tabs.y + 1.0,
        tabs.w - 2.0,
        tabs.h - 1.0,
        f.theme.bg_elevated,
        f.scale,
    );
    if index == active_group {
        f.canvas.fill_rect(
            tabs.x + 1.0,
            tabs.y + 1.0,
            tabs.w - 2.0,
            2.0,
            f.theme.accent,
            f.scale,
        );
    }

    let markdown = group.active.as_deref().is_some_and(crate::markdown::is_markdown);
    let close_group = is_split && index == 1;
    let actions = editor_action_icons(tabs.w, is_split, markdown, close_group);
    let reserve = editor_action_reserve(actions.len());
    let tab_pane = Rect {
        x: tabs.x,
        y: tabs.y,
        w: (tabs.w - reserve).max(0.0),
        h: tabs.h,
    };
    let font_size = (crate::text::UI_FONT_SIZE as f64 * f.scale) as f32;
    let m = f
        .text
        .mono_metrics(font_size, (font_size as f64 * 1.35) as f32);
    let advance = f64::from(m.advance) / f.scale;
    let rects = super::file_tab_rects(tab_pane, group.tabs.len());
    for (rect, path) in rects.iter().zip(group.tabs.iter()) {
        let active = group.active.as_deref() == Some(path.as_path());
        if active {
            f.canvas
                .fill_rect(rect.x, rect.y, rect.w, rect.h, f.theme.bg, f.scale);
            f.canvas.fill_rect(
                rect.x,
                rect.y + rect.h - 2.0,
                rect.w,
                2.0,
                f.theme.accent,
                f.scale,
            );
        } else if rect.contains(f.pointer.x, f.pointer.y) {
            f.canvas
                .fill_rect(rect.x, rect.y, rect.w, rect.h, f.theme.selection, f.scale);
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default();
        let max_chars = (((rect.w - 44.0) / advance).floor()).max(1.0) as usize;
        let label = crate::frame::truncate_chars(name.as_ref(), max_chars);
        let baseline = (rect.y + rect.h / 2.0) * f.scale + f64::from(m.ascent - m.descent) / 2.0;
        f.text.draw_line(
            f.canvas,
            &label,
            ((rect.x + 10.0) * f.scale) as f32,
            baseline as f32,
            TextStyle {
                color: f.theme.fg,
                font_size,
                weight: Weight::NORMAL,
            },
        );
        let close = Rect {
            x: rect.x + rect.w - 22.0,
            y: rect.y + (rect.h - 16.0) / 2.0,
            w: 16.0,
            h: 16.0,
        };
        if close.contains(f.pointer.x, f.pointer.y) {
            f.icon_tooltip = Some(IconTooltip {
                label: "Close Tab",
                anchor: close,
            });
        }
        f.text.draw_line(
            f.canvas,
            "\u{d7}",
            ((close.x + 4.0) * f.scale) as f32,
            baseline as f32,
            TextStyle {
                color: f.theme.fg_dim,
                font_size,
                weight: Weight::NORMAL,
            },
        );
        if f.pointer.click && rect.contains(f.pointer.x, f.pointer.y) {
            if close.contains(f.pointer.x, f.pointer.y) {
                effects.close = Some(path.clone());
            } else {
                effects.select = Some(path.clone());
                effects.focus = true;
            }
        }
    }

    if !actions.is_empty() {
        for (glyph, rect) in actions.iter().copied().zip(editor_action_rects(tabs, actions.len())) {
            let cx = rect.x + rect.w / 2.0;
            let cy = rect.y + rect.h / 2.0;
            icon(f, glyph, cx, cy, 14.0, f.theme.text_muted);
            if f.pointer.click && rect.contains(f.pointer.x, f.pointer.y) {
                match glyph {
                    Icon::Close if close_group => effects.close_group = true,
                    Icon::Markdown => effects.toggle_markdown = true,
                    Icon::Split => effects.toggle_split = true,
                    _ => {}
                }
            }
        }
    }

    if source_control_body && index == active_group {
        draw_source_control_breadcrumb(f, layout.breadcrumb);
    } else if let Some(path) = group.active.as_deref() {
        super::draw_path_breadcrumb(f, layout.breadcrumb, path);
    } else {
        f.canvas.fill_rect(
            layout.breadcrumb.x,
            layout.breadcrumb.y,
            layout.breadcrumb.w,
            layout.breadcrumb.h,
            f.theme.bg,
            f.scale,
        );
    }
    effects
}

pub(super) fn draw_terminal_resize_handle(f: &mut Frame, layout: &AppLayout) {
    let Some(rect) = super::terminal_resize_handle(layout) else {
        return;
    };
    let hovered = layout.terminal_resize.contains(f.pointer.x, f.pointer.y);
    if hovered {
        f.icon_tooltip = Some(IconTooltip {
            label: "Resize Terminal",
            anchor: rect,
        });
    }
    f.canvas.fill_round_rect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        rect.h / 2.0,
        f.theme.border_subtle,
        f.scale,
    );
    f.canvas.fill_round_rect(
        rect.x + 1.0,
        rect.y + 1.0,
        rect.w - 2.0,
        rect.h - 2.0,
        (rect.h - 2.0) / 2.0,
        f.theme.surface_chrome,
        f.scale,
    );
    icon(
        f,
        Icon::ResizeGrip,
        rect.x + rect.w / 2.0,
        rect.y + rect.h / 2.0,
        14.0,
        if hovered {
            f.theme.accent
        } else {
            f.theme.text_muted
        },
    );
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TerminalActions {
    pub plus: Rect,
    pub menu: Rect,
    pub close: Rect,
}

impl Default for TerminalActions {
    fn default() -> Self {
        Self {
            plus: Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            menu: Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            close: Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct TerminalChromeEffects {
    pub open: bool,
    pub close: Option<usize>,
    pub select: Option<usize>,
    pub menu_toggle: bool,
    pub menu_action: Option<TerminalMenuAction>,
    pub menu_dismiss: bool,
}

pub(super) fn terminal_action_icons() -> &'static [Icon] {
    &[Icon::Plus, Icon::ChevronDown, Icon::Trash]
}

pub(super) fn terminal_actions(layout: &AppLayout) -> TerminalActions {
    let pane = layout.term_dock;
    let toolbar = layout.terminal_toolbar;
    if pane.w <= 0.0 || pane.h <= 0.0 || toolbar.h < 20.0 {
        return TerminalActions::default();
    }
    let y = pane.y + (toolbar.h - 20.0) / 2.0;
    let close_x = pane.x + pane.w - 28.0;
    let menu_x = close_x - 24.0;
    let plus_x = menu_x - 24.0;
    TerminalActions {
        plus: Rect {
            x: plus_x,
            y,
            w: 20.0,
            h: 20.0,
        },
        menu: Rect {
            x: menu_x,
            y,
            w: 20.0,
            h: 20.0,
        },
        close: Rect {
            x: close_x,
            y,
            w: 20.0,
            h: 20.0,
        },
    }
}

pub(super) fn terminal_tab_rects(layout: &AppLayout, count: usize) -> Vec<Rect> {
    if count == 0 || layout.term_dock.w <= 0.0 || layout.terminal_toolbar.h < 20.0 {
        return Vec::new();
    }
    let actions = terminal_actions(layout);
    let toolbar = layout.terminal_toolbar;
    let start = toolbar.x + 8.0;
    let available = (actions.plus.x - 8.0 - start).max(0.0);
    if available < 24.0 {
        return Vec::new();
    }
    let gap = 2.0;
    let width = ((available - gap * (count - 1) as f64) / count as f64).clamp(24.0, 140.0);
    let total = width * count as f64 + gap * (count - 1) as f64;
    let width = if total > available {
        ((available - gap * (count - 1) as f64) / count as f64).max(1.0)
    } else {
        width
    };
    (0..count)
        .map(|index| Rect {
            x: start + index as f64 * (width + gap),
            y: toolbar.y + 4.0,
            w: width,
            h: toolbar.h - 8.0,
        })
        .collect()
}

pub(super) fn terminal_tab_close_rect(tab: Rect) -> Rect {
    Rect {
        x: tab.x + tab.w - 18.0,
        y: tab.y + 4.0,
        w: 14.0,
        h: tab.h - 8.0,
    }
}

pub(super) fn terminal_menu_layout(layout: &AppLayout) -> Option<(Rect, Vec<Rect>)> {
    let pane = layout.term_dock;
    if pane.w <= 0.0 || pane.h <= 0.0 {
        return None;
    }
    let actions = terminal_actions(layout);
    let width = 260.0_f64.min(pane.w - 16.0).max(120.0);
    let row_h = 28.0;
    let height = row_h * terminal_menu_options().len() as f64 + 8.0;
    let below = layout.terminal_toolbar.y + layout.terminal_toolbar.h + 4.0;
    let y = if below + height <= pane.y + pane.h - 4.0 {
        below
    } else {
        (layout.terminal_toolbar.y - 4.0 - height).max(layout.workbench.y + 4.0)
    };
    let x = (actions.menu.x + actions.menu.w / 2.0 - width / 2.0)
        .max(pane.x + 4.0)
        .min(pane.x + pane.w - width - 4.0);
    let panel = Rect {
        x,
        y,
        w: width,
        h: height,
    };
    let rows = terminal_menu_options()
        .iter()
        .enumerate()
        .map(|(index, _)| Rect {
            x: x + 4.0,
            y: y + 4.0 + index as f64 * row_h,
            w: width - 8.0,
            h: row_h,
        })
        .collect();
    Some((panel, rows))
}

#[allow(clippy::too_many_arguments)] // explicit raster context and tab state
fn draw_terminal_tab(
    canvas: &mut Canvas,
    text: &mut TextSystem,
    theme: &Theme,
    scale: f64,
    ui_scale: f64,
    pointer: Pointer,
    rect: Rect,
    label: &str,
    active: bool,
    closable: bool,
    tooltip: &mut Option<IconTooltip>,
) {
    if active {
        canvas.fill_rect(rect.x, rect.y, rect.w, rect.h, theme.surface_hover, scale);
        canvas.fill_rect(
            rect.x,
            rect.y + rect.h - 2.0,
            rect.w,
            2.0,
            theme.accent,
            scale,
        );
    }
    let compact = rect.w < 64.0;
    let icon_x = if compact {
        rect.x + rect.w / 2.0
    } else {
        rect.x + 12.0
    };
    let icon_size = super::ui_size(12.0, ui_scale);
    draw_icon(
        canvas.pixmap_mut(),
        Icon::Terminal,
        icon_x,
        rect.y + rect.h / 2.0,
        icon_size,
        if active { theme.fg } else { theme.text_muted },
        scale,
    );
    if tooltip.is_none() {
        *tooltip = Icon::Terminal.hovered_tooltip(
            pointer,
            icon_x,
            rect.y + rect.h / 2.0,
            icon_size,
        );
    }
    if !compact {
        let right = rect.x + rect.w - if closable { 22.0 } else { 8.0 };
        let max_chars = ((right - icon_x - 12.0) / 6.6).floor().max(0.0) as usize;
        let display = super::truncate_chars(label, max_chars);
        let font_size = (super::ui_size(9.0, ui_scale) * scale) as f32;
        let metrics = text.mono_metrics(font_size, font_size * 1.35);
        let baseline =
            (rect.y + rect.h / 2.0) * scale + f64::from(metrics.ascent - metrics.descent) / 2.0;
        text.draw_line(
            canvas,
            &display,
            ((icon_x + 12.0) * scale) as f32,
            baseline as f32,
            TextStyle {
                color: if active { theme.fg } else { theme.text_muted },
                font_size,
                weight: Weight::NORMAL,
            },
        );
    }
    if closable && rect.w >= 44.0 {
        let close = terminal_tab_close_rect(rect);
        let close_size = super::ui_size(10.0, ui_scale);
        draw_icon(
            canvas.pixmap_mut(),
            Icon::Close,
            close.x + close.w / 2.0,
            close.y + close.h / 2.0,
            close_size,
            theme.text_muted,
            scale,
        );
        if tooltip.is_none() {
            *tooltip = Icon::Close.hovered_tooltip(
                pointer,
                close.x + close.w / 2.0,
                close.y + close.h / 2.0,
                close_size,
            );
        }
    }
}

pub(super) fn draw_terminal_chrome(f: &mut Frame, layout: &AppLayout) -> TerminalChromeEffects {
    let mut effects = TerminalChromeEffects::default();
    let pane = layout.term_dock;
    if pane.h <= 0.0 {
        return effects;
    }
    let toolbar = layout.terminal_toolbar;
    f.canvas.fill_rect(
        toolbar.x + 1.0,
        toolbar.y + 1.0,
        toolbar.w - 2.0,
        toolbar.h - 1.0,
        f.theme.bg_elevated,
        f.scale,
    );
    let has_terms = f.terms.as_ref().is_some_and(|terms| terms.is_open());
    let tab_count = f.terms.as_ref().map_or(1, |terms| terms.tabs.len().max(1));
    let active = f.terms.as_ref().map_or(0, |terms| terms.active);
    let menu_open = f.terms.as_ref().is_some_and(|terms| terms.menu_open);
    let tabs = terminal_tab_rects(layout, tab_count);
    let mut tab_tooltip = None;
    if let Some(terms) = f.terms.as_ref() {
        for (index, rect) in tabs.iter().copied().enumerate() {
            if let Some(term) = terms.tabs.get(index) {
                draw_terminal_tab(
                    f.canvas,
                    f.text,
                    f.theme,
                    f.scale,
                    f.ui_scale,
                    f.pointer,
                    rect,
                    term.label(),
                    index == active,
                    true,
                    &mut tab_tooltip,
                );
            }
        }
    } else {
        for rect in tabs.iter().copied() {
            draw_terminal_tab(
                f.canvas,
                f.text,
                f.theme,
                f.scale,
                f.ui_scale,
                f.pointer,
                rect,
                "Terminal",
                true,
                false,
                &mut tab_tooltip,
            );
        }
    }
    f.icon_tooltip = tab_tooltip.or(f.icon_tooltip);

    let actions = terminal_actions(layout);
    let plus_hover = actions.plus.contains(f.pointer.x, f.pointer.y)
        || actions.menu.contains(f.pointer.x, f.pointer.y);
    if plus_hover {
        f.canvas.fill_round_rect(
            actions.plus.x - 2.0,
            actions.plus.y,
            44.0,
            actions.plus.h,
            4.0,
            f.theme.surface_hover,
            f.scale,
        );
    }
    for (glyph, rect) in terminal_action_icons()
        .iter()
        .copied()
        .zip([actions.plus, actions.menu, actions.close])
    {
        icon(
            f,
            glyph,
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            13.0,
            f.theme.text_muted,
        );
        if glyph == Icon::ChevronDown && rect.contains(f.pointer.x, f.pointer.y) {
            if let Some(tooltip) = f.icon_tooltip.as_mut() {
                tooltip.label = "Terminal Profiles";
            }
        }
    }

    if f.pointer.click {
        if actions.plus.contains(f.pointer.x, f.pointer.y) {
            effects.open = true;
            effects.menu_dismiss = menu_open;
        } else if actions.menu.contains(f.pointer.x, f.pointer.y) {
            effects.menu_toggle = true;
        } else if actions.close.contains(f.pointer.x, f.pointer.y) && has_terms {
            effects.close = Some(active);
            effects.menu_dismiss = menu_open;
        } else {
            for (index, rect) in tabs.iter().copied().enumerate() {
                if !rect.contains(f.pointer.x, f.pointer.y) {
                    continue;
                }
                if has_terms
                    && index < tab_count
                    && terminal_tab_close_rect(rect).contains(f.pointer.x, f.pointer.y)
                {
                    effects.close = Some(index);
                } else if has_terms && index < tab_count {
                    effects.select = Some(index);
                }
                effects.menu_dismiss = menu_open;
                break;
            }
        }
    }

    effects
}

/// Draw the profile menu last so terminal glyphs can never paint over it.
pub(super) fn draw_terminal_menu(
    f: &mut Frame,
    layout: &AppLayout,
    effects: &mut TerminalChromeEffects,
) {
    if !f.terms.as_ref().is_some_and(|terms| terms.menu_open) {
        return;
    }
    let Some((panel, rows)) = terminal_menu_layout(layout) else {
        return;
    };
    card(f, panel);
    let shortcuts = ["Ctrl+Shift+`", "Ctrl+Shift+Alt+`", "", "", ""];
    for (index, (option, row)) in terminal_menu_options()
        .iter()
        .zip(rows.iter().copied())
        .enumerate()
    {
        if option.separator_before {
            f.canvas.fill_rect(
                row.x,
                row.y,
                row.w,
                1.0,
                f.theme.border_subtle,
                f.scale,
            );
        }
        let hovered = row.contains(f.pointer.x, f.pointer.y);
        if hovered {
            f.canvas
                .fill_rect(row.x, row.y, row.w, row.h, f.theme.surface_hover, f.scale);
        }
        text(
            f,
            option.label,
            row.x + 10.0,
            row.y + (row.h - 10.0) / 2.0,
            10.0,
            f.theme.fg,
            false,
        );
        if !shortcuts[index].is_empty() {
            let shortcut_w = shortcuts[index].len() as f64 * 6.2;
            text(
                f,
                shortcuts[index],
                row.x + row.w - shortcut_w - 10.0,
                row.y + (row.h - 9.0) / 2.0,
                9.0,
                f.theme.text_muted,
                false,
            );
        }
        if f.pointer.click && hovered {
            effects.menu_action = Some(option.action);
        }
    }
    let actions = terminal_actions(layout);
    let tab_count = f.terms.as_ref().map_or(1, |terms| terms.tabs.len().max(1));
    let tabs = terminal_tab_rects(layout, tab_count);
    let inside_menu = rows
        .iter()
        .any(|row| row.contains(f.pointer.x, f.pointer.y));
    let inside_actions = [actions.plus, actions.menu, actions.close]
        .iter()
        .any(|rect| rect.contains(f.pointer.x, f.pointer.y));
    let inside_tabs = tabs
        .iter()
        .any(|rect| rect.contains(f.pointer.x, f.pointer.y));
    if f.pointer.click
        && !inside_menu
        && !inside_actions
        && !inside_tabs
        && effects.menu_action.is_none()
    {
        effects.menu_dismiss = true;
    }
}

pub(super) fn draw_terminal_placeholder(f: &mut Frame, layout: &AppLayout) {
    let grid = layout.term_grid;
    if grid.w <= 0.0 || grid.h <= 0.0 {
        return;
    }
    let prompt = format!("ark@ark  in  repo:{}  on  main", f.title);
    text(
        f,
        &prompt,
        grid.x,
        grid.y + super::ui_size(8.0, f.ui_scale),
        11.0,
        f.theme.fg_dim,
        false,
    );
    text(
        f,
        "> Type a command to begin",
        grid.x,
        grid.y + super::ui_size(34.0, f.ui_scale),
        11.0,
        f.theme.text_dim,
        false,
    );
}

/// Width reserved for the editor actions that are visible at this width.
#[cfg(test)]
pub(super) fn tab_strip(layout: &AppLayout) -> Rect {
    let reserve = editor_action_reserve(editor_action_count(layout.editor_tabs.w));
    Rect {
        x: layout.editor_tabs.x,
        y: layout.editor_tabs.y,
        w: (layout.editor_tabs.w - reserve).max(0.0),
        h: layout.editor_tabs.h,
    }
}

#[cfg(test)]
fn editor_action_count(width: f64) -> usize {
    if width >= 640.0 {
        1
    } else {
        0
    }
}

/// One File-menu row: label, optional shortcut hint, action, separator before.
pub(crate) const FILE_MENU_ITEMS: [(&str, &str, FileMenuAction, bool); 5] = [
    ("New File", "", FileMenuAction::NewFile, false),
    ("New Folder", "", FileMenuAction::NewFolder, false),
    ("New Ark Window", "Ctrl+Shift+N", FileMenuAction::NewWindow, true),
    ("Open File...", "", FileMenuAction::OpenFile, true),
    ("Open Folder...", "", FileMenuAction::OpenFolder, false),
];

#[derive(Default)]
pub(crate) struct FileMenuEffects {
    pub action: Option<FileMenuAction>,
    /// The click landed outside the menu: close it (and swallow the click).
    pub dismiss: bool,
}

/// Panel and row geometry for the File menu, anchored under the title-bar
/// button. `None` when the button is hidden by the responsive gate.
pub(crate) fn file_menu_layout(layout: &AppLayout) -> Option<(Rect, Vec<Rect>)> {
    let button = file_button_rect(layout);
    if button.w <= 0.0 {
        return None;
    }
    let window_w = layout.title_bar.w;
    let width = 240.0_f64.min((window_w - 16.0).max(140.0));
    let row_h = 28.0;
    let height = row_h * FILE_MENU_ITEMS.len() as f64 + 8.0;
    let x = (button.x + button.w - width).clamp(4.0, (window_w - width - 4.0).max(4.0));
    let y = layout.title_bar.h + 2.0;
    let panel = Rect { x, y, w: width, h: height };
    let rows = FILE_MENU_ITEMS
        .iter()
        .enumerate()
        .map(|(index, _)| Rect {
            x: x + 4.0,
            y: y + 4.0 + index as f64 * row_h,
            w: width - 8.0,
            h: row_h,
        })
        .collect();
    Some((panel, rows))
}

/// Draw the File menu last so no scene chrome or terminal glyph paints over
/// it. Returns the chosen action, or `dismiss` for an outside click.
pub(crate) fn draw_file_menu(
    canvas: &mut Canvas,
    text_sys: &mut TextSystem,
    theme: &Theme,
    scale: f64,
    ui_scale: f64,
    layout: &AppLayout,
    pointer: Pointer,
) -> FileMenuEffects {
    let mut effects = FileMenuEffects::default();
    let Some((panel, rows)) = file_menu_layout(layout) else {
        return effects;
    };
    if !(scale > 0.0 && scale.is_finite()) {
        return effects;
    }
    // Card: border + elevated surface (same look as the terminal menu).
    canvas.fill_round_rect(panel.x, panel.y, panel.w, panel.h, CARD_RADIUS, theme.border, scale);
    canvas.fill_round_rect(
        panel.x + 1.0,
        panel.y + 1.0,
        panel.w - 2.0,
        panel.h - 2.0,
        (CARD_RADIUS - 1.0).max(0.0),
        theme.surface,
        scale,
    );
    let font_size = (super::ui_size(10.0, ui_scale) * scale) as f32;
    let m = text_sys.mono_metrics(font_size, font_size * 1.35);
    let baseline_off = f64::from(m.ascent - m.descent) / 2.0;
    for ((label, shortcut, action, separator_before), row) in
        FILE_MENU_ITEMS.iter().zip(rows.iter().copied())
    {
        if *separator_before {
            canvas.fill_rect(row.x, row.y, row.w, 1.0, theme.border_subtle, scale);
        }
        let hovered = row.contains(pointer.x, pointer.y);
        if hovered {
            canvas.fill_rect(row.x, row.y, row.w, row.h, theme.surface_hover, scale);
        }
        let baseline = (row.y + row.h / 2.0) * scale + baseline_off;
        text_sys.draw_line(
            canvas,
            label,
            ((row.x + 10.0) * scale) as f32,
            baseline as f32,
            TextStyle {
                color: theme.fg,
                font_size,
                weight: cosmic_text::Weight::NORMAL,
            },
        );
        if !shortcut.is_empty() {
            let small = (super::ui_size(9.0, ui_scale) * scale) as f32;
            let sm = text_sys.mono_metrics(small, small * 1.35);
            let w = shortcut.chars().count() as f64 * f64::from(sm.advance) / scale;
            text_sys.draw_line(
                canvas,
                shortcut,
                ((row.x + row.w - w - 10.0) * scale) as f32,
                ((row.y + row.h / 2.0) * scale + f64::from(sm.ascent - sm.descent) / 2.0) as f32,
                TextStyle {
                    color: theme.text_muted,
                    font_size: small,
                    weight: cosmic_text::Weight::NORMAL,
                },
            );
        }
        if pointer.click && hovered {
            effects.action = Some(*action);
        }
    }
    if pointer.click && effects.action.is_none() && !panel.contains(pointer.x, pointer.y) {
        effects.dismiss = true;
    }
    effects
}
