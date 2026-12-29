<script lang="ts">
  // HexView — port de `HexEditor.HexView` (EditHex.cs) + renderizado DOM del
  // vendor `Be.Windows.Forms.HexBox` (3701 líneas; comportamiento en
  // `$lib/hexbox.ts`). Adaptación web documentada (PLAN.md §9 / bitácora 3c):
  //
  // - Rejilla virtualizada (sólo líneas visibles) con scroll nativo
  //   (≈ `VScrollBarVisible`); Courier New 9pt → 12px/18px.
  // - Columnas: line info (offset 8d hex, `LineInfoOffset=0`, ForeColor ya
  //   que `LineInfoForeColor=Empty` ⇒ paint usa ForeColor) | hex (2 chars por
  //   byte, mayúsculas: `_hexStringFormat="X"`) | string
  //   (`DefaultByteCharConverter.ToChar`).
  // - Selección: fondo azul/blanco (`SelectionBackColor=Blue`,
  //   `SelectionForeColor=White`) sólo en el panel activo; "shadow selection"
  //   ARGB(100,60,188,255) sobre el byte actual / la selección
  //   (`ShadowSelectionColor`), sólo con foco.
  // - Caret: barra 1px en modo Insert, media-celda en Overwrite (el Win32
  //   caret usa ancho 1px / char-width); sólo sin selección y con foco.
  // - Clipboard vía eventos copy/cut/paste del navegador (Ctrl+C/X/V):
  //   payload ASCII (`Encoding.ASCII`), >0x7F ↔ '?'.
  // - Menú contextual del vendor (`BuiltInContextMenu`: Cut/Copy/Paste/sep/
  //   Select All, habilitados por CanCut/CanCopy/CanPaste) reimplementado a
  //   mano; el clipboard programático es best-effort (permisos del webview).
  // - Tab/Shift+Tab conmutan panel hex↔string (el vendor saca el foco con Tab
  //   desde la vista string; aquí se mantiene el foco dentro del form).
  import { onMount } from "svelte";
  import { HexBoxModel, BYTES_PER_LINE, isHexDigit } from "$lib/hexbox";
  import { byteToDisplayChar } from "$lib/hexfmt";

  let { box, bytesPerElem }: { box: HexBoxModel; bytesPerElem: number } = $props();

  /** Alto de línea px (Courier New 9pt). */
  const LH = 18;
  let scroller = $state<HTMLDivElement | null>(null);
  let scrollTop = $state(0);
  let viewH = $state(264);
  let focused = $state(false);
  let ctx = $state<{ x: number; y: number } | null>(null);

  const totalLines = $derived(Math.ceil(box.bytes.length / BYTES_PER_LINE));
  const firstLine = $derived(Math.max(0, Math.floor(scrollTop / LH) - 1));
  const visCount = $derived(Math.ceil(viewH / LH) + 3);
  /** Bytes visibles (para PageUp/PageDown: `_iHexMaxBytes`). */
  const visibleBytes = $derived(BYTES_PER_LINE * Math.max(1, Math.ceil(viewH / LH)));

  onMount(() => {
    // El form es FixedDialog (no se redimensiona): basta medir al montar.
    if (scroller) viewH = scroller.clientHeight || 264;
    // El vendor da el foco al HexBox al activarse la pestaña.
    scroller?.focus();
    const up = () => box.mouseUp();
    window.addEventListener("mouseup", up);
    return () => window.removeEventListener("mouseup", up);
  });

  const rows = $derived.by(() => {
    const out: { line: number; start: number }[] = [];
    const end = Math.min(totalLines, firstLine + visCount);
    for (let l = firstLine; l < end; l++) out.push({ line: l, start: l * BYTES_PER_LINE });
    return out;
  });

  const hexActive = $derived(!box.stringPanel);
  const selEnd = $derived(box.pos + box.sel);

  /** Offset de línea: `firstLineByte.ToString("X")` con relleno a 8; ≥9 → `~`×8. */
  function lineInfoText(start: number): string {
    const h = start.toString(16).toUpperCase();
    return h.length > 8 ? "~".repeat(8) : h.padStart(8, "0");
  }

  function inSel(i: number): boolean {
    return box.sel > 0 && i >= box.pos && i < selEnd;
  }

  function hexCls(i: number): string {
    const c: string[] = ["byte"];
    if (hexActive && inSel(i)) c.push("sel");
    if (focused && hexActive && (box.sel > 0 ? inSel(i) : i === box.pos)) c.push("shadow");
    if (focused && hexActive && box.sel === 0 && i === box.pos) {
      c.push("caret");
      c.push(box.insertActive ? "ins" : "ovr");
      c.push(box.cp === 0 ? "n0" : "n1");
    }
    return c.join(" ");
  }

  function strCls(i: number): string {
    const c: string[] = ["schar"];
    if (!hexActive && inSel(i)) c.push("sel");
    if (focused && !hexActive && (box.sel > 0 ? inSel(i) : i === box.pos)) c.push("shadow");
    if (focused && !hexActive && box.sel === 0 && i === box.pos) c.push("caret", "ovr", "n0");
    return c.join(" ");
  }

  function scrollCaretIntoView(): void {
    const el = scroller;
    if (!el) return;
    const line = Math.floor(box.pos / BYTES_PER_LINE);
    const top = line * LH;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + LH > el.scrollTop + el.clientHeight) el.scrollTop = top + LH - el.clientHeight;
  }

  // -- teclado ------------------------------------------------------------------

  function onKeydown(e: KeyboardEvent): void {
    // Ctrl+C/X/V → eventos copy/cut/paste del navegador (el vendor:
    // `Control.ModifierKeys == Keys.Control` ⇒ BasePreProcessMessage).
    if (e.ctrlKey || e.metaKey || e.altKey) return;

    // Shift (primer keydown): captura el anchor (`ShiftShiftKey`).
    if (e.key === "Shift") {
      if (!e.repeat) box.captureShiftAnchor();
      return;
    }

    const hex = hexActive;
    let handled = true;
    switch (e.key) {
      case "ArrowLeft":
        if (e.shiftKey) box.shiftLeft();
        else if (hex) box.moveLeft();
        else box.moveLeftByte();
        break;
      case "ArrowRight":
        if (e.shiftKey) box.shiftRight();
        else if (hex) box.moveRight();
        else box.moveRightByte();
        break;
      case "ArrowUp":
        if (e.shiftKey) box.shiftUp();
        else box.moveUp();
        break;
      case "ArrowDown":
        if (e.shiftKey) box.shiftDown();
        else box.moveDown();
        break;
      case "PageUp":
        box.pageUp(visibleBytes);
        break;
      case "PageDown":
        box.pageDown(visibleBytes);
        break;
      case "Home":
        box.home();
        break;
      case "End":
        box.end();
        break;
      case "Tab":
        box.togglePanel();
        break;
      case "Backspace":
        box.backspace();
        break;
      case "Delete":
        box.deleteKey();
        break;
      case "Enter":
        // El vendor no procesa Enter (no hay WM_CHAR \r en un control no-multilinea).
        handled = false;
        break;
      default:
        if (e.key.length === 1) {
          if (hex) {
            if (isHexDigit(e.key)) box.typeHexChar(e.key);
            else handled = false; // `Uri.IsHexDigit` false ⇒ ignorado
          } else {
            box.typeStringChar(e.key);
          }
        } else {
          handled = false;
        }
    }
    if (handled) {
      e.preventDefault();
      scrollCaretIntoView();
    }
  }

  function onKeyup(e: KeyboardEvent): void {
    // Insert se conmuta en el key-**UP** (`PreProcessWmKeyUp_Insert`).
    if (e.key === "Insert") {
      e.preventDefault();
      box.toggleInsert();
    }
  }

  // -- ratón ----------------------------------------------------------------------

  /** Hit-test: celda `[data-byte]` bajo el cursor (null = fuera de celdas). */
  function cellAt(e: MouseEvent): { byte: number; nibble: number; str: boolean } | null {
    const t = e.target;
    if (!(t instanceof HTMLElement)) return null;
    const cell = t.closest("[data-byte]");
    if (!(cell instanceof HTMLElement)) return null;
    const byte = Number(cell.getAttribute("data-byte"));
    const str = cell.hasAttribute("data-str");
    let nibble = 0;
    if (!str) {
      const r = cell.getBoundingClientRect();
      nibble = e.clientX - r.left < r.width / 2 ? 0 : 1;
    }
    return { byte, nibble, str };
  }

  function onMousedown(e: MouseEvent): void {
    if (e.button !== 0) return; // sólo botón izquierdo (OnMouseDown del vendor)
    const c = cellAt(e);
    if (!c) return;
    e.preventDefault();
    box.clickAt(c.byte, c.nibble, e.shiftKey, c.str);
    scroller?.focus();
  }

  function onMousemove(e: MouseEvent): void {
    if (!box.mouseDown) return;
    const c = cellAt(e);
    if (c) box.dragTo(c.byte);
  }

  function onContextmenu(e: MouseEvent): void {
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    // El menú es `position: absolute` dentro del contenedor scrolleado:
    // la Y de viewport debe sumarse con el scroll (si no, se desalinea).
    ctx = { x: e.clientX - r.left, y: e.clientY - r.top + (scroller?.scrollTop ?? 0) };
  }

  // -- clipboard (eventos del navegador ≈ Ctrl+C/X/V del vendor) -------------------

  function onCopy(e: ClipboardEvent): void {
    const text = box.copyAscii();
    if (text !== null) {
      e.clipboardData?.setData("text/plain", text);
      e.preventDefault();
    }
  }

  function onCut(e: ClipboardEvent): void {
    const text = box.cut();
    if (text !== null) {
      e.clipboardData?.setData("text/plain", text);
      e.preventDefault();
    }
  }

  function onPaste(e: ClipboardEvent): void {
    const text = e.clipboardData?.getData("text/plain") ?? "";
    e.preventDefault();
    if (text.length > 0) box.pasteText(text);
  }

  // -- menú contextual (BuiltInContextMenu) -----------------------------------------

  const canCut = $derived(box.sel >= 1);
  const canCopy = $derived(box.sel >= 1);

  async function menuCut(): Promise<void> {
    const text = box.cut();
    if (text !== null) {
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        // best-effort (permisos del webview)
      }
    }
    ctx = null;
  }

  async function menuCopy(): Promise<void> {
    const text = box.copyAscii();
    if (text !== null) {
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        // best-effort
      }
    }
    ctx = null;
  }

  async function menuPaste(): Promise<void> {
    ctx = null;
    try {
      const text = await navigator.clipboard.readText();
      if (text.length > 0) box.pasteText(text);
    } catch {
      // best-effort (permisos del webview)
    }
  }

  function menuSelectAll(): void {
    box.selectRange(0, box.length);
    ctx = null;
  }
