//! The plugin of xmide for the tools of WebAssembly.
//!
//! The language server, which the IDE starts and talks to itself, the kind of project and how
//! wasmtime writes an error are in its manifest (`xmide-plugin.toml`). The component finds what
//! can be run with wasmtime in a project, and says when wasmtime is not there. It lists the
//! scripts of tests (`*.wast`) as tests, and runs them with `wasmtime wast`. For each folder of
//! WIT files it offers to fetch the packages they name, with wkg.

mod exports;
mod packages;
mod runs;
mod wast;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use xm_plugin_api::guest::{
    self, LogLevel, MessageLevel, Plugin, files, process, run, tests as testing,
};

use runs::{Listed, Project};
use wast::{Run, Running};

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
    /// The runs of tests that are not finished.
    runs: HashMap<testing::RunId, Run>,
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

/// The scripts of tests in the project at `root`, by their paths from it.
fn scripts(root: &str) -> Result<Vec<String>, String> {
    let listed = files::list_files(root, &[wast::PATTERN.to_owned()])?;
    Ok(listed.into_iter().map(|file| file.path).collect())
}

/// Starts the next script of a run, or finishes it when none is left. One that cannot be
/// started has failed, and the run goes on.
fn go_on(run: testing::RunId) {
    let mut state = state();
    let Some(going) = state.runs.get_mut(&run) else {
        return;
    };
    while let Some(path) = going.waiting.pop_front() {
        let options = process::SpawnOptions {
            program: runs::PROGRAM.into(),
            args: wast::arguments(&path),
            cwd: Some(going.root.clone()),
            env: Vec::new(),
        };
        testing::output(
            run,
            &format!("{} {}\n", runs::PROGRAM, options.args.join(" ")),
        );
        match process::spawn_background(&options) {
            Ok(process) => {
                let running = testing::TestState::Running;
                testing::report(run, &path, &wast::starting(running));
                going.running = Some(Running {
                    process,
                    path,
                    output: Vec::new(),
                    since: Instant::now(),
                });
                return;
            }
            Err(error) => {
                testing::output(run, &format!("{error}\n"));
                testing::report(run, &path, &wast::not_started(&error));
            }
        }
    }
    state.runs.remove(&run);
    drop(state);
    testing::finish(run);
}

/// Stops a run: what it is on is killed, and the rest is not run.
fn stop(run: testing::RunId) {
    let stopped = state().runs.remove(&run);
    if let Some(running) = stopped.and_then(|it| it.running) {
        process::kill(running.process);
    }
    testing::finish(run);
}

/// What fetches the packages that each WIT package of the project at `root` names.
fn fetches(root: &str) -> Vec<run::RunConfiguration> {
    let listed = files::list_files(root, &[packages::PATTERN.to_owned()]);
    let listed = listed.unwrap_or_else(|error| {
        let text = format!("cannot look for the WIT packages of {root}: {error}");
        guest::log(LogLevel::Warn, &text);
        Vec::new()
    });
    let folders = packages::folders(listed.iter().map(|file| file.path.as_str()));
    let fetch = |folder| packages::configuration(root, folder);
    folders.into_iter().filter_map(fetch).collect()
}

impl Plugin for WasmTools {
    fn discover_tests(root: String, _project: String) {
        match scripts(&root) {
            Ok(paths) => testing::set_items(&root, &wast::items(&root, paths)),
            Err(error) => {
                let text = format!("cannot look for the tests of {root}: {error}");
                guest::log(LogLevel::Warn, &text);
            }
        }
    }

    fn run_tests(run: testing::RunId, root: String, chosen: Vec<String>) {
        // Without any, all of them: those that are there now.
        let paths = match chosen.is_empty() {
            false => Ok(chosen),
            true => scripts(&root),
        };
        match paths {
            Ok(paths) => {
                state().runs.insert(run, Run::new(root, paths));
                go_on(run);
            }
            Err(error) => {
                testing::output(run, &format!("cannot look for the tests: {error}\n"));
                testing::finish(run);
            }
        }
    }

    fn cancel_test_run(run: testing::RunId) {
        stop(run);
    }

    fn handle_process_output(
        process: process::ProcessId,
        _output: process::OutputStream,
        bytes: Vec<u8>,
    ) {
        let mut state = state();
        let of_process = |(_, run): &(&testing::RunId, &mut Run)| {
            run.running.as_ref().is_some_and(|it| it.process == process)
        };
        if let Some((run, going)) = state.runs.iter_mut().find(of_process) {
            testing::output(*run, &String::from_utf8_lossy(&bytes));
            going.running.as_mut().unwrap().output.extend(bytes);
        }
    }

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
        let mut found = found;
        found.extend(fetches(&root));
        run::set_configurations(&root, &found);
        if look {
            look_for_wasmtime(&root);
        }
    }

    fn handle_project_closed(root: String, _project: String) {
        let mut state = state();
        state.projects.remove(&root);
        let runs = state.runs.iter().filter(|(_, run)| run.root == root);
        let runs: Vec<_> = runs.map(|(run, _)| *run).collect();
        drop(state);
        runs.into_iter().for_each(stop);
    }

    fn handle_process_exit(process: process::ProcessId, exit_code: Option<i32>) {
        let mut state = state();
        if let Some(root) = state.looking.remove(&process) {
            drop(state);
            if exit_code == Some(NOT_FOUND) {
                guest::show_message(MessageLevel::Warning, &missing(&root));
            }
            return;
        }
        // The script of a run ended: it says how it went, and the next one is started. Of a
        // run that was stopped nothing is known any more.
        let ended = state.runs.iter_mut().find_map(|(run, going)| {
            let running = going.running.take_if(|it| it.process == process)?;
            Some((*run, going.root.clone(), running))
        });
        drop(state);
        if let Some((run, root, running)) = ended {
            let output = String::from_utf8_lossy(&running.output);
            let result = wast::outcome(&root, &running.path, exit_code, &output, running.since);
            testing::report(run, &running.path, &result);
            go_on(run);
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
        // The tests are found in the same projects, where a script is a marker.
        assert_eq!(manifest.tests.as_ref().unwrap().projects, ["wasm"]);
        let [project] = &manifest.projects[..] else {
            panic!("one kind of project");
        };
        // A folder with a file that is run is a project, or nothing would ask about it.
        let read = [super::wast::PATTERN, super::packages::PATTERN];
        for pattern in super::runs::PATTERNS.into_iter().chain(read) {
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
    fn the_debugger_is_started_when_wasmtime_says_where_it_waits() {
        let manifest = manifest();
        let [debugger] = &manifest.debuggers[..] else {
            panic!("one debugger");
        };
        assert_eq!(
            (debugger.id.as_str(), &debugger.languages[..]),
            ("wasmtime", &["rust".to_owned()][..])
        );
        let adapter = debugger.adapter.as_ref().expect("an adapter");
        assert!(adapter.install.is_some() && adapter.args[1].contains("exec lldb-dap"));
        // As wasmtime 52.0.1 wrote it, and the line after it, which is not the one.
        let line = regex::Regex::new(adapter.ready.as_deref().unwrap()).unwrap();
        let found = line.captures("Debugger: Debugger listening on 127.0.0.1:39579");
        assert_eq!(&found.unwrap()["address"], "127.0.0.1:39579");
        let next = "Debugger: In LLDB, attach with: process connect --plugin wasm \
                    connect://127.0.0.1:39579";
        assert!(!line.is_match(next));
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
