//! The scripts of the tests of WebAssembly (`*.wast`) as tests: which they are, how wasmtime is
//! told to run one, and what it says of one that fails. Nothing here calls the IDE.

use std::collections::VecDeque;
use std::path::Path;
use std::time::Instant;

use xm_plugin_api::guest::tests::{TestItem, TestResult, TestState};

/// The files that are tests, by their names.
pub const PATTERN: &str = "*.wast";

/// What wasmtime says before the line of the directive that failed, and the path of the file.
const DIRECTIVE: &str = "failed directive on ";

/// What it says before the place of an error in the text: the path, the line and the column.
const PLACE: &str = "--> ";

/// Where `path`, from the root, is on disk.
fn absolute(root: &str, path: &str) -> String {
    Path::new(root).join(path).to_string_lossy().into_owned()
}

/// A test for each file: wasmtime stops a script at the first directive that fails, and says
/// nothing of those that pass, so the directives cannot be told apart.
pub fn items(root: &str, paths: impl IntoIterator<Item = String>) -> Vec<TestItem> {
    let item = |path: String| TestItem {
        file: Some(absolute(root, &path)),
        line: Some(0),
        label: path.clone(),
        parent: None,
        id: path,
    };
    paths.into_iter().map(item).collect()
}

/// What wasmtime is started with for the script at `path`.
pub fn arguments(path: &str) -> Vec<String> {
    // Not to be taken for an option.
    let file = match path.starts_with('-') {
        true => format!("./{path}"),
        false => path.to_owned(),
    };
    vec!["wast".into(), file]
}

/// The line that `text` ends with, from 0, if it ends as `:line` or `:line:column`.
fn line_at_end(text: &str) -> Option<u32> {
    let mut numbers = text.rsplit(':').map(|it| it.trim().parse::<u32>());
    let (last, before) = (numbers.next()?.ok()?, numbers.next());
    // With a column, the line is the number before it.
    let line = before.and_then(Result::ok).unwrap_or(last);
    line.checked_sub(1)
}

/// Why a script failed, and the line of it where, from what wasmtime printed. It writes the
/// cause as a numbered list, with what it ran first: that one only says the place.
pub fn failure(output: &str) -> (String, Option<u32>) {
    let cause = output.split_once("Caused by:").map_or(output, |it| it.1);
    let mut line = None;
    let mut message = Vec::new();
    for text in cause.lines() {
        let trimmed = text.trim_start();
        // `0: `, `1: `, before each cause of the list.
        let numbered = trimmed.split_once(": ").filter(|(number, _)| {
            !number.is_empty() && number.bytes().all(|it| it.is_ascii_digit())
        });
        let said = numbered.map_or(trimmed, |it| it.1);
        if let Some(place) = said.strip_prefix(DIRECTIVE) {
            line = line.or(line_at_end(place));
        } else if let Some(place) = said.strip_prefix(PLACE) {
            line = line.or(line_at_end(place));
        } else if numbered.is_some() || message.is_empty() {
            message.push(said.trim_end().to_owned());
        } else {
            // What goes on below a cause keeps how far in it is written, as a table does.
            message.push(text.trim_end().to_owned());
        }
    }
    let message = message.join("\n").trim().to_owned();
    (message, line)
}

/// How the script at `path` went, by the code wasmtime ended with and what it printed.
pub fn outcome(
    root: &str,
    path: &str,
    code: Option<i32>,
    output: &str,
    since: Instant,
) -> TestResult {
    let duration_ms = Some(since.elapsed().as_millis().try_into().unwrap_or(u64::MAX));
    if code == Some(0) {
        return TestResult {
            state: TestState::Passed,
            message: None,
            file: None,
            line: None,
            duration_ms,
        };
    }
    let (message, line) = failure(output);
    let message = match (message.is_empty(), code) {
        (false, _) => message,
        (true, Some(code)) => format!("wasmtime ended with the code {code}"),
        (true, None) => "wasmtime was stopped".into(),
    };
    TestResult {
        state: TestState::Failed,
        message: Some(message),
        // The line is only taken with the file.
        file: line.map(|_| absolute(root, path)),
        line,
        duration_ms,
    }
}

/// A script that has started, or any state that says nothing else.
pub fn starting(state: TestState) -> TestResult {
    TestResult {
        state,
        message: None,
        file: None,
        line: None,
        duration_ms: None,
    }
}

