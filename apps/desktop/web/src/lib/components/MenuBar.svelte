<script lang="ts">
  // Menús HTML (dropdowns propios) — port de MainForm.MainMenuStrip 2.8.0.
  // File / Edit / Search / Help, con los 16 iconos `_menuItem*.Image` del
  // resx shipped (extraídos en Fase 0), los ShortcutKeys del Designer y el
  // gating de `MainForm.UpdateUI` (3e).
  //
  // Divergencias documentadas (PLAN §9):
  // - Multi-selección: el gating upstream (`CanOperateOnSelection`) es AND +
  //   consistencia `ElideChildren` + `SufficientCapabilities`; aquí se usa la
  //   aproximación de selección simple por caps (igual que ContextMenu/actions
  //   desde 3a).
  // - "Open in Explorer": upstream deja el ítem *enabled* pegajoso con
  //   multi-selección o selección vacía (`UpdateUI` sólo corre sobre la
  //   selección); aquí se exige selección simple = Directory.
  // - Recents vacíos: upstream muestra un dropdown vacío; aquí un ítem
  //   deshabilitado "(empty)" (decisión 3a).
  // - Mnemónicos (&File, Alt+F…): omitidos (los shortcuts cubren la acción).
  import { app } from "$lib/app.svelte";
  import { search } from "$lib/search.svelte";
  import { selectedId } from "$lib/editing.svelte";
  import { CAP } from "$lib/types";
  import type { NodeMeta } from "$lib/types";

  let {
    actions,
    recents,
  }: {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    actions: Record<string, (...args: any[]) => void>;
    recents: { files: string[]; dirs: string[] };
  } = $props();

  let open = $state<string | null>(null);

  function toggle(name: string) {
    open = open === name ? null : name;
  }

  function close() {
    open = null;
  }

  // -- gating (port de `MainForm.UpdateUI`) -----------------------------------

  /** Meta de la selección simple (primer id), o undefined. */
  function selMeta(): NodeMeta | undefined {
    const id = selectedId();
    return id !== undefined ? app.nodes.get(id) : undefined;
  }
  function hasCap(bit: number): boolean {
    const m = selMeta();
    return m !== undefined && (m.caps & bit) !== 0;
  }

  const can = $derived.by(() => {
    const m = selMeta();
    // Move Up/Down: `TagDataNode.CanMoveNodeUp/Down` (índice en el contenedor
    // ordenado) — misma aproximación que ContextMenu (cap REORDER + aritmética
    // de índice).
    let canUp = false;
    let canDown = false;
    if (m !== undefined && (m.caps & CAP.REORDER) !== 0) {
      canUp = m.index > 0;
      const parent = m.parent !== null ? app.nodes.get(m.parent) : undefined;
      canDown = parent === undefined || m.index < parent.childCount - 1;
    }
    return {
      save: app.modified,
      cut: hasCap(CAP.CUT),
      copy: hasCap(CAP.COPY),
      paste: hasCap(CAP.PASTE_INTO),
      rename: hasCap(CAP.RENAME),
      edit: hasCap(CAP.EDIT),
      delete: hasCap(CAP.DELETE),
      moveUp: canUp,
      moveDown: canDown,
      find: hasCap(CAP.SEARCH),
      findNext: search.nvActive,
      refresh: hasCap(CAP.REFRESH),
      // `node is DirectoryDataNode` sobre la selección simple.
      openInExplorer: app.selection.size === 1 && m !== undefined && m.kind === "Directory",
    };
  });

  // -- especificación de menús (MainForm.Designer.cs) --------------------------

  interface Leaf {
    label: string;
    /** Icono 16×16 (`/icons/menu-*.png`); undefined = sin imagen upstream. */
    icon?: string;
    /** ShortcutKeys del Designer, en display WinForms ("Ctrl+Shift+O"). */
    shortcut?: string;
    /** Gating de UpdateUI; undefined = siempre habilitado. */
    enabled?: boolean;
    fn: () => void;
  }
  type Item = Leaf | { sep: string } | { label: string; sub: { label: string; fn: () => void; key: string }[] };

  const menus = $derived([
    {
      name: "File",
      // Orden de `fileToolStripMenuItem.DropDownItems` (separator 12/3/4/8).
      items: [
        { label: "Open...", icon: "menu-open", shortcut: "Ctrl+O", fn: () => actions["open"]?.() },
        { label: "Open Folder...", icon: "menu-openfolder", shortcut: "Ctrl+Shift+O", fn: () => actions["openFolder"]?.() },
        { label: "Open Minecraft Save Folder", fn: () => actions["openSave"]?.() },
        { sep: "f1" },
        { label: "Open in Explorer", shortcut: "Ctrl+Shift+E", enabled: can.openInExplorer, fn: () => actions["openInExplorer"]?.() },
        { sep: "f2" },
        { label: "Save", icon: "menu-save", shortcut: "Ctrl+S", enabled: can.save, fn: () => actions["save"]?.() },
        { label: "Refresh", icon: "menu-refresh", shortcut: "F5", enabled: can.refresh, fn: () => actions["refresh"]?.() },
        { sep: "f3" },
        {
          label: "Recent Files",
          // `BuildRecentEntriesDropDown`: "&" + (i+1) + " " + entry.
          sub: recents.files.map((p, i) => ({ label: `${i + 1} ${p}`, fn: () => actions["openRecent"]?.(p), key: "rf" + i })),
        },
        {
          label: "Recent Folders",
          sub: recents.dirs.map((p, i) => ({ label: `${i + 1} ${p}`, fn: () => actions["openRecent"]?.(p), key: "rd" + i })),
        },
        { sep: "f4" },
        { label: "Exit", icon: "menu-exit", shortcut: "Alt+F4", fn: () => actions["exit"]?.() },
      ] as Item[],
    },
    {
      name: "Edit",
      items: [
        { label: "Cut", icon: "menu-cut", shortcut: "Ctrl+X", enabled: can.cut, fn: () => actions["cut"]?.() },
        { label: "Copy", icon: "menu-copy", shortcut: "Ctrl+C", enabled: can.copy, fn: () => actions["copy"]?.() },
        { label: "Paste", icon: "menu-paste", shortcut: "Ctrl+V", enabled: can.paste, fn: () => actions["paste"]?.() },
        { sep: "e1" },
        { label: "Rename", icon: "menu-rename", shortcut: "Ctrl+R", enabled: can.rename, fn: () => actions["rename"]?.() },
        { label: "Edit Value", icon: "menu-editvalue", shortcut: "Ctrl+E", enabled: can.edit, fn: () => actions["edit"]?.() },
        { label: "Delete", icon: "menu-delete", shortcut: "Del", enabled: can.delete, fn: () => actions["delete"]?.() },
        { sep: "e2" },
        { label: "Move Up", icon: "menu-moveup", shortcut: "Ctrl+Up", enabled: can.moveUp, fn: () => actions["moveUp"]?.() },
        { label: "Move Down", icon: "menu-movedown", shortcut: "Ctrl+Down", enabled: can.moveDown, fn: () => actions["moveDown"]?.() },
      ] as Item[],
    },
    {
      name: "Search",
      // Replace/Chunk Finder/OpenMinecraftSaveFolder/OpenInExplorer sin imagen upstream.
      items: [
        { label: "Find...", icon: "menu-find", shortcut: "Ctrl+F", enabled: can.find, fn: () => actions["find"]?.() },
        { label: "Find Next", icon: "menu-findnext", shortcut: "F3", enabled: can.findNext, fn: () => actions["findNext"]?.() },
        { sep: "s1" },
        { label: "Replace...", shortcut: "Ctrl+H", fn: () => actions["replace"]?.() },
        { sep: "s2" },
        { label: "Chunk Finder...", fn: () => actions["findChunk"]?.() },
      ] as Item[],
    },
    {
      name: "Help",
      items: [{ label: "About", icon: "menu-about", shortcut: "F1", fn: () => actions["about"]?.() }] as Item[],
    },
  ]);
