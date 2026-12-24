//! The plugin of xmide for the tools of WebAssembly.
//!
//! The language server, which the IDE starts and talks to itself, the kind of project and how
//! wasmtime writes an error are in its manifest (`xmide-plugin.toml`). The component finds what
//! can be run with wasmtime in a project, and says when wasmtime is not there.

mod exports;
mod runs;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use xm_plugin_api::guest::{self, LogLevel, MessageLevel, Plugin, files, process, run};

use runs::{Listed, Project};

/// How long the files of a project are read in one call. Every plugin waits meanwhile, and the
/// IDE stops one that takes five seconds.
const READING_TIME: Duration = Duration::from_secs(2);

/// Looks for wasmtime where the project is, this machine or another: a shell ends with the code
/// 127 for a program that is not there.
const LOOK: &str = "command -v wasmtime >/dev/null 2>&1 || exit 127";
const NOT_FOUND: i32 = 127;

#[derive(Default)]
struct State {
    /// What was read of each project, by its root.
    projects: HashMap<String, Project>,
    /// The shells that look for wasmtime, each with the root it is for.
    looking: HashMap<process::ProcessId, String>,
}

/// The component stays loaded between calls, and is called by one thread.
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

struct WasmTools;

/// Looks for wasmtime for the project at `root`: the answer comes to
/// [`Plugin::handle_process_exit`].
fn look_for_wasmtime(root: &str) {
    let options = process::SpawnOptions {
        program: "sh".into(),
        args: vec!["-c".into(), LOOK.into()],
        cwd: Some(root.to_owned()),
        env: Vec::new(),
    };
    match process::spawn_background(&options) {
        Ok(process) => {
            state().looking.insert(process, root.to_owned());
        }
        Err(error) => guest::log(LogLevel::Warn, &error),
    }
}

/// What the user reads when there is something to run in `root` and no wasmtime.
fn missing(root: &str) -> String {
    let name = Path::new(root).file_name().unwrap_or(root.as_ref());
    format!(
        "{} has WebAssembly that can be run with wasmtime, which is not installed, or is not in \
         the PATH. To get it: brew install wasmtime, or see https://wasmtime.dev",
        name.to_string_lossy()
    )
}

impl Plugin for WasmTools {
    fn discover_run_configurations(root: String, _project: String) {
        let listed = match files::list_files(&root, &runs::PATTERNS.map(str::to_owned)) {
            Ok(listed) => listed.into_iter(),
            Err(error) => {
                let text = format!("cannot look for what can be run in {root}: {error}");
                guest::log(LogLevel::Warn, &text);
                return;
            }
        };
        let listed = listed.map(|file| Listed {
            path: file.path,
            size: file.size,
            modified: file.modified,
        });
        let start = Instant::now();
        let mut state = state();
        let project = state.projects.entry(root.clone()).or_default();
        let found = project.find(
            &listed.collect::<Vec<_>>(),
            |path| files::read_file(&root, path).ok(),
            || start.elapsed() > READING_TIME,
        );
        let look = !found.is_empty() && !project.looked;
        project.looked |= look;
        drop(state);
        run::set_configurations(&root, &found);
        if look {
            look_for_wasmtime(&root);
        }
    }

    fn handle_project_closed(root: String, _project: String) {
        state().projects.remove(&root);
    }

    fn handle_process_exit(process: process::ProcessId, exit_code: Option<i32>) {
        let root = state().looking.remove(&process);
        if let Some(root) = root.filter(|_| exit_code == Some(NOT_FOUND)) {
            guest::show_message(MessageLevel::Warning, &missing(&root));
        }
    }
}

xm_plugin_api::export_plugin!(WasmTools);

#[cfg(test)]
mod tests {
    use xm_plugin_api::{Capability, Manifest};

    fn manifest() -> Manifest {
        Manifest::parse(include_str!("../xmide-plugin.toml")).expect("a manifest the IDE takes")
    }

    #[test]
    fn the_manifest_names_the_component_and_where_things_are_run() {
        let manifest = manifest();
        assert_eq!(
            manifest.entry.as_deref(),
            Some(std::path::Path::new("plugin.wasm"))
        );
        assert_eq!(manifest.capabilities, [Capability::Process]);
        let [project] = &manifest.projects[..] else {
            panic!("one kind of project");
        };
        // A folder with a file that is run is a project, or nothing would ask about it.
        for pattern in super::runs::PATTERNS {
            assert!(project.outer_markers.iter().any(|it| it == pattern));
        }
    }

    #[test]
    fn each_language_has_its_server_in_the_same_kind_of_project_with_how_to_get_it() {
        let manifest = manifest();
        let servers = manifest.language_servers.iter();
        let found: Vec<_> = servers
            .map(|it| (&it.languages[..], &it.projects[..], it.program.as_str()))
            .collect();
        let wasm = &["wasm".to_owned()][..];
        let expected = [
            (&["wat".to_owned()][..], wasm, "wat_server"),
            (&["wit".to_owned()][..], wasm, "wit-language-server"),
        ];
        assert_eq!(found, expected);
        for server in &manifest.language_servers {
            let install = server.install.as_deref().expect("how to get it");
            assert!(install.starts_with("cargo install ") && install.ends_with(&server.program));
        }
        // A folder with only WIT files is a project, or its server would have no root.
        let project = &manifest.projects[0];
        assert!(project.outer_markers.iter().any(|it| it == "*.wit"));
    }

    #[test]
    fn the_errors_of_wasmtime_with_a_place_are_read() {
        let manifest = manifest();
        let [errors] = &manifest.problems[..] else {
            panic!("one way to write a problem");
        };
        let [what, place] = &errors.lines[..] else {
            panic!("two lines");
        };
        let read = |line: &str, text: &str| {
            let line = regex::Regex::new(line).unwrap();
            let found = line.captures(text)?;
            let named = line.capture_names().flatten();
            Some(named.map(|it| found[it].to_owned()).collect::<Vec<_>>())
        };
        // As wasmtime 52.0.1 wrote it.
        let error = "Error: unknown func: failed to find name `$nope`";
        let message = "unknown func: failed to find name `$nope`";
        assert_eq!(read(what, error).unwrap(), [message]);
        let at = read(place, "     --> sub/a b.wat:3:10").unwrap();
        assert_eq!(at, ["sub/a b.wat", "3", "10"]);
        assert_eq!(read(place, "    3 |     call $nope))"), None);
    }

    #[test]
    fn a_missing_wasmtime_is_told_with_the_folder_and_how_to_get_it() {
        let text = super::missing("/work/demo");
        assert!(text.starts_with("demo has ") && text.contains("brew install wasmtime"));
    }
}