/// A script that could not be started: `why` is what the IDE said.
pub fn not_started(why: &str) -> TestResult {
    let message = format!(
        "wasmtime was not started: {why}. To get it: brew install wasmtime, or see \
         https://wasmtime.dev"
    );
    TestResult {
        state: TestState::Failed,
        message: Some(message),
        file: None,
        line: None,
        duration_ms: None,
    }
}

/// The script that a run is on, and the process that runs it.
pub struct Running {
    /// As the IDE names it.
    pub process: u64,
    pub path: String,
    /// What it printed so far.
    pub output: Vec<u8>,
    pub since: Instant,
}

/// A run of tests: one script at a time, so that what each prints is not mixed.
pub struct Run {
    pub root: String,
    /// The scripts still to be run, in order.
    pub waiting: VecDeque<String>,
    pub running: Option<Running>,
}

impl Run {
    pub fn new(root: String, paths: Vec<String>) -> Self {
        Run {
            root,
            waiting: paths.into(),
            running: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // As wasmtime 52.0.1 wrote them.
    const ASSERTION: &str = "Error: failed to run script file 'sub/bad.wast'

Caused by:
    0: failed directive on sub/bad.wast:4
    1: result 0 didn't match
    2: expected                  5 / 0x0000000000000005
       actual                    4 / 0x0000000000000004
";
    const SYNTAX: &str = "Error: failed to run script file 'syn.wast'

Caused by:
    expected `)`
         --> syn.wast:4:1
          |
        4 |
          | ^
";

    #[test]
    fn each_script_is_a_test_at_the_top_of_its_file() {
        let found = items("/work", ["a.wast".to_owned(), "sub/b.wast".to_owned()]);
        let shown: Vec<_> = found
            .iter()
            .map(|it| (it.id.as_str(), it.label.as_str(), it.file.as_deref()))
            .collect();
        let expected = [
            ("a.wast", "a.wast", Some("/work/a.wast")),
            ("sub/b.wast", "sub/b.wast", Some("/work/sub/b.wast")),
        ];
        assert_eq!(shown, expected);
        assert!(
            found
                .iter()
                .all(|it| it.parent.is_none() && it.line == Some(0))
        );
        assert_eq!(arguments("sub/b.wast"), ["wast", "sub/b.wast"]);
        assert_eq!(arguments("-x.wast"), ["wast", "./-x.wast"]);
    }

    #[test]
    fn an_assertion_that_fails_says_why_and_its_line() {
        let (message, line) = failure(ASSERTION);
        let expected = "result 0 didn't match\n\
                        expected                  5 / 0x0000000000000005\n       \
                        actual                    4 / 0x0000000000000004";
        assert_eq!(message, expected);
        assert_eq!(line, Some(3));
        let result = outcome("/work", "sub/bad.wast", Some(1), ASSERTION, Instant::now());
        assert_eq!(result.state, TestState::Failed);
        assert_eq!(result.file.as_deref(), Some("/work/sub/bad.wast"));
        assert_eq!(result.line, Some(3));
    }

    #[test]
    fn an_error_in_the_text_says_why_and_its_line() {
        let (message, line) = failure(SYNTAX);
        assert!(message.starts_with("expected `)`"), "{message}");
        assert_eq!(line, Some(3));
    }

    #[test]
    fn a_script_passes_with_the_code_0_and_fails_with_any_other_also_without_a_reason() {
        let passed = outcome("/work", "a.wast", Some(0), "", Instant::now());
        assert_eq!((passed.state, passed.message), (TestState::Passed, None));
        let failed = outcome("/work", "a.wast", Some(3), "", Instant::now());
        assert_eq!(failed.state, TestState::Failed);
        assert_eq!(
            failed.message.as_deref(),
            Some("wasmtime ended with the code 3")
        );
        assert_eq!((failed.file, failed.line), (None, None));
        let stopped = outcome("/work", "a.wast", None, "", Instant::now());
        assert_eq!(stopped.message.as_deref(), Some("wasmtime was stopped"));
        // What it says without a list of causes is the reason.
        let other = outcome(
            "/work",
            "a.wast",
            Some(1),
            "Error: no such file\n",
            Instant::now(),
        );
        assert_eq!(other.message.as_deref(), Some("Error: no such file"));
        assert!(
            not_started("no program")
                .message
                .unwrap()
                .contains("brew install wasmtime")
        );
    }
}
