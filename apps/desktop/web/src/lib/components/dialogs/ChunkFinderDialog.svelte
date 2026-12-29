<script lang="ts">
  // Chunk Finder — port de NBTExplorer.Windows.FindBlock ("Find Chunk",
  // modal, AcceptButton=Find Chunk). 5 grupos (Region/Chunk/Block/Local
  // Chunk/Local Block) × ejes X/Z, cada casilla un WatermarkTextBox con
  // fan-out entre coordenadas.
  //
  // WatermarkTextBox: cada casilla tiene texto primario (negro) o watermark
  // (gris). El grupo guarda el valor **parseado** (independiente del display):
  // un watermark entero (p.ej. chunk derivado "163") setea el campo del grupo,
  // un watermark de rango ("(0 to 31)") lo deja en null. El fan-out (Apply*)
  // replica exactamente FindBlock.cs: al escribir un valor primario que
  // parsea, los otros 4 campos se derivan (enteros o rangos según el set).
  //
  // Validate: Find Chunk habilitado sólo si ambos LocalChunk del grupo parsean.
  // Search usa Region (objetivo) + LocalChunk (el chunk finder matchea
  // `RegionChunk.X/Z` contra el chunk **local**, no el global).
  //
  // Desviación documentada (3d): si Region queda null (alcanzable escribiendo
  // Local Block primero), C# lanza (`.Value` en null); el port short-circuit a
  // "Chunk not found." en vez de crashear.
  import Dialog from "./Dialog.svelte";
  import { search, doFindChunk, showMessage, closeSearchDialog } from "$lib/search.svelte";
  import {
    parseInt32, regionFromBlock, chunkFromBlock, localChunkFromBlock, localBlockFromBlock,
    regionFromChunk, localChunkFromChunk, blockFromChunkRange, blockFromChunkLocal, localBlockFromChunk,
    chunkFromRegionRange, blockFromRegionRange, localChunkFromRegion, localBlockFromRegion,
    regionFromLocalChunk, chunkFromLocalChunkAny, chunkFromLocalChunk, blockFromLocalChunkAny,
    blockFromLocalChunkRange, localBlockFromLocalChunk,
    regionFromLocalBlock, chunkFromLocalBlockAny, chunkFromLocalBlock, blockFromLocalBlockAny,
    blockFromLocalBlock,
  } from "$lib/coords";

  interface Box { text: string; wm: string; active: boolean }
  interface Group {
    region: number | null;
    chunk: number | null;
    block: number | null;
    localChunk: number | null;
    localBlock: number | null;
    bRegion: Box; bChunk: Box; bBlock: Box; bLocalChunk: Box; bLocalBlock: Box;
  }
  type BoxKey = "region" | "chunk" | "block" | "localChunk" | "localBlock";

  function mkBox(): Box {
    return { text: "", wm: "Type here", active: true };
  }
  function boxOf(g: Group, k: BoxKey): Box {
    return k === "region" ? g.bRegion
      : k === "chunk" ? g.bChunk
      : k === "block" ? g.bBlock
      : k === "localChunk" ? g.bLocalChunk
      : g.bLocalBlock;
  }
  function display(b: Box): string {
    return b.active ? b.wm : b.text;
  }
  function applyValueToBox(b: Box, value: string, primary: boolean) {
    if (primary) {
      b.active = false;
      b.text = value;
    } else {
      b.wm = value;
      b.active = true;
    }
  }

  // -- fan-out (puerto directo de FindBlock.Apply*) ---------------------------

  function applyRegion(g: Group, value: string, primary: boolean) {
    g.region = parseInt32(value);
    applyValueToBox(g.bRegion, value, primary);
    if (primary && g.region !== null) {
      if (g.localChunk !== null && !g.bLocalChunk.active) {
        applyChunk(g, chunkFromLocalChunk(g.region, g.localChunk), false);
        if (g.localBlock !== null && !g.bLocalBlock.active) {
          applyBlock(g, blockFromLocalBlock(g.region, g.localChunk, g.localBlock), false);
        } else {
          applyBlock(g, blockFromLocalChunkRange(g.region, g.localChunk), false);
          applyLocalBlock(g, localBlockFromLocalChunk(), false);
        }
      } else {
        applyChunk(g, chunkFromRegionRange(g.region), false);
        applyBlock(g, blockFromRegionRange(g.region), false);
        applyLocalChunk(g, localChunkFromRegion(), false);
        applyLocalBlock(g, localBlockFromRegion(), false);
      }
    }
  }

  function applyChunk(g: Group, value: string, primary: boolean) {
    g.chunk = parseInt32(value);
    applyValueToBox(g.bChunk, value, primary);
    if (primary && g.chunk !== null) {
      applyRegion(g, String(regionFromChunk(g.chunk)), false);
      applyLocalChunk(g, String(localChunkFromChunk(g.chunk)), false);
      if (g.localBlock !== null && !g.bLocalBlock.active) {
        applyBlock(g, blockFromChunkLocal(g.chunk, g.localBlock), false);
      } else {
        applyBlock(g, blockFromChunkRange(g.chunk), false);
        applyLocalBlock(g, localBlockFromChunk(), false);
      }
    }
  }

  function applyBlock(g: Group, value: string, primary: boolean) {
    g.block = parseInt32(value);
    applyValueToBox(g.bBlock, value, primary);
    if (primary && g.block !== null) {
      applyRegion(g, String(regionFromBlock(g.block)), false);
      applyChunk(g, String(chunkFromBlock(g.block)), false);
      applyLocalChunk(g, String(localChunkFromBlock(g.block)), false);
      applyLocalBlock(g, String(localBlockFromBlock(g.block)), false);
    }
  }

  function applyLocalChunk(g: Group, value: string, primary: boolean) {
    g.localChunk = parseInt32(value);
    applyValueToBox(g.bLocalChunk, value, primary);
    if (primary && g.localChunk !== null) {
      if (g.region !== null) {
        applyChunk(g, chunkFromLocalChunk(g.region, g.localChunk), false);
        if (g.localBlock !== null && !g.bLocalBlock.active) {
          applyBlock(g, blockFromLocalBlock(g.region, g.localChunk, g.localBlock), false);
        } else {
          applyBlock(g, blockFromLocalChunkRange(g.region, g.localChunk), false);
          applyLocalBlock(g, localBlockFromLocalChunk(), false);
        }
      } else {
        applyRegion(g, regionFromLocalChunk(), false);
        applyChunk(g, chunkFromLocalChunkAny(), false);
        applyBlock(g, blockFromLocalChunkAny(), false);
        applyLocalBlock(g, localBlockFromLocalChunk(), false);
      }
    }
  }

  function applyLocalBlock(g: Group, value: string, primary: boolean) {
    g.localBlock = parseInt32(value);
    applyValueToBox(g.bLocalBlock, value, primary);
    if (primary && g.localBlock !== null) {
      if (g.region !== null && g.localChunk !== null && !g.bLocalChunk.active) {
        applyChunk(g, chunkFromLocalBlock(g.region, g.localChunk), false);
        applyBlock(g, blockFromLocalBlock(g.region, g.localChunk, g.localBlock), false);
      } else {
        applyRegion(g, regionFromLocalBlock(), false);
        applyChunk(g, chunkFromLocalBlockAny(), false);
        applyBlock(g, blockFromLocalBlockAny(), false);
      }
    }
  }

  function applyOf(k: BoxKey) {
    return k === "region" ? applyRegion
      : k === "chunk" ? applyChunk
      : k === "block" ? applyBlock
      : k === "localChunk" ? applyLocalChunk
      : applyLocalBlock;
  }

  // -- estado ------------------------------------------------------------------

  function makeGroup(): Group {
    const g: Group = {
      region: null, chunk: null, block: null, localChunk: null, localBlock: null,
      bRegion: mkBox(), bChunk: mkBox(), bBlock: mkBox(), bLocalChunk: mkBox(), bLocalBlock: mkBox(),
    };
    applyRegion(g, "0", true); // ctor upstream: ApplyRegion(group, "0", true)
    return g;
  }

  const gX = $state(makeGroup());
  const gZ = $state(makeGroup());
  const scopeRoot = $state<number>(
    search.dialog?.kind === "chunkfinder" ? search.dialog.root : -1,
  );

  const canFind = $derived(gX.localChunk !== null && gZ.localChunk !== null);

  function onBoxInput(g: Group, k: BoxKey, raw: string) {
    const box = boxOf(g, k);
    box.text = raw;
    box.active = false;
    // TextChanged upstream: parse fail → return (campo del grupo intacto).
    if (parseInt32(raw) === null) return;
    applyOf(k)(g, raw, true);
  }
  function onBoxFocus(b: Box) {
    if (b.active) {
      b.active = false;
      b.text = "";
    }
  }
  function onBoxBlur(b: Box) {
    if (b.active || b.text === "") b.active = true;
  }

  async function onFind() {
    const rx = gX.region;
    const rz = gZ.region;
    if (rx === null || rz === null) {
      // C# crashearía aquí (Region.Value en null); port seguro.
      closeSearchDialog();
      showMessage("Chunk not found.");
      return;
    }
    await doFindChunk(scopeRoot, rx, rz, gX.localChunk as number, gZ.localChunk as number);
  }

  const d = $derived(search.dialog);

  // Foco en la primera casilla (Region X) al abrir, como el form WinForms.
  $effect(() => {
    if (d?.kind === "chunkfinder") {
      document.querySelector<HTMLInputElement>("input[data-cf-first]")?.focus();
    }
  });

  const sections: { key: BoxKey; label: string }[] = [
    { key: "region", label: "Region" },
    { key: "chunk", label: "Chunk" },
    { key: "block", label: "Block" },
    { key: "localChunk", label: "Local Chunk" },
    { key: "localBlock", label: "Local Block" },
  ];
