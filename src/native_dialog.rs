//! Native OS file/folder dialogs (GTK/KDE chooser) run as a short-lived
//! subprocess: zenity → yad → kdialog, then the in-app picker as fallback.
//!
//! No new dependency: this is the same `std::process::Command` pattern the git
//! and terminal features already use. The dialog blocks only while the user is
//! choosing; `output()` waits for the process, so nothing leaks.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Which picker the user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    OpenFile,
    OpenFolder,
}

/// Supported native picker front-ends, in preference order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeTool {
    Zenity,
    Yad,
    Kdialog,
}

impl NativeTool {
    pub fn program(self) -> &'static str {
        match self {
            Self::Zenity => "zenity",
            Self::Yad => "yad",
            Self::Kdialog => "kdialog",
        }
    }
}

/// Preference order: GTK zenity, GTK yad, then KDE kdialog.
pub const CANDIDATES: [(&str, NativeTool); 3] = [
    ("zenity", NativeTool::Zenity),
    ("yad", NativeTool::Yad),
    ("kdialog", NativeTool::Kdialog),
];

/// One dialog command line (kept separate so argv is unit-testable).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogOutcome {
    Selected(PathBuf),
    /// The user pressed Cancel (or closed the dialog).
    Cancelled,
    /// The tool is missing, exited unexpectedly, or returned no usable path.
    Failed(String),
}

/// Result of trying the native picker before the in-app fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeAttempt {
    /// No native tool is installed: use the in-app picker.
    Unavailable,
    Selected(PathBuf),
    Cancelled,
    /// The tool failed: surface the error and use the in-app picker.
    Failed(String),
}

/// Pick the first installed candidate. `probe` reports whether a command name
/// exists (tests inject a fake).
pub fn detect_with(probe: impl Fn(&str) -> bool) -> Option<NativeTool> {
    CANDIDATES
        .iter()
        .find(|(name, _)| probe(name))
        .map(|(_, tool)| *tool)
}

/// Detect a picker on the real `PATH`.
#[cfg_attr(test, allow(dead_code))] // exercised by the release binary
pub fn detect() -> Option<NativeTool> {
    detect_with(on_path)
}

#[cfg_attr(test, allow(dead_code))] // exercised by the release binary
fn on_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| {
        let candidate = dir.join(name);
        match std::fs::metadata(&candidate) {
            Ok(meta) => is_executable(&meta),
            Err(_) => false,
        }
    })
}

#[cfg(unix)]
#[cfg_attr(test, allow(dead_code))] // exercised by the release binary
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.is_file() && meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    meta.is_file()
}

fn dir_argument(start: &Path) -> String {
    let mut text = start.to_string_lossy().into_owned();
    if !text.ends_with('/') {
        text.push('/');
    }
    text
}

/// Build the command for one tool/mode. `start` seeds the dialog's folder.
pub fn invocation(tool: NativeTool, kind: DialogKind, start: &Path, title: &str) -> Invocation {
    match tool {
        NativeTool::Zenity => {
            let mut args = vec!["--file-selection".to_owned(), format!("--title={title}")];
            if kind == DialogKind::OpenFolder {
                args.push("--directory".to_owned());
            }
            args.push(format!("--filename={}", dir_argument(start)));
            Invocation {
                program: tool.program().to_owned(),
                args,
            }
        }
        NativeTool::Yad => {
            let mut args = vec!["--file".to_owned(), format!("--title={title}")];
            if kind == DialogKind::OpenFolder {
                args.push("--directory".to_owned());
            }
            args.push(format!("--filename={}", dir_argument(start)));
            Invocation {
                program: tool.program().to_owned(),
                args,
            }
        }
        NativeTool::Kdialog => Invocation {
            program: tool.program().to_owned(),
            args: vec![
                "--title".to_owned(),
                title.to_owned(),
                match kind {
                    DialogKind::OpenFile => "--getopenfilename".to_owned(),
                    DialogKind::OpenFolder => "--getexistingdirectory".to_owned(),
                },
                start.to_string_lossy().into_owned(),
            ],
        },
    }
}

/// First non-empty line of stdout, when it is an absolute path.
pub fn parse_stdout(stdout: &str) -> Option<PathBuf> {
    let line = stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let path = PathBuf::from(line);
    path.is_absolute().then_some(path)
}

