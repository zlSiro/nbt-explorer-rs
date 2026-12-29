# PLAN — NBTExplorer nativo para Linux (Rust + Tauri)

> Port nativo de **NBTExplorer 2.8.0** (Windows/.NET 4.0 WinForms) para la familia Arch Linux,
> usando el binario Windows como target de reverse engineering (REA) y como oráculo de paridad.
>
> Estado: plan aprobado. **Fase 5 implementada (2026-12-29)** — depuración runtime GUI sobre
> bugs reportados por el usuario: twisties `+`/`−` clicables, doble-click = EditNode (paridad
> 2.8.0), CSS global (StatusBar cortada), close flow + ACL Linux (ventana zombi); ver §9.
> Port cerrado (Fases 0–4) + Fase 5 de depuración.

---

## 0. Decisiones

| Decisión | Elección |
|---|---|
| Lenguaje | **Rust** (reescritura total: core + UI) |
| GUI | **Tauri 2** (Rust backend + frontend web TypeScript) |
| Runtime/distribución | Binario único embebiendo el frontend; dep de sistema `webkit2gtk-4.1` + `libsoup3` (en Arch `extra`) |
| Paridad objetivo | **2.8.0** (el binario en `NBTExplorer-2.8.0/`); master upstream (2023-12) solo como referencia, no como meta |
| Frontend | **Svelte + TypeScript** (recomendado; React/Vue intercambiables) |
| Modelo de datos | Port de `NBTModel` + `Substrate` (subset usado por la GUI) a Rust puro |

## 1. Target: anatomía establecida con REA

