# ark

ark is an ultra-lightweight, agent-first desktop code editor for Linux. Humans
view code while AI agents edit it. The only human-writable project surfaces are
whitelisted config files such as `.env`, YAML, and TOML.

ark is rendered entirely on the CPU with Rust-native windowing and software
rasterization. It does not embed a browser, webview, GPU renderer, or LSP.

## Features

- Read-only code viewer with syntax highlighting and text selection
- Real terminal tabs powered by PTYs
- Terminal text selection and clipboard copy
- Agent launcher tabs for tools such as OpenCode
- Live filesystem refresh
- Git status badges and per-file diff marks
- Commit and push panel
- Title-bar File menu (new file, new folder, new window, open file, open folder)
- Welcome window with four Start actions
- Whitelisted `.env`, YAML, and TOML config editors
- Bundled fonts only
- Bounded caches and terminal scrollback

## Requirements

- Linux x86_64
- Wayland or X11
- `git` for repository features
- A supported shell such as `bash` or `fish`

Rust is only required for source/developer installs.

## Install

### Prebuilt release

Download the latest Linux release from:

<https://github.com/kushagrapokera/ark/releases>

The `0.1.0-beta` release adds a one-line installer:

```bash
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/kushagrapokera/ark/releases/latest/download/ark-installer.sh | sh
```

### Developer install

Build and run from the source tree:

```bash
cargo run --release -- .
```

Install a development build next to the release app:

```bash
./install.sh --user   # installs the `ark-test` command
ark-test .
```

To reinstall an existing `target/release/ark` without rebuilding:

```bash
ARK_SKIP_BUILD=1 ./install.sh --user
```

`ARK_CMD` overrides the installed command name. The release installer keeps
`ark`, so a source install never replaces the app you installed.

> KDE's archiver may be installed as `/usr/bin/ark`. Only `ARK_CMD=ark` source
> installs shadow it; the default `ark-test` keeps the two separate.

## Usage

```bash
ark .                 # the installed release app
ark /path/to/project
ark-test .            # a source development build
ark --version
ark --help
```

### UI zoom

- `Ctrl++` increases the whole-UI scale.
- `Ctrl+-` decreases it.
- `Ctrl+wheel down` increases it; `Ctrl+wheel up` decreases it.

Zoom ranges from **75% to 150%** in 10% steps and resets when ark restarts.

### File menu and new windows

- **File** in the title bar opens New File, New Folder, New Ark Window, Open
  File and Open Folder.
- `Ctrl+Shift+N` opens a new ark window with the welcome screen: exactly New
  File, New Folder, Open File and Open Folder.
- New File/New Folder on the welcome screen ask for a parent folder first, then
  the usual inline name prompt appears.
- Open File/Open Folder use the desktop's native chooser (zenity, yad, or
  kdialog, whichever is installed) starting at the project root (`$HOME` on the
  welcome window); a file outside the current root re-roots the window to its
  folder. With no native tool, or if it fails, ark falls back to its in-app
  picker (`Esc` cancels).
- Each window is its own process, so one window never blocks another.

### Terminal shortcuts

- `Ctrl+T` — open a new terminal tab
- Drag — select terminal text
- `Ctrl+Shift+C` — copy terminal selection
- `Ctrl+Shift+V` — paste into the terminal
- `Ctrl+C` — send SIGINT to the terminal application

## Updates

When an update is available, a blue **Update** button appears on the right of
the title bar and opens the update panel; with nothing pending it stays hidden.

The initial beta supports downloading the latest release. The planned `0.1.0`
release adds an in-app **Update** button with verified download, atomic install,
and restart-to-finish behavior.

## Known limitations

- Linux x86_64 is the first supported platform.
- Code files are read-only for humans by design.
- No LSP integration.
- No GPU renderer or webview.
- Project configuration lives in `ark.toml` at the repository root.

## License

MIT. See [LICENSE](LICENSE).
