//! In-app modal picker for the File menu and welcome screen (P1–P3).
//!
//! One bounded directory listing at a time (the shared 50 000-entry cap from
//! `fs::read_dir_sorted`), one text field, no external dialog helper and no new
//! dependency. Symlinked directories are listed but never descended into,
//! matching the tree and `fs_create` no-follow rule.

use std::path::{Path, PathBuf};

use cosmic_text::Weight;
use winit::keyboard::{Key, NamedKey};

use crate::fs::{self, DirEntry};
use crate::icons::{self, Icon};
use crate::render::{Canvas, Theme};
use crate::text::{TextSystem, TextStyle};
use crate::ui::{Pointer, Rect, TextInput};

const MAX_ERROR_CHARS: usize = 160;
const MODAL_MAX_W: f64 = 720.0;
const MODAL_MAX_H: f64 = 520.0;
const HEADER_H: f64 = 34.0;
const PATH_ROW_H: f64 = 30.0;
const ROW_H: f64 = 24.0;
const FOOTER_H: f64 = 28.0;
const PAD: f64 = 12.0;

/// What a confirmed selection means to the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerMode {
    /// Pick one file (or a folder to descend); confirms a file path.
    OpenFile,
    /// Pick one directory.
    OpenFolder,
    /// Pick a parent directory for a new file/folder.
    ChooseFolder,
}

impl PickerMode {
    pub fn title(self) -> &'static str {
        match self {
            Self::OpenFile => "Open File",
            Self::OpenFolder => "Open Folder",
            Self::ChooseFolder => "Choose Folder",
        }
    }

    fn accepts_files(self) -> bool {
        matches!(self, Self::OpenFile)
    }
}

#[derive(Debug)]
pub struct Picker {
    pub mode: PickerMode,
    /// Directory currently listed.
    pub dir: PathBuf,
    entries: Vec<DirEntry>,
    truncated: bool,
    /// Editable absolute path; Enter jumps to it.
    pub input: TextInput,
    /// Index into the entry rows (the ".." row is index 0 in the panel).
    pub selected: Option<usize>,
    /// First visible entry row.
    pub scroll: f64,
    pub error: Option<String>,
    /// Set when the user confirmed a path; the caller consumes it.
    pub confirm: Option<PathBuf>,
    pub cancel: bool,
}

impl Picker {
    pub fn new(mode: PickerMode, start: &Path) -> Self {
        let dir = if start.is_dir() {
            start.to_path_buf()
        } else {
            start.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"))
        };
        let mut picker = Picker {
            mode,
            dir,
            entries: Vec::new(),
            truncated: false,
            input: TextInput {
                focused: true,
                ..TextInput::default()
            },
            selected: None,
            scroll: 0.0,
            error: None,
            confirm: None,
            cancel: false,
        };
        picker.sync_input();
        picker.reload();
        picker
    }

    fn sync_input(&mut self) {
        self.input.text = self.dir.to_string_lossy().into_owned();
        self.input.cursor = self.input.text.len();
    }

    fn reload(&mut self) {
        self.reload_with_cap(fs::MAX_ENTRIES_PER_DIR);
    }

    fn reload_with_cap(&mut self, cap: usize) {
        match fs::read_dir_sorted_with_cap(&self.dir, cap) {
            Ok(listing) => {
                self.entries = listing.entries;
                self.truncated = listing.truncated;
                self.error = None;
            }
            Err(e) => {
                self.entries = Vec::new();
                self.truncated = false;
                self.set_error(&format!("cannot list {}: {e}", self.dir.display()));
            }
        }
        self.selected = None;
        self.scroll = 0.0;
    }

