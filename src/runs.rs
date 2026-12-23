//! What can be run in each project: what was read of its files, and how wasmtime is told.
//! Nothing here calls the IDE.

use std::collections::HashMap;

use xm_plugin_api::guest::run::RunConfiguration;

use crate::exports::{self, Uses};

/// What runs the files.
pub const PROGRAM: &str = "wasmtime";

/// The files that are read, by their names.
pub const PATTERNS: [&str; 2] = ["*.wat", "*.wasm"];

/// The largest file the IDE gives, in bytes.
const MAX_SIZE: u64 = 8 * 1024 * 1024;

/// Where what answers HTTP is served. wasmtime by itself would let other machines in.
const ADDRESS: &str = "127.0.0.1:8080";

/// A file of a project, as the IDE lists it.
pub struct Listed {
    pub path: String,
    pub size: u64,
    pub modified: Option<u64>,
}

/// What was read of the files of a project, so that only those that change are read again.
#[derive(Default)]
pub struct Project {
    /// By path, with the size and the time of the file then.
    known: HashMap<String, (u64, Option<u64>, Uses)>,
    /// Whether it was looked for wasmtime: once there is something to run.
    pub looked: bool,
}

impl Project {
    /// What can be run of `files`. `read` gives what is in one, or nothing if it cannot be read
    /// now. Once `is_late`, only what is known already is taken: the rest is read when the IDE
    /// asks again.
    pub fn find(
        &mut self,
        files: &[Listed],
        mut read: impl FnMut(&str) -> Option<Vec<u8>>,
        mut is_late: impl FnMut() -> bool,
    ) -> Vec<RunConfiguration> {
        let mut old = std::mem::take(&mut self.known);
        let mut found = Vec::new();
        for file in files.iter().filter(|file| file.size <= MAX_SIZE) {
            let same = |known: &(u64, Option<u64>, Uses)| {
                known.0 == file.size && known.1 == file.modified && file.modified.is_some()
            };
            let known = old.remove(&file.path).filter(same).map(|known| known.2);
            let uses = known.or_else(|| {
                if is_late() {
                    return None;
                }
                let bytes = read(&file.path)?;
                Some(match file.path.ends_with(".wat") {
                    true => exports::of_text(&String::from_utf8_lossy(&bytes)),
                    false => exports::of_binary(&bytes),
                })
            });
            let Some(uses) = uses else {
                continue;
            };
            let known = (file.size, file.modified, uses);
            self.known.insert(file.path.clone(), known);
            if uses.run {
                found.push(configuration(&file.path, false));
            }
            if uses.serve {
                found.push(configuration(&file.path, true));
            }
        }
        found
    }
}

/// How the file at `path` is run, or served.
fn configuration(path: &str, serve: bool) -> RunConfiguration {
    // Not to be taken for an option.
    let file = match path.starts_with('-') {
        true => format!("./{path}"),
        false => path.to_owned(),
    };
    let (id, label, args) = match serve {
        false => (
            format!("run:{path}"),
            path.to_owned(),
            vec!["run".into(), file],
        ),
        // Most components also ask for what a command has, such as the clock and the output,
        // which serving alone does not give. It opens no files and no connections to them.
        true => (
            format!("serve:{path}"),
            format!("{path} (serve)"),
            ["serve", "--addr", ADDRESS, "-S", "cli"]
                .map(str::to_owned)
                .into_iter()
                .chain([file])
                .collect(),
        ),
    };
    RunConfiguration {
        id,
        label,
        program: PROGRAM.into(),
        args,
        // The root, where the paths of the files are from.
        cwd: None,
        env: Vec::new(),
        debug: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMAND: &str = r#"(module (func (export "_start")))"#;

    fn file(path: &str, modified: u64) -> Listed {
        Listed {
            path: path.into(),
            size: 10,
            modified: Some(modified),
        }
    }

    fn ids(found: &[RunConfiguration]) -> Vec<&str> {
        found.iter().map(|it| it.id.as_str()).collect()
    }

    #[test]
    fn commands_are_run_and_what_answers_http_is_served_on_this_machine_only() {
        let both = r#"(component (export "wasi:cli/run@0.2.0" (instance 0))
            (export "wasi:http/incoming-handler@0.2.0" (instance 0)))"#;
        let read = |path: &str| {
            Some(match path {
                "a.wasm" => wat::parse_str(COMMAND).unwrap(),
                "b/both.wat" => both.into(),
                "lib.wat" => "(module)".into(),
                _ => COMMAND.into(),
            })
        };
        let files = ["-x.wat", "a.wasm", "b/both.wat", "lib.wat"].map(|path| file(path, 1));
        let found = Project::default().find(&files, read, || false);
        let shown: Vec<_> = found
            .iter()
            .map(|it| (it.label.as_str(), it.args.join(" ")))
            .collect();
        let expected = [
            ("-x.wat", "run ./-x.wat"),
            ("a.wasm", "run a.wasm"),
            ("b/both.wat", "run b/both.wat"),
            (
                "b/both.wat (serve)",
                "serve --addr 127.0.0.1:8080 -S cli b/both.wat",
            ),
        ];
        assert_eq!(
            shown,
            expected.map(|(label, args)| (label, args.to_owned()))
        );
        assert_eq!(ids(&found)[2..], ["run:b/both.wat", "serve:b/both.wat"]);
    }

    #[test]
    fn only_the_files_that_changed_are_read_again_and_large_ones_never() {
        let mut project = Project::default();
        let mut find = |files: &[Listed], late: bool| {
            let mut read = Vec::new();
            let found = project.find(
                files,
                |path| {
                    read.push(path.to_owned());
                    Some(COMMAND.into())
                },
                || late,
            );
            (ids(&found).len(), read)
        };
        let large = Listed {
            size: MAX_SIZE + 1,
            ..file("large.wat", 1)
        };
        let mut files = vec![file("a.wat", 1), file("b.wat", 1), large];
        assert_eq!(find(&files, false).1, ["a.wat", "b.wat"]);
        files[1].modified = Some(2);
        assert_eq!(find(&files, false), (2, vec!["b.wat".to_owned()]));
        // Without time, what is known is offered, and the rest when there is.
        files.push(file("c.wat", 1));
        assert_eq!(find(&files, true), (2, vec![]));
        assert_eq!(find(&files, false), (3, vec!["c.wat".to_owned()]));
    }

    #[test]
    fn a_file_that_cannot_be_read_now_is_tried_again() {
        let mut project = Project::default();
        let files = [file("a.wat", 1)];
        assert!(project.find(&files, |_| None, || false).is_empty());
        let found = project.find(&files, |_| Some(COMMAND.into()), || false);
        assert_eq!(ids(&found), ["run:a.wat"]);
    }
}
