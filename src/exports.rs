//! What can be done with a file of WebAssembly, by what it exports: nothing here calls the IDE.

use wasmparser::{Parser, Payload};

/// What wasmtime can do with a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    /// It is a command, for `wasmtime run`.
    pub run: bool,
    /// It answers HTTP, for `wasmtime serve`.
    pub serve: bool,
    /// It says which lines of which source it was built from, for a debugger.
    pub debug: bool,
}

impl Uses {
    /// Takes a name that a module exports.
    fn module_exports(&mut self, name: &str) {
        self.run |= name == "_start";
    }

    /// Takes a name that a component exports: of an interface, with any version of it.
    fn component_exports(&mut self, name: &str) {
        let interface = name
            .split_once('@')
            .map_or(name, |(interface, _)| interface);
        self.run |= interface == "wasi:cli/run";
        // The first until WASI 0.2, the second from 0.3.
        self.serve |= matches!(
            interface,
            "wasi:http/incoming-handler" | "wasi:http/handler"
        );
    }
}

/// The section with the debug information of a module, in the format DWARF.
const DEBUG_INFO: &str = ".debug_info";

/// What can be done with a `.wasm` file. Of one that is not valid, what was read of it says.
pub fn of_binary(bytes: &[u8]) -> Uses {
    let mut uses = Uses::default();
    // A component has modules and components inside, whose exports are not its own.
    let mut depth = 0;
    for payload in Parser::new(0).parse_all(bytes) {
        match payload {
            Ok(Payload::Version { .. }) => depth += 1,
            Ok(Payload::End(_)) => depth -= 1,
            Ok(Payload::ExportSection(exports)) if depth == 1 => {
                let exports = exports.into_iter().flatten();
                exports.for_each(|export| uses.module_exports(export.name));
            }
            // Of the file or of a module inside it: that is where a compiler leaves it.
            Ok(Payload::CustomSection(section)) if section.name() == DEBUG_INFO => {
                uses.debug = true;
            }
            Ok(Payload::ComponentExportSection(exports)) if depth == 1 => {
                let exports = exports.into_iter().flatten();
                exports.for_each(|export| uses.component_exports(export.name.name));
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    uses
}

/// What can be done with a `.wat` file. Only words, strings and parentheses are read, so that
/// one with an error is still offered: running it is how wasmtime says what is wrong.
pub fn of_text(text: &str) -> Uses {
    let mut uses = Uses::default();
    // The first word of each parenthesis that is open, once it is read.
    let mut open: Vec<Option<&str>> = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '(' if rest.starts_with("(;") => comment(rest),
            ';' if rest.starts_with(";;") => rest.find('\n').unwrap_or(rest.len()),
            '(' => {
                open.push(None);
                1
            }
            ')' => {
                open.pop();
                1
            }
            '"' => {
                let length = string(rest);
                let name = rest[1..length].trim_end_matches('"');
                if let Some((Some("export"), around)) = open.split_last() {
                    exported(&mut uses, around, name);
                }
                length
            }
            _ if first.is_whitespace() => first.len_utf8(),
            _ => {
                let ends = |it: char| it.is_whitespace() || matches!(it, '(' | ')' | '"' | ';');
                // A lone `;` is no word: it is passed over.
                let length = rest.find(ends).unwrap_or(rest.len()).max(first.len_utf8());
                if let Some(word @ None) = open.last_mut() {
                    *word = Some(&rest[..length]);
                }
                length
            }
        };
        rest = &rest[length..];
    }
    uses
}

/// Takes the name of an export inside the parentheses `around`. It counts if it is of the module
/// or the component of the file, written apart, `(export "_start" (func $main))`, or in what is
/// exported, `(func (export "_start"))`.
fn exported(uses: &mut Uses, around: &[Option<&str>], name: &str) {
    match around {
        // A file can have the fields of a module without `(module`.
        [] | [Some("func" | "module")] | [Some("module"), Some("func")] => {
            uses.module_exports(name);
        }
        [Some("component")] | [Some("component"), Some("instance")] => {
            uses.component_exports(name);
        }
        _ => {}
    }
}

/// How long the string at the start of `text` is, with its quotes.
fn string(text: &str) -> usize {
    let mut escaped = false;
    for (at, byte) in text.bytes().enumerate().skip(1) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return at + 1,
            _ => {}
        }
    }
    text.len()
}

