<p align="center">
  <img src="icon.png" width="128" height="128" alt="Memrium extensions, light icon">
  &nbsp;&nbsp;
  <img src="icon-dark.png" width="128" height="128" alt="Memrium extensions, dark icon">
</p>

# Memrium extensions

One extension system for the programs of the [Memrium desktop](https://github.com/Supchik22/memrium-desktop): the launcher, the notes, the browser and Quick Look. An extension is a WebAssembly component in a sandbox; it describes what to show with ready-made elements and the program draws them.

| Folder | What it is |
|---|---|
| `host/` | `memrium_plugins`: runs the extensions with `wasmtime`, checks their permissions and limits, and serves them to the programs |
| `wit/` | the interface an extension is written against |
| `emoji/` | launcher: finds an emoji by name (`emoji cat`) |
| `crypto/` | launcher: prices from CoinGecko (`crypto btc`) |
| `rozbir/` | notes: parsing Ukrainian sentences by hand |
| `ask-claude/` | browser: asks the person's own `claude` command about an area of a page |
| `icalook/` | Quick Look: the events of an `.ics` file as a page |

[PLUGINS.md](PLUGINS.md) says how it works, which permissions there are, and what is not done yet: permissions are declared but not asked for, and packages are not signed.

## Building

```sh
cargo build --release                          # the host
./icalook/build.sh                             # an extension (Nix brings the linker and wasm-tools)
target/release/memrium_plugins install icalook/target/package
```

This repository is synced from the desktop's working tree; changes made here directly may be overwritten.

License: the host is [GPL 3.0 or later](LICENSE); the interface and the extensions are [MPL 2.0](LICENSE-MPL).
