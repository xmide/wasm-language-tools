# xmide-wasm-tools

The plugin of xmide for the tools of WebAssembly: what needs a program to be started.

With it, a WAT file (`*.wat`) has what
[WebAssembly Language Tools](https://github.com/g-plane/wasm-language-tools) gives: errors and
warnings, hover, completion, go to definition, rename and formatting. The server is
`wat_server`, which you install yourself: see below. Running with wasmtime and fetching WIT
packages come next.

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
| [`wasmtime`](https://github.com/bytecodealliance/wasmtime) (Apache-2.0 with the LLVM exception) | Running modules and components, and `.wast` files as tests | `brew install wasmtime`, or its [other ways](https://docs.wasmtime.dev/cli-install.html) | not yet |
| `wkg`, of [wasm-pkg-tools](https://github.com/bytecodealliance/wasm-pkg-tools) (Apache-2.0 with the LLVM exception) | Fetching the WIT packages a project depends on | `cargo install wkg`, or a [release](https://github.com/bytecodealliance/wasm-pkg-tools/releases) | not yet |

Without `wat_server` the IDE says so once for each project, and the rest works as before:

> The language server wat-server was not started: wat_server is not installed, or is not in the
> PATH. To get it: cargo install wat_server

In a folder on another machine or in a container it says where it is missing, and that is where to
install it. The IDE does not install it for you. After installing it, press **Restart** in the
list of language servers, which the status bar opens.

It is only for modules in text. The scripts of the tests of WebAssembly (`*.wast`) are not for
it: it finds errors in all of them.

A language server for WIT is still to be chosen.

## Projects

A folder with a `wkg.toml` or a `wkg.lock` is a project of WebAssembly. So is the outermost
folder that directly holds a `*.wat` or `*.wast` file, if it is in no other: a tree of such
files is one project, and has one language server.

## Install

In xmide, run **Plugins: Install from Folder...** from the command palette and choose this
folder. After a change, install it again.

While working on it, xmide can load the plugin from here instead. From `ide/`, this takes
every plugin whose repository is beside it, and **Plugins: Reload Plugins** takes a change:

```sh
XMIDE_PLUGINS_DIR=.. cargo run
```
