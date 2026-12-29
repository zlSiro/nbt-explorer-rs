# AGENTS.md — nbt-explorer-linux

## Qué es este repo

**Release binario de NBTExplorer 2.8.0 (Windows, .NET) sin fuente**, en `NBTExplorer-2.8.0/`. Objetivo: analizarlo con REA y **reconstruirlo/portarlo para Linux**. No hay `.git`, ni build, ni tests: es un target de reverse engineering, no un proyecto compilable.

Upstream (fuente C# original, para comparar): `github.com/jaquadro/NBTExplorer` (email del autor incrustado en el binario). NBTExplorer derive de NBTEdit (copygirl); iconos: Fugue set.

## Inventario del target

| Archivo | Qué es |
|---|---|
| `NBTExplorer.exe` | GUI WinForms, PE32 i386, assembly v2.8.0.0, .NET Framework 4.0 Client Profile (+ v2.0) |
| `NBTModel.dll` | Modelo de datos (namespaces `NBTExplorer.Model`, `.Model.Search`) |
| `NBTUtil.exe` | CLI consola (`PrintUsage`, `WriteNbtTag`), .NET 2.0 |
| `Substrate.dll` | Librería NBT serialización (`Substrate.Core`, `Substrate.Data`) |

PDB leak en el exe: `E:\Workspace\Managed\NBTExplorer\NBTExplorer\obj\Release\NBTExplorer.pdb`.

## Análisis: REA (instalado)

REA 7.2.0 global + Ghidra 12.2 (`/opt/ghidra`, JDK 27 en `/usr/lib/jvm/java-27-openjdk`), registrado como MCP `rea` en OpenCode y Pi. Skill `reverse-engineer-anything`.

**Son PE managed: usa la lane managed, no Ghidra.** Ghidra solo para nativo (si apareciera).

- Verificado sin proveedor externo (estático puro, no carga CLR ni decompila):
  - `rea inspect-managed-artifact <abs-path> --json` — identidad PE/CLI
  - `rea inspect-managed-members <abs-path> --json` — miembros, firmas, CIL, `ldstr`
  - `rea inventory-managed-features <abs-path> --json` — enums, GUIDs
- Reconstrucción: `rea compare-managed-members`, `rea import-managed-reconstruction`, `rea evaluate-reconstruction-coverage`, `rea project-managed-application-graph`.
- MCP: `open_binary` → `list_procedures`/`search`/`trace` → `close_binary` (exporta snapshot si sirve).

### Gotchas de REA en esta máquina

- **Lanza el CLI desde fuera del target** (p. ej. `cd ~`) con **rutas absolutas**. Verificado: desde dentro de `NBTExplorer-2.8.0/` con ruta relativa, REA degrada la identidad del artefacto a `"format":"file"` y pierde PE/arquitectura; desde fuera con ruta absoluta detecta `pe/x86` correctamente.
- `rea doctor`/CLI en shell no-interactiva no ven `JAVA_HOME` (está en `~/.zshrc`, solo interactivo): prefija `JAVA_HOME=/usr/lib/jvm/java-27-openjdk` o el provider ghidra dirá `unsupported_version` (ve JDK 21, pide 25+). El servidor MCP ya lo trae en su `env`.
- Resultados grandes (>32 KB) se entregan como resumen + caché en `~/.cache/rea/evidence/`; pagina con `inspect-analysis-view` o `--detail complete`.
- Frida **no** funciona (binding nativo bloqueado por npm al instalar): `npm install -g --allow-scripts=frida` cuando se necesite.
- Si cambias el `env` del registro MCP, **reinicia OpenCode** para que el servidor lo herede.

## Ejecutar el target en Linux

- **Wine 11.23** instalado (`/usr/bin/wine`); no hay mono. Prueba: `wine NBTExplorer-2.8.0/NBTUtil.exe` (consola, más fiable que la GUI).
- La GUI WinForms 2.8.0 puede requerir `winecfg` (virtual desktop) — no verificado.

## Reglas de trabajo

- Target inmutable: los binarios son la evidencia; no modificar `NBTExplorer-2.8.0/`. Salida de análisis/reconstrucción en carpetas hermanas.
- Cita Evidence y limitaciones en los hallazgos (REA las reporta; p. ej. el análisis managed estático "did not load the assembly, resolve dependencies, decompile C#, or execute").
- Comparar la reconstrucción contra el fuente upstream de jaquadro y contra `compare-managed-members` antes de darla por buena.

## Retomar el port (memoria persistente)

- **`PLAN.md`** (raíz del repo) es la memoria persistente del port **Rust + Tauri 2** (paridad 2.8.0). Antes de cualquier tarea: leer **§9 Progreso** y continuar la siguiente fase. Al terminar: marcar checkboxes + entrada fechada en la bitácora + `cp PLAN.md ~/.opencode/plan/PLAN.md`.
- Evidencia REA: bundles en `~/.cache/rea/evidence/` (retención 7 días); dumps de miembros en `/tmp/opencode/*-members.json` (volátiles → mover a `analysis/` al iniciar Fase 0).
