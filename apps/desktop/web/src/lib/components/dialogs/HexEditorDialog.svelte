<script lang="ts">
  // HexEditor — port de NBTExplorer.Windows.HexEditor (EditHex.cs, 532×355
  // FixedDialog): tabs "Text View"/"Hex View" (ambas siempre visibles — la
  // guarda `IsMono()` del vendor sólo oculta Hex View bajo Mono/Wine), botones
  // Import/Export/Cancel/OK (CancelButton, **sin** AcceptButton), StatusStrip
  // por vista y errores de Import/Export como MessageBox (aquí dentro del
  // form, convención 3b — el form queda abierto).
  //
  // Flujo verificado contra el binario shipped 2.8.0:
  // - Ctor: TextView.SetRawData(data) + HexView.SetRawData(data); pestaña
  //   inicial Text si bytesPerElem > 1, si no Hex. `_data` = copia inicial.
  // - Cambio de pestaña (`HandleTabChanged`): oldView.GetRawData →
  //   newView.SetRawData → Activate. **Quirk reproducido**: SetRawData de
  //   TextView dispara TextChanged ⇒ el form queda `Modified` aunque el dato
  //   no cambie (Text→Hex no marca; Hex→Text sí).
  // - OK (`Apply` + `EditByteArrayHandler`): datos = GetRawData de la vista
  //   activa; el handler sólo aplica si `DialogResult.OK && Modified`.
  // - Import/Export: filtro "Binary Data|*|Text Data (*.txt)|*.txt"
  //   (FilterIndex 0); extensión `== ".txt"` **case-sensitive** ⇒ ruta texto
  //   (UTF8 + RawToText/TextToRaw), si no ruta raw (fichero entero / vista
  //   entera). Errores: `Failed to import data from "<path>"` /
  //   `Failed to export data to "<path>"` + `\n\nException: <msg>`.
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Dialog from "./Dialog.svelte";
  import HexView from "./HexView.svelte";
  import { editor, applyHex, closeEditor } from "$lib/editing.svelte";
  import * as ipc from "$lib/ipc";
  import { rawToText, textToRaw, utf8GetString, utf8GetBytes } from "$lib/hexfmt";
  import {
    HexBoxModel,
    rebuildElementIndex,
    elementAtIndex,
  } from "$lib/hexbox";

  const ed = $derived(editor.current);

  let box = $state<HexBoxModel | null>(null);
  let text = $state("");
  let tab = $state<"text" | "hex">("text");
  let bytesPerElem = $state(1);
  /** Ediciones del TextView (TextChanged ⇒ `_modified`). */
  let textModified = $state(false);
  let elemIndex = $state(new Map<number, number>());
  let elemLabel = $state("Element 0");
  /** Error de Import/Export (MessageBox upstream; ver header). */
  let formError = $state<string | null>(null);
  let ta = $state<HTMLTextAreaElement | null>(null);

  // Apertura del form (ctor upstream): vistas iniciales + pestaña según bpe.
  $effect(() => {
    const c = editor.current;
    if (c && c.kind === "hex") {
      bytesPerElem = c.bytesPerElem;
      box = new HexBoxModel(c.bytes);
      text = rawToText(Uint8Array.from(c.bytes), c.bytesPerElem);
      tab = c.bytesPerElem > 1 ? "text" : "hex";
      elemIndex = rebuildElementIndex(text);
      elemLabel = "Element 0";
      textModified = false;
      formError = null;
    } else {
      box = null;
    }
  });

  // Foco a la vista activa (el vendor: Activate + foco al control de la pestaña).
  $effect(() => {
    if (tab === "text") ta?.focus();
  });

  // -- TextView -------------------------------------------------------------------

  function onTextInput(): void {
    // TextChanged ⇒ OnModified + RebuildElementIndex.
    textModified = true;
    elemIndex = rebuildElementIndex(text);
  }

  function updateElemLabel(): void {
    if (!ta) return;
    elemLabel = "Element " + elementAtIndex(elemIndex, ta.selectionStart);
  }

  // -- cambio de pestaña (HandleTabChanged) ------------------------------------------

  function switchTab(next: "text" | "hex"): void {
    if (next === tab || !box) return;
    if (next === "hex") {
      // Text → Hex: bytes = TextToRaw(text). SetRawData del provider nuevo no
      // dispara Changed ⇒ NO se marca modified.
      box.setRawData(Array.from(textToRaw(text, bytesPerElem)));
      tab = "hex";
    } else {
      // Hex → Text: text = RawToText(bytes). El TextChanged implícito del
      // TextBox marca el form Modified (quirk del vendor, reproducido).
      text = rawToText(Uint8Array.from(box.getRawData()), bytesPerElem);
      elemIndex = rebuildElementIndex(text);
      textModified = true;
      tab = "text";
    }
  }

  // -- datos de la vista activa ----------------------------------------------------------

  function activeRawData(): number[] {
    if (!box) return [];
    return tab === "text"
      ? Array.from(textToRaw(text, bytesPerElem))
      : box.getRawData();
  }

  function setActiveRawData(data: number[]): void {
    if (!box) return;
    if (tab === "text") {
      text = rawToText(Uint8Array.from(data), bytesPerElem);
      elemIndex = rebuildElementIndex(text);
    } else {
      box.setRawData(data);
    }
  }

  // -- OK / Cancel ------------------------------------------------------------------------

  function submit(): void {
    if (!box) return;
    // Apply: _data = vista activa; el handler aplica sólo si Modified.
    applyHex(activeRawData(), textModified || box.modified);
  }

  // -- Import / Export ----------------------------------------------------------------------

  /** `Path.GetExtension` (todo tras el último '.' del nombre; case-sensitive). */
  function extOf(path: string): string {
    const sep = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
    const dot = path.lastIndexOf(".");
    return dot > sep ? path.slice(dot) : "";
  }

  function msgOf(e: unknown): string {
    return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
  }

  const filters = [
    { name: "Binary Data", extensions: ["*"] },
    { name: "Text Data (*.txt)", extensions: ["txt"] },
  ];

  async function doImport(): Promise<void> {
    const path = await open({ multiple: false, directory: false, filters });
    if (path === null) return;
    formError = null;
    try {
      const raw = await ipc.readFileBytes(path as string); // File.OpenRead
      if (extOf(path as string) === ".txt") {
        // ImportText: UTF8 decode → TextToRaw.
        const data = Array.from(textToRaw(utf8GetString(Uint8Array.from(raw)), bytesPerElem));
        setActiveRawData(data);
      } else {
        // ImportRaw: fichero entero.
        setActiveRawData(raw);
      }
      // _modified = true (ambas rutas).
      textModified = true;
      if (box) box.modified = true;
    } catch (e) {
      formError = `Failed to import data from "${path}"\n\nException: ${msgOf(e)}`;
    }
  }

  async function doExport(): Promise<void> {
    const path = await save({ filters });
    if (path === null) return;
    formError = null;
    try {
      const data = activeRawData();
      if (extOf(path as string) === ".txt") {
        // ExportText: RawToText → UTF8.
        const bytes = utf8GetBytes(rawToText(Uint8Array.from(data), bytesPerElem));
        await ipc.writeFileBytes(path as string, Array.from(bytes));
      } else {
        // ExportRaw: datos de la vista activa.
        await ipc.writeFileBytes(path as string, data);
      }
    } catch (e) {
      formError = `Failed to export data to "${path}"\n\nException: ${msgOf(e)}`;
    }
  }

  // -- status bar ----------------------------------------------------------------------------

  /** HexView: `"0x" + pos.ToString("X4")` (pos = byte del caret). */
  const posLabel = $derived(
    "0x" + (box ? box.pos : 0).toString(16).toUpperCase().padStart(4, "0"),
  );
  const hexElemLabel = $derived(
    "Element " + (box ? Math.floor(box.pos / bytesPerElem) : 0),
  );
  const insertLabel = $derived(box?.insertActive ? "Insert" : "Overwrite");