/// How long the block comment at the start of `text` is, with those inside it.
fn comment(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut at, mut depth) = (0, 0);
    while at < bytes.len() {
        match &bytes[at..] {
            [b'(', b';', ..] => (at, depth) = (at + 2, depth + 1),
            [b';', b')', ..] => (at, depth) = (at + 2, depth - 1),
            _ => at += 1,
        }
        if depth == 0 {
            return at;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: Uses = Uses {
        run: true,
        serve: false,
        debug: false,
    };
    const SERVE: Uses = Uses {
        run: false,
        serve: true,
        debug: false,
    };

    /// A component that exports an interface with the function `run`, as `name`.
    fn component(name: &str) -> String {
        format!(
            r#"(component
                (core module $m (func (export "_start")) (func (export "f")))
                (core instance $i (instantiate $m))
                (func $f (canon lift (core func $i "f")))
                (instance $it (export "run" (func $f)))
                (export "{name}" (instance $it)))"#
        )
    }

    #[test]
    fn a_file_is_run_or_served_by_what_it_exports_as_text_and_as_binary() {
        let cases = [
            (r#"(module (func (export "_start")))"#.to_owned(), RUN),
            (
                r#"(module $a (func $main) (export "_start" (func $main)))"#.into(),
                RUN,
            ),
            (r#"(func (export "f") (export "_start"))"#.into(), RUN),
            (r#"(func $main) (export "_start" (func $main))"#.into(), RUN),
            // A library, and one that has it as an import or in its data.
            (r#"(module (func (export "add")))"#.into(), Uses::default()),
            (
                r#"(module (import "a" "_start" (func)) (memory 1) (data (i32.const 0) "_start"))"#
                    .into(),
                Uses::default(),
            ),
            (component("wasi:cli/run@0.2.0"), RUN),
            (component("wasi:cli/run@0.3.0"), RUN),
            (component("wasi:http/incoming-handler@0.2.6"), SERVE),
            (component("wasi:http/handler@0.3.0"), SERVE),
            // The `_start` of a module inside is not of the component.
            (component("my:own/run@0.2.0"), Uses::default()),
        ];
        for (text, uses) in cases {
            assert_eq!(of_text(&text), uses, "{text}");
            let binary = wat::parse_str(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            assert_eq!(of_binary(&binary), uses, "{text}");
        }
    }

    #[test]
    fn a_binary_with_debug_information_can_be_debugged_also_if_it_is_inside_a_component() {
        let with = |text: &str| {
            let text = text.replace("DEBUG", r#"(@custom ".debug_info" "\00")"#);
            of_binary(&wat::parse_str(&text).unwrap())
        };
        let debugged = Uses { debug: true, ..RUN };
        assert_eq!(with(r#"(module (func (export "_start")) DEBUG)"#), debugged);
        let inside =
            component("wasi:cli/run@0.2.0").replace("(core module $m", "(core module $m DEBUG");
        assert_eq!(with(&inside), debugged);
        // Other sections of its own say nothing.
        let other = r#"(module (func (export "_start")) (@custom "name" "\00"))"#;
        assert_eq!(of_binary(&wat::parse_str(other).unwrap()), RUN);
    }

    #[test]
    fn an_instance_can_be_exported_where_it_is_written() {
        let text =
            r#"(component (instance (export "wasi:cli/run@0.2.0") (export "run" (func 0))))"#;
        assert_eq!(of_text(text), RUN);
    }

    #[test]
    fn what_is_in_comments_and_strings_is_not_code() {
        let text = r#"(module ;; (func (export "_start"))
            (; (; é ;) (func (export "_start")) ;)
            (data "\") (export \"_start\"") (func (export "a\"b")))"#;
        assert_eq!(of_text(text), Uses::default());
        let text = format!(r#"{text} "#).replace("a\\\"b", "_start");
        assert_eq!(of_text(&text), RUN);
    }

    #[test]
    fn text_with_errors_is_read_to_its_end() {
        assert_eq!(
            of_text("(module (func (export \"_start\")\n i32.cons 1"),
            RUN
        );
        for text in [
            "",
            ")",
            "))(",
            "(",
            "(;",
            "\"",
            "\"\\",
            ";",
            "(export",
            "é ; é(\"é",
        ] {
            assert_eq!(of_text(text), Uses::default(), "{text}");
        }
        for bytes in [&b""[..], b"\0asm", b"no", b"\0asm\x01\0\0\0\x07\xff"] {
            assert_eq!(of_binary(bytes), Uses::default());
        }
    }
}