/// Map an exit code + streams to an outcome (shared by every tool).
pub fn classify(code: Option<i32>, stdout: &str, stderr: &str) -> DialogOutcome {
    match code {
        Some(0) => match parse_stdout(stdout) {
            Some(path) => DialogOutcome::Selected(path),
            None => DialogOutcome::Failed("the dialog returned no path".to_owned()),
        },
        // All three tools use exit 1 for Cancel/close.
        Some(1) => DialogOutcome::Cancelled,
        other => {
            let message = stderr
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("dialog failed");
            match other {
                Some(code) => DialogOutcome::Failed(format!("{message} (exit {code})")),
                None => DialogOutcome::Failed(format!("{message} (terminated by a signal)")),
            }
        }
    }
}

/// Map one finished/failed process to an outcome.
pub fn outcome(result: io::Result<Output>) -> DialogOutcome {
    match result {
        Ok(output) => classify(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        ),
        Err(e) => DialogOutcome::Failed(format!("could not run the dialog: {e}")),
    }
}

/// Run the dialog command and wait for it (modal-equivalent: it returns when
/// the user chooses, cancels, or the tool exits).
#[cfg_attr(test, allow(dead_code))] // exercised by the release binary
pub fn pick(tool: NativeTool, kind: DialogKind, start: &Path, title: &str) -> DialogOutcome {
    let invocation = invocation(tool, kind, start, title);
    outcome(run(&invocation))
}

#[cfg_attr(test, allow(dead_code))] // exercised by the release binary
fn run(invocation: &Invocation) -> io::Result<Output> {
    Command::new(&invocation.program)
        .args(&invocation.args)
        .output()
}

/// Try the installed native picker; `run_picker` is injected so tests never
/// open a GUI.
pub fn acquire(
    kind: DialogKind,
    start: &Path,
    title: &str,
    detect: impl FnOnce() -> Option<NativeTool>,
    run_picker: impl FnOnce(NativeTool, DialogKind, &Path, &str) -> DialogOutcome,
) -> NativeAttempt {
    match detect() {
        None => NativeAttempt::Unavailable,
        Some(tool) => match run_picker(tool, kind, start, title) {
            DialogOutcome::Selected(path) => NativeAttempt::Selected(path),
            DialogOutcome::Cancelled => NativeAttempt::Cancelled,
            DialogOutcome::Failed(e) => NativeAttempt::Failed(e),
        },
    }
}

