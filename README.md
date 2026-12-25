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
| [`wasmtime`](https://github.com/bytecodealliance/wasmtime) (Apache-2.0 with the LLVM exception) | Running modules and components, and `.wast` files as tests; debugging, if it has `-g` | `brew install wasmtime`, which has no `-g`, or its [other ways](https://docs.wasmtime.dev/cli-install.html), which have | yes: tried with 52.0.1 |
| `lldb-dap`, of [LLVM](https://lldb.llvm.org) (Apache-2.0 with the LLVM exception) | Debugging what wasmtime runs | With Xcode, or with LLVM | yes: tried with the one of Xcode 27.3 |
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

## Debugging

A `*.wasm` file that is a command and has debug information (it was built with `-g`; with cargo,
the dev profile) has **Debug** beside **Run**. It stops at the breakpoints of the source it was
built from, with the frames and the variables, and steps. The debugger sees only the
WebAssembly: none of wasmtime's own frames.

Debug starts `wasmtime run -g 0 file.wasm`, which waits for a debugger on a free port and says
where; the IDE then starts `lldb-dap`, and lldb connects there. Two things to know:

- It stops once before the program runs, where there is nothing to see: only then can lldb
  take the breakpoints. Press **Continue**.
- Breakpoints are set in Rust files. A program in another language is debugged too, without
  breakpoints in its files yet.

What it takes:

| | macOS | Linux |
|---|---|---|
| wasmtime | From [wasmtime.dev](https://wasmtime.dev). The one of Homebrew has no `-g`: Debug then says so in the output | From wasmtime.dev |
| lldb-dap | The one of Xcode; tried with Xcode 27.3 (LLVM 21) | One newer than 19, with WebAssembly, as the one of [wasi-sdk](https://github.com/WebAssembly/wasi-sdk): lldb 19 does not connect |

Tried with wasmtime 52.0.1 running on Linux and lldb-dap of Xcode on macOS, connected over the
network: not with both on the same machine.

There is another way, which any wasmtime can: lldb starts wasmtime itself
(`wasmtime run -D debug-info`) and finds the source in what it compiles. The plugin does not
offer it. On a Mac with Apple Silicon the first breakpoint is reached, and the program cannot go
on after it: lldb does not take its trap out of the code wasmtime compiled (tried with wasmtime
52.0.1 and the lldb of Xcode 27.3). On Linux it works with lldb alone, with wasmtime's own frames
among the program's; it was not tried there inside xmide.

What cargo builds is in `target`, which git ignores, so it is not offered by itself. Say it in
`.xmide/run.toml`:

```toml
[[run]]
name = "app"
program = "wasmtime"
args = ["run", "target/wasm32-wasip2/debug/app.wasm"]

[run.debug]
debugger = "wasmtime"
request = "attach"
# What is started and waits for the debugger, in place of the program above.
build = { program = "wasmtime", args = ["run", "-g", "0", "target/wasm32-wasip2/debug/app.wasm"] }
arguments = { attachCommands = ["process connect --plugin wasm connect://${address}"], stopOnEntry = true }
```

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

- `xmide-plugin.toml`: the manifest, with the language servers, the debugger, the kind of
  project, the tests and how wasmtime writes an error.
- `plugin.wasm`: the plugin's code, built from `src` with `./build.sh`, so that nothing has to be
  built to install it:
  - `src/exports.rs`: what can be done with a file. A `.wasm` is read with
    [wasmparser](https://github.com/bytecodealliance/wasm-tools) (MIT, among others);
  - `src/runs.rs`: how each is run, and debugged;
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
