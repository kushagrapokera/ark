# Changelog

All notable changes to ark are documented here.

## 0.1.2 — 2026-12-01

- Fix the app icon: it now ships as `ark-editor` and the launcher uses the
  absolute installed PNG, so KDE's Ark archiver icon can no longer shadow it.
  The icon is regenerated from `logo.png`.

## 0.1.1 — 2026-12-01

- `Ctrl+Shift+N` and File → New Ark Window open a separate welcome window with
  exactly four actions: New File, New Folder, Open File, Open Folder.
- Title-bar File menu: New File, New Folder, New Ark Window, Open File, Open
  Folder. The File button now sits at the left edge next to the logo.
- Open File/Open Folder and the welcome screen's parent-folder choice use the
  desktop's native chooser (zenity, yad, or kdialog) with the in-app picker as
  fallback. No new dependency.
- The update control is a blue "Update" pill shown only while an update exists.
- Under the hood: keyboard routing is unit-tested with a live PTY, window
  re-rooting is covered (watcher, tabs, git), and overlay click gating stops
  menu/picker clicks from reaching the terminal beneath.

## 0.1.0-beta — 2026-11-27

- Initial public Linux x86_64 beta.
- Read-only code viewer with syntax highlighting, search, and selection.
- Real terminal tabs with drag selection and clipboard copy.
- Clean terminal background rendering and blinking carets.
- Agent launcher tabs for tools such as OpenCode.
- Live filesystem refresh.
- Git status badges and per-file diff marks.
- Commit and push panel.
- Whitelisted `.env`, YAML, and TOML config editors.
- Bundled fonts and bounded caches.