/// Production entry point: detect on `PATH`, then run the chosen tool.
#[cfg_attr(test, allow(dead_code))] // exercised by the release binary
pub fn acquire_auto(kind: DialogKind, start: &Path, title: &str) -> NativeAttempt {
    acquire(kind, start, title, detect, pick)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    fn start() -> PathBuf {
        PathBuf::from("/home/user/project")
    }

    fn fake_output(code: i32, stdout: &str, stderr: &str) -> Output {
        Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[test]
    fn detection_prefers_zenity_then_yad_then_kdialog() {
        let all = |_: &str| true;
        assert_eq!(detect_with(all), Some(NativeTool::Zenity));
        assert_eq!(
            detect_with(|name| name != "zenity"),
            Some(NativeTool::Yad),
            "without zenity, yad wins over kdialog"
        );
        assert_eq!(
            detect_with(|name| name == "kdialog"),
            Some(NativeTool::Kdialog)
        );
        assert_eq!(detect_with(|_| false), None, "no tool installed");
    }

    #[test]
    fn argv_uses_a_file_selection_for_files() {
        let file = invocation(NativeTool::Yad, DialogKind::OpenFile, &start(), "Open File");
        assert_eq!(file.program, "yad");
        assert_eq!(
            file.args,
            vec![
                "--file",
                "--title=Open File",
                "--filename=/home/user/project/"
            ]
        );
        assert!(!file.args.iter().any(|arg| arg == "--directory"));

        let zenity = invocation(NativeTool::Zenity, DialogKind::OpenFile, &start(), "Open File");
        assert_eq!(zenity.program, "zenity");
        assert!(zenity.args.contains(&"--file-selection".to_owned()));
        assert!(!zenity.args.iter().any(|arg| arg == "--directory"));
    }

    #[test]
    fn argv_uses_a_directory_selection_for_folders() {
        for tool in [NativeTool::Zenity, NativeTool::Yad] {
            let inv = invocation(tool, DialogKind::OpenFolder, &start(), "Open Folder");
            assert!(inv.args.contains(&"--directory".to_owned()), "{tool:?}");
            assert!(inv.args.iter().any(|arg| arg == "--filename=/home/user/project/"));
        }

        let kdialog = invocation(NativeTool::Kdialog, DialogKind::OpenFolder, &start(), "Open Folder");
        assert_eq!(kdialog.program, "kdialog");
        assert_eq!(
            kdialog.args,
            vec!["--title", "Open Folder", "--getexistingdirectory", "/home/user/project"]
        );
        let kdialog_file = invocation(NativeTool::Kdialog, DialogKind::OpenFile, &start(), "Open File");
        assert!(kdialog_file.args.iter().any(|arg| arg == "--getopenfilename"));
    }

    #[test]
    fn start_directories_never_gain_a_double_slash() {
        let inv = invocation(NativeTool::Yad, DialogKind::OpenFolder, Path::new("/"), "Folders");
        assert!(inv.args.iter().any(|arg| arg == "--filename=/"));
    }

    #[test]
    fn stdout_parsing_takes_the_first_absolute_line() {
        assert_eq!(
            parse_stdout("  /home/user/file.txt \n"),
            Some(PathBuf::from("/home/user/file.txt"))
        );
        assert_eq!(
            parse_stdout("\n/home/user/first.txt\n"),
            Some(PathBuf::from("/home/user/first.txt"))
        );
        assert_eq!(
            parse_stdout("relative/path\n/home/user/first.txt\n"),
            None,
            "the first non-empty line wins and must be absolute"
        );
        assert_eq!(parse_stdout("\n \n"), None);
        assert_eq!(parse_stdout(""), None);
        assert_eq!(parse_stdout("./relative"), None, "relative paths are refused");
    }

    #[test]
    fn exit_codes_map_to_selected_cancelled_and_failed() {
        assert_eq!(
            classify(Some(0), "/tmp/a.txt\n", ""),
            DialogOutcome::Selected(PathBuf::from("/tmp/a.txt"))
        );
        assert_eq!(classify(Some(1), "", ""), DialogOutcome::Cancelled);
        assert_eq!(
            classify(Some(0), "", ""),
            DialogOutcome::Failed("the dialog returned no path".to_owned())
        );
        match classify(Some(2), "", "cannot open display\n") {
            DialogOutcome::Failed(message) => {
                assert!(message.contains("cannot open display"));
                assert!(message.contains("exit 2"));
            }
            other => panic!("expected failure, got {other:?}"),
        }
        match classify(None, "", "") {
            DialogOutcome::Failed(message) => assert!(message.contains("signal")),
            other => panic!("expected failure, got {other:?}"),
        }
    }

    #[test]
    fn spawn_errors_become_failures_not_panics() {
        let failed = outcome(Err(io::Error::new(io::ErrorKind::NotFound, "missing binary")));
        match failed {
            DialogOutcome::Failed(message) => assert!(message.contains("could not run the dialog")),
            other => panic!("expected failure, got {other:?}"),
        }
        assert_eq!(
            outcome(Ok(fake_output(0, "/tmp/chosen\n", ""))),
            DialogOutcome::Selected(PathBuf::from("/tmp/chosen"))
        );
        assert_eq!(outcome(Ok(fake_output(1, "", ""))), DialogOutcome::Cancelled);
    }

    #[test]
    fn acquire_falls_back_only_when_no_tool_or_on_failure() {
        let start = start();
        let unavailable = acquire(
            DialogKind::OpenFile,
            &start,
            "Open File",
            || None,
            |_, _, _, _| panic!("must not run a dialog without a tool"),
        );
        assert_eq!(unavailable, NativeAttempt::Unavailable);

        let selected = acquire(
            DialogKind::OpenFile,
            &start,
            "Open File",
            || Some(NativeTool::Yad),
            |tool, kind, path, title| {
                assert_eq!(tool, NativeTool::Yad);
                assert_eq!(kind, DialogKind::OpenFile);
                assert_eq!(path, Path::new("/home/user/project"));
                assert_eq!(title, "Open File");
                DialogOutcome::Selected(PathBuf::from("/tmp/picked"))
            },
        );
        assert_eq!(selected, NativeAttempt::Selected(PathBuf::from("/tmp/picked")));

        let cancelled = acquire(
            DialogKind::OpenFolder,
            &start,
            "Open Folder",
            || Some(NativeTool::Kdialog),
            |_, _, _, _| DialogOutcome::Cancelled,
        );
        assert_eq!(cancelled, NativeAttempt::Cancelled);

        let failed = acquire(
            DialogKind::OpenFolder,
            &start,
            "Open Folder",
            || Some(NativeTool::Kdialog),
            |_, _, _, _| DialogOutcome::Failed("boom".to_owned()),
        );
        assert_eq!(failed, NativeAttempt::Failed("boom".to_owned()));
    }
}
