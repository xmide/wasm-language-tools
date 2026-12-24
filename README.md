# xmide-wasm-tools

The plugin of xmide for the tools of WebAssembly: what needs a program to be started.

With it, a WAT file (`*.wat`) has what
[WebAssembly Language Tools](https://github.com/g-plane/wasm-language-tools) gives: errors and
warnings, hover, completion, go to definition, rename and formatting. The server is
`wat_server`. A WIT file (`*.wit`) has what `wit-language-server` of
[zed-wit](https://github.com/chiploom/zed-wit) gives: see below. Files that can be run are offered in **Run**, with
[wasmtime](https://wasmtime.dev), and the scripts of tests (`*.wast`) are tests in the **Tests**
panel. You install both programs yourself: see below. The WIT
packages that a package names are fetched with `wkg`, from **Run**.

The colours of WIT and WAT and the viewer of `.wasm` files are in another plugin,
[xmide-wasm](https://github.com/xmide/xmide-wasm). Install that one too: neither needs the
other, but without it WAT files have no colours here. They are apart so that whoever only reads
WebAssembly has a plugin that runs nothing.

## The programs

The plugin asks for the capability `process`, which lets the IDE start programs for it. It
brings none of them: install those you want, where your `PATH` finds them.

| Program | What it is for | How to get it | Used |
|---|---|---|---|
| `wat_server`, of [WebAssembly Language Tools](https://github.com/g-plane/wasm-language-tools) (MIT) | Problems, completion, hover, definition and formatting in WAT files | `cargo install wat_server`, or its [other ways](https://github.com/g-plane/wasm-language-tools/blob/main/docs/guide/getting-started/executable.md) | yes: tried with 0.12.0 |
| `wit-language-server`, of [zed-wit](https://github.com/chiploom/zed-wit) (MIT or Apache-2.0) | Problems, hover, completion of types, references and formatting in WIT files | `cargo install --locked --git https://github.com/chiploom/zed-wit wit-language-server`, or a [release](https://github.com/chiploom/zed-wit/releases) | yes: tried with 0.1.2, on Linux only |
| [`wasmtime`](https://github.com/bytecodealliance/wasmtime) (Apache-2.0 with the LLVM exception) | Running modules and components, and `.wast` files as tests | `brew install wasmtime`, or its [other ways](https://docs.wasmtime.dev/cli-install.html) | yes: tried with 52.0.1 |
| `wkg`, of [wasm-pkg-tools](https://github.com/bytecodealliance/wasm-pkg-tools) (Apache-2.0 with the LLVM exception) | Fetching the WIT packages a project depends on | `cargo install wkg`, or a [release](https://github.com/bytecodealliance/wasm-pkg-tools/releases) | yes: tried with 0.16.3, on Linux only |

Without a server the IDE says so once for each project where a file of its language is opened,
and the rest works as before:

> The language server wat-server was not started: wat_server is not installed, or is not in the
> PATH. To get it: cargo install wat_server

In a folder on another machine or in a container it says where it is missing, and that is where to
install it. The IDE does not install it for you. After installing it, press **Restart** in the
list of language servers, which the status bar opens.

It is only for modules in text. The scripts of the tests of WebAssembly (`*.wast`) are not for
it: it finds errors in all of them.

### WIT

`wit-language-server` reads a folder of `*.wit` files as one package, with the packages in its
`deps` folder, and finds what [wit-parser](https://github.com/bytecodealliance/wasm-tools) finds:
the first error of the package, with its place. It has hover on the name of a type, completion
where a type is written, references within the file, formatting, and a fix for a mistyped name.
Go to definition stops at the `use` line of the same file. It has no symbols, rename or folding.

It is young, and kept by one person: the choice, and what the others do, is in xmide's study of
2026-12-24. On crates.io the name `wit-language-server` is of another project, which is why the
line of install names the repository. It was built with wit-parser 0.260: what WIT gains after
that is an error for it.

Without `wasmtime` the IDE says so once for each project that has something to run, with how to
get it.

## Running

What a `*.wat` or `*.wasm` file exports says what can be done with it, and **Run** offers it:

| It exports | It is run with |
|---|---|
| `_start`, if it is a module; `wasi:cli/run`, if it is a component | `wasmtime run` |
| `wasi:http/incoming-handler`, or `wasi:http/handler` of WASI 0.3 | `wasmtime serve`, at http://127.0.0.1:8080 |

What is served is only for this machine, and one at a time, since they share the port. A program
is given no folder, none of your variables and no argument. To give it some, or another port, add a
configuration of your own in `.xmide/run.toml`, with `wasmtime` and what you want to tell it.

An error in the text of a WAT file is in the Problems panel when wasmtime says its line. Of an
error of types it says only the byte: `wat_server` finds those while you write.

Not offered are the files that git ignores, such as what cargo leaves in `target`, and those of
more than 8 MB.

## WIT packages

A WIT package names others, as `wasi:http`, whose files are kept in the `deps` folder inside its
own. For each folder that directly holds `*.wit` files, **Run** offers **Fetch WIT packages
(folder)**. It runs `wkg fetch` for that folder, started in the folder beside it, as you would
for a folder `wit`: what is fetched goes to `deps`, and `wkg.lock`, beside the folder, says
which versions. It goes to the network, and only when you run it.

Without `wkg`, what you read in the output is how to get it. The folders under a `deps` are
what was fetched, and are not offered.

## Tests

Each `*.wast` file of a project is a test in the **Tests** panel, run with `wasmtime wast`, one
after another. One that fails says why, as wasmtime says it, and goes to the line of the
directive that failed, or of the error in its text:

> result 0 didn't match
> expected 5 / 0x0000000000000005
> actual 4 / 0x0000000000000004

The assertions of a file are not listed: wasmtime stops a script at the first that fails, and
says nothing of those that pass. The files that git ignores are not tests.

## Projects

A folder with a `wkg.toml` or a `wkg.lock` is a project of WebAssembly. So is the outermost
folder that directly holds a `*.wat`, `*.wast`, `*.wasm` or `*.wit` file, if it is in no other: a tree of
such files is one project, and has one language server.

## Install

In xmide, run **Plugins: Install from Folder...** from the command palette and choose this
folder. After a change, install it again.

While working on it, xmide can load the plugin from here instead. From `ide/`, this takes
every plugin whose repository is beside it, and **Plugins: Reload Plugins** takes a change:

```sh
XMIDE_PLUGINS_DIR=.. cargo run
```

## What is in it

- `xmide-plugin.toml`: the manifest, with the language servers, the kind of project, the tests and how
  wasmtime writes an error.
- `plugin.wasm`: the plugin's code, built from `src` with `./build.sh`, so that nothing has to be
  built to install it:
  - `src/exports.rs`: what can be done with a file. A `.wasm` is read with
    [wasmparser](https://github.com/bytecodealliance/wasm-tools) (MIT, among others);
  - `src/runs.rs`: how each is run;
  - `src/packages.rs`: the folders that are WIT packages, and how wkg fetches for one;
  - `src/wast.rs`: the scripts that are tests, and what wasmtime says of one that fails;
  - `src/lib.rs`: the calls of the IDE.

After a change in `src`, build it again and commit `plugin.wasm` with it. The build needs xmide's
own repository, `ide/`, beside this one: the plugin API comes from there. The checks:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```