</script>

<svelte:window onclick={close} onkeydown={(e) => e.key === "Escape" && close()} />

<div class="menubar" onclick={(e) => e.stopPropagation()}>
  {#each menus as menu (menu.name)}
    <div class="menu">
      <button
        class="menu-title"
        class:open={open === menu.name}
        onclick={() => toggle(menu.name)}
      >
        {menu.name}
      </button>
      {#if open === menu.name}
        <div class="dropdown">
          {#each menu.items as item, i (i)}
            {#if "sep" in item}
              <div class="sep" />
            {:else if "sub" in item}
              <div class="item has-sub">
                <span class="gutter"></span>
                <span class="label">{item.label}</span>
                <span class="arrow">▸</span>
                <div class="dropdown sub">
                  {#each item.sub as s (s.key)}
                    <button class="item subitem" onclick={() => { s.fn(); close(); }}>
                      <span class="gutter"></span>
                      <span class="label">{s.label}</span>
                    </button>
                  {:else}
                    <div class="item subitem disabled"><span class="gutter"></span><span class="label">(empty)</span></div>
                  {/each}
                </div>
              </div>
            {:else}
              <button
                class="item"
                disabled={item.enabled === false}
                onclick={() => { item.fn(); close(); }}
              >
                <span class="gutter">
                  {#if item.icon}
                    <img src="/icons/{item.icon}.png" alt="" width="16" height="16" />
                  {/if}
                </span>
                <span class="label">{item.label}</span>
                {#if item.shortcut}
                  <span class="shortcut">{item.shortcut}</span>
                {/if}
              </button>
            {/if}
          {/each}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .menubar {
    display: flex;
    align-items: center;
    height: 24px;
    background: #f0f0f0;
    border-bottom: 1px solid #d0d0d0;
    flex: none;
    font-size: 13px;
    user-select: none;
  }
  .menu {
    position: relative;
  }
  .menu-title {
    height: 24px;
    padding: 0 10px;
    border: none;
    background: transparent;
    cursor: default;
    font: inherit;
  }
  .menu-title:hover,
  .menu-title.open {
    background: #e0e0e0;
  }
  .dropdown {
    position: absolute;
    top: 24px;
    left: 0;
    min-width: 200px;
    background: #fff;
    border: 1px solid #c0c0c0;
    box-shadow: 2px 2px 6px rgba(0, 0, 0, 0.2);
    z-index: 100;
    padding: 2px 0;
  }
  .dropdown.sub {
    top: -2px;
    left: 100%;
  }
  .item {
    display: flex;
    align-items: center;
    width: 100%;
    text-align: left;
    padding: 3px 24px 3px 6px;
    border: none;
    background: transparent;
    cursor: default;
    font: inherit;
    white-space: nowrap;
  }
  .item:hover:not(:disabled):not(.disabled) {
    background: #0078d7;
    color: #fff;
  }
  .item:disabled,
  .item.disabled {
    color: #aaa;
  }
  .item .gutter {
    width: 22px;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .item .label {
    flex: 1 1 auto;
  }
  .item .shortcut {
    margin-left: 28px;
    color: #666;
  }
  .item:hover:not(:disabled):not(.disabled) .shortcut {
    color: #fff;
  }
  .item .arrow {
    margin-left: 16px;
    font-size: 10px;
  }
  .item.subitem {
    padding: 3px 24px 3px 6px;
  }
  .has-sub {
    position: relative;
  }
  .has-sub:hover {
    background: #0078d7;
    color: #fff;
  }
  .sep {
    height: 1px;
    background: #e0e0e0;
    margin: 3px 1px;
  }
</style>