REA 7.2.0, lane *managed* (estático: no carga CLR, no decompila C#, no ejecuta).

| Artefacto | Assembly | TypeDefs | MethodDefs | Referencias externas |
|---|---|---|---|---|
| `NBTExplorer.exe` | NBTExplorer **2.8.0.0** (PE32 i386, CLI 2.5, IL-only) | 73 | 1139 | mscorlib 2.0, System 2.0, **System.Windows.Forms 2.0, System.Drawing 2.0**, NBTModel 1.1, Substrate 1.3.11 |
| `NBTModel.dll` | NBTModel **1.1.0.0** | 84 | 570 | mscorlib, System, Substrate (cero WinForms) |
| `Substrate.dll` | Substrate **1.3.11.0** | 372 | 2977 | mscorlib, System, System.Drawing |
| `NBTUtil.exe` | NBTUtil **1.0.1.0** | 25 | 169 | mscorlib 2.0, System 2.0, NBTModel, Substrate |

**Evidence IDs** (bundles retenidos en `~/.cache/rea/evidence/`):

- exe: `ev_077b1638126fa67adcddbbd9f2e6dcf6392ac6ca8afad7c430c39bd4d9db46e2`
- model: `ev_b919655f5c4161429ebb8db3396b074899f6826512ffd38a011fcf11b663d6ba`
- substrate: `ev_72ab7e61cc9cb3eefb525cf88f40dcfa877886f1fc09d741a89cfe71777d47ef`
- util: `ev_a5414773bc7b5dcd69c5ac7d8136a987dd7dbd4165f5545a9ea45d61f1e22892`

Dumps de miembros (REA `inspect-managed-members`, JSON): `/tmp/opencode/{nbtmodel,nbtexplorer,substrate}-members.json`, features: `/tmp/opencode/nbtexplorer-features.json`.

### Hallazgos que definen el port

1. **73% de los métodos (3547/4855) son platform-neutral**: Substrate + NBTModel. NBTModel **no referencia WinForms**; su namespace `NBTModel.Interop` (9 tipos: `INbtClipboardController`, `*FormData`, `FormRegistry`) es un puente por interfaces hacia la UI → el seam modelo/UI ya está diseñado.
2. **La GUI domina los call sites del exe**: `System.Windows.*` 3085, `System.Drawing` 703, `Be.Windows` 615, `NBTExplorer.Windows` 590, Controllers 274, Vendor 73 vs solo 252 (`NBTExplorer.Model`) + 32 (`Substrate.Nbt`) + 39 (`NBTModel.Interop`) hacia el modelo. ~94% UI.
3. **Acoplamiento Win32 mínimo**: `ImplMap` = 5 P/Invoke en todo el exe (0 en las DLLs).
4. **Substrate empaqueta `Ionic.Zlib`** (29 tipos: DeflateStream, GZipStream, ZlibCodec) → en Rust lo cubre `flate2` (vía crates).
5. **16 ManifestResource** en el exe = `.resx` compilados: forms + `Properties.Resources` con los **iconos Fugue** (`document-attribute-{b,s,i,l,f,d}`, `edit-code*`, `box`, `folder`, `block`, `wooden-box`, `map`, `arrow-315`, `asterisk-yellow`, `sql-join-{inner,outer}`, `question-white`) → extraer con REA en Fase 0.
6. Namespaces clave: `Substrate.Core` (region/anvil: `RegionFile`, `ChunkFile`, `RegionManager`, `ChunkCache`, `LRUCache`), `Substrate.Nbt` (tag nodes, schema, `NbtVerifier`), `Substrate.Entities` (45) y `Substrate.TileEntities` (13) — **verificar en Fase 1 si la GUI los usa o son API muerta** (call edges del exe no los mencionan).
7. `NBTExplorer.exe.config`: targetea .NET 4.0 Client Profile (+ fallback 2.0). Strings de arranque: chequeo `devenv`/`Mono.Runtime`, `error.log`, mensajes de assemblies faltantes.
8. Detección `.minecraft` vía `%APPDATA%` + `.minecraft/saves` (asunción Win32) → en Rust: `$HOME/.minecraft/saves` (y fallback XDG).
9. `user_strings` del exe = **spec funcional de la UI 2.8.0** (ver §4).

### Estado del arte Linux (baseline a superar)

- AUR `nbtexplorer` (2.8.0-3): build upstream con mono+msbuild; funciona con mono + gtk-sharp (comentario verificado 2023-01); truco `APPDATA=~/…` para `.minecraft`.
- AUR `nbtexplorer-bin`: versión binaria, dep mono.
- Flathub `com.jaquadro.NBTExplorer`: comunidad, no verificado, ~917 dl/mes, x86_64+aarch64, build from source (2025-08).
- README upstream: soporte Linux oficial vía Mono ≥ 2.6 (`mono-core` + `mono-winforms`); issue #166 "Linux support" abierto (2026).
- Upstream: 2.8.0 = última release (2017-11); master con push hasta 2023-12; 5 contribuidores; **MIT**.

## 2. Crates Rust

| Capa | Crate | Decisión |
|---|---|---|
| NBT tags (de)ser | **fastnbt 2.6.3** (owengage, MIT/Apache-2.0, activo 2026-08): `Value`, `nbt!`, `ByteArray/IntArray/LongArray`, zero-copy, CESU-8/MUTF-8 | Usar como capa de parsing/serialización; envolver en árbol editable propio con **byte-spans** (equivalente a `DataMap`/`FixedByteProvider` para hex edit) |
| Region `.mca` | **mca 2.1.2** (VilleOlof, MIT, 2026-03): GZip+Zlib+Uncompressed+LZ4+custom, read/write | Usar (superset de `Substrate.Core.CompressionType`) |
| Region legacy `.mcr`, `ChunkFile`, CubicChunks `r2*` | — | Portar a mano desde fuente upstream MIT (`Substrate.Core`) |
| Schematic (WorldEdit) | mc_schem (GPL-3.0) o mano | **Portar a mano** (~200 líneas; gzip+NBT simple; evita GPL) |
| gzip/zlib | **flate2** (transitivo de mca/fastnbt) | Usar |
| GUI backend | **tauri 2** + `tauri-plugin-dialog` (abrir/guardar), `tauri-plugin-clipboard-manager` o IPC propio, channels para streaming | Usar |
| Frontend | Svelte + TS; fuente monospace bundled (OFL, p. ej. JetBrains Mono) | Usar |
| Settings | JSON propio en XDG (`directories`/xdg) o `tauri-plugin-store` | Usar (reemplaza `Properties.Settings`: RecentFiles, RecentDirectories, geometría de ventana) |
| CLI | clap o superficie propia (port fiel de NBTUtil) | Decidir en Fase 2 (paridad: misma superficie de args que NBTUtil) |

## 3. Arquitectura

```
nbtexplorer-rs/
├── Cargo.toml              # workspace
├── crates/
│   ├── nbt-core/           # Rust puro, sin UI (testable)
│   │   ├── tags            # 13 tipos + MUTF-8; parse/serialize big-endian
│   │   ├── tree            # árbol editable con byte-spans (port NBTModel 84 tipos:
│   │   │                   #   Root/Directory/RegionFile/CubicRegion/RegionChunk/
│   │   │                   #   NbtFile/Tag*DataNode, FileTypeRegistry, NodeCapabilities)
│   │   ├── sources         # region anvil (mca), legacy .mcr, ChunkFile, cubic r2*,
│   │   │                   #   schematic, NBTFile (gzip/zlib/plain), PlayerFile
│   │   ├── nbt-path        # port NbtPath/PathPart/PathPartDesc + FilterExpressionParser
│   │   ├── search          # 19 tipos Model.Search: Root/Group(and|any|intersect)/
│   │   │                   #   TagRule por tipo, NumericOperator, StringOperator,
│   │   │                   #   WildcardRule + NaturalComparer
│   │   ├── text            # SNBT/text + JSON (port Substrate.Data; clipboard + Text View)
│   │   └── cache           # lazy-load de chunks (port ChunkCache/LRUCache)
│   └── nbtutil/            # CLI: port fiel de NBTUtil (25 tipos, PrintUsage, WriteNbtTag)
└── apps/desktop/
    ├── src-tauri/          # comandos Tauri: estado, IPC, threading de búsqueda, settings
    └── web/                # frontend Svelte+TS (árbol, pestañas, editores, hex, find/replace)
```

### Contrato IPC (borrador; Tauri v2 commands + channels)

```rust
// ciclo de vida
open_source(path) -> NodeMeta            // archivo o directorio; detecta tipo (FileTypeRegistry)
open_minecraft_save_folder() -> NodeMeta // $HOME/.minecraft/saves
recent_files() / recent_dirs() / add_recent(...)
// árbol (lazy)
get_children(parent_path, offset, limit) -> Vec<NodeMeta>   // páginas; chunks bajo región
get_node_meta(path) -> NodeMeta          // tipo, capabilities, modified
collapse/expand son estado del frontend
// edición
read_value(path) -> TagValue             // Edit Value / Text View
write_value(path, TagValue) -> ()
set_name(path, name)                     // Rename (+ validación no-vacío/duplicado)
add_tag(parent_path, TagKind, value)     // ×13 tipos (Create Tag; size para arrays)
delete_tags(paths) ; move_tag(path, dir) // Move Up/Down
cut/copy/paste (clipboard NBT-texto)
// bytes crudos (hex editor)
read_bytes(path, offset, len) -> Vec<u8>
write_bytes(path, offset, &[u8])         // overwrite
insert_bytes(path, offset, &[u8]) ; delete_bytes(path, offset, len)  // shift (FileByteProvider)
// búsqueda (streaming por channel, port SearchWorker)
find(rule_tree, scope) -> Channel<ResultBatch>   // cancelable (CancelSearchForm)
find_next(scope)
replace(rule_tree, replacement, delete_matched: bool) -> Channel<...>
// vista
read_text(path) -> String                // Text View (SNBT)
save_all() ; refresh(path)
// chunk finder
find_chunk(region_x, region_z, chunk_x, chunk_z, block_x, block_z) -> Option<path>
// misc
import_data(path, format: Binary|Text) ; export_data(path, format)
settings_get/settings_set
```

## 4. Superficie UI 2.8.0 (spec de paridad, de `user_strings`)

- **Menú File**: Open… · Open Folder… · Open Minecraft Save Folder · Open in Explorer (→ `xdg-open`) · Save · Refresh · Recent Files · Recent Folders · Exit
- **Menú Edit**: Cut · Copy · Paste · Rename · Edit Value · Delete · Move Up · Move Down
- **Menú Search**: Find… · Find Next · Replace… · Chunk Finder…
- **Menú Help**: About (link `github.com/jaquadro/NBTExplorer`, `{ver}`, icono Fugue)
- **Toolbar**: Open, OpenFolder, Save, Refresh, Cut, Copy, Paste, Rename, Edit, Delete, **Add Tag ×13** (byte, short, int, long, float, double, bytearray, intarray, string, list, compound, longarray), Find/FindNext
- **Menú contextual (nodo)**: Collapse · Expand Children · Expand Tree · Move Down · Open in Explorer · Edit Tag Rule · Edit Rule · Edit Tag · Add *Tag
- **Find**: árbol de reglas (Byte/Short/Int/Long/Float/Double/String/**Wildcard**/Any) + grupos **AND/OR** + edit/delete rule + Find Next; barra "Searching… ({0} to {1})"
- **Replace**: ídem + tags de reemplazo ×13 + checkbox *"Delete matched tags before applying replacements"* + Replace/Replace All + árbol de resultados ("End of Results")
- **Chunk Finder**: Region X/Z · Chunk X/Z · Block X/Z · Local Chunk · Local Block · "Find Chunk" / "Chunk not found."
- **Diálogos**: Create Tag (Name + Size para arrays) · Edit Value (validación: *"The value is formatted incorrectly for the given type."* / *"…outside the acceptable range…"*) · Edit String · Edit Name (*"nonempty"* / *"Duplicate name"*) · Import/Export (*"Binary Data|*|Text Data (*.txt)|*.txt"*)
- **Hex editor**: paneles hex+ASCII · **Overwrite/Insert** · prefijo `0x` · `X4` · read-only (*"File is in read-only mode."*) · `InsertBytes`/`DeleteBytes` (shift) · `findOffset` · opción **EBCDIC (Code Page 500)** · `Courier New`/`WhiteSmoke`
- **Vistas**: Text View + Hex View como pestañas por nodo; status bar; prompt *unsaved changes* ("You currently have unsaved changes. Close anyway?"); `error.log` + "NBTExplorer Error Report"
- **Filtros de archivo**: `NBT Files (*.dat, *.nbt, *.schematic)` · `Region Files (*.mca, *.mcr)` · All Files (2.7.6: cualquier extensión se abre)
- **Otros**: `Segoe UI` (→ fuente del sistema), iconos Fugue (extraer del binario), `RecentFiles`/`RecentDirectories` en settings

## 5. Fases

### Fase 0 — Oráculo + assets + spike Tauri
1. `wine NBTExplorer-2.8.0/NBTUtil.exe` (consola) → documentar usage; si falla, `winecfg` virtual desktop y reintentar; GUI WinForms como referencia visual (opcional).
2. Muestras reales: `level.dat` (gzip), `r.0.0.mca` (anvil), `.mcr` legacy, cubic `r2*.mcr`, `.schematic`, `player.dat`, `.dat` sin comprimir, mundo con varios chunks.
3. REA: `inspect_artifact`/`extract_artifact` sobre los 16 ManifestResource del exe → PNGs Fugue a `apps/desktop/web/src/assets/` + icono `.desktop`/AppImage.
4. Spike: `create-tauri-app` hello-world en Arch (`webkit2gtk-4.1`, `libsoup3` dev) → verifica build+run antes de comprometerse.
5. (Opcional) marcar en los dumps REA qué tipos de `Substrate.dll` usa realmente la GUI (¿`Substrate.Entities`/`TileEntities` vivos o muertos?).

**Sale**: oráculo corriendo, corpus de muestras, iconos extraídos, spike Tauri verde.

### Fase 1 — `nbt-core`
- Tags: parse/serialize los 13 tipos, MUTF-8, big-endian, schema (`Substrate.Nbt.SchemaNode*`).
- Árbol editable con byte-spans (port NBTModel 40 tipos `NBTExplorer.Model` + capabilities).
- Sources: anvil vía `mca`; legacy `.mcr`/ChunkFile/cubic a mano (Substrate.Core); schematic a mano; NBTFile gzip/zlib/plain; PlayerFile.
- `FileTypeRegistry` (extensiones → tipo de fuente; 2.7.6: abrir cualquiera).
- `NbtPath` + `FilterExpressionParser` (port; REA dumps como spec).
- Search: 19 tipos de reglas + operadores (numeric/string/wildcard) + `NaturalComparer`.
- Texto: JSON (`Substrate.Nbt.JSONSerializer`) + formato de texto de NBTUtil/Text View
  (la GUI TextView.cs vive en el exe — spec vía REA en Fase 3; el formato de texto NBTUtil
  ya está portado y verificado con el oráculo). **SNBT no existe en 2.8.0** (0 ocurrencias;
  `Substrate.Data` = map managers, no texto).
- Cache lazy (ChunkCache/LRUCache).
- **Tests**: round-trip sobre el corpus; diff de salida vs Wine (NBTUtil) y vs Substrate (leer/escribir los mismos archivos).

**Sale**: `nbt-core` pasa corpus completo; cobertura de paridad documentada.

### Fase 2 — `nbtutil` (CLI)
- Port fiel de NBTUtil (25 tipos: `PrintUsage`, `WriteNbtTag`, etc.).
- **Validación automática**: `diff` salida Wine vs salida Rust sobre todo el corpus. Primer gate de paridad duro.

**Sale**: CLI idéntica en comportamiento; modelo validado contra el oráculo.

### Fase 3 — `apps/desktop` (Tauri + Svelte)
1. Shell: ventana, menús, toolbar, status bar, pestañas, tema (claro/oscuro), fuente monospace bundled.
2. Árbol: lista virtualizada (TanStack Virtual o propio) + collapse + multi-selección (ctrl/shift) + lazy `get_children` paginado; capabilities por tipo de nodo.
3. Editores: EditValue (validación por tipo), EditString, EditName, CreateNode (+size), Import/Export.
4. **Hex editor**: grid virtualizado (canvas o DOM monospace) sobre `read_bytes`; selection, Overwrite/Insert, `0x`, EBCDIC CP500 (opcional), read-only; insert/delete con shift vía IPC.
5. Text View: SNBT vía IPC (resaltado básico).
6. Find/Replace: árbol de reglas (13 tipos + wildcard + grupos AND/OR), results streaming por channel, cancelación, replace/replace-all + delete-matched.
7. Chunk Finder (coordenadas region/chunk/block + locales).
8. Settings XDG: recent files/dirs, geometría, últimas opciones. `.minecraft` → `$HOME/.minecraft/saves`. `xdg-open` para "Open in Explorer".
9. Unsaved-changes prompt; logging `tracing` → archivo en XDG state (equivalente a error.log).

**Sale**: GUI funcional paridad 2.8.0.

### Fase 4 — Paridad + packaging Arch
- Diff comportamental GUI vs Wine sobre el corpus (capturas + archivos de salida).
- `tauri icon` (set completo) + `.desktop` + hicolor.
- **PKGBUILD AUR**: `cargo` + `node` (build frontend), deps `webkit2gtk-4.1 libsoup3`, strip, `nbtexplorer` + `nbtutil` en `/usr/bin`.
- AppImage (Tauri lo emite) y Flatpak opcional (plantilla Tauri/flatpak).
- README + Capturas.

**Sale**: `paru -S nbtexplorer` (o AppImage) funcionando en Arch.

### Fase 5 — Depuración runtime GUI (bugs de uso real)
Fase creada tras la primera prueba interactiva del usuario con `./target/release/nbtexplorer`
(abrir `.minecraft` → nodos visibles pero no interaccionables). Cuatro síntomas, cuatro causas
raíz (todas regresiones que los smokes de Fase 3 no podían pillar: la automatización de input
uinput→KWin está rota desde 3b y el cierre nunca se verificó interactivo):

1. **5a — Twisties + doble-click**: el port renderizaba ▸/▾ **no clicables** y mapeaba
   doble-click a expandir. 2.8.0 (vendor `MultiSelectTreeView`, WinForms `ShowPlusMinus`):
   cajitas `+`/`−` que expanden con **un click**, y **doble-click = `EditNode`**
   (`MainForm.cs:643`). Fix: twisty clicable + `has_children` backend fiel al gate upstream
   (`HasUnexpandedChildren || Nodes.Count > 0`; compound/lista vacíos **sin** twisty) +
   doble-click → `openEdit`.
2. **5b — CSS global**: no existía ningún CSS global → `body { margin: 8px }` default del
   navegador → `.app { height: 100vh }` desbordaba 16px y la StatusBar quedaba cortada.
3. **5c — Close flow**: `core:default` **no** incluye `core:window:allow-close`/`allow-destroy`;
   tao inhibe el delete-event de GTK y delega en JS → `destroy()` rechazado por la ACL →
   ventana zombi al pulsar la X (y el Exit del menú). Fix: capabilities + handler endurecido
   (`preventDefault` primero, confirm con try/catch, `destroy` explícito).
4. **5d — Verificación**: smoke visual (spectacle) + tests de regresión (gate de twisties,
   ACL); lo interactivo (doble-click edita, X cierra, `+` expande) lo confirma el usuario.

**Sale**: los 4 síntomas resueltos y verificados; sin regresiones (suite verde).

## 6. Estrategia de validación (paridad 2.8.0)

1. **Oráculo Wine**: `NBTUtil.exe` output diff-eable (gate duro, Fase 2); GUI como referencia visual.
2. **Fuente upstream MIT** (tag v2.8.0, `github.com/jaquadro/NBTExplorer`) como spec viva del comportamiento.
3. **Dumps REA** (`/tmp/opencode/*-members.json`, Evidence IDs §1) para semántica difícil: `NbtPath`, `FilterExpressionParser`, reglas de búsqueda, schema `Substrate.Nbt`, capacidades de nodos.
4. **Corpus round-trip**: leer/escribir cada muestra y re-leer (idempotencia); Minecraft-lo-lee es la meta; byte-idéntica es bonus.

## 7. Riesgos

| Riesgo | Mitigación |
|---|---|
| Árbol con miles de nodos (región 1024 chunks, directorios grandes) | Lazy IPC paginado + virtualización + culling; `ChunkCache` portado |
| Hex editor insert/delete (shift de archivo) | Portear modelo `IByteProvider` (FileByteProvider.InsertBytes/DeleteBytes) en nbt-core, no en UI |
| `Substrate.Entities`/`TileEntities` (58 tipos) | Fase 1: confirmar vía call edges si la GUI los usa; si son API muerta, fuera de scope |
| webkit2gtk-4.1 en Arch (rendering, IME, clipboard) | Spike Fase 0; clipboard binario vía IPC propio si el plugin falla |
| Paridad de escritura de región (layout/location table) | `mca` write + tests round-trip; byte-idéntica = bonus |
| SNBT/text format divergente | Port fiel de Substrate.Data + diff vs Wine |
| EBCDIC CP500 (nichos) | Baja prioridad; feature flag |

## 8. Limitaciones de la evidencia REA

- Inspección **estática**: no cargó CLR, no resolvió dependencias, no decompiló C#, no ejecutó (cita REA en cada Evidence).
- Tokens de metadata son build-local (atados al SHA-256 + MVID).
- `System.Drawing` en Substrate: tipo concreto desconocido sin descompilación.
- Los call edges del exe miden acoplamiento *dentro del exe*, no volumen total de código.
- Coverage de páginas = filas devueltas por el productor; agotar páginas no prueba ausencia.

## 9. Progreso (ledger)

> **Fuente de verdad persistente entre sesiones.** Cada sesión que trabaje en el port:
> marcar checkboxes y añadir una entrada fechada al final de la bitácora (plantilla abajo).
> Copias: `PLAN.md` en la raíz del repo (canónica) y `~/.opencode/plan/PLAN.md` (sincronizar con `cp`).

### Estado de fases

- [x] **Fase 0** — Oráculo Wine + corpus de muestras + iconos (REA extract) + spike Tauri
- [x] **Fase 1** — `nbt-core` (tags, árbol, sources, path, search, text, cache) — **paridad oráculo 4/4** (2026-12-28)
- [x] **Fase 2** — `nbtutil` CLI + diff duro vs Wine — **readonly 37 + mutación 26 + sweep 89×2** (2026-12-28)
- [x] **Fase 3** — `apps/desktop` (Tauri + Svelte: shell, árbol, editores, hex, find/replace, chunk finder, settings) — **3a–3e completas** (2026-12-28/29)
  - [x] **3a** — Scaffold + IPC + shell + árbol (2026-12-28): workspace `src-tauri` + SvelteKit static; 25 comandos IPC; TreeView (arena `usize`, lazy `get_children`, orden `compare_nodes` Directory-first); Toolbar/MenuBar/StatusBar/ContextMenu; open file/dir + **CLI startup paths** (`nbtexplorer <path…>`); recents; iconos 12 AddTag + 6 Fugue; **keyboard nav** (arrows/Enter, `svelte:window`); smoke tests visuales (KWin+spectacle+uinput)
  - [x] **3b** — Editores (EditValue, EditString, EditName, CreateNode) (2026-12-28):
    Import/Export + hex de arrays → 3c (son del `HexEditor` en 2.8.0); ContextMenu fiel a
    `BuildNodeContextMenu` (sin ítems de edición); shortcuts de teclado completos
  - [x] **3c** — Hex editor + Text view (+ Import/Export + `EditByteHexValue`) (2026-12-28):
    `HexBoxModel` + `hexfmt` (RawToText/TextToRaw LE) + `HexView` virtualizada + `HexEditorDialog`
    (tabs Text/Hex, quirk Modified al cambiar a Text, Import/Export filtro `.txt` case-sensitive);
    backend `read_array`/`set_array`/`read_file_bytes`/`write_file_bytes` + `array_to_bytes`/
    `bytes_to_array`; **fix camelCase en respuestas IPC** (`NodeMeta`/`ArrayData` — Tauri no
    convierte respuestas, bug latente 3a/3b); clippy 0 warnings
  - [x] **3d** — Find/Replace + Chunk Finder (2026-12-28): 9 comandos IPC (`search_start`/
    `search_next`/`rule_find`/`replace_current`/`replace_all`/`find_chunk`/`expand_ancestors`/
    `search_cancel`/`rule_reset`) + sesiones `nv_session`/`rule_session`; FindDialog +
    FindReplaceDialog (árbol de reglas anidado, toolstrips, breadcrumb ExplorerBar,
    delete-matched) + ChunkFinderDialog (fan-out Apply* fiel + watermarks) + RuleEditorDialog +
    ReplTagEditorDialog; `coords.ts` (8 tests node); shortcuts Ctrl+F/F3/Ctrl+H; fix bug
    persistencia de árbol (`TreeMut`)
  - [x] **3e** — Settings XDG + menús/iconos polish (2026-12-28): persistencia de recents en
    `$XDG_CONFIG_HOME/nbtexplorer/settings.json` (load en setup, save en `onCloseRequested`
    **antes** del confirm — quirk `MainForm_Closing`); menús con los 16 iconos resx + shortcuts
    del Designer + gating `UpdateUI`; About (texto verificado byte a byte del exe);
    Open in Explorer (`xdg-open`); Open Minecraft Save Folder (resolver `$HOME/.minecraft/saves`
    + fallback XDG); confirms de unsaved-changes (título "Unsaved Changes"); crash report
    `error.log` (formato exacto upstream); fix recents (todo path existente, no sólo éxitos);
    fix icono Schematic→15 (`DefaultIcon`); iconos menu/About auténticos del resx shipped
- [x] **Fase 4** — Paridad GUI-vs-Wine + PKGBUILD AUR + `.desktop` + hicolor (2026-12-29)
  - [x] **4a** — Paridad GUI real side-by-side (GUI 2.8.0 corre bajo wine-mono 2.0): capturas del mismo mundo idénticas (`packaging/screenshots/`)
  - [x] **4b** — Build release: `[profile.release]` al workspace root (LTO+strip, sin `panic=abort`) + fix `[features] default=["custom-protocol"]` → binario 6.6 MB que embebe el frontend
  - [x] **4c** — Iconos auténticos: fix del carve de Fase 0 (flip DIB + AND mask) → Dead Bush del exe, 256 byte-idéntico a upstream master; set vía `tauri icon`
  - [x] **4d** — Packaging: bundles Tauri (deb/rpm/AppImage/pacman) + `packaging/aur/PKGBUILD`+`.SRCINFO` (makepkg local verde, 86 tests) + `.desktop` + hicolor + `LICENSE` + `README.md` + icono de ventana verificado end-to-end
- [x] **Fase 5** — Depuración runtime GUI (twisties `+`/`−` clicables + doble-click=EditNode, CSS global, close flow + ACL Linux) (2026-12-29)

### Bitácora

**2026-12-28** — Plan aprobado (Fase 0 pendiente).
- Hecho: análisis REA completo (managed lane) de los 4 artefactos; Evidence IDs y dumps en §1; decisiones de stack (§0); spec de UI extraída de `user_strings` (§4).
- Evidencia retenida: bundles en `~/.cache/rea/evidence/` (retención 7 días); dumps de miembros en `/tmp/opencode/{nbtmodel,nbtexplorer,substrate}-members.json` + `/tmp/opencode/nbtexplorer-features.json` (**volátiles**: mover a `analysis/` hermana al iniciar Fase 0/1; target inmutable).
- Decisiones: Rust + Tauri 2 + Svelte/TS; paridad 2.8.0; `fastnbt` + `mca` + `flate2`; ports a mano: `.mcr`/ChunkFile/cubic, schematic, SNBT, search, NbtPath.
- Siguiente: **Fase 0** — (1) `wine NBTUtil.exe` documentar usage; (2) corpus (level.dat, r.0.0.mca, .mcr, cubic r2*, .schematic, player.dat, .dat plano); (3) `rea inspect_artifact`/`extract_artifact` sobre los 16 ManifestResource → iconos; (4) spike `create-tauri-app` con `webkit2gtk-4.1`.

**2026-12-28** — Fase 0 completada: oráculo + corpus + iconos + spike Tauri.
- Hecho:
  - **Oráculo**: NBTUtil 2.8.0 bajo wine 11.23. Usage + sintaxis completa (fuente upstream + probes):
    NDesk.Options (`--name=value|:value`); `--path` = archivo + NbtPath; `--json=<archivo>` escribe JSON
    (`JSONSerializer`, ruta absoluta recomendada); `--setvalue`/`--setlist` con **write-back**
    (`targetNode.Root.Save()`); `OpenFile` vía `FileTypeRegistry` (compartido con la GUI).
    Docs: `analysis/oracle/nbtutil-syntax.md` (+ `nbtutil-help.txt`, `nbtutil-usage.txt`,
    `nbtutil-user-strings.txt` 94 lits, `nbtutil-json-sample.json`). Dump dedicado NBTUtil:
    `analysis/dumps/nbtutil-members.json` (ev_23908386…; completo ev_baec7bb3…, 25 tipos/169 métodos).
  - **Corpus** (`analysis/corpus/`, 179 MB, README): 18 mundos de `Substrate.Tests/Data` —
    master 10 (1.6.4→1.9.2) + historial git 8 (1_9_2-survival, 1_12_2×2, 1_21_4×2 con
    entities/playerdata/poi/stats/DIM-1/DIM1, 3 mapas-aventura 7-52 MB con mcedit_waypoints)
    + `NBToolkit test.nbt` (53 B gzip). Huecos documentados: `.mcr` legacy, cubic `r2*`,
    `.schematic`, `players/player.dat` viejo, `.dat` plano.
  - **Iconos** (`analysis/icons/`, README): REA `extract-artifact` → **16 ManifestResource**
    (4 con contenido: MainForm 39 imgs + FindReplace 26 + About 1 + Properties ArrowUp/Down;
    12 vacíos 180 B); `inspect-pe-resources` (ev_2936f660…) → 8 PE carved con sha256 ✓:
    5 RT_ICON **Dead Bush 8bpp 16/32/48/128/256 → PNG** (BMP+palette+AND), GROUP_ICON (5 imgs,
    ids 1-5), VERSION, MANIFEST→XML; resx master base64 → **66 PNG 16×16** (MainForm 39 +
    FindReplace 26 + About 150×150) + 2 ICO 17.5 KB + ImageStreams. **Paridad exe↔repo 39/26/1/2 ✓**.
    Fugue = Yusuke Kamiyamane (texto About 2.8.0).
  - **Spike Tauri** (`spike/`): create-tauri-app svelte-ts → `tauri build --debug` **55 s** + run
    8 s sin crash (webkit2gtk-4.1 2.54.6; `WEBKIT_DISABLE_DMABUF_RENDERER=1` para NVIDIA).
    Bundles: deb, rpm, AppImage, **pacman tar.gz + PKGBUILD** (regalo para Fase 4).
  - **Persistencia**: dumps `/tmp/opencode/*` → `analysis/dumps/`; fuentes → `analysis/src/`
    (NBTUtil, NBTModel con `Data/CubicRegionFile.cs`, SubstrateCS 2 MB: Core/Nbt/Data/Entities/
    TileEntities/ImportExport). rust 1.101 via rustup (sudo pide password); pip vía get-pip.py.
- Hallazgos / Evidence:
  - **Substrate.Entities (45) + Substrate.TileEntities (13) = API muerta**: 0 tokens en dumps
    exe+NBTModel (ni "Entities"/"TileEntity" sueltos) → fuera de scope (riesgo §7 resuelto).
  - NBTUtil lee **región anvil completa**: `--path=region/r.0.0.mca --printtree` = 1 MB →
    oráculo duro de corpus para Fase 1/2.
  - Bug observable NBTUtil: si `Process`==false igualmente hace `Save()`+`OK` (+2 contadores).
  - MS-PERES: header 145 B (magic BEEFCACE) + blob BinaryFormatter (PADN, strings UTF-16,
    valores Icon/Bitmap/ImageStream); `binaryformatter` no existe en PyPI → iconos vía repo.
  - `--json=level.dat` sobre el propio input = JSON + `Root.Save()` → net-zero (corpus `cmp` ✓).
  - **McrFile**: 0 ocurrencias de "Mcr" en dump Substrate 1.3.11, SubstrateCS master ni Core/
    → el soporte legacy `.mcr` de 2.8.0 vive en NBTModel/FFileTypeRegistry (a confirmar en Fase 1).
- Decisiones: iconos del port = repo (66 PNG 16×16) + carved PE (app icon Dead Bush); pixels del
  exe (BinaryFormatter) = opcional pendiente. Corpus inmutable; probes de escritura sobre copias /tmp.
- Bloqueos: ninguno duro. Pendientes menores: confirmar McrFile/legacy en Fase 1; generar huecos
  del corpus; parser BinaryFormatter (opcional); GUI WinForms como referencia visual (opcional).
- Siguiente: **Fase 1 — `nbt-core`** (tags, árbol, sources, path, search, text, cache) con tests
  round-trip sobre el corpus + diff vs NBTUtil wine.

**2026-12-28** — Fase 1 completada: `nbt-core` con paridad de oráculo 4/4.
- Hecho:
  - **Crate `nbt-core`** (`crates/nbt-core/`, workspace raíz; deps `indexmap`+`flate2`+`thiserror`,
    dev-dep `fastnbt 2.6`): `tags/` (tag_type, node — `TagNodeCompound`=`IndexMap`, io big-endian,
    schema, verifier, json), `tree/` (**arena** `NodeTree { nodes, root }` con parent/children/dead
    + `ensure_compound`/`sync_container`/`sync_list`; registry; clipboard; nbt_path), `sources/`
    (base36, keys, nbt_file, region_file, cubic_region_file, chunk_file, player_file, schematic),
    `nbt_path/` + `search/` (19 reglas + NaturalComparer), `text/`, `cache/`.
  - **Tests**: 64 lib + 4 oráculo (printtree/json/round-trip/region) con staging en
    `/tmp/opencode/nbt-oracle-<test>/` (corpus inmutable) + `LANG=C LC_ALL=C` en wine.
  - **Run oráculo final: 4/4** — printtree **88/88**, json **89/89**, round-trip corpus completo,
    region round-trip. (Antes del fix: printtree 6/88 fail, json 89/89 fail.) Clippy 0 warnings.
- Hallazgos / Evidence (CIL verificado; docs: `analysis/oracle/nbtutil-syntax.md` §"parte 2"):
  - **0x0C/LONG_ARRAY display vacío**: `TypePrinter._key` shipped (NBTUtil.exe, 17 entradas) **no
    tiene TagLongArrayDataNode** → `Print` retorna `""` (la `'L'` es para TagList). Substrate lee
    bien (ReadLongArray→TagNodeLongArray) y NBTModel tiene el NodeDisplay, pero el TypePrinter no.
    Evidencia: log (6/6 "long integers" solo ours) + probes pA-pY/pB/pBC + TypeRef table del PE.
    Paridad: `type_key(LongArray) = None`.
  - **`NbtFileDataNode.ExpandCore`** (0x060000f8): `SortedList<TagKey, TagNode>` → root **ordenado
    por TagKey**; `RegionChunkDataNode` **sin ordenar**. `CreateFromTag` = dict estático TagType→Type
    + Activator.CreateInstance.
  - **`TagKey.Compare`** (0x0600018e): typeDiff + **`String.Compare(x, y, false)` culture-aware** →
    wine+LANG=C invariante: puntuación ignorable en primario (`"[27,-17]"`→`"2717"` < `"[-6,-24]"`→
    `"624"`). **Mineshaft "Children 97 vs 98" = desplazamiento por orden** (ground truth
    `/tmp/opencode/nbtdeep.py`: 97 y 98, ambos correctos). Port: `culture_cmp`.
  - **JSONSerializer 1.3.11** (0x060008ea-f5): leading `\r\n` + CRLF; compound `(","+CRLF)` entre
    entradas; list coma para todo item (scalar/arrays + CRLF; compound/list aportan su propio
    `\r\n`+indent); Empty → `{ }`/`[ ]`; **Escape: `<0x20`→`\u`+byte sin zero-pad, `"`→`\"`, `\\`
    NO se escapa**; LongArray/ShortArray→`""`; BA→Base64 código muerto. Ground truth
    `legacy/test.nbt` = 28 bytes.
  - **`JsonOperation.Process`** (0x06000090): `Expand()` → `Nodes` (TagKey) → `root.Add(NodeName,
    Tag)` (tag original → anidados file order) → `Serialize`. Port: `NodeTree::json_operation`.
  - **`NbtTree.Name`**: `ReadRoot` → `_rootName`; `NodeDisplay` → `[rootName: N entries]`
    (`legacy/test.nbt` → `[hello world: 1 entries]`). Bug: `read_with` sobrescribía con stub `""`.
  - **Cultura**: wine deriva CurrentCulture del locale → `LANG=C LC_ALL=C` en el oráculo (es-AR
    daba comas en floats). **Detección compresión** = `TryCreateFrom`: GZip→None, **sin Zlib**.
    **SNBT no existe en 2.8.0** (texto real = JSON + TextView GUI → Fase 3).
- Decisiones: workspace `Cargo.toml` raíz + `crates/nbt-core/`; arena para el árbol (port a mano,
  no `fastnbt` en runtime — solo dev-dep de test); `NbtTree` conserva el árbol en el registry
  (`create_nbt_file` → `tree: Some`); globs de segmento completo en NbtPathEnumerator; `ExpandSet`
  struct; shunting-yard con break en `filter_expression_convert`; `text` = formato PrintTreeOperation
  (TextView GUI → Fase 3); clipboard `{"root": tag}` + MakeUniqueName `"name (Copy N)"`/`"UNNAMED"`;
  cubic = `RegionFile::with_params(SectorParams::cubic(), NamePattern::Cubic)`; JSON root reconstruido
  por `json_operation` (fiel a JsonOperation) en vez de serialize directo.
- Bloqueos: ninguno. Pendientes menores: `NbtTreeDataNode.ExpandCore` (GUI, Fase 3) sin dump dédié;
  huecos de corpus (`.mcr` legacy, cubic, schematic, player.dat viejo) → generar en Fase 2 si hace
  falta diff extra; pixels BinaryFormatter de iconos (opcional).
- Siguiente: **Fase 2 — `nbtutil`** (port fiel de los 25 tipos + diff duro Wine-vs-Rust sobre el
  corpus; el modelo ya está validado por la Fase 1).

**2026-12-28** — Fase 2 completada: `nbtutil` CLI con paridad dura vs Wine.
- Hecho:
  - **Crate `nbtutil`** (`crates/nbtutil/`, workspace member, dep solo `nbt-core` path):
    `main` (`catch_unwind` → exit 1), `ndesk` (subset NDesk.Options porteado a mano: regex
    `ValueOption`, Required pendiente → siguiente arg, `<>`/Unprocessed gateado por
    `_currentKey`, ParseBool +/-, `--` corta, ParseBundledValue siempre false),
    `options` (ConsoleOptions/ConsoleCommand: Command **last-wins**, `_currentKey` nunca se
    resetea, `--path=` vacío → Path `""`), `runner` (ConsoleRunner: help → path null →
    command table → OptionsValid → loop por nodo **sin `else`** → `Root.Save()`
    incondicional → summary con dos espacios), `ops` (5 ConsoleOperation + TypePrinter vía
    `nbt_core::text`), `help` (9 líneas de descripción byte-verificadas; **`concat!`** —
    rustc 1.101 ya no concatena literales adyacentes en ninguna edition).
  - **Gate `tests/cli_oracle.rs`** (3 tests; wine 11.23, `LANG=C LC_ALL=C`, CRLF→LF, stages
    `/tmp/opencode/nbt-cli-*` con corpus staged — inmutable): **readonly 37 casos**
    (help/usage, NDesk edge cases, print/printtree, paths con espacios/corchetes, NRE +
    ArgumentException) + **mutación 26 casos** (setvalue/setlist/json: stage propio por caso
    + write-back y json **byte-idénticos**, MTIME normalizado) + **sweep 89×2** (printtree +
    json sobre TODO el corpus). **Verdes**: 161s + 120s + 961s. Re-validación Fase 1 con el
    registry lazy: 4/4 (138s). Clippy 0 warnings.
- Hallazgos / Evidence (CIL shipped + probes wine; orden de spec: REA CIL > fuente master >
  probes):
  - **`NbtFileDataNode` lazy** (`TryCreateFrom` 0x06000096): el árbol leído se usa **solo
    para validar** (`Root == null` → None) y el ctor privado devuelve `_tree = null` →
    `NodeDisplay` = nombre **sin conteo** hasta `ExpandCore`; el enumerador
    (`NbtPathEnumerator.EnumerateNodes`) expande **por nivel** → el target sí tiene conteo.
    El port Fase 1 lo creaba eager → `tree: None` + pre-expand del root en los tests de
    oráculo (emula al enumerador).
  - **GZip writer = zlib C level 9**: `GZipStream` de Mono (Substrate
    `NBTFile.GetDataInputStream`) **sin nivel** → 9 (probe: body 908 B == level 9; flate2
    default 6 → 913; **miniz_oxide difiere en tie-break**: 901 vs 902 con contenido idéntico).
    Fix: flate2 workspace → feature `zlib` (libz-ng 1.3.1 del sistema, ABI zlib) +
    `Compression::best()` + **parche post-`finish` de MTIME (bytes 4-7, tiempo actual) y
    XFL (byte 8) = 0** (flate2 escribe 0 y 2; Mono escribe tiempo actual y 0). El gate
    normaliza MTIME (`read_file_norm`); smoke wine-vs-rust byte-idéntico salvo MTIME.
  - **`JsonOperation.Process` 3-way** (fuente C#): `Values.Count == 0` → false;
    `TagDataNode` → `WriteNbtTag`; `NbtFileDataNode` → Expand + root compound; **else →
    ninguna rama** → `File.OpenWrite` (**sin truncate**) crea el fichero vacío y Process
    devuelve **true** → `: OK` pese a CanProcess false (fail +2, success +1).
  - **`EditOperation.CanProcess` shipped** excluye solo **3** arrays (CIL 0x5a/0x5b/0x5c;
    **LongArray NO** — master tiene 4) → `--setvalue` sobre LongArray: ERROR (apply) +
    Save + OK.
  - **NRE shipped**: `dataNode as Tag*DataNode` **sin null-check** → wine exit 1, stdout
    termina tras `ERROR (invalid command)` (traza a stderr); Rust: `panic!` +
    `catch_unwind` → exit 1 (stderr no se compara). Igual: NDesk `OptionValues[0]` out of
    range (Required sin valor al final → exit 1, 0 líneas) y `Path.GetPathRoot("")`
    (`--path=` vacío → ArgumentException, 0 líneas).
  - **`dotnet_g`** (nbt-core): cero → siempre `"0"` (Mono comprueba el signo con
    `v < 0.0`; `-0.0 < 0.0` es false); notación científica → `format!("{:.*e}",
    precision-1, v)` — **un solo redondeo** desde el valor exacto (la vieja `v / 10^exp`
    doble-redondeaba → último dígito off-by-1 en denormals; probe region Motion
    `-2.78423389447155E-101`).
- Decisiones: `crates/nbtutil` como workspace member (dep solo `nbt-core`); parser NDesk a
  mano (subset fiel, sin crate externo); ops delegan en nbt-core (tag parse/serialize,
  tree save); el gate normaliza `/wine/` → `/stage/` (la status line arranca en el basename
  del CWD) y MTIME del gzip; `print!` (no `println!`) en Print/PrintTree —
  `text::print_*` ya terminan en `\n`; op trait `options_valid / can_process / process`.
- Bloqueos: ninguno. Pendientes menores: wine con **path absoluto** (`GetPathRoot` → `\` →
  0 nodos) vs Rust `/` → divergencia documentada (el corpus usa relativos);
  `NbtTreeDataNode.ExpandCore` (GUI) → Fase 3; huecos de corpus (`.mcr`/cubic/schematic) →
  Fase 3/4 si hace falta.
- Siguiente: **Fase 3 — `apps/desktop`** (Tauri + Svelte: shell, árbol virtualizado,
  editores, hex, find/replace, chunk finder, settings XDG).

**2026-12-28** — Fase 3a completada: scaffold Tauri + IPC + shell + árbol (subfase de Fase 3).
- Hecho:
  - **Scaffold** (`apps/desktop/`): `src-tauri/` workspace member (package `nbtexplorer`, lib
    `nbtexplorer_lib`, edition 2021) + `web/` SvelteKit static (adapter-static, Svelte 5 runes,
    TS, puerto 1420, `frontendDist ../web/build`). **Layout**: el CLI exige `src-tauri` como
    subdirectorio del dir frontend → symlink `web/src-tauri → ../src-tauri` (build OK; `tauri dev`
    necesita `TAURI_APP_PATH`/`TAURI_FRONTEND_PATH` o runner). Menús HTML propios (polish 3e).
  - **Rust IPC** (`src-tauri/src/`): `state` (`Mutex<AppState>` con `tree: Option<NodeTree>`,
    clipboard, recents, `startup_paths`), `meta` (NodeMeta serde: id/kind/tagType/name/display/
    path/parent/index/depth/childCount/hasChildren/expanded/modified/caps/icon), `commands`
    (**25 comandos**: open_file/open_dir/get_children/get_node/toggle_expand/select/rename/
    edit_value/create_node/delete/copy/paste/cut/clipboard/recents/startup_paths/save/…),
    `lib` (`run()` + setup startup_paths + handler). **E0515**: helpers `tree()`/`tree_mut()`
    devuelven **clone** del `NodeTree` (barato: `RegionFile` son `Arc<Mutex>`). `parse_value`
    movido de nbtutil a `nbt_core::tree::node::parse_value` (lo comparte EditValue/CreateNode).
  - **Orden visual** (`compare_nodes` = upstream `NodeTreeComparer.Compare`, NodeTreeController.cs:27-109):
    al menos un no-tag → `OrderForNode` (Directory=0, otros=1) + natural compare; ambos tag → algún
    padre LIST → Equal (orden modelo, sort estable); si no `OrderForTag` (compound 0, list 1,
    escalares 2, arrays 3) + natural compare de NodeDisplay. `sort_children` post-expand y en open.
    **Fix**: rank Directory también en la rama ambos-no-tag (antes orden alfabético puro mixes) →
    `data, region` antes de `level.dat*` ✓.
  - **Frontend SvelteKit** (`web/src/`): `lib/{ipc,types,iconmap,app.svelte}.ts` (store runes:
    `app`, `getRows`, `rebuildVisible`, `toggleExpand`, `select`; `.svelte.ts` porque `$state`
    fuera de componente lo exige) + componentes TreeView/Toolbar/MenuBar/StatusBar/ContextMenu +
    `+page.svelte`. **Nodo addressing**: índice de arena `usize`; root sintético `DataNode::Root`
    vacío; paths abiertos = hijos; root no se renderiza. **Multi-select**: solo Delete =
    `MultiMixedType | ElideChildren`; resto Single. Gate: mismo padre + mismo tipo. Recents máx 5.
  - **CLI startup paths** (feature real de asociación de ficheros): `nbtexplorer <path…>` → setup
    guarda args existentes no-flag en `AppState::startup_paths`; comando `startup_paths`; frontend
    los abre al montar (`$effect`). Sirve también para smoke tests automatizados.
  - **TreeView keyboard nav**: `svelte:window onkeydown` (foco DOM del árbol frágil en webview;
    guard input/textarea/select); ArrowDown/Up mueven selección, ArrowRight expande/siguiente,
    ArrowLeft colapsa/sube al padre, Enter alterna. Filas con tabindex + aria-selected.
  - **Iconos**: 12 AddTag PNG resx (auténticos) + 6 Fugue; huecos 16 (edit-code-s) y 18 (root) →
    fallback. 19 PNG en `web/static/icons/`.
  - **Bundles**: deb/rpm/AppImage/tar.gz (Tauri los emite; regalo Fase 4).
- Hallazgos / Evidence (smoke tests visuales KWin 6.8 + spectacle + uinput):
  - **Svelte 5.56 gotchas**: store en `app.svelte.ts` (runes fuera de componente exigen
    `.svelte.ts`); `{@const}` deprecado → `getRows()`; `$derived` exportado de módulo → función
    (`derived_invalid_export`); `each_key_duplicate` (claves `sep`).
  - **`rebuildVisible` bug**: caminaba desde root id 0 sin cachear ("1 node", cero filas) →
    arranca de los hijos del root vía `getChildren(0)`.
  - **KWin 6.8 scripting** (`/tmp/opencode/kwin-*.js`): `stackingOrder` es **propiedad** (lista de
    C++ Window raw, no método); `caption`/`active` son **propiedades** (no métodos); activar vía
    `workspace.activeWindow = found` (settable) + `workspace.raiseWindow` + `slotWindowMaximize()`
    (**toggle**); `found.keepAbove = true` pone la ventana siempre arriba; diagnosticar vía
    **throw new Error(payload)** (los uncaught exceptions sí se loguean; el return value no).
  - **wtype → KWin**: "Compositor does not support the virtual keyboard protocol" (KDE usa su
    propio `org_kde_kwin_virtual_keyboard`, wtype 0.4 no lo soporta) → **inyector propio vía
    `/dev/uinput`** (ACL logind `user:jpablo:rw-`, sin sudo): teclado EV_KEY + puntero EV_REL +
    BTN_LEFT. `/tmp/opencode/wtype-build/inject.c` → `inject` (Down/Right/…, `--hold MOD KEY`,
    `--mrel DX DY [--click]`, `--at X Y [--click]`).
  - **Pointer space = escala KWin (5760×1080)**, screenshot 2× (11520×2160 → crop 3 monitores
    5760×1080); `frameGeometry` en coords de escala; `--at` resetea a 0,0 (REL -20000) + REL.
  - **Bug clave del keymap** (`inject.c`): `{"Down",172}` → 172 = `KEY_HOMEPAGE` → WebKit lo
    traduce a `e.key="BrowserHome"` (no "ArrowDown"); `{"Up",102}` → 102 = `KEY_HOME`. Codes
    correctos (linux/input-event-codes.h): **Up=103, Down=108**, Left=105, Right=106, Home=102,
    End=107. `Ctrl+=` (Equals=13) funcionaba (zoom WebKit, sin DOM) pero Down no → el overlay
    debug (`dbgKey`) reveló `key=BrowserHome`. Fix → **keyboard nav verificado**: Down mueve
    selección (region → level.dat_old), overlay confirmó `ArrowRight`.
  - **Focus de ventana**: `activeWindow = found` activa en KWin pero el **surface Wayland del
    webview** necesita foco para keydown DOM; `Ctrl+=` (zoom WebKit) no lo requiere → diagnosticar
    con overlay `dbgKey` (title bar de KWin no sincroniza `document.title` en Tauri 2).
  - Smoke: abrir `level.dat` → `level.dat [1 entries]` → Data 24 entries; abrir directorio →
    `1_7_10-creative` con data/region/level.dat*, "6 nodes"; click → selección; Down×N →
    level.dat_old seleccionado.
- Decisiones: `src-tauri` como workspace member + symlink `web/src-tauri`; arena `usize` para
  nodo addressing; clone pattern E0515; root sintético no renderizado; multi-select solo Delete;
  menús HTML (polish 3e); `parse_value` compartido en nbt-core; startup paths como feature real.
- Bloqueos: ninguno duro. Pendientes menores: `tauri dev` necesita env vars (symlink OK para
  build); Right en directorio sin children cargados no expande (lazy load pendiente de verificar);
  Enter (toggle expand) sobre `data` no mostró children (verificar en 3b); pixels BinaryFormatter
  de iconos (opcional); wtype oficial (`sudo pacman -S wtype`) opcional (inyector propio basta).
- Siguiente: **Fase 3b — editores** (EditValue con validación por tipo, EditString, EditName,
  CreateNode +size, Import/Export) sobre el IPC ya existente.

**2026-12-28** — Fase 3b completada: editores (EditValue, EditString, EditName, CreateNode).
- Hecho:
  - **nbt-core** (`tree/node.rs`): `rename_nbt_file_root` (port de `NbtFileDataNode.RenameNode`:
    gate `_tree != null` = expandido, form EditString AllowEmpty, **sin** chequeo de duplicados,
    no-op si el nombre no cambia); `create_tag_named(parent, name, type, size)` (CreateNodeForm:
    `Math.Max(0, size)` + array cero-relleno para los 4 tipos array; `change_value_type` en lista
    vacía; nombre ignorado en listas); `create_tag` suma los gates `CanCreateTag` (RegionChunk
    **nunca**; NbtFile/Schematic solo con árbol cargado). Tests **66/66** (+2:
    `rename_nbt_file_root_name`, `create_tag_with_name_and_size`).
  - **src-tauri**: `read_value` (escalares `to_string_display`; NbtFile/Schematic → nombre del
    árbol raíz); `create_tag(parent, tagType, name, size)` despacha Lista (sin form) vs
    contenedor nombrado; **fix `cut_node`** = copy+delete (3a solo copiaba pese al comentario);
    `set_name` despacha NbtFile/Schematic → root-name vs tag; **`create_mask`** en `meta.rs`
    (port del método virtual `CanCreateTag`, **no** flag de caps: Compound/Root todo ≠END,
    List por ValueType, fichero expandido, RegionChunk 0). `cargo check`/`build` ✓.
  - **web**: `lib/validate.ts` — validación con los mensajes **byte-idénticos** a los user_strings
    del exe y semántica .NET (FormatException→"formatted incorrectly", Overflow→"outside the
    acceptable range"; **Byte parsea como sbyte** -128..127; rangos f32/f64; NaN/inf literales
    válidos; EditName nonempty+dup con exclusión del original; CreateNode Int32.TryParse+clamp) —
    **46/46 tests node** (type-stripping nativo Node 26, `/tmp/opencode/smoke3b/test-validate.mjs`);
    `lib/editing.svelte.ts` (orquestación: `openEdit`/`openRename`/`openCreate` + `apply*`;
    List → tag default **sin form**; post-éxito = refresh meta + `rebuildVisible` + modified);
    5 diálogos (`Dialog` shell + EditValue single-line + EditString **multiline sin
    AcceptButton** + EditName con variante file-root AllowEmpty + CreateNode Name/Size);
    **Toolbar completo** (orden exacto `toolStrip1.Items`, tooltips resx auténticos, 12 AddTag +
    gating caps/createMask, FindNext deshabilitado → 3d); **ContextMenu fiel a 2.8.0**
    (`BuildNodeContextMenu`: Collapse/Expand bold + Expand Children/Tree + Move Up/Down gated
    por REORDER y enabled por posición; **sin** Cut/Copy/Paste/Rename/Edit/Delete);
    `+page.svelte`: acciones gateadas por caps + delete multi-selección + refresh con confirm
    `"You currently have unsaved changes.  Refresh data anyway?"` (plugin-dialog `confirm`,
    `dialog:default` ✓) + **shortcuts** (Ctrl+O, Ctrl+Shift+O, Ctrl+S, F5, Ctrl+X/C/V, Ctrl+R,
    Ctrl+E, Delete, Ctrl+Up/Down, Alt+F4; guard con form abierto). svelte-check **0 errores**
    (13 warnings de estilo/a11y, mismo patrón que 3a); `vite build` ✓.
- Hallazgos / Evidence:
  - **Import/Export = solo HexEditor en 2.8.0** (dump `analysis/dumps/nbtexplorer-members.json`:
    `ImportRaw/ImportText/ExportRaw/ExportText/_buttonImport_Click/_buttonExport_Click` los
    declara `NBTExplorer.Windows.HexEditor`; el filtro "Binary Data|*|Text Data (*.txt)|*.txt"
    es suyo) → 3c. igual el hex de arrays (`EditByteHexValue`).
  - **Menú contextual 2.8.0** (NodeTreeController.cs:804-851): sin ítems de edición; Move
    Up/Down solo si `CanReoderNode`; "Open in E&xplorer" solo Directory. El plan previo de
    añadir Cut/Copy/Paste al contexto **contradecía la spec shipped** — corregido.
  - **Cadenas de validación** verificadas en user_strings del exe (lits 0x700038da..0x70003b50).
  - **Tauri v2 convierte args camelCase→snake_case** (docs oficiales: `invokeMessage` ↔
    `invoke_message`): `create_tag(tagType,…)` OK.
  - **Smoke GUI bloqueado (regresión ambiental vs 3a)**: inyector uinput reconstruido
    (`/tmp/opencode/wtype-build/inject.c`: key/hold/text/at+click, codes parseados de
    input-event-codes.h; bug propio encontrado y fix: prefijo `"#define "` en la comparación
    de keys) crea device válido (`ID_INPUT_KEYBOARD=1`, sesión seat0) pero **KWin no recibe
    sus eventos** (app inmóvil a DOWN/RIGHT; PRINT no abre Spectacle; Super sin launcher).
    KWin scripting sí funciona (`/Scripting` loadScript+start; `GEO::{x:2430,y:187,900×668}`;
    activación `workspace.activeWindow` ok). Inspector remoto WebKit
    (`WEBKIT_INSPECTOR_SERVER`+`WEBKIT_INSPECTOR_HTTP_SERVER`): lista HTTP + WS
    `/socket/1/1/WebPage` conecta y emite `Target.targetCreated`, pero el socket **no expone
    dominios** ("'Runtime' domain was not found"; sin `Target.attachToTarget`) y el frontend
    oficial Main.js ni siquiera maneja `targetCreated` → protocolo incompatible, descartado.
    App arrancó y renderizó correcto (árbol `smoke3b` → `1_7_10-survival`+`test.nbt`,
    "3 nodes", toolbar/menús/icons) — lo único no verificable es la entrada de usuario.
  - `is_container_type` incluye Directory/NbtFile/Schematic → `has_children` correcto; la
    lógica ArrowRight/Enter de 3a es sana a nivel de modelo (`expand` testado en nbt-core);
    su pendiente "Right en directorio no expande" comparte raíz con este bloqueo (teclas no
    llegaban al webview).
- Decisiones: scope 3b = EditValue/EditString/EditName/CreateNode (Import/Export y hex de
  arrays → 3c); ContextMenu fiel a 2.8.0; validación pre-chejada en frontend con mensajes
  exactos y `parse_value` del backend como autoridad; EditString aplica solo por click OK
  (upstream sin AcceptButton; Enter = newline fiel).
- Bloqueos: smoke GUI (routing uinput→KWin en la sesión actual; 3a lo verificó — investigar
  seat/libinput o probar `wtype` oficial con `sudo pacman -S wtype`); "Open in Explorer"
  requiere `tauri-plugin-opener`. Pendientes menores: 3a Right/Enter en directorio (misma
  raíz); iconos edit-code-s/root (fallback, 3e).
- Siguiente: **Fase 3c — hex editor + text view** (Import/Export, `EditByteHexValue`, TextView
  con el formato PrintTree ya porteado en `nbt_core::text`).

**2026-12-28** — Fase 3c completada: HexEditor (Text View + Hex View + Import/Export) + fix wire format camelCase de respuestas IPC.
- Hecho:
  - **nbt-core** (`tree/node.rs`): `array_to_bytes`/`bytes_to_array` — mitades de aplicación de
    `Edit*HexValue`: extracción LE de los 4 arrays + **reemplazo completo** con cambio de longitud
    y descarte de bytes parciales finales (`Data.Length / n` con división entera); round-trip test.
  - **src-tauri**: `read_array`/`set_array` (`ByteArrayFormData`: `Data` LE + `BytesPerElement`;
    CIL shipped 0x06000173-0x06000176), `read_file_bytes`/`write_file_bytes` (`ImportRaw`/
    `ExportRaw`/`ExportText` — `File.OpenRead`/`File.Open(Create,Write)`, sin plugin-fs).
    **Fix wire format** (bug latente 3a/3b): `NodeMeta` + `ArrayData` con
    `#[serde(rename_all = "camelCase")]` — Tauri v2 convierte solo **argumentos**
    (camelCase→snake_case), **no respuestas** (verificado en fuente 2.13.1:
    `ipc/command.rs` `ResultTag::block` → `respond` = serde puro; el macro usa
    `respond_async_serialized`; el "camelCase" de core.js:262 es de nombres de comandos de
    plugin). Sin el fix, `tagType`/`childCount`/`hasChildren`/`createMask`/`bytesPerElem`
    llegaban snake_case → `undefined` en runtime (oculto porque el smoke GUI de 3b quedó sin
    entrada de usuario). Tests de regresión **rojo→verde**:
    `meta::tests::node_meta_serializes_camel_case` + `commands::tests::array_data_serializes_camel_case`.
  - **web**: `lib/hexfmt.ts` (`RawToText`/`TextToRaw`: separador `"  "`, fin de línea `"\r\n"`,
    elementos por línea 16/8/4/2 según bpe, elemento parcial final ignorado, token inválido → 0
    pero cuenta, `Split(null, RemoveEmptyEntries)` con blancos .NET; `readLe`/`writeLe`
    BitConverter LE — **bug propio encontrado y fix**: el sign-extend usa el bit alto del
    **último** byte, no del primero; `byteToDisplayChar`/`charToByte` `DefaultByteCharConverter`;
    `utf8GetString` conserva BOM / `utf8GetBytes`); `lib/hexbox.ts` (`HexBoxModel` completo:
    movimiento nibble/byte con los early-returns exactos del vendor, Shift-selection con anchor
    capturado en el **primer** keydown de Shift (`ShiftShiftKey`), insert/overwrite,
    backspace/delete con las guardas del vendor, copy/cut/paste ASCII (>0x7F ↔ '?'), ratón
    click/drag; + índice de elementos de `TextView`); `HexView.svelte` (rejilla DOM virtualizada
    12px/18px Courier New, line info 8d hex mayúsculas, selección azul/blanco sólo en el panel
    activo, shadow ARGB(100,60,188,255) sólo con foco, caret 1px en Insert / char-width en
    Overwrite, clicks fuera de datos ignorados, clipboard vía eventos copy/cut/paste del
    navegador, menú contextual del vendor `BuiltInContextMenu` Cut/Copy/Paste/sep/Select All);
    `HexEditorDialog.svelte` (tabs "Text View"/"Hex View" siempre visibles, título
    `"Editing: " + NodeName`, pestaña inicial Text si bpe>1, status bar por vista, Import/Export
    con filtro `"Binary Data|*|Text Data (*.txt)|*.txt"` FilterIndex 0 y extensión `== ".txt"`
    **case-sensitive**, errores dentro del form con los mensajes exactos, **quirk reproducido**:
    cambiar a Text marca Modified (`TextView.SetRawData` → TextChanged; Hex→Text sí, Text→Hex
    no), OK aplica sólo si Modified); `Dialog.svelte` (snippets opcionales `buttonsStart` +
    `status`); wiring: `openEdit` hex para los 4 arrays vía `readArray`, `applyHex` gated por
    modified (sin cambios cierra sin tocar el tag), `Toolbar.canEdit` + los 4 arrays.
    **118/118 tests node** (type-stripping nativo Node 26,
    `/tmp/opencode/smoke3c/test-hexfmt.mjs`: hexfmt todos los bpe/negativos/parciales/BOM +
    HexBoxModel movimiento/selección/edición/clipboard/ratón + índice TextView);
    svelte-check **0 errores** (15 warnings, mismo patrón estilo/a11y que 3a/3b); `vite build` ✓.
  - **Clippy 0 warnings** (rust-1.101.0, `--workspace --all-targets`): fixes
    `chunks_exact`→`as_chunks` ×3 (3c), `map_or(false,·)`→`is_some_and` ×2 +
    `NaturalComparer::default()`→unit struct (3b), `impl Default for AppState` (3a).
  - **`cargo test --workspace` 76/76** (nbt-core lib 67 + oráculo wine 4/4 printtree 427 s +
    CLI oracle 3 + src-tauri 2; log `/tmp/opencode/smoke3c/test-workspace.log`).
- Hallazgos / Evidence:
  - **Flujo HexEditor verificado contra el binario shipped 2.8.0** (dump
    `analysis/dumps/nbtexplorer-members.json` + `analysis/src/NBTExplorerSrc/NBTExplorer/Windows/EditHex.cs`):
    HexEditor abre **sólo** desde `FormHandlers.EditByteArrayHandler` (bytes en memoria del tag,
    no hex por file-offset); aplica sólo si `DialogResult.OK && Modified`; `HandleTabChanged` =
    oldView.GetRawData → newView.SetRawData → Activate. Import/Export actúan sólo sobre la vista
    activa (`_views[viewTabs.SelectedTab]`) y marcan `_modified = true` (EditHex.cs:484-552).
  - **Suite oracle wine**: ~6 s por invocación de NBTUtil bajo wineserver (`cargo test --workspace`
    ≈ 18 min). Un `futex_wait` + zombie `[NBTUtil.exe]` **parecía** cuelgue del harness, pero
    progresaba (pipes/zombies nuevos cada 6 s; diagnosticado con `/proc/<pid>/fd` + `wchan`).
    Ojo para futuras corridas: no matar la suite por esta apariencia.
- Decisiones (divergencias documentadas vs vendor):
  - `IsMono()` del vendor (oculta Hex View bajo Mono/Wine) → el port nativo muestra ambas tabs.
  - Bug ShiftUp del vendor (`sel -= 16` doble → longitud negativa) porteado como sustracción única.
  - Tab/Shift+Tab conmutan panel hex↔string de forma simétrica (el vendor saca el foco del control
    desde la vista string; adaptación para mantener el foco dentro del form).
  - Status bar con datos vacíos: `0x0000` (no se reproduce el quirk de valor negativo de WinForms).
  - `BuiltInContextMenu` reimplementado como menú DOM; el clipboard programático del menú es
    best-effort (permisos del webview); Ctrl+C/X/V vía eventos del navegador.
  - Click en la zona de line-info ignorado; el menú contextual se cierra al scrollear.
  - Skip + document: EBCDIC CP500, modo read-only, `HexBox.Find`, `PasteHex`/`CopyHex`
    (sin key-binding en 2.8.0).
- Bloqueos: ninguno. Smoke GUI opcional (routing uinput→KWin sigue roto desde 3b; la lógica
  queda cubierta por tests node + svelte-check + build + suite Rust).
- Siguiente: **Fase 3d — Find/Replace + Chunk Finder**.

**2026-12-28** — Fase 3d completada: Find/Replace + Chunk Finder.
- Hecho:
  - **Fix bug persistencia de árbol (prerrequisito)**: newtype `TreeMut<'a>` en `commands.rs`
    (sostiene `MutexGuard<AppState>` + `Deref`/`DerefMut`); `tree`/`tree_mut`/`sort_children`
    pasan a `pub(crate)`; tests de regresión verdes. El patrón clone de 3a (E0515) mutaba una
    copia — search/replace no habrían persistido.
  - **src-tauri**: `search.rs` — **9 comandos** (`search_start`, `search_next`, `rule_find`,
    `replace_current`, `replace_all`, `find_chunk`, `expand_ancestors`, `search_cancel`,
    `rule_reset`) + wire `RuleJson` (camelCase; `op` = símbolo de display) + `ReplTag`
    (`{name, tagType, value, bytes}`) + fns puras (`to_search_rule`, `build_repl_tag`,
    `apply_replacements`) + **5 tests**; `state.rs` — `SearchSession { root, matches, cursor,
    done, last_found }` ×2 (`nv_session` + `rule_session`) + `next_match()` (renombrado de
    `next()` — confusión clippy con Iterator); `commands.rs` resetea sesiones en `open_paths`;
    `meta.rs` — `path_name` (`NodePathName`) para el breadcrumb; nbt-core — wrapper pub
    `anvil_coordinates`.
  - **web**: `ipc.ts` (9 wrappers); `types.ts` (`RuleJson`/`ReplTag`/`*_OPS`, `CAP.SEARCH`);
    `search.svelte.ts` (kinds find/chunkfinder/findreplace, `nvActive`, mensajes como toast
    auto-limpio, `revealNode`/`doFind`/`doFindNext`/`findNextOrOpen`/`openChunkFinder`/
    `doFindChunk`/`openFindReplace`/`closeSearchDialog`/`resetSearch`); `coords.ts`
    (matemática FindBlock fiel, **8/8 tests node** — type-stripping Node 26,
    `/tmp/opencode/smoke3d/coords.test.ts`); `TreeView` (`data-id` + scroll de reveal);
    `Dialog.svelte` (`okLabel`/`cancelLabel` + Enter respetando `defaultPrevented` + **pila
    modal a nivel de módulo** — sólo el diálogo top responde a Esc/Enter, necesario para
    RuleEditor/ReplTagEditor anidados + snippet `footer`); 5 diálogos: `FindDialog` (361×100,
    checkboxes decorativos), `ChunkFinderDialog` (5 grupos × X/Z, fan-out `Apply*` fiel,
    watermarks, Find gated en ambos `localChunk`), `FindReplaceDialog` (718×314: árbol de
    reglas anidado + expand + doble-click edit, toolstrips 1/2 en orden/separadores/tooltips
    del Designer, breadcrumb, checkbox "Delete matched tags…", Cancel/Find Next/Replace/
    Replace All), `RuleEditorDialog` (273×151, combo con **nombres de enum**, validación
    dentro del form), `ReplTagEditorDialog` (Name + Value|Size); `SearchDialogs.svelte`
    (dispatcher + toast); `+page.svelte` (acciones, Ctrl+F/F3/Ctrl+H con guarda
    `search.dialog !== null`, `doOpen`→`resetSearch`, Toolbar `onFind={findNextOrOpen}`);
    MenuBar Search (Find.../Find Next/sep/Replace.../sep/Chunk Finder...); Toolbar FindNext
    (`CanSearchNode || nvActive`) + **fix 2 iconos rotos desde 3a** (`tb-open-folder`→
    `tb-openfolder`, `tb-find-next`→`tb-findnext` — 404 en runtime).
  - svelte-check **0 errores** (28 warnings estilo/a11y, mismo patrón que 3a-3c); `vite build` ✓;
    clippy **0 warnings** (`--workspace --all-targets`); **`cargo test --workspace` 83/83**
    (nbt-core lib 67 + oráculo wine 4/4 131 s + src-tauri 9 + CLI oracle 3 62 s; log
    `/tmp/opencode/smoke3d/test-workspace.log`).
- Hallazgos / Evidence (fuente upstream + CIL shipped; orden de spec REA > upstream > wine):
  - **Name/value** (`NameValueSearchState.TestNode`): substring ignore-case sobre `NodeName`/
    `NodeDisplay` (`CompareInfo.IndexOf`); tokens siempre `Some(raw)` (nunca null) → token
    vacío matchea nodos **con** nombre pero excluye los sin nombre; **checkboxes
    MatchName/MatchValue decorativos** (auto-marca al escribir, nunca se leen — Find.cs).
    Mensaje MainForm: "End of results" (r minúscula); **FindReplace: "End of Results"**
    (FindReplace.cs:318).
  - **`SearchWorker.Run`** llama `MoveNext()` **una sola vez**: false → `InvokeEndCallback`.
    Find Next (`TerminateOnDiscover=true`) cede un match por click; agotamiento → "End of
    Results" y la sesión **no se nulla** (sólo `Reset`) → se repite hasta cambio de scope/
    cierre. Replace All (`TerminateOnDiscover=false`) ejecuta el generador entero en el primer
    `MoveNext` → **siempre** EndCallback al final; `RunContinuousReplace` → `Reset()` tras
    correr. MainForm (name/value) **sí** nulla `_searchState` en End (`MainForm.cs:417`) —
    ambas asimetrías reproducidas.
  - **Búsqueda por reglas sólo compound** (`ContainerRuleSearchState.TestNode` castea a
    `TagCompoundDataNode`). `RuleTreeController`: el combo muestra **nombres de enum**
    (`Items.Add(op.Key)`), los símbolos son sólo de `NodeDisplay`; iconos 18-21
    (root/union/intersect/wildcard) **fuera del ImageList (0-17)** → blancos upstream → se
    renderizan sin icono; iconos de hoja = Fugue `document-attribute-*` (byte→0 … string→7).
  - **Fan-out FindBlock** (verificado línea a línea, `FindBlock.cs:282-366`): estado de grupo
    por eje + cajas `{text, wm, active}`; oninput parsea **primero** (fallo → sólo texto de la
    caja, campo del grupo intacto); primario=negro / derivado=gris; campo de grupo =
    `parseInt32` del string aplicado (watermarks de rango "(0 to 31)" → null; enteros como
    "163" → setean); foco limpia watermark, blur restaura si vacío; inicial
    `applyRegion("0", true)`; **Region puede quedar null** (escribir Local Block primero →
    "(ANY)") → C# crashea en `.Value`; el port short-circuita a "Chunk not found.". Find
    habilitado sólo si ambos `localChunk` no-null.
  - **ExplorerBar**: `SearchRootChanged` → `_mainSearchRoot = nuevo; Reset()` (= `rule_reset`).
  - **Toolbar**: `_buttonFindNext.Enabled = node.CanSearchNode || _searchState != null`
    (`MainForm.cs:485`); `_buttonFindNext_Click` = sesión ? siguiente : abre Find.
  - **Menú** (`MainForm.Designer.cs`): Find...=Ctrl+F, Find Next=F3, sep, Replace...=Ctrl+H,
    sep, Chunk Finder... (sin shortcut). Tooltips toolstrips 1/2 verificados
    (`FindReplace.Designer.cs:155/360` + Text de cada botón).
  - **Svelte 5**: `export let` **inválido en runes mode** (`legacy_export_invalid`) —
    RuleEditorDialog quedó escrito así en la sesión previa → svelte-check **18 errores**;
    convertido a `$props()` (+ `state_referenced_locally`: `OPS[family]`/`SIZED.has(tagType)`
    → `$derived`); `bind:this` no acepta ternarios → foco vía `data-cf-first` +
    `querySelector` en `$effect`.
- Decisiones (divergencias documentadas):
  - **Sin `CancelSearchForm`/streaming de progreso** (IPC síncrono; patrón 3a-3c) → follow-up.
  - **Edición de reglas en mitad de búsqueda**: la sesión retiene el `RuleJson` de la creación
    (C# sostiene referencia viva al árbol de reglas — divergencia de borde).
  - **Replace All**: una llamada IPC batching (C# reemplaza por match durante el recorrido;
    resultado observable idéntico) + "End of Results" al final.
  - **Region null → short-circuit** ("Chunk not found." en vez del crash de C#).
  - **Breadcrumb sin dropdown de hijos-contenedor** (ExplorerBarController) → follow-up.
  - **Editor de reemplazo consolidado** (Name + Value|Size en un form) vs 2 pasos upstream
    (CreateNodeForm luego EditValue/EditString); display de arrays = contador práctico
    (`[N bytes]`/`[N]`) en vez de `System.Byte[]` (cosmético).
  - FindReplace **modal** aquí (upstream `form.Show()` no-modal; conducta funcional igual).
- Bloqueos: ninguno. Smoke GUI opcional (routing uinput→KWin sigue roto desde 3b; lógica
  cubierta por tests node + svelte-check + build + suite Rust).
- Siguiente: **Fase 3e — Settings XDG + menús/iconos polish** (+ follow-ups de 3d: dropdown
  del breadcrumb, CancelSearchForm/streaming de progreso, edición anidada del árbol de
  reemplazo).

**2026-12-28** — Fase 3e completada: Settings XDG + menús/iconos polish + About + crash report.
- Hecho:
  - **src-tauri**:
    - `settings.rs` (nuevo): `SettingsFile {recentFiles, recentDirs}` (camelCase + `default`);
      `config_path()` = `$XDG_CONFIG_HOME/nbtexplorer/settings.json` → fallback
      `$HOME/.config/…`; `load` (ausente/corrupto → default, fiel al `catch` de
      `GetRecentFiles`); `save` (create_dir_all + pretty JSON); 3 tests.
    - `logging.rs` (nuevo): hook de panic que appenda el `error.log` en formato upstream
      (`$XDG_STATE_HOME/nbtexplorer/error.log`): "NBTExplorer Error Report\r\n" +
      `DD/MM/YYYY HH:MM:SS` + "…while trying to run: Panic\r\n" + "Message: …" + stack +
      `-------` (CRLF exacto); `dotnet_now()` con Hinnant `civil_from_days` (sin chrono);
      hook encadenado (conserva stderr) + `Backtrace::capture`; 5 tests con fechas fijas.
    - `commands.rs`: **fix fidelidad recents** — `open_paths` registra en el historial
      **todo path existente** (`is_dir`→RecentDirectories, `is_file`→RecentFiles) abriese o
      no el fichero (3a sólo registraba éxitos; upstream `OpenPaths` pushea sin condición);
      `minecraft_save_dir()` (candidatos `$HOME/.minecraft/saves` → XDG data
      `$XDG_DATA_HOME`|`$HOME/.local/share` + `minecraft/saves`; primer dir existente o
      `None` → el frontend reproduce el camino de fallo upstream); `open_in_explorer(id)`
      (resuelve `NodeData::Directory{path}` server-side → `xdg-open` detached, Err
      "Can't open directory: {e}"); `open_external(target)` (link de About; sólo `https://`
      sin whitespace/controles); `save_settings(state)`; +2 tests. Comando viejo
      `open_minecraft_save` retirado (2.8.0 no tiene ese flow; el menú resuelve solo).
    - `meta.rs`: **fix** `icon_of` Schematic 13→**15** (`DefaultIcon`) + test de regresión
      `schematic_uses_default_icon`.
    - `lib.rs`: módulos `settings`/`logging`; setup = `logging::init()` + carga de settings
      en `AppState` **antes** que los startup paths; handlers ±. Versión → **2.8.0**
      (`Cargo.toml` + `tauri.conf.json`) para que `app_info`/About digan "NBTExplorer 2.8.0".
  - **web**:
    - `ipc.ts`: `minecraftSaveDir`, `openInExplorer`, `openExternal`, `saveSettings`.
    - `iconmap.ts`: fuera la entrada 18 — `root.png` (copia de `folder.png` inventada en 3a)
      se elimina; el ImageList shipped sólo tiene keys 0-17 y el root nunca se renderiza →
      fallback `question-white` (= `DefaultIcon` upstream).
    - `MenuBar.svelte`: reescrito — **16 iconos de menú auténticos** (resx `_menuItem*.Image`
      → `static/icons/menu-*.png`), ShortcutKeys del Designer alineados a la derecha, gating
      `UpdateUI` (save=`app.modified`; cut/copy/paste/rename/edit/find/refresh=caps de
      selección simple; delete=algún DELETE; moveUp/Down=REORDER + límites de índice;
      findNext=`nvActive`; openInExplorer=selección simple Directory), orden upstream de
      `DropDownItems` (File: seps 12/3/4/8), recents numerados `"1  path"`
      (`BuildRecentEntriesDropDown`), Exit=Alt+F4.
    - `AboutDialog.svelte` (nuevo): fiel a `About.Designer.cs` — 380×144 FixedDialog, título
      "About NBTExplorer", **sin botones**, pictureBox 78×78 StretchImage @(12,12) con el
      `about.png` **auténtico** (MD5 idéntico al `pictureBox1.Image` del resx shipped),
      linkLabel 272×133 @(96,12) Segoe UI 9pt; **texto verificado byte a byte** del resx
      shipped (8 líneas, 203 chars CRLF; `{ver}`→"2.8.0"); link → `open_external` →
      github.com/jaquadro/NBTExplorer; cierra con Esc.
    - `+page.svelte`: helper `confirmUnsaved(msg)` (título **"Unsaved Changes"** — el
      refresh de 3a/3d usaba "NBTExplorer"); confirms antes de Open/Open Folder/Minecraft
      Save Folder/Refresh (strings "…anyway?" verificados en `user_strings` shipped);
      `doOpen` con fallos → toast "One or more selected files failed to open."; acciones
      `openInExplorer` (Ctrl+Shift+E) y `about` (F1); **`onCloseRequested` =
      saveSettings → confirm("Close anyway?") → `destroy()`** (fiel a `MainForm_Closing`:
      los recents se persisten **aunque se cancele** el cierre); `exit` (menú) →
      `getCurrentWindow().close()`; `pickOpenSave` = flow del resolver (None → resetTree +
      toast); recents **sin** confirmación (fiel: `_menuItemRecentPaths_Click` → `OpenPaths`
      directo); `handleKeys` se omite con About abierto (upstream: `ShowDialog` modal).
  - Verificación: svelte-check **0 errores** (28 warnings estilo/a11y, mismo patrón 3a-3d);
    `vite build` ✓; clippy **0 warnings** (`--workspace --all-targets`; tras fix de 4
    `doc_list_item_overindented` en la doc de `logging.rs`); `cargo test --workspace`
    **93/93** (nbt-core lib 67 + oracle wine 4/4 426 s + src-tauri 19 + CLI oracle 3 154 s;
    log `/tmp/opencode/smoke3e/test-workspace.log`).
- Hallazgos / Evidence:
  - **Close flow de Tauri 2.13.1** (verificado en el fuente del wrapper JS,
    `@tauri-apps/api/window.js`): si existe listener `onCloseRequested`, el backend hace
    `api.prevent_close()` antes de emitir al webview; el wrapper hace **`await handler(evt)`**
    y auto-`destroy()` **sólo** si el handler no hizo `preventDefault` (semántica segura para
    handlers async). `window.close()` re-dispara el evento (loop) → forzar cierre =
    `destroy()`.
  - **Settings shipped 2.8.0**: sólo `RecentFiles`/`RecentDirectories` (dump REA
    `analysis/dumps/nbtexplorer-members.json`) → **no persiste geometría de ventana**; se
    descarta la mención de §2 ("geometría de ventana") como suposición sin evidencia.
  - **About**: `analysis/icons/resx/About/linkLabel1.Text.txt` (resx shipped) = 203 chars
    CRLF; el resx de upstream master es idéntico → sin divergencia. `LinkArea(171,32)` cubre
    la última línea ("NBTExplorer Github Project Page", 31 chars @172; `{ver}` y "2.8.0"
    miden 5 → adj=0).
  - **Schematic**: `SchematicDataNode` **no** está registrado en el registro efectivo
    `NodeTreeController.InitializeIconRegistry` (CIL shipped) → `DefaultIcon` (15); el slot
    13 (`map.png`) queda muerto upstream.
  - **Strings de confirmación** (`user_strings` shipped): "You currently have unsaved
    changes.  Close anyway?" / "Open new file anyway?" / "Open new folder anyway?" /
    "Open Minecraft save folder anyway?" / "Refresh data anyway?"; título "Unsaved Changes";
    fallo de apertura "One or more selected files failed to open."; "Can't open directory".
    **Doble espacio** tras "changes." (verificado con `repr()`).
  - **Shortcuts de menú** (Designer): Ctrl+O, Ctrl+Shift+O, Ctrl+Shift+E, Ctrl+S, F5,
    Alt+F4 | Ctrl+X/C/V, Ctrl+R, Ctrl+E, Del, Ctrl+Up/Down | Ctrl+F, F3, Ctrl+H | F1. Sólo
    los 16 ítems tienen icono (OpenMinecraftSaveFolder/OpenInExplorer/Replace/Chunk Finder
    no); mnemónicos `&` omitidos en el port.
  - **Crash report** (`Program.cs:95-108`): `WriteLine("NBTExplorer Error Report")` +
    `WriteLine(DateTime.Now)` + `-------` + texto + stack + `-------` + línea vacía (CRLF).
    El timestamp es `DateTime.Now.ToString()` **según la cultura actual** (en-US:
    `12/28/2026 2:30:00 PM`; es-ES: `28/12/2026 14:30:00`) → no hay un formato único
    "exacto"; el port fija `DD/MM/YYYY HH:MM:SS` (24 h, inequívoco, cultura de la máquina).
  - **Recents**: `AddPathToHistory` trunca a máx 5 (`while (list.Count >= 5)`); no se
    trunca al cargar (fiel: una colección a mano puede traer más).
- Decisiones (divergencias documentadas):
  - **Sin tracing-subscriber**: no hay emitters en la app, el feature `tracing` de tauri no
    está activo, y upstream 2.8.0 no produce fichero de log alguno más allá de `error.log`
    (anti-paridad); el hook de panic cubre el "equivalente a error.log" de §5. Documentado
    en la doc del módulo `logging.rs`.
  - Gating multi-selección: upstream `CanOperateOnSelection` es AND + consistencia
    `ElideChildren` + `SufficientCapabilities`; el port mantiene la aproximación de
    selección simple por caps (igual que ContextMenu/actions desde 3a).
  - "Open in Explorer": upstream deja el ítem *enabled* pegajoso con multi-selección o
    selección vacía (`UpdateUI` sólo corre sobre la selección); el port exige selección
    simple = Directory.
  - Recents vacíos: upstream muestra un dropdown vacío; el port un ítem deshabilitado
    "(empty)" (decisión 3a).
  - Sin títulos de MessageBox en el port (toasts); Esc cierra About (upstream sólo la X del
    title bar); `handleKeys` se omite con editor/search/About abiertos (conducta
    observable igual: upstream bloquea el menú tras `ShowDialog`).
  - Follow-ups de 3d siguen diferidos: dropdown del breadcrumb, CancelSearchForm/streaming
    de progreso, edición anidada del árbol de reemplazo.
- Bloqueos: ninguno. Smoke GUI opcional (routing uinput→KWin sigue roto desde 3b; lógica
  cubierta por tests + svelte-check + build + suite Rust).
- Siguiente: **Fase 4 — Paridad GUI-vs-Wine + packaging Arch** (diff comportamental sobre el
  corpus, `tauri icon` + `.desktop` + hicolor, PKGBUILD AUR, AppImage; Flatpak/README
  opcionales).

**2026-12-28** — Demo visual post-3e (GUI viva en el escritorio).
- Hecho: lanzada la app con corpus vía CLI (`1_6_4-survival/level.dat` + `data/villages.dat`);
  captura spectacle: árbol con orden directory-first e iconos reales, menubar/toolbar/status bar
  ("4 nodes · 0 selected"), ventana 900×640. Instancias terminadas y puerto 1420 liberado al
  cerrar la sesión.
- Hallazgos:
  - **Sin tauri-cli, `cargo build` corre en modo dev**: el feature `tauri/custom-protocol` no
    queda activo → el contexto generado tiene `dev: true` (`tauri-macros`:
    `dev: cfg!(not(feature = "custom-protocol"))`) → el webview carga `devUrl`
    (localhost:1420) y muestra "Could not connect to localhost: Connection refused". Los smoke
    tests de 3a funcionaban porque había un servidor en 1420. Workaround de la demo:
    `python3 -m http.server 1420 --directory web/build`. **Fix para Fase 4**:
    `[features] default = ["custom-protocol"]` en `src-tauri/Cargo.toml` (o instalar tauri-cli).
  - Dos 404 en el log del servidor (`tb-open-folder.png`, `tb-find-next.png`, nombres pre-3d):
    sin referencias rancias en fuente ni en `build/` → caché rancia del webview de runs
    anteriores; inofensivo.
- Bloqueos: ninguno. uinput→KWin sigue roto: la demo es manual (el usuario opera; capturas
  bajo demanda con spectacle + crop PIL).
- Siguiente: **Fase 4** — paridad GUI-vs-Wine + packaging (incluye el fix `custom-protocol`).

**2026-12-29** — Fase 4: paridad GUI-vs-Wine + packaging Arch (fase de cierre).
- Hecho:
  - **Paridad GUI real**: la GUI WinForms 2.8.0 **corre** bajo wine-mono 2.0 (el fallback
    `supportedRuntime v2.0` del exe basta — la premisa de Fase 0 de "GUI Wine inutilizable" era
    falsa). Mismo mundo abierto en ambos
    (`analysis/corpus/substrate-data/1_6_4-survival`): árbol idéntico (`data, region, level.dat,
    level.dat_mcr, level.dat_old`, Directory-first + orden natural), twisties idénticos, menús
    (File/Edit/Search/Help) + toolbar Fugue idénticos. Capturas en `packaging/screenshots/parity-
    {wine-2.8.0,port}.png`. Ground-truth en fuente upstream: `NodeTreeController.CreateUnexpandedNode`
    (:790-799), `Directory/NbtFileDataNode.HasUnexpandedChildren => !IsExpanded`.
  - **Build release**: `[profile.release]` movido al workspace root (`codegen-units=1, lto=true,
    opt-level=3, strip=true`; **sin** clave `panic` — cargo ignora perfiles por paquete y el
    `catch_unwind`→exit 1 de `nbtutil` debe preservarse) → binario 12.8 → 6.6 MB stripped.
    `[features] default = ["custom-protocol"]` en `src-tauri/Cargo.toml`: fix del bug de la demo
    post-3e (`cargo build` sin tauri-cli generaba un binario que carga `devUrl`).
  - **Iconos auténticos**: fix del bug del carve de Fase 0 — la máscara DIB XOR se leía
    top-to-bottom (falta el flip bottom-up) y la AND mask se ignoraba (alpha=0 en todo).
    Re-parseo de los 5 bins RT_ICON (`analysis/icons/pe/res*_RT_ICON_*.bin`: BITMAPINFOHEADER 40B +
    paleta 256 + XOR bottom-up + AND 1bpp) → `icon-{16,32,48,128,256}.png` regenerados; el 256 del
    exe resultó **byte-idéntico** al `Dead_Bush_256.png` de upstream master (doble validación).
    Set completo regenerado con `npx tauri icon` (dirs ios/android eliminados).
  - **Bundles**: `npx tauri build` → deb/rpm/AppImage/pacman tar.gz+PKGBUILD (2.71 MiB c/u) en
    `target/release/bundle/`; layout FHS del tarball pacman verificado (bin, hicolor, desktop,
    `libgsttauriasset.so` de gstreamer — ése sólo lo emite el bundle de Tauri, no el PKGBUILD).
  - **Packaging AUR**: `packaging/aur/PKGBUILD` (source-build: `prepare`=npm ci, `build`=vite +
    `cargo build --release --locked -p nbtexplorer -p nbtutil`, `check`=tests unitarios; instala
    `/usr/bin/nbtexplorer` + `/usr/bin/nbtutil` + `.desktop` + hicolor 32/128/256 + LICENSE;
    comentarios de adaptación AUR: ya existen `nbtexplorer` (mono) y `nbtexplorer-bin` →
    rename/replace al enviar) + `.SRCINFO` (`makepkg --printsrcinfo`) + `LICENSE` (MIT) +
    `README.md` (features, paridad, instalación, layout).
  - **makepkg local**: `cd packaging/aur && makepkg -fd` → `nbtexplorer 2.8.0-1` compilado;
    `check()` verde (**67** nbt-core + **19** nbtexplorer tests unitarios, release+LTO); contenido
    del `.pkg.tar.zst` verificado (2.58 MiB: `usr/bin/×2`, desktop, hicolor ×3, LICENSE).
  - **Regresión final**: `cargo test --workspace` verde tras los cambios de perfil/features —
    incluye el gate duro del oráculo (`cli_oracle.rs` **3/3**: corpus sweep + readonly +
    mutación, 157 s bajo Wine) y los 19 tests de `nbtexplorer_lib`.
- Hallazgos / Evidence:
  - **Icono de ventana en Linux**: Tauri **no** embebe icono en el binario; KWin lo resuelve vía
    `.desktop` (StartupWMClass) + tema de iconos. Sin instalar → fallback (en esta máquina, el logo
    Wine de hicolor — de ahí la "pista" del icono naranja). Verificado end-to-end: instalar
    `.desktop`+hicolor en `~/.local` (exactamente lo que hace el PKGBUILD) → Dead Bush en el title
    bar. Documentado en README como esperado al correr el binario sin empaquetar.
  - Twisties: upstream añade placeholder cuando `HasUnexpandedChildren || Nodes.Count>0` y
    `HasUnexpandedChildren = !IsExpanded` para Directory **y** NbtFile → el `+` aparece en todos los
    contenedores sin expandir (incl. `.dat`); el `hasChildren` por capacidades del port coincide →
    **sin divergencia** (relectura previa corregida con zoom 4×).
  - KWin scripting (KWin 6): `caption`/`resourceClass` son **propiedades** (no métodos);
    `LayerShellV1Window` no tiene `caption` (guardar con `typeof`); `Scripting.start` no admite
    args; los logs salen por `journalctl --user _COMM=kwin_wayland`; `workspace.raiseWindow` +
    `keepAbove` para capturar ventanas tapadas.
  - makepkg: `-p <ruta>` exige el PKGBUILD en el cwd → `repo_root()` navega hacia arriba hasta
    `Cargo.toml` (funciona desde `packaging/aur` o la raíz). Los makedepends fallan aquí porque
    cargo/nodejs vienen de rustup/fnm, no de pacman → test local con `-d/--nodeps` (en AUR el
    check tiene sentido). `options=('debug')` quitado (cargo ya streamea; evita paquete -dbg).
  - Footgun repetido: `pkill -f "release/nbtexplorer"` en el mismo command line que relanza el
    binario mata el shell (exit 143) — separar kill y lanzamiento en llamadas distitas.
- Decisiones:
  - Icono de la app = Dead Bush carvado del exe shipped (aunque resultó byte-idéntico al de
    upstream master, la procedencia REA es la correcta para el target inmutable).
  - PKGBUILD source-build (no el estilo binario de Tauri); `pkgname=nbtexplorer` con
    provides/conflicts; deps runtime confirmadas vía ldd (webkit2gtk-4.1, gtk3, libsoup3, ssl,
    dbus); deb depends `libwebkit2gtk-4.1-0 libgtk-3-0 libssl3` (portable vía Provides t64).
  - Flatpak omitido (opcional en el plan; AppImage + pacman cumplen el criterio de salida).
- Bloqueos: ninguno. uinput→KWin sigue roto (desde 3b): la paridad GUI se hizo con capturas +
  CLI startup paths, sin automatización interactiva.
- Siguiente: **port completo** (Fases 0–4 ✅). Opcionales (fuera del criterio de salida):
  follow-ups diferidos de 3d (dropdown breadcrumb, CancelSearchForm/progreso streaming, edición
  anidada del árbol de reemplazo), plantilla Flatpak, envío al AUR (rename/replace).

**2026-12-29** — Fase 5: depuración runtime GUI (bugs reportados por el usuario).
- Hecho:
  - **5a — Twisties + doble-click (paridad 2.8.0)**: `TreeView.svelte` ahora renderiza
    cajitas `+`/`−` (13px, border 1px, estilo `MultiSelectTreeView`/WinForms `ShowPlusMinus`)
    **clicables** con un click (`stopPropagation`: no cambian la selección; tooltip
    Expand/Collapse) y el **doble-click = `EditNode`** (upstream `MainForm.cs:643-646` →
    `openEdit`; no-op en Directory/Compound/List/Fichero vía gate `CanEditNode` = cap EDIT).
    Bug propio pillado en revisión: el doble-click sobre la caja twisteaba **y** abría el
    editor (el dblclick bubbleaba a la fila) → `ondblclick` stopPropagation en `.tbox`.
    Backend `meta.rs`: **`has_children_of`** = port fiel del gate upstream
    `HasUnexpandedChildren || Nodes.Count > 0` (`NodeTreeController.CreateUnexpandedNode`:798):
    contenedores de tag `!expanded && TagCount > 0` (`TagDataNode.cs`:68 — compound/lista
    **vacíos sin `+`**); ficheros/directorios/regiones/chunks `!expanded` (siempre `+`
    colapsados: DirectoryDataNode.cs:48, NbtFileDataNode.cs:94, RegionFileDataNode.cs:57,
    CubicRegionDataNode.cs:40, RegionChunkDataNode.cs:50); expandido = hijos reales en la
    arena (`remove_child` poda muertos). `ContextMenu.svelte`: gate expandido ahora
    `hasChildren` (arregla bug latente: usaba `childCount > 0` y Directory/RegionFile
    devuelven `tag_count` 0 → nunca mostraba Collapse). Test de regresión
    `meta::tests::has_children_gate_matches_upstream` (9 casos: compound/lista vacíos,
    con entradas, directorio/fichero colapsados, expandido con/sin hijos, escalar).
  - **5b — CSS global**: nuevos `web/src/app.css` + `web/src/routes/+layout.svelte`
    (`html, body { margin/padding: 0; height: 100%; overflow: hidden }` +
    `box-sizing: border-box`). Sin él se aplicaba el margen default `body { margin: 8px }`
    → `.app { height: 100vh }` desbordaba 16px el viewport → **StatusBar (22px) cortada
    por la mitad** (síntoma del usuario).
  - **5c — Close flow Linux**: `capabilities/default.json` += `core:window:allow-close` +
    `core:window:allow-destroy` (**`core:default` no los incluye** — verificado en
    `tauri-2.13.1/permissions/window/autogenerated/reference.md`). `+page.svelte`
    `onCloseRequested` endurecido: `e.preventDefault()` **antes de cualquier await** (lo
    exige la doc de Tauri; antes el `preventDefault` iba después de `await saveSettings()`
    y un reject del handler — p.ej. `confirm()` fallando — saltaba el `destroy()` → ventana
    zombi), confirm con try/catch (fallo → cerrar), `destroy()` **explícito en ambas
    ramas** (sin depender del auto-destroy del wrapper). Test de regresión
    `src-tauri/tests/capabilities.rs` (falla si las permissions desaparecen).
  - **Verificación**: clippy **0 warnings** (`--workspace --all-targets`); svelte-check
    **0 errores** (29 warnings estilo/a11y — +1 vs 3e = el span twisty nuevo, mismo patrón
    que los divs de fila existentes; la nav de teclado ya cubre expand/colapsar);
    `cargo test -p nbtexplorer` **20+1 verdes**; `vite build` ✓; release vía
    `npm run tauri -- build --no-bundle` (frontend re-embedeado; `touch` lib.rs+build.rs
    para forzar re-compilación tras el fix del dblclick); **smoke visual** (spectacle `-a`,
    KWin raise): `1_6_4-survival` → 6 nodos con `+` (data, region, level.dat, level.dat_mcr,
    level.dat_old + carpella) y StatusBar **"6 nodes 0 selected" completa**; orden
    directory-first intacto. `strings` del binario: `tbox` presente (frontend nuevo); las
    identifiers ACL no aparecen como strings (tauri-codegen las resuelve en compile-time —
    un typo en el identifier habría rotado el build).
- Hallazgos / Evidence:
  - **Doble-click 2.8.0 = `EditNode`**, no expandir (`MainForm.cs:643-646`:
    `_nodeTree_NodeMouseDoubleClick → _controller.EditNode`; `EditNode` gatea por
    `CanEditNode` = cap `Edit` — escalares/string/arrays; Directory/Compound/List/File no-op).
    El port mapeaba doble-click a `toggleExpand` → el usuario no encontraba el editor.
  - **Twisty WinForms**: el árbol es el vendor `MultiSelectTreeView` (extiende TreeView,
    `ShowPlusMinus` default true) → `+`/`−` de un click (`BeforeExpand`/`AfterExpand`);
    el port usaba ▸/▾ no clicables. `CollapseNode` upstream re-añade placeholder → el `+`
    vuelve al colapsar (nuestro `has_children` colapsado lo reproduce por kind).
  - **Contenedores de tag vacíos**: upstream **no** muestra twisty (`TagDataNode.cs`:68
    `!IsExpanded && TagCount > 0`); el port 3a-4 usaba `is_container_type && !expanded`
    (divergencia en compound/lista vacíos — corregida en 5a).
  - **`tag_count` (TagCount) = 0 en Directory/RegionFile** (se enumeran al expandir) →
    no sirve de gate UI; `childCount` del wire solo vale para display ("N entries").
  - **Close Linux (cadena completa verificada en las crates)**: tao-0.38
    `platform_impl/linux/event_loop.rs`: `connect_delete_event` → `Propagation::Stop`
    (inhibe **siempre**) + emite `CloseRequested` con `signal_tx`; tauri-2.13.1
    `manager/window.rs`: `prevent_close()` sólo si `has_js_listener(close-requested)` +
    `emit_to_window`; wrapper `@tauri-apps/api/window.js`:2030-2039: `await handler(evt)`
    → `destroy()` si no prevented. Sin `allow-destroy` en la ACL → invoke rechazado →
    ventana zombi (tao ya inhibió el close nativo). Menú Exit (`close()`) igual.
  - **`rebuildVisible` se auto-sana**: camina desde `getChildren(0)` re-trayendo página
    fresca por nivel (`cacheMetas`) → las metas de los nodos visibles siempre reflejan el
    estado backend (expand/collapse/expandTree) → **no** hace falta refresh extra de metas
    al togglear (el fix de metas stale del plan inicial era innecesario).
  - Smoke interactivo: uinput→KWin sigue roto (desde 3b) → verificación visual por
    spectacle + captura de ventana activa; lo interactivo (click `+`, doble-click edita,
    X cierra) queda para el usuario. `qdbus6 org.kde.KWin /Scripting` sigue operativo
    (loadScript+start; logs vía `journalctl --user _COMM=kwin_wayland`).
- Decisiones (divergencias documentadas):
  - Doble-click = **sólo edición** (paridad estricta 2.8.0); expandir = twisty/flechas.
  - Tooltips Expand/Collapse en el twisty (adaptación web; upstream no los tiene).
  - `confirm()` de cierre que falla → **cerrar** (no atrapar al usuario; upstream crashearía).
  - Doble-click sobre la caja twisty no abre el editor (stopPropagation del dblclick).
  - El warning a11y del span twisty (click sin keydown) se acepta: mismo patrón que 3a-3e
    y la nav de teclado global ya gestiona expand/colapsar.
- Bloqueos: ninguno. Pendiente: confirmación interactiva del usuario de los 4 síntomas
  (doble-click edita, `+` expande, StatusBar completa, X cierra con y sin cambios).
- Siguiente: confirmación del usuario; follow-ups diferidos de 3d/3e siguen abiertos
  (dropdown breadcrumb, CancelSearchForm/progreso streaming, edición anidada del árbol de
  reemplazo).

**2026-12-29** — README: guía completa de build/packaging (docs-only).
- Hecho: reescritas las secciones `Install` + `Build from source` del README en una sola
  sección **Build & install** con: (1) deps por distro (Arch/Debian-Ubuntu/Fedora, runtime
  WebKitGTK system-wide); (2) build de ejecutables (`npm ci && npm run build` + `cargo build
  --release -p nbtexplorer -p nbtutil`, feature `custom-protocol` embebe frontend, sin tauri-cli;
  `npx tauri dev` para desarrollo); (3) bundles con `npm run tauri build` → tabla AppImage/.deb/
  .rpm/pacman con rutas reales de `target/release/bundle/` y comandos de instalación; pacman en
  dos rutas: `packaging/aur && makepkg -fci` (fuente, ambos binarios + desktop + iconos,
  recomendada) y bundle pre-hecho `target/release/bundle/pacman && makepkg -fi` (GUI-only,
  `nbt-explorer-bin`). Nota AUR y sección Window/taskbar icon intactas.
- Verificado contra el repo real: nombres de members del workspace, `bundle.targets` en
  `tauri.conf.json` (`deb/rpm/appimage/pacman`), contenido del tarball pacman (sólo
  `usr/bin/nbtexplorer` + `.desktop`, sin `nbtutil` → por eso la ruta (a) sigue siendo la
  recomendada), symlink `apps/desktop/web/src-tauri → ../src-tauri` (de ahí que el comando
  tauri se lance desde `web/`).
- Bloqueos: ninguno.
- Siguiente: follow-ups diferidos abiertos (dropdown breadcrumb, CancelSearchForm/progreso,
  edición anidada del árbol de reemplazo).

**2026-12-29** — Limpieza del workspace + preparación para GitHub (docs/ops-only).
- Hecho:
  - **Bundles rescatados** → `~/Releases/nbtexplorer-2.8.0/` (appimage/deb/rpm/pacman, 489 MB).
  - **Borrados regenerables**: `spike/` (5.0 GB), `target/` (~19.5 GB), `apps/desktop/web/node_modules`
    (104 MB) → ~24.6 GB liberados.
  - **Rust desinstalado**: `rustup self uninstall -y` (toolchain stable + `~/.rustup` + `~/.cargo`,
    ~878 MB); sin leftovers ni refs en rc files. El usuario reinstalará vía **paru**.
  - **`.gitignore`** creado: ignora `target/`, `node_modules/`, `apps/desktop/web/build/`,
    `apps/desktop/src-tauri/gen/`, `/analysis`, `/NBTExplorer-2.8.0`, `/spike`.
- Estado post-limpieza: repo versionable **6.3 MB**; `analysis/` (214 MB) y `NBTExplorer-2.8.0/`
  (864 KB) conservados locales como evidencia (ignorados por git). `git init` lo hace el usuario.
- Bloqueos: ninguno. ⚠️ Hasta reinstalar rust/node no se puede rebuild; bundles terminados en
  `~/Releases/nbtexplorer-2.8.0/`.
- Siguiente: follow-ups diferidos abiertos (dropdown breadcrumb, CancelSearchForm/progreso,
  edición anidada del árbol de reemplazo).

*Plantilla de entrada (copiar/pegar al cerrar cada sesión de trabajo):*

```text
**YYYY-MM-DD** — <Fase N / tema>
- Hecho:
- Hallazgos / Evidence:
- Decisiones:
- Bloqueos:
- Siguiente:
```

## 10. Cómo retomar en una sesión fresca

1. **Sesión nueva en el mismo directorio** (recomendada): `opencode` → nueva sesión → `AGENTS.md` se inyecta solo → primer prompt: *"Lee PLAN.md (§9 Progreso) y continúa la siguiente fase."* Al cerrar: actualizar §9 + `cp` a `~/.opencode/plan/PLAN.md`.
2. **Continuar sesión existente**: `opencode run --continue "continúa el PLAN.md"` · `opencode mini --continue` · o `opencode session list` + `opencode run --session ses_xxx "..."`.
3. **Alternativa a `/clear`: compactación manual** — `opencode api post /api/session/<ses_id>/compact --data '{}'`: conserva la sesión con resumen estructurado (Objective/Next Move/decisiones/archivos) en vez de borrarla. La automática (default) dispara cerca del límite (~85% con buffer 15%); `compaction.keep.tokens` (default 15000) controla el detalle reciente conservado.
4. **Higiene de contexto**: salidas grandes → archivos (jq/grep sobre dumps, no volcar JSON); análisis REA pesado → subagentes (contexto propio, devuelven conclusiones); `~/.cache/rea` 7 días de retención → re-generar con los comandos de §1 si expira; corpus y dumps persistentes en `analysis/` (carpeta hermana, fuera del target).

---

*Generado el 2026-12-28 a partir de: REA 7.2.0 (managed lane) + `inspect-managed-artifact`/`inspect-managed-members`/`inventory-managed-features` sobre los 4 binarios, `user_strings` del exe, web (upstream GitHub, AUR, Flathub, crates.io). Target inmutable: `NBTExplorer-2.8.0/`.*