    fn set_error(&mut self, message: &str) {
        self.error = Some(message.chars().take(MAX_ERROR_CHARS).collect());
        log::warn!("picker: {message}");
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn entries(&self) -> &[DirEntry] {
        &self.entries
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// Descend into `dir`. Symlinked directories are refused with an inline
    /// message (the tree/`fs_create` no-follow rule).
    pub fn navigate(&mut self, dir: &Path) -> bool {
        let Ok(meta) = std::fs::symlink_metadata(dir) else {
            self.set_error(&format!("{} does not exist", dir.display()));
            return false;
        };
        if meta.file_type().is_symlink() {
            self.set_error("cannot open a symlinked directory");
            return false;
        }
        if !meta.is_dir() {
            self.set_error(&format!("{} is not a directory", dir.display()));
            return false;
        }
        self.dir = dir.to_path_buf();
        self.sync_input();
        self.reload();
        true
    }

    pub fn parent(&self) -> Option<PathBuf> {
        self.dir.parent().map(Path::to_path_buf)
    }

    /// Wheel notch: two rows per notch (dy is already px, negative = down).
    pub fn wheel(&mut self, dy: f64) -> bool {
        let rows = if dy < 0.0 { 2.0 } else { -2.0 };
        self.scroll_rows(rows, 8)
    }

    /// Move to the parent directory (the ".." row).
    pub fn navigate_parent(&mut self) -> bool {
        match self.parent() {
            Some(parent) => self.navigate(&parent),
            None => {
                self.set_error("already at the filesystem root");
                false
            }
        }
    }

    pub fn scroll_rows(&mut self, rows: f64, visible: usize) -> bool {
        let max = self.entries.len().saturating_sub(visible) as f64;
        let next = (self.scroll + rows).clamp(0.0, max);
        if (next - self.scroll).abs() < f64::EPSILON {
            return false;
        }
        self.scroll = next;
        true
    }

    fn select_row(&mut self, row: usize) -> bool {
        let next = if row == 0 {
            None
        } else {
            Some(row - 1).filter(|index| *index < self.entries.len())
        };
        if self.selected == next {
            return false;
        }
        self.selected = next;
        self.error = None;
        true
    }

    fn move_selection(&mut self, delta: isize) -> bool {
        let rows = self.entries.len() + 1; // includes ".."
        let current = self.selected.map_or(0, |index| index + 1);
        let next = (current as isize + delta).clamp(0, rows as isize - 1) as usize;
        self.select_row(next)
    }

    /// Deliver the path the user confirmed (file or folder).
    fn confirm_selection(&mut self) {
        let Some(index) = self.selected else {
            self.set_error("select a file or folder");
            return;
        };
        let Some(entry) = self.entries.get(index) else {
            self.set_error("select a file or folder");
            return;
        };
        if entry.is_dir {
            let path = entry.path.clone();
            let opened = self.navigate(&path);
            if opened && self.mode != PickerMode::OpenFile {
                self.confirm = Some(self.dir.clone());
            }
        } else if self.mode.accepts_files() {
            self.confirm = Some(entry.path.clone());
        } else {
            self.set_error("choose a folder, not a file");
        }
    }

    /// Enter: jump to the typed path when it differs from the listing,
    /// otherwise confirm the selection.
    fn submit(&mut self) {
        let typed = self.input.text.trim().to_owned();
        if typed.is_empty() || Path::new(&typed) == self.dir {
            // Folder modes accept the listed directory itself ("choose this
            // folder"); file mode still needs a file row.
            if self.selected.is_none() && self.mode != PickerMode::OpenFile {
                self.confirm = Some(self.dir.clone());
                return;
            }
            self.confirm_selection();
            return;
        }
        let raw = PathBuf::from(&typed);
        let target = if raw.is_absolute() {
            raw
        } else {
            self.dir.join(raw)
        };
        match target.canonicalize() {
            Ok(path) if path.is_dir() => {
                self.navigate(&path);
            }
            Ok(path) if path.is_file() && self.mode.accepts_files() => {
                self.confirm = Some(path);
            }
            Ok(_) => self.set_error("select a file or folder"),
            Err(_) => self.set_error(&format!("{typed} does not exist")),
        }
    }

    pub fn handle_key(&mut self, key: &Key, text: Option<&str>) -> bool {
        match key {
            Key::Named(NamedKey::Escape) => {
                self.cancel = true;
                true
            }
            Key::Named(NamedKey::Enter) => {
                self.submit();
                true
            }
            Key::Named(NamedKey::ArrowDown) => self.move_selection(1),
            Key::Named(NamedKey::ArrowUp) => self.move_selection(-1),
            _ => {
                let mut changed = false;
                for edit in TextInput::keys_from_logical_and_text(key, text) {
                    changed |= self.input.handle_key(edit);
                }
                if changed {
                    self.error = None;
                }
                changed
            }
        }
    }

    // ---- drawing ----

    pub fn modal_rect(window: Rect) -> Rect {
        let w = MODAL_MAX_W
            .min((window.w - 48.0).max(160.0))
            .min(window.w);
        let h = MODAL_MAX_H
            .min((window.h - 48.0).max(120.0))
            .min(window.h);
        Rect {
            x: window.x + (window.w - w) / 2.0,
            y: window.y + (window.h - h) / 2.0,
            w,
            h,
        }
    }

    pub fn row_area(modal: Rect) -> Rect {
        Rect {
            x: modal.x + PAD,
            y: modal.y + HEADER_H + PATH_ROW_H + 4.0,
            w: (modal.w - 2.0 * PAD).max(0.0),
            h: (modal.h - HEADER_H - PATH_ROW_H - 4.0 - FOOTER_H).max(0.0),
        }
    }

    pub fn row_at(row_area: Rect, row: usize, scroll: f64) -> Option<Rect> {
        let y = row_area.y + (row as f64 - scroll) * ROW_H;
        if y + ROW_H <= row_area.y || y >= row_area.y + row_area.h {
            return None;
        }
        Some(Rect {
            x: row_area.x,
            y,
            w: row_area.w,
            h: ROW_H,
        })
    }

    fn visible_rows(row_area: Rect) -> usize {
        (row_area.h / ROW_H).floor().max(1.0) as usize
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        text: &mut TextSystem,
        theme: &Theme,
        scale: f64,
        ui_scale: f64,
        window: Rect,
        pointer: Pointer,
        dbl_click: bool,
    ) -> PickerEffects {
        let mut effects = PickerEffects::default();
        if !(scale > 0.0 && scale.is_finite()) || window.w <= 0.0 || window.h <= 0.0 {
            return effects;
        }
        let modal = Self::modal_rect(window);
        // Dim the workbench behind the modal (the picker is modal).
        canvas.fill_rect(
            window.x,
            window.y,
            window.w,
            window.h,
            theme.bg,
            scale,
        );
        canvas.fill_round_rect(
            modal.x,
            modal.y,
            modal.w,
            modal.h,
            8.0,
            theme.border,
            scale,
        );
        canvas.fill_round_rect(
            modal.x + 1.0,
            modal.y + 1.0,
            modal.w - 2.0,
            modal.h - 2.0,
            7.0,
            theme.surface,
            scale,
        );
        canvas.fill_rect(
            modal.x + 1.0,
            modal.y + HEADER_H,
            modal.w - 2.0,
            1.0,
            theme.border_subtle,
            scale,
        );
        draw_label(
            text,
            canvas,
            self.mode.title(),
            modal.x + PAD,
            modal.y + (HEADER_H - label_size(ui_scale)) / 2.0,
            label_size(ui_scale),
            theme.fg,
            scale,
            true,
        );

        let input_rect = Rect {
            x: modal.x + PAD,
            y: modal.y + HEADER_H + 4.0,
            w: (modal.w - 2.0 * PAD).max(0.0),
            h: PATH_ROW_H - 6.0,
        };
        if pointer.click && input_rect.contains(pointer.x, pointer.y) {
            self.input.focused = true;
        }
        self.input.draw_rounded(canvas, input_rect, theme, text, scale, 4.0);

        let rows_area = Self::row_area(modal);
        let visible = Self::visible_rows(rows_area);
        // Keep the selected row on screen after keyboard moves.
        if let Some(selected) = self.selected {
            let row = selected as f64 + 1.0;
            if row < self.scroll {
                self.scroll = row;
            } else if row >= self.scroll + visible as f64 {
                self.scroll = row - visible as f64 + 1.0;
            }
        }
        canvas.fill_rect(
            rows_area.x,
            rows_area.y,
            rows_area.w,
            rows_area.h,
            theme.bg,
            scale,
        );
        let last = (self.scroll as usize + visible).min(self.entries.len() + 1);
        for row in self.scroll as usize..last {
            let Some(rect) = Self::row_at(rows_area, row, self.scroll) else {
                continue;
            };
            let (is_dir, name) = if row == 0 {
                (true, "..".to_owned())
            } else {
                let entry = &self.entries[row - 1];
                (entry.is_dir, entry.name.clone())
            };
            let hovered = rect.contains(pointer.x, pointer.y);
            let selected = self.selected.map(|index| index + 1) == Some(row);
            if selected {
                canvas.fill_rect(rect.x, rect.y, rect.w, rect.h, theme.selection, scale);
            } else if hovered {
                canvas.fill_rect(rect.x, rect.y, rect.w, rect.h, theme.surface_hover, scale);
            }
            let icon = if row == 0 {
                Icon::ChevronRight
            } else if is_dir {
                Icon::Folder
            } else {
                Icon::File
            };
            icons::draw(
                canvas.pixmap_mut(),
                icon,
                (rect.x + 14.0) as f32,
                (rect.y + rect.h / 2.0) as f32,
                (14.0 * ui_scale) as f32,
                if is_dir { theme.accent } else { theme.text_muted },
                scale,
            );
            let size = label_size(ui_scale);
            draw_label(
                text,
                canvas,
                &name,
                rect.x + 28.0,
                rect.y + (rect.h - size) / 2.0,
                size,
                theme.fg,
                scale,
                false,
            );
            if pointer.click && hovered {
                if row == 0 {
                    effects.changed |= self.navigate_parent();
                } else {
                    let index = row - 1;
                    effects.changed |= self.select_row(row);
                    if dbl_click && index < self.entries.len() {
                        let path = self.entries[index].path.clone();
                        let is_dir = self.entries[index].is_dir;
                        if is_dir {
                            effects.changed |= self.navigate(&path);
                        } else if self.mode.accepts_files() {
                            self.confirm = Some(path);
                        } else {
                            self.set_error("choose a folder, not a file");
                        }
                    }
                }
            }
        }

        let footer_y = modal.y + modal.h - FOOTER_H;
        let hint = if self.mode.accepts_files() {
            "Enter: open · Esc: cancel"
        } else {
            "Enter: choose folder · Esc: cancel"
        };
        let size = label_size(ui_scale) * 0.9;
        let footer = if let Some(error) = &self.error {
            (error.as_str(), theme.git_deleted)
        } else if self.truncated {
            ("listing truncated at 50000 entries", theme.text_muted)
        } else {
            (hint, theme.text_muted)
        };
        draw_label(
            text,
            canvas,
            footer.0,
            modal.x + PAD,
            footer_y + (FOOTER_H - size) / 2.0,
            size,
            footer.1,
            scale,
            false,
        );
        if self.error.is_some() && self.truncated {
            draw_label(
                text,
                canvas,
                "listing truncated at 50000 entries",
                modal.x + modal.w - 230.0,
                footer_y + (FOOTER_H - size) / 2.0,
                size,
                theme.text_muted,
                scale,
                false,
            );
        }

        if pointer.click && !modal.contains(pointer.x, pointer.y) {
            effects.cancel = true;
        }
        effects.confirm = self.confirm.take();
        effects.cancel |= self.cancel;
        if effects.confirm.is_some() {
            self.cancel = false;
        }
        effects
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickerEffects {
    /// A confirmed absolute path (file in OpenFile, folder otherwise).
    pub confirm: Option<PathBuf>,
    pub cancel: bool,
    /// Internal navigation/selection changed (caller repaints).
    pub changed: bool,
}

fn label_size(ui_scale: f64) -> f64 {
    11.0 * 1.15 * if ui_scale > 0.0 { ui_scale } else { 1.0 }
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
    use crate::fs::testutil::temp_dir;
    use std::fs;

    fn fixture(name: &str) -> (crate::fs::testutil::TempDir, Picker) {
        let d = temp_dir(name);
        fs::create_dir(d.path().join("src")).expect("dir");
        fs::write(d.path().join("a.txt"), "a").expect("file");
        let picker = Picker::new(PickerMode::OpenFile, d.path());
        (d, picker)
    }

    #[test]
    fn lists_dirs_first_and_navigates() {
        let (d, mut picker) = fixture("picker-nav");
        let names: Vec<_> = picker.entries().iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, vec!["src", "a.txt"]);
        assert!(picker.select_row(1), "select the first entry");
        assert!(picker.navigate(&d.path().join("src")));
        assert_eq!(picker.dir, d.path().join("src"));
        assert!(picker.navigate_parent());
        assert_eq!(picker.dir, d.path());
    }

    #[test]
    fn enter_confirms_files_only_in_open_file() {
        let (d, mut picker) = fixture("picker-confirm");
        picker.select_row(2); // a.txt
        picker.handle_key(&Key::Named(NamedKey::Enter), None);
        assert_eq!(picker.confirm.as_deref(), Some(d.path().join("a.txt").as_path()));

        let mut folder_picker = Picker::new(PickerMode::OpenFolder, d.path());
        folder_picker.select_row(1);
        folder_picker.handle_key(&Key::Named(NamedKey::Enter), None);
        assert_eq!(folder_picker.dir, d.path().join("src"));
        assert_eq!(folder_picker.confirm.as_deref(), Some(d.path().join("src").as_path()));
    }

    #[test]
    fn folder_modes_confirm_the_listed_folder_with_enter() {
        let (d, mut picker) = fixture("picker-folder-current");
        picker.mode = PickerMode::OpenFolder;
        picker.handle_key(&Key::Named(NamedKey::Enter), None);
        assert_eq!(picker.confirm.as_deref(), Some(d.path()));
    }

    #[test]
    fn escape_cancels() {
        let (_d, mut picker) = fixture("picker-cancel");
        assert!(picker.handle_key(&Key::Named(NamedKey::Escape), None));
        assert!(picker.cancel);
    }

    #[test]
    fn typed_paths_jump_and_report_errors() {
        let (d, mut picker) = fixture("picker-jump");
        picker.input.text = d.path().join("src").to_string_lossy().into_owned();
        picker.input.cursor = picker.input.text.len();
        picker.handle_key(&Key::Named(NamedKey::Enter), None);
        assert_eq!(picker.dir, d.path().join("src"));
        assert!(picker.error.is_none());

        picker.input.text = d.path().join("missing").to_string_lossy().into_owned();
        picker.input.cursor = picker.input.text.len();
        picker.handle_key(&Key::Named(NamedKey::Enter), None);
        assert!(picker.error.is_some(), "nonexistent path surfaces inline");
    }

    #[test]
    fn symlinked_directories_are_refused() {
        let (d, mut picker) = fixture("picker-symlink");
        let link = d.path().join("link");
        if std::os::unix::fs::symlink(d.path().join("src"), &link).is_err() {
            return; // filesystem without symlinks: nothing to check
        }
        assert!(!picker.navigate(&link));
        assert!(picker.error.as_deref().unwrap_or("").contains("symlink"));
        assert_eq!(picker.dir, d.path(), "stayed in the listed directory");
    }

    #[test]
    fn truncated_listings_are_flagged() {
        let (_d, mut picker) = fixture("picker-truncate");
        picker.reload_with_cap(1);
        assert_eq!(picker.entries().len(), 1);
        assert!(picker.truncated());
    }

    #[test]
    fn draw_paints_the_modal_with_rows() {
        let (d, mut picker) = fixture("picker-draw");
        let theme = crate::render::Theme::DARK_PLUS;
        let mut canvas = crate::render::Canvas::new(800, 600);
        let mut text = TextSystem::new();
        let window = Rect { x: 0.0, y: 0.0, w: 800.0, h: 600.0 };
        let effects = picker.draw(
            &mut canvas,
            &mut text,
            &theme,
            1.0,
            1.0,
            window,
            Pointer::default(),
            false,
        );
        assert!(effects.confirm.is_none());
        let modal = Picker::modal_rect(window);
        let ink = crate::ui::testutil::count_not_color_in(
            &canvas,
            theme.bg,
            modal.x as u32 + 2,
            modal.y as u32 + 2,
            (modal.x + modal.w) as u32 - 2,
            (modal.y + modal.h) as u32 - 2,
        );
        assert!(ink > 0, "modal chrome, path field and rows must be visible");
        drop(d);
    }

    #[test]
    fn modal_geometry_stays_inside_small_windows() {
        let modal = Picker::modal_rect(Rect { x: 0.0, y: 0.0, w: 200.0, h: 160.0 });
        assert!(modal.x >= 0.0 && modal.y >= 0.0);
        assert!(modal.x + modal.w <= 200.0 && modal.y + modal.h <= 160.0);
    }
}
