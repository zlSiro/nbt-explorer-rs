# NBTExplorer for Linux — native port

Native Linux port of [NBTExplorer 2.8.0](https://github.com/jaquadro/NBTExplorer) (the
Windows/.NET WinForms editor for Minecraft NBT data), rebuilt from scratch in
**Rust + Tauri 2 + Svelte 5** with the original Windows binary as reverse-engineering
target and parity oracle.

<p align="center">
  <img src="packaging/screenshots/parity-wine-2.8.0.png" width="46%" alt="NBTExplorer 2.8.0 running under Wine (oracle)" />
  <img src="packaging/screenshots/parity-port.png" width="46%" alt="This port rendering the same world" />
</p>

<em>Left: the original 2.8.0 running under Wine (parity oracle). Right: this port
rendering the same save — same tree, ordering, icons and chrome.</em>

## Features (parity 2.8.0)

- **Tree view** of NBT files, gzip/plain NBT, anvil regions (`.mca`), legacy `.mcr`,
  CubicChunks, schematics, player files and whole worlds (folders), with lazy
  expansion and directory-first natural ordering.
- **Editors**: rename, edit value (per-type validation), edit string, create tag
  (×13 types, with size for arrays), cut/copy/paste, delete, move up/down.
- **Hex editor** with Text View / Hex View tabs, overwrite/insert, import/export
  (binary + text), faithful to the shipped `HexEditor`/`EditHex` behavior.
- **Search**: find by name/value, rule-based find & replace (AND/OR/intersect rule
  trees, wildcard rules), find-next session, **Chunk Finder** (region/chunk/block +
  local coordinates).
- **Menus/toolbar/context menus** replicating the 2.8.0 `MainForm` designer layout,
  icons and shortcuts; recents (max 5) persisted in XDG config; unsaved-changes
  confirms; `error.log` crash report in upstream format.
- **`nbtutil` CLI**: faithful port of the 2.8.0 console tool (`--path`,
  `--printtree`, `--json=`, `--setvalue`, `--setlist`, …), byte-diffed against the
  original running under Wine.

## Build & install

The GUI uses the **system WebKitGTK** (no bundled browser), so every option
below needs `webkit2gtk-4.1` + `gtk3` + `libsoup3` installed at runtime.

### 1. Install dependencies

**Arch Linux** (build + runtime):

```sh
sudo pacman -S --needed rust nodejs npm gcc pkgconf webkit2gtk-4.1 gtk3 libsoup3
```

