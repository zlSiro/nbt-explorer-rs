<script lang="ts">
  // Menú contextual de nodo — port de NodeTreeController.BuildNodeContextMenu
  // (2.8.0):
  // - Expandido con hijos: Collapse (bold) + sep + Expand Children + Expand Tree.
  // - Sin expandir con hijos sin expandir: Expand (bold).
  // - Move Up/Down solo en nodos reordenables (`CanReoderNode` = items de
  //   lista), habilitados según `CanMoveNodeUp/Down` (posición en el padre).
  // Cut/Copy/Paste/Rename/Edit/Delete NO están en el menú contextual upstream
  // (solo toolbar + menú Edit). "Open in E&xplorer" (DirectoryDataNode) se
  // pospone: requiere tauri-plugin-opener (ver PLAN.md).
  import { app } from "$lib/app.svelte";
  import { CAP } from "$lib/types";
  import type { NodeMeta } from "$lib/types";

  let {
    x,
    y,
    meta,
    actions,
  }: {
    x: number;
    y: number;
    meta: NodeMeta;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    actions: Record<string, (...args: any[]) => void>;
  } = $props();

  type Item =
    | { key: string; label: string; fn: () => void; bold?: boolean; enabled?: boolean }
    | { key: string; sep: true };

  const items = $derived.by((): Item[] => {
    const it: Item[] = [];
    // `HasUnexpandedChildren || Nodes.Count > 0` (upstream). El backend
    // proyecta ese gate completo en `hasChildren` (Fase 5a): expandido =
    // hijos reales en la arena; colapsado = TagCount>0 (tags) / siempre
    // (ficheros, directorios, regiones, chunks). `childCount` NO sirve aquí:
    // Directory/RegionFile devuelven 0 (tag_count los enumera al expandir).
    if (meta.expanded) {
      if (meta.hasChildren) {
        it.push({ key: "collapse", label: "Collapse", fn: actions["collapse"]!, bold: true });
        it.push({ key: "s0", sep: true });
        it.push({ key: "expandChildren", label: "Expand Children", fn: actions["expandChildren"]! });
        it.push({ key: "expandTree", label: "Expand Tree", fn: actions["expandTree"]! });
      }
    } else if (meta.hasChildren) {
      it.push({ key: "expand", label: "Expand", fn: actions["expand"]!, bold: true });
    }
    if ((meta.caps & CAP.REORDER) !== 0) {
      // CanMoveNodeUp/Down: posición en el padre (meta del padre cacheada si
      // está expandido; si no, se habilita — el backend no-optea fuera de rango).
      const parent = meta.parent !== null ? app.nodes.get(meta.parent) : undefined;
      const canUp = meta.index > 0;
      const canDown = parent === undefined || meta.index < parent.childCount - 1;
      it.push({ key: "moveUp", label: "Move Up", fn: actions["moveUp"]!, enabled: canUp });
      it.push({ key: "moveDown", label: "Move Down", fn: actions["moveDown"]!, enabled: canDown });
    }
    return it;
  });
</script>

<div class="ctx" style="left: {x}px; top: {y}px">
  {#each items as item (item.key)}
    {#if "sep" in item}
      <div class="sep" />
    {:else}
      <button
        class="item"
        class:bold={item.bold}
        disabled={item.enabled === false}
        onclick={() => item.fn()}
      >{item.label}</button>
    {/if}
  {/each}
</div>

<style>
  .ctx {
    position: fixed;
    min-width: 160px;
    background: #fff;
    border: 1px solid #c0c0c0;
    box-shadow: 2px 2px 6px rgba(0, 0, 0, 0.2);
    z-index: 200;
    padding: 2px 0;
  }
  .item {
    display: block;
    width: 100%;
    text-align: left;
    padding: 3px 16px;
    border: none;
    background: transparent;
    cursor: default;
    font: inherit;
    font-size: 13px;
  }
  .item.bold {
    font-weight: 600;
  }
  .item:hover:not(:disabled) {
    background: #0078d7;
    color: #fff;
  }
  .item:disabled {
    color: #a0a0a0;
  }
  .sep {
    height: 1px;
    background: #e0e0e0;
    margin: 3px 1px;
  }
</style>
