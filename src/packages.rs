//! The WIT packages a project depends on: which folders are WIT packages, and how wkg is told
//! to fetch what each names. Nothing here calls the IDE.

use std::collections::BTreeSet;
use std::path::Path;

use xm_plugin_api::guest::run::RunConfiguration;

/// The files of a WIT package, by their names.
pub const PATTERN: &str = "*.wit";

/// Where the packages that a package names are kept, inside its folder: those are fetched,
/// and are not packages of the project.
const FETCHED: &str = "deps";

/// Says how to get wkg when it is not there, with the code of a shell for a program that it
/// does not find, and then fetches for the folder it is given. wkg prints nothing when all
/// goes well, so the last line says where to look. In one line, and with short ones to read:
/// the IDE shows the command before what it prints, and does not wrap.
const SCRIPT: &str = concat!(
    "command -v wkg >/dev/null 2>&1 || { ",
    "echo 'wkg was not found. To get it: cargo install wkg'; ",
    "echo 'Other ways: https://github.com/bytecodealliance/wasm-pkg-tools'; ",
    "exit 127; }; ",
    r#"wkg fetch "$1" && echo "Fetched into $1/deps: wkg.lock says which versions""#,
);

/// The folders that directly hold WIT files, from the root and sorted: each is a package.
/// The root itself is the empty text.
pub fn folders<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let folder = |path: &'a str| path.rsplit_once('/').map_or("", |it| it.0);
    let fetched = |folder: &&str| folder.split('/').any(|it| it == FETCHED);
    let found: BTreeSet<_> = paths.into_iter().map(folder).collect();
    found.into_iter().filter(|it| !fetched(it)).collect()
}

/// What fetches the packages that the WIT of `folder` names, in the project at `root`. wkg is
/// started beside the folder, where it writes `wkg.lock`, as it does for a folder `wit`; for
/// the root itself that is the folder the root is in.
pub fn configuration(root: &str, folder: &str) -> Option<RunConfiguration> {
    let (beside, name) = match folder.rsplit_once('/') {
        Some((beside, name)) => (Path::new(root).join(beside), name.to_owned()),
        None if !folder.is_empty() => (Path::new(root).to_owned(), folder.to_owned()),
        None => {
            let root = Path::new(root);
            let name = root.file_name()?.to_string_lossy().into_owned();
            (root.parent()?.to_owned(), name)
        }
    };
    // Not to be taken for an option.
    let named = match name.starts_with('-') {
        true => format!("./{name}"),
        false => name.clone(),
    };
    let shown = match folder.is_empty() {
        true => name.as_str(),
        false => folder,
    };
    Some(RunConfiguration {
        id: format!("fetch:{folder}"),
        label: format!("Fetch WIT packages ({shown})"),
        program: "sh".into(),
        // After the script, the name the shell gives it and what it calls `$1`.
        args: ["-c", SCRIPT, "sh", &named].map(str::to_owned).into(),
        cwd: Some(beside.to_string_lossy().into_owned()),
        env: Vec::new(),
        debug: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_wit_files_is_a_package_and_what_was_fetched_is_not() {
        let paths = [
            "wit/world.wit",
            "wit/types.wit",
            "wit/deps/wasi-io-0.2.0/package.wit",
            "wit/deps/single.wit",
            "crates/api/wit/a.wit",
            "top.wit",
        ];
        assert_eq!(folders(paths), ["", "crates/api/wit", "wit"]);
        assert!(folders([]).is_empty());
    }

    #[test]
    fn wkg_is_started_beside_the_folder_with_its_name() {
        let shown = |folder: &str| {
            let it = configuration("/work/demo", folder).unwrap();
            assert_eq!((it.program.as_str(), it.args.len()), ("sh", 4));
            assert_eq!(it.args[1], SCRIPT);
            (it.id, it.label, it.cwd.unwrap(), it.args[3].clone())
        };
        let expected = |id: &str, label: &str, cwd: &str, name: &str| {
            (
                id.to_owned(),
                label.to_owned(),
                cwd.to_owned(),
                name.to_owned(),
            )
        };
        assert_eq!(
            shown("wit"),
            expected("fetch:wit", "Fetch WIT packages (wit)", "/work/demo", "wit")
        );
        assert_eq!(
            shown("crates/api/-wit"),
            expected(
                "fetch:crates/api/-wit",
                "Fetch WIT packages (crates/api/-wit)",
                "/work/demo/crates/api",
                "./-wit"
            )
        );
        // The root is a package itself: wkg.lock goes beside it.
        assert_eq!(
            shown(""),
            expected("fetch:", "Fetch WIT packages (demo)", "/work", "demo")
        );
        assert!(configuration("/", "").is_none());
    }

    #[test]
    fn the_script_says_how_to_get_wkg_and_fetches_for_the_folder_it_is_given() {
        assert!(SCRIPT.contains("cargo install wkg") && SCRIPT.contains("exit 127"));
        assert!(SCRIPT.contains(r#"wkg fetch "$1""#));
    }
}
