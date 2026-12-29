<script lang="ts">
  import { app, getRows, toggleExpand, select } from "$lib/app.svelte";
  import { editor, openEdit } from "$lib/editing.svelte";
  import { iconPath } from "$lib/iconmap";

  let { onContextMenu }: { onContextMenu?: (id: number, x: number, y: number) => void } = $props();

  let treeEl = $state<HTMLDivElement | null>(null);

  // Foco al árbol al montar (teclado desde el arranque, como el TreeView de
  // NBTExplorer que tiene el foco inicial).
  $effect(() => {
    if (treeEl) treeEl.focus();
  });

  // Scroll al nodo revelado por una búsqueda (3d): `app.revealTarget.nonce`
  // cambia → buscamos la fila y la traemos al view (`ScrollNode`/
  // `TreeNode.EnsureVisible` upstream).
  $effect(() => {
    const target = app.revealTarget;
    if (!target || !treeEl) return;
    // espera al render de las filas (rebuildVisible ya corrió antes)
    queueMicrotask(() => {
      const el = treeEl?.querySelector(`[data-id="${target.id}"]`);
      el?.scrollIntoView({ block: "nearest" });
    });
  });

  function handleClick(e: MouseEvent, id: number) {
    select(id, e.ctrlKey || e.metaKey, e.shiftKey);
    treeEl?.focus();
  }

  function handleDblClick(id: number) {
    // Upstream `_nodeTree_NodeMouseDoubleClick` → `_controller.EditNode`:
    // abre el editor del tag (no-op si `CanEditNode` false — Directorio/
    // Compound/List/Fichero). Expandir/colapsar es del twisty `+`/`−`.
    openEdit(id);
  }

  /// Click en el twisty `+`/`−` — WinForms `BeforeExpand`/`AfterExpand`:
  /// alterna sin cambiar la selección (stopPropagation: la fila no selecta).
  function handleTwistyClick(e: MouseEvent, id: number) {
    e.stopPropagation();
    toggleExpand(id);
  }

  function handleContext(e: MouseEvent, id: number) {
    e.preventDefault();
    if (!app.selection.has(id)) select(id, false, false);
    treeEl?.focus();
    onContextMenu?.(id, e.clientX, e.clientY);
  }

  // Navegación de teclado (MainForm: flechas mueven, Right expande, Left
  // colapsa/sube al padre, Enter alterna). Handler a nivel de ventana: el
  // foco DOM del árbol es frágil en webview; se omite si hay input enfocado,
  // un form de edición abierto, o Ctrl/Meta (Ctrl+Up/Down = Move Up/Down).
  async function handleKey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey) return;
    if (editor.current !== null) return;
    const ae = document.activeElement;
    if (
      ae &&
      (ae.tagName === "INPUT" || ae.tagName === "TEXTAREA" || ae.tagName === "SELECT")
    ) {
      return;
    }
    const sel = [...app.selection][0];
    const idx = sel !== undefined ? app.visible.indexOf(sel) : -1;
    let handled = true;
    switch (e.key) {
      case "ArrowDown": {
        const next = app.visible[Math.min(idx + 1, app.visible.length - 1)];
        if (next !== undefined) select(next, false, false);
        break;
      }
      case "ArrowUp": {
        const prev = app.visible[Math.max(idx - 1, 0)];
        if (prev !== undefined) select(prev, false, false);
        break;
      }
      case "ArrowRight": {
        if (sel !== undefined) {
          const meta = app.nodes.get(sel);
          if (meta && meta.hasChildren && !meta.expanded) {
            await toggleExpand(sel);
          } else if (idx + 1 < app.visible.length) {
            select(app.visible[idx + 1], false, false);
          }
        }
        break;
      }
      case "ArrowLeft": {
        if (sel !== undefined) {
          const meta = app.nodes.get(sel);
          if (meta && meta.expanded) {
            await toggleExpand(sel);
          } else if (meta && meta.parent !== null && app.nodes.has(meta.parent)) {
            select(meta.parent, false, false);
          }
        }
        break;
      }
      case "Enter": {
        if (sel !== undefined) await toggleExpand(sel);
        break;
      }
      default:
        handled = false;
    }
    if (handled) {
      e.preventDefault();
    }
  }
</script>

<svelte:window onkeydown={handleKey} />

<div
  class="tree"
  role="tree"
  tabindex="0"
  bind:this={treeEl}
>
  {#each getRows() as row (row.meta.id)}
    <div
      class="row"
      class:selected={app.selection.has(row.meta.id)}
      class:modified={row.meta.modified}
      style="padding-left: {8 + row.depth * 16}px"
      role="treeitem"
      aria-selected={app.selection.has(row.meta.id)}
      aria-expanded={row.meta.expanded}
      data-id={row.meta.id}
      tabindex="0"
      onclick={(e) => handleClick(e, row.meta.id)}
      ondblclick={() => handleDblClick(row.meta.id)}
      oncontextmenu={(e) => handleContext(e, row.meta.id)}
      title={row.meta.path}
    >
      <span class="twisty">
        {#if row.meta.hasChildren}
          <span
            class="tbox"
            onclick={(e) => handleTwistyClick(e, row.meta.id)}
            ondblclick={(e) => e.stopPropagation()}
            title={row.meta.expanded ? "Collapse" : "Expand"}
            >{row.meta.expanded ? "−" : "+"}</span
          >
        {/if}
      </span>
      <img class="icon" src={iconPath(row.meta.icon)} alt="" width="16" height="16" />
      <span class="label">{row.meta.display}</span>
    </div>
  {:else}
    <div class="empty">
      <p>Open a file or folder to get started.</p>
      <p class="hint">File → Open… / Open Folder…</p>
    </div>
  {/each}
</div>

<style>
  .tree {
    height: 100%;
    overflow: auto;
    background: #fff;
    user-select: none;
    font-size: 13px;
    outline: none;
  }
  .row {
    display: flex;
    align-items: center;
    height: 18px;
    line-height: 18px;
    white-space: nowrap;
    cursor: default;
  }
  .row:hover {
    background: #e8e8e8;
  }
  .row.selected {
    background: #0078d7;
    color: #fff;
  }
  .twisty {
    width: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex: none;
  }
  /* Twisty estilo WinForms TreeView (ShowPlusMinus): cajita `+`/`−` clicable
     (Fase 5a — paridad con el `MultiSelectTreeView` de 2.8.0). */
  .tbox {
    width: 13px;
    height: 13px;
    border: 1px solid #696969;
    background: #fff;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
    color: #000;
    cursor: default;
    user-select: none;
  }
  .tbox:hover {
    background: #f0f0f0;
  }
  .icon {
    width: 16px;
    height: 16px;
    margin: 0 4px;
    flex: none;
    image-rendering: pixelated;
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty {
    padding: 24px;
    color: #777;
    text-align: center;
  }
  .empty .hint {
    font-size: 12px;
    color: #aaa;
  }
</style>