</script>

{#snippet importExportButtons()}
  <button class="btn" onclick={doImport}>Import</button>
  <button class="btn" onclick={doExport}>Export</button>
{/snippet}

{#snippet statusBar()}
  {#if tab === "text"}
    <span>{elemLabel}</span>
    <span class="spring"></span>
  {:else}
    <span class="fixed100">{posLabel}</span>
    <span class="fixed60">{hexElemLabel}</span>
    <span class="spring"></span>
    <span class="fixed60">{insertLabel}</span>
  {/if}
{/snippet}

{#if ed && ed.kind === "hex" && box}
  <Dialog
    title={"Editing: " + ed.initial}
    width={532}
    onOk={submit}
    onCancel={closeEditor}
    buttonsStart={importExportButtons}
    status={statusBar}
  >
    <div class="tabs" role="tablist">
      <button
        class="tab"
        class:sel={tab === "text"}
        role="tab"
        aria-selected={tab === "text"}
        onclick={() => switchTab("text")}
      >
        Text View
      </button>
      <button
        class="tab"
        class:sel={tab === "hex"}
        role="tab"
        aria-selected={tab === "hex"}
        onclick={() => switchTab("hex")}
      >
        Hex View
      </button>
    </div>

    <div class="page">
      {#if tab === "text"}
        <textarea
          class="tv"
          bind:this={ta}
          bind:value={text}
          wrap="off"
          spellcheck="false"
          aria-label="Text view"
          oninput={onTextInput}
          onkeyup={updateElemLabel}
          onclick={updateElemLabel}
          onmouseup={updateElemLabel}
        ></textarea>
      {:else}
        <HexView {box} bytesPerElem={bytesPerElem} />
      {/if}
    </div>

    {#if formError}
      <div class="error">{formError}</div>
    {/if}
  </Dialog>
{/if}

<style>
  .tabs {
    display: flex;
    gap: 2px;
    margin-bottom: -1px;
    position: relative;
    z-index: 1;
  }
  .tab {
    padding: 3px 12px;
    border: 1px solid #adadad;
    border-bottom: none;
    border-radius: 2px 2px 0 0;
    background: #e1e1e1;
    font: inherit;
    font-size: 12px;
    cursor: default;
  }
  .tab.sel {
    background: #fff;
    font-weight: 600;
  }
  .page {
    height: 264px;
    border: 1px solid #adadad;
    background: #fff;
    overflow: hidden;
  }
  .tv {
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    border: none;
    outline: none;
    resize: none;
    padding: 2px 4px;
    font: 12px "Courier New", Courier, monospace;
    white-space: pre;
    overflow-y: scroll;
  }
  .error {
    margin-top: 6px;
    color: #c00;
    font-size: 12px;
    white-space: pre-line;
  }
  .spring {
    flex: 1 1 auto;
  }
  .fixed100 {
    width: 100px;
  }
  .fixed60 {
    width: 60px;
  }
</style>