</script>

<svelte:window
  onclick={() => {
    ctx = null;
  }}
/>

<div
  class="hexview"
  bind:this={scroller}
  tabindex="0"
  role="grid"
  aria-label="Hex view"
  onkeydown={onKeydown}
  onkeyup={onKeyup}
  onfocus={() => (focused = true)}
  onblur={() => (focused = false)}
  onscroll={() => {
    scrollTop = scroller?.scrollTop ?? 0;
    ctx = null; // el menú contextual se cierra al scrollear
  }}
  onmousedown={onMousedown}
  onmousemove={onMousemove}
  oncontextmenu={onContextmenu}
  oncopy={onCopy}
  oncut={onCut}
  onpaste={onPaste}
>
  <div class="sizer" style="height: {Math.max(totalLines, 1) * LH}px">
    {#each rows as { line, start } (line)}
      <div class="row" style="top: {line * LH}px">
        <span class="lineinfo">{lineInfoText(start)}</span>
        <span class="hexpanel">
          {#each Array.from({ length: BYTES_PER_LINE }, (_, k) => start + k) as i (i)}
            {#if i < box.bytes.length}
              <span class={hexCls(i)} data-byte={i}>{box.bytes[i]!.toString(16).toUpperCase().padStart(2, "0")}</span>
            {:else}
              <span class="byte empty">&nbsp;&nbsp;</span>
            {/if}
          {/each}
        </span>
        <span class="strpanel">
          {#each Array.from({ length: BYTES_PER_LINE }, (_, k) => start + k) as i (i)}
            {#if i < box.bytes.length}
              <span class={strCls(i)} data-byte={i} data-str>{byteToDisplayChar(box.bytes[i]!)}</span>
            {:else}
              <span class="schar empty">&nbsp;</span>
            {/if}
          {/each}
        </span>
      </div>
    {/each}
  </div>

  {#if ctx}
    <div class="ctxmenu" style="left: {ctx.x}px; top: {ctx.y}px" role="menu">
      <button class="ctxitem" disabled={!canCut} onclick={menuCut} role="menuitem">Cut</button>
      <button class="ctxitem" disabled={!canCopy} onclick={menuCopy} role="menuitem">Copy</button>
      <button class="ctxitem" onclick={menuPaste} role="menuitem">Paste</button>
      <div class="ctxsep"></div>
      <button class="ctxitem" onclick={menuSelectAll} role="menuitem">Select All</button>
    </div>
  {/if}
</div>

<style>
  .hexview {
    position: relative;
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    background: #fff;
    color: #000;
    font: 12px "Courier New", Courier, monospace;
    line-height: 18px;
    outline: none;
    cursor: text;
    user-select: none;
  }
  .sizer {
    position: relative;
    min-width: max-content;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 18px;
    white-space: pre;
  }
  .lineinfo {
    display: inline-block;
    width: 9ch;
    padding-right: 1ch;
    color: #000; /* LineInfoForeColor=Empty ⇒ ForeColor */
  }
  .hexpanel,
  .strpanel {
    display: inline-block;
  }
  .byte,
  .schar {
    position: relative;
    display: inline-block;
  }
  .byte {
    width: 2ch;
    text-align: center;
  }
  .byte.empty {
    color: transparent;
  }
  /* Selección: SelectionBackColor=Blue / SelectionForeColor=White, sólo panel activo */
  .sel {
    background: #0000ff;
    color: #fff;
  }
  /* Shadow selection: ARGB(100,60,188,255) sobre el byte actual / selección */
  .shadow {
    box-shadow: inset 0 0 0 20px rgba(60, 188, 255, 0.392);
  }
  /* Caret: 1px en Insert; media-celda (char-width) en Overwrite */
  .caret::before {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    background: #000;
  }
  .caret.ins::before {
    width: 1px;
  }
  .caret.ovr::before {
    width: 50%;
    background: rgba(0, 0, 0, 0.45);
  }
  .caret.n0::before {
    left: 0;
  }
  .caret.n1::before {
    left: 50%;
  }
  .schar.caret.ovr::before {
    width: 100%;
  }
  /* Menú contextual del vendor */
  .ctxmenu {
    position: absolute;
    z-index: 10;
    min-width: 120px;
    background: #fff;
    border: 1px solid #c0c0c0;
    box-shadow: 2px 2px 6px rgba(0, 0, 0, 0.2);
    padding: 2px 0;
  }
  .ctxitem {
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
  .ctxitem:hover:not(:disabled) {
    background: #0078d7;
    color: #fff;
  }
  .ctxitem:disabled {
    color: #a0a0a0;
  }
  .ctxsep {
    height: 1px;
    background: #e0e0e0;
    margin: 3px 1px;
  }
</style>