</script>

{#if d?.kind === "chunkfinder"}
  <Dialog
    title="Chunk Finder"
    width={470}
    okLabel="Find Chunk"
    okDisabled={!canFind}
    onOk={onFind}
    onCancel={closeSearchDialog}
  >
    <div class="grid">
      {#each sections.slice(0, 3) as sec (sec.key)}
        <fieldset class="grp">
          <legend>{sec.label}</legend>
          <div class="axis">
            <label for="cf-{sec.key}-x">X:</label>
            <input
              id="cf-{sec.key}-x"
              data-cf-first={sec.key === "region" ? "" : undefined}
              value={display(boxOf(gX, sec.key))}
              onfocus={() => onBoxFocus(boxOf(gX, sec.key))}
              onblur={() => onBoxBlur(boxOf(gX, sec.key))}
              oninput={(e) => onBoxInput(gX, sec.key, (e.currentTarget as HTMLInputElement).value)}
            />
          </div>
          <div class="axis">
            <label for="cf-{sec.key}-z">Z:</label>
            <input
              id="cf-{sec.key}-z"
              value={display(boxOf(gZ, sec.key))}
              onfocus={() => onBoxFocus(boxOf(gZ, sec.key))}
              onblur={() => onBoxBlur(boxOf(gZ, sec.key))}
              oninput={(e) => onBoxInput(gZ, sec.key, (e.currentTarget as HTMLInputElement).value)}
            />
          </div>
        </fieldset>
      {/each}
      <div class="spacer"></div>
      {#each sections.slice(3) as sec (sec.key)}
        <fieldset class="grp">
          <legend>{sec.label}</legend>
          <div class="axis">
            <label for="cf-{sec.key}-x">X:</label>
            <input
              id="cf-{sec.key}-x"
              value={display(boxOf(gX, sec.key))}
              onfocus={() => onBoxFocus(boxOf(gX, sec.key))}
              onblur={() => onBoxBlur(boxOf(gX, sec.key))}
              oninput={(e) => onBoxInput(gX, sec.key, (e.currentTarget as HTMLInputElement).value)}
            />
          </div>
          <div class="axis">
            <label for="cf-{sec.key}-z">Z:</label>
            <input
              id="cf-{sec.key}-z"
              value={display(boxOf(gZ, sec.key))}
              onfocus={() => onBoxFocus(boxOf(gZ, sec.key))}
              onblur={() => onBoxBlur(boxOf(gZ, sec.key))}
              oninput={(e) => onBoxInput(gZ, sec.key, (e.currentTarget as HTMLInputElement).value)}
            />
          </div>
        </fieldset>
      {/each}
    </div>
  </Dialog>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 8px;
    padding: 2px 0 6px;
  }
  .grp {
    border: 1px solid #c0c0c0;
    border-radius: 2px;
    margin: 0;
    padding: 4px 6px 6px;
  }
  .grp legend {
    font-size: 11px;
    padding: 0 3px;
  }
  .axis {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-bottom: 4px;
  }
  .axis label {
    width: 14px;
    flex: none;
    font-size: 12px;
  }
  .axis input {
    flex: 1;
    min-width: 0;
    padding: 1px 3px;
    border: 1px solid #adadad;
    font: inherit;
    font-size: 12px;
  }
  .spacer {
    grid-column: 1;
  }
</style>