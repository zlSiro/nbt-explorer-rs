<script lang="ts">
  // Hub de acciones — port del cableado MainForm 2.8.0 (toolbar/menús/
  // shortcuts + NodeTreeController). Los forms de edición (3b) viven en
  // `$lib/editing.svelte` + `<EditDialogs />`.
  import { onMount } from "svelte";
  import { open, confirm } from "@tauri-apps/plugin-dialog";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import MenuBar from "$lib/components/MenuBar.svelte";
  import Toolbar from "$lib/components/Toolbar.svelte";
  import TreeView from "$lib/components/TreeView.svelte";
  import StatusBar from "$lib/components/StatusBar.svelte";
  import ContextMenu from "$lib/components/ContextMenu.svelte";
  import EditDialogs from "$lib/components/dialogs/EditDialogs.svelte";
  import SearchDialogs from "$lib/components/dialogs/SearchDialogs.svelte";
  import AboutDialog from "$lib/components/dialogs/AboutDialog.svelte";
  import * as ipc from "$lib/ipc";
  import { app, cacheMetas, rebuildVisible, resetTree } from "$lib/app.svelte";
  import { editor, selectedId, openEdit, openRename } from "$lib/editing.svelte";
  import {
    search,
    openFindDialog,
    doFindNext,
    findNextOrOpen,
    openChunkFinder,
    openFindReplace,
    resetSearch,
    showMessage,
  } from "$lib/search.svelte";
  import { CAP } from "$lib/types";
  import type { NodeMeta } from "$lib/types";

  // -- recents ---------------------------------------------------------------
  let recents = $state<{ files: string[]; dirs: string[] }>({ files: [], dirs: [] });
  async function loadRecents() {
    recents = { files: await ipc.recentFiles(), dirs: await ipc.recentDirs() };
  }

  // -- unsaved changes (3e) ----------------------------------------------------
  // `MainForm.ConfirmAction(actionMessage)`: si `_controller.CheckModifications()`
  // → MessageBox "You currently have unsaved changes.  {actionMessage}" título
  // **"Unsaved Changes"** (doble espacio tras "changes.", verificado en los
  // user_strings shipped). `ConfirmExit` usa "Close anyway?".
  const UNSAVED_TITLE = "Unsaved Changes";
  async function confirmUnsaved(actionMessage: string): Promise<boolean> {
    if (!app.modified) return true;
    return confirm(`You currently have unsaved changes.  ${actionMessage}`, {
      title: UNSAVED_TITLE,
      kind: "warning",
    });
  }

  // -- context menu ----------------------------------------------------------
  let ctx = $state<{ id: number; x: number; y: number; meta: NodeMeta } | null>(null);
  function showCtx(id: number, x: number, y: number) {
    const meta = app.nodes.get(id);
    if (meta) ctx = { id, x, y, meta };
  }

  // -- open ------------------------------------------------------------------
  async function doOpen(paths: string[]) {
    if (paths.length === 0) return;
    resetSearch(); // abrir una fuente nueva descarta sesiones de búsqueda
    resetTree();
    const res = await ipc.openPaths(paths);
    cacheMetas(res.nodes);
    app.hasTree = true;
    await rebuildVisible();
    app.modified = await ipc.checkModifications();
    await loadRecents();
    // `MainForm.OpenPaths`: failCount > 0 → MessageBox (sin título).
    if (res.failures.length > 0) {
      showMessage("One or more selected files failed to open.");
    }
  }

  async function pickOpen() {
    if (!(await confirmUnsaved("Open new file anyway?"))) return;
    const sel = await open({ multiple: true, filters: [{ name: "NBT", extensions: ["dat", "nbt", "mca", "mcr", "schematic", "schem"] }] });
    if (sel) doOpen(Array.isArray(sel) ? sel : [sel]);
  }
  async function pickOpenFolder() {
    if (!(await confirmUnsaved("Open new folder anyway?"))) return;
    const sel = await open({ directory: true });
    if (sel) doOpen([sel]);
  }
  /// `MainForm.OpenMinecraftDirectory`: confirma, resuelve el dir de saves
  /// (`%APPDATA%/.minecraft/saves` upstream; `$HOME/.minecraft/saves` +
  /// fallback XDG aquí) y lo abre. Si no existe upstream cae a `MyComputer`
  /// (no es directorio → OpenPaths falla): aquí el camino de fallo = árbol
  /// vacío + "One or more selected files failed to open.".
  async function pickOpenSave() {
    if (!(await confirmUnsaved("Open Minecraft save folder anyway?"))) return;
    const dir = await ipc.minecraftSaveDir();
    if (dir !== null) {
      doOpen([dir]);
    } else {
      resetSearch();
      resetTree();
      showMessage("One or more selected files failed to open.");
    }
  }

  // -- mount: recents + paths de la CLI (asociación de ficheros) --------------
  $effect(() => {
    queueMicrotask(async () => {
      await loadRecents();
      const sp = await ipc.startupPaths();
      if (sp.length > 0) await doOpen(sp);
    });
  });

  // -- close request (3e, endurecido en 5c) ---------------------------------------
  // `MainForm.MainForm_Closing`: **primero** `Settings.Default.Save()` (los
  // recents se persisten incluso si el usuario cancela el cierre — quirk
  // fiel), **después** `ConfirmExit()` ("Close anyway?", título "Unsaved
  // Changes").
  //
  // Flujo de cierre en Linux (verificado en tauri 2.13.1 + tao 0.38): el
  // delete-event de GTK lo inhibe tao **siempre** (`Propagation::Stop`) y
  // delega en JS — el backend hace `prevent_close()` si hay listener de
  // `tauri://close-requested` y el wrapper llama `destroy()` tras el
  // handler. Dos modos de fallo arreglados en 5c:
  // 1. `preventDefault()` debe llamarse **antes de cualquier await** (doc de
  //    Tauri): si el handler rechazaba (p.ej. `confirm()` fallando), el
  //    `destroy()` nunca se llegaba a llamar y la ventana quedaba zombi.
  // 2. La ACL debe permitir `core:window:allow-close`/`allow-destroy` (no
  //    las trae `core:default`; ver capabilities/default.json + test de
  //    regresión `tests/capabilities.rs`).
  // Ahora: preventDefault incondicional + `destroy()` explícito en ambas
  // ramas (sin depender del auto-destroy del wrapper).
  let aboutOpen = $state(false);
  onMount(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWindow()
      .onCloseRequested(async (e) => {
        e.preventDefault();
        try {
          await ipc.saveSettings();
        } catch {
          // best-effort: un fallo de persistencia no bloquea el cierre
        }
        if (app.modified) {
          let ok = false;
          try {
            ok = await confirm("You currently have unsaved changes.  Close anyway?", {
              title: UNSAVED_TITLE,
              kind: "warning",
            });
          } catch {
            // confirm falló → cerrar (no atrapar al usuario; upstream crashearía)
            ok = true;
          }
          if (!ok) return;
        }
        await getCurrentWindow().destroy();
      })
      .then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  // -- helpers ---------------------------------------------------------------
  /** Meta de la selección simple (primer id), o undefined. */
  function selMeta(): NodeMeta | undefined {
    const id = selectedId();
    return id !== undefined ? app.nodes.get(id) : undefined;
  }
  /** Gate de cap sobre la selección (upstream UpdateUI). */
  function hasCap(bit: number): boolean {
    const m = selMeta();
    return m !== undefined && (m.caps & bit) !== 0;
  }
  /** Paste/Rename en ficheros: gate dinámico `_tree != null` (expandido). */
  function fileGateOk(m: NodeMeta): boolean {
    if (m.kind === "NbtFile" || m.kind === "Schematic") return m.expanded;
    return true;
  }
  async function refreshModified() {
    app.modified = await ipc.checkModifications();
  }

  // -- actions ---------------------------------------------------------------
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const actions: Record<string, (...args: any[]) => void> = {
    open: pickOpen,
    openFolder: pickOpenFolder,
    openSave: pickOpenSave,
    save: async () => {
      await ipc.saveAll();
      app.modified = false;
    },
    refresh: async () => {
      // `_controller_ConfirmAction`: confirma si hay cambios sin guardar.
      if (!(await confirmUnsaved("Refresh data anyway?"))) return;
      const id = selectedId();
      if (id !== undefined) {
        await ipc.refreshNode(id);
        await rebuildVisible();
      }
    },
    exit: () => getCurrentWindow().close(),
    cut: async () => {
      if (!hasCap(CAP.CUT)) return;
      const id = selectedId();
      if (id === undefined) return;
      await ipc.cutNode(id);
      // el nodo desaparece del árbol → limpiar selección (WinForms reposiciona;
      // aquí se pierde la selección, equivalente funcional).
      app.selection = new Set();
      await rebuildVisible();
      await refreshModified();
    },
    copy: async () => {
      if (!hasCap(CAP.COPY)) return;
      const id = selectedId();
      if (id !== undefined) await ipc.copyNode(id);
    },
    paste: async () => {
      if (!hasCap(CAP.PASTE_INTO)) return;
      const m = selMeta();
      const id = selectedId();
      if (m === undefined || id === undefined) return;
      // RegionChunk: CanPasteIntoNode=false en 2.8.0; ficheros: árbol cargado.
      if (m.kind === "RegionChunk" || !fileGateOk(m)) return;
      const ok = await ipc.pasteInto(id);
      if (ok) {
        await rebuildVisible();
        await refreshModified();
      }
    },
    rename: async () => {
      const id = selectedId();
      if (id !== undefined) await openRename(id);
    },
    edit: async () => {
      const id = selectedId();
      if (id !== undefined) await openEdit(id);
    },
    delete: async () => {
      // Multi-selección: elimina cada nodo seleccionado con cap DELETE.
      const ids = [...app.selection].filter((i) => {
        const m = app.nodes.get(i);
        return m !== undefined && (m.caps & CAP.DELETE) !== 0;
      });
      if (ids.length === 0) return;
      await ipc.deleteNodes(ids);
      app.selection = new Set();
      await rebuildVisible();
      await refreshModified();
    },
    moveUp: () => moveSelected(-1),
    moveDown: () => moveSelected(1),
    find: () => openFindDialog(),
    findNext: () => doFindNext(),
    replace: () => openFindReplace(),
    findChunk: () => openChunkFinder(),
    about: () => (aboutOpen = true),
    /// `MainForm._menuItemOpenInExplorer_Click` (gate de UI: selección simple
    /// = Directory; el backend revalida el kind del nodo).
    openInExplorer: async () => {
      const id = selectedId();
      const m = id !== undefined ? app.nodes.get(id) : undefined;
      if (id === undefined || m === undefined || m.kind !== "Directory") return;
      try {
        await ipc.openInExplorer(id);
      } catch (err) {
        // upstream: MessageBox "Can't open directory" (Win32Exception.Message)
        showMessage(String(err));
      }
    },
    openRecent: (p: string) => doOpen([p]),
    // context
    expand: async () => {
      if (ctx) {
        await ipc.expandNode(ctx.id);
        await rebuildVisible();
        ctx = null;
      }
    },
    collapse: async () => {
      if (ctx) {
        await ipc.collapseNode(ctx.id);
        await rebuildVisible();
        ctx = null;
      }
    },
    expandChildren: async () => {
      if (ctx) {
        await ipc.expandNode(ctx.id);
        await rebuildVisible();
        ctx = null;
      }
    },
    expandTree: async () => {
      if (ctx) {
        await ipc.expandTree(ctx.id);
        await rebuildVisible();
        ctx = null;
      }
    },
  };

  /** Move Up/Down (ítems de lista, cap REORDER). */
  async function moveSelected(offset: number) {
    if (!hasCap(CAP.REORDER)) return;
    const id = selectedId();
    if (id === undefined) return;
    const ok = await ipc.moveNode(id, offset);
    if (ok) {
      await rebuildVisible();
      await refreshModified();
    }
  }

  // -- keyboard shortcuts (MainForm.Designer ShortcutKeys) --------------------
  // Ctrl+O open, Ctrl+Shift+O open folder, Ctrl+Shift+E open in explorer,
  // Ctrl+S save, F5 refresh, Ctrl+X/C/V cut/copy/paste, Ctrl+R rename,
  // Ctrl+E edit, Delete delete, Ctrl+Up/Down move, Ctrl+F find, F3 find next,
  // Ctrl+H replace, F1 about, Alt+F4 exit.
  // Se omiten con un form abierto (los diálogos gestionan sus teclas; upstream
  // los menús quedan bloqueados tras un `ShowDialog`) y TreeView ya ignora
  // Ctrl/Meta en flechas.
  function handleKeys(e: KeyboardEvent) {
    if (editor.current !== null) return;
    if (search.dialog !== null) return;
    if (aboutOpen) return; // About es ShowDialog modal upstream → menú bloqueado
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key;
    if (mod && !e.altKey) {
      if (e.shiftKey) {
        if (k.toLowerCase() === "o") {
          e.preventDefault();
          pickOpenFolder();
        } else if (k.toLowerCase() === "e") {
          e.preventDefault();
          actions.openInExplorer();
        }
        return;
      }
      switch (k.toLowerCase()) {
        case "o":
          e.preventDefault();
          pickOpen();
          return;
        case "s":
          e.preventDefault();
          actions.save();
          return;
        case "f":
          e.preventDefault();
          actions.find();
          return;
        case "h":
          e.preventDefault();
          actions.replace();
          return;
        case "x":
          e.preventDefault();
          actions.cut();
          return;
        case "c":
          e.preventDefault();
          actions.copy();
          return;
        case "v":
          e.preventDefault();
          actions.paste();
          return;
        case "r":
          e.preventDefault();
          actions.rename();
          return;
        case "e":
          e.preventDefault();
          actions.edit();
          return;
        case "arrowup":
          e.preventDefault();
          actions.moveUp();
          return;
        case "arrowdown":
          e.preventDefault();
          actions.moveDown();
          return;
      }
      return;
    }
    if (k === "F5") {
      e.preventDefault();
      actions.refresh();
      return;
    }
    if (k === "F3") {
      e.preventDefault();
      actions.findNext();
      return;
    }
    if (k === "F1") {
      e.preventDefault();
      actions.about();
      return;
    }
    if (k === "Delete") {
      e.preventDefault();
      actions.delete();
      return;
    }
    if (e.altKey && k === "F4") {
      e.preventDefault();
      actions.exit();
    }
  }
</script>

<svelte:window
  onclick={() => (ctx = null)}
  onkeydown={(e) => {
    if (e.key === "Escape") ctx = null;
    handleKeys(e);
  }}
/>

<div class="app">
  <MenuBar {actions} {recents} />
  <Toolbar
    onOpen={pickOpen}
    onOpenFolder={pickOpenFolder}
    onSave={actions.save}
    onRefresh={actions.refresh}
    onCut={actions.cut}
    onCopy={actions.copy}
    onPaste={actions.paste}
    onDelete={actions.delete}
    onRename={actions.rename}
    onEdit={actions.edit}
    onFind={findNextOrOpen}
  />
  <div class="body">
    <TreeView onContextMenu={showCtx} />
  </div>
  <StatusBar count={app.visible.length} />
</div>

{#if ctx}
  <ContextMenu x={ctx.x} y={ctx.y} meta={ctx.meta}
    actions={{
      expand: actions.expand,
      collapse: actions.collapse,
      expandChildren: actions.expandChildren,
      expandTree: actions.expandTree,
      moveUp: actions.moveUp,
      moveDown: actions.moveDown,
    }}
  />
{/if}

<EditDialogs />

<SearchDialogs />

{#if aboutOpen}
  <AboutDialog onClose={() => (aboutOpen = false)} />
{/if}

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    overflow: hidden;
  }
  .body {
    flex: 1;
    overflow: hidden;
  }
</style>