**Debian/Ubuntu 22.04+** (Rust ≥ 1.101 via [rustup](https://rustup.rs), Node
from your distro or [nvm](https://github.com/nvm-sh/nvm)):

```sh
sudo apt install build-essential curl wget file \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libssl-dev librsvg2-dev
```

**Fedora**:

```sh
sudo dnf install gcc webkit2gtk4.1-devel gtk3-devel libsoup3-devel \
  openssl-devel librsvg2-tools
```

### 2. Build the executables

```sh
cd apps/desktop/web && npm ci && npm run build   # frontend -> web/build
cd ../.. && cargo build --release -p nbtexplorer -p nbtutil
```

Produces two binaries:

- `target/release/nbtexplorer` — the GUI
- `target/release/nbtutil` — the CLI (faithful port of the 2.8.0 NBTUtil)

The default `custom-protocol` feature embeds the built frontend into the
binary, so no Tauri CLI is needed for production builds. Run with
`./target/release/nbtexplorer [paths…]` or `./target/release/nbtutil --help`.
For development with hot reload: `cd apps/desktop/web && npx tauri dev`.

### 3. Bundled packages (AppImage, .deb, .rpm, pacman)

From `apps/desktop/web`, `npm run tauri build` builds the frontend and emits
all bundles under `target/release/bundle/`:

| Bundle | Artifact | Install |
|---|---|---|
| AppImage | `appimage/NBTExplorer_2.8.0_amd64.AppImage` | `chmod +x` and run it directly (no install step) |
| .deb | `deb/NBTExplorer_2.8.0_amd64.deb` | `sudo apt install ./NBTExplorer_2.8.0_amd64.deb` |
| .rpm | `rpm/NBTExplorer-2.8.0-1.x86_64.rpm` | `sudo dnf install ./NBTExplorer-2.8.0-1.x86_64.rpm` |
| pacman | `pacman/` (tarball + PKGBUILD) | see below |

The AppImage is self-contained apart from system WebKitGTK; on older distros
it may also need `libfuse2` to run.

#### Pacman — two routes

**a) Source build (recommended).** `packaging/aur/PKGBUILD` builds from this
repo and installs **both** binaries (`/usr/bin/nbtexplorer` + `/usr/bin/nbtutil`),
the `.desktop` entry, the hicolor icons and the license:

```sh
cd packaging/aur && makepkg -fci
```

**b) Pre-built Tauri bundle.** The pacman bundle ships its own PKGBUILD
(packaged as `nbt-explorer-bin`, GUI only); build and install it in place:

```sh
cd target/release/bundle/pacman && makepkg -fi
```

> **AUR note:** the AUR already hosts `nbtexplorer` (mono-based) and
> `nbtexplorer-bin`. To publish this package, request ownership/replace of the
> former or rename it — see the header comments in `packaging/aur/PKGBUILD`.

### Window/taskbar icon

Tauri does not embed a window icon in the binary on Linux; the icon is resolved
by the desktop environment from the installed `.desktop` + hicolor icons. Running
the bare binary without installing the package will show a fallback icon — this
is expected; install the package (or copy `packaging/aur/nbtexplorer.desktop` and
the icons under `~/.local/share/`) for the Dead Bush icon.

## Layout

| Path | Contents |
|---|---|
| `crates/nbt-core` | pure-Rust NBT model: tags, editable tree (byte spans), sources (anvil/legacy/cubic/schematic), NbtPath, search rules, text, cache |
| `crates/nbtutil` | CLI, faithful port of NBTUtil 2.8.0 |
| `apps/desktop/src-tauri` | Tauri backend: IPC commands, state, XDG settings, crash logging |
| `apps/desktop/web` | Svelte 5 + TypeScript frontend (tree, editors, hex, find/replace, dialogs) |
| `packaging/aur` | AUR-style PKGBUILD + `.desktop` |
| `packaging/screenshots` | parity screenshots |
| `analysis/` | reverse-engineering evidence: REA dumps, carved PE resources, corpus, upstream sources |
| `PLAN.md` | full plan, phase ledger and parity findings |

## Parity & validation

- **Hard gate:** `nbtutil` output is diffed byte-for-byte against the original
  NBTUtil running under Wine over the whole sample corpus (read-only, mutation and
  full sweeps) — see `PLAN.md` Fase 2.
- **GUI parity:** the original WinForms GUI runs under Wine (wine-mono 2.0 satisfies
  the exe's `supportedRuntime` fallback) and was compared visually against this
  port over the corpus (tree content/order, twisty display, menus, toolbar, icons).
- **Icons:** the app icon (Dead Bush) was carved from the shipped 2.8.0 executable's
  RT_ICON resource and is byte-identical to the upstream master's
  `Dead_Bush_256.png`; toolbar/menu icons are the shipped `.resx` bitmaps.

Known divergences (documented in `PLAN.md` §9): no search-progress cancel form,
breadcrumb dropdown and nested replace-tree editing are deferred; FindReplace is
modal here (non-modal upstream, same observable behavior); EBCDIC CP500 skipped.

## Credits

- Upstream project and MIT license: [jaquadro/NBTExplorer](https://github.com/jaquadro/NBTExplorer)
  (© 2011-2017 Justin Aquadro), based on NBTEdit by copygirl.
- Toolbar/menu icons: [Fugue icon set](http://p.yusukekamiyamane.com/) by Yusuke
  Kamiyamane, as credited in the original About dialog.
- This port: see `LICENSE` (MIT) and `PLAN.md` for the reverse-engineering provenance.