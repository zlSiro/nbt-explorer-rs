// Modelo del HexBox (Fase 3c) — port fiel de
// `Be.Windows.Forms.HexBox` (vendor de NBTExplorer 2.8.0) + su uso en
// `HexEditor` (EditHex.cs). Lógica pura (sin DOM/runes) testeable con node,
// mismo patrón que `validate.ts`/`hexfmt.ts` (3b).
//
// Semántica verificada contra el vendor (HexBox.cs, 3701 líneas):
// - Estado: `_bytePos` (caret/inicio de selección), `_byteCharacterPos` (cp:
//   0=nibble alto, 1=nibble bajo), `_selectionLength` (bytes), `_insertActive`
//   (default false = Overwrite; se invierte con Insert **key-up**).
// - Movimiento hex: granular por nibble (Left/Right); Up/Down/PageUp/PageDown/
//   Home/End liberan la selección (con los early-return exactos del vendor).
// - Movimiento string (StringKeyInterpreter): granular por byte, **sin**
//   liberar la selección (PerformPosMoveLeftByte/RightByte no la tocan).
// - Selección: `[pos, pos+sel)`; `InternalSelect(start, len)` fija pos=start,
//   cp=0. Anchor (`_bpiStart`) para Shift+arrows y drag de ratón.
// - Edición: `DynamicByteProvider` (write/insert/delete ⇒ evento `Changed` ⇒
//   `modified`). Hex char input sólo dígitos hex; string char input cualquier
//   char → `(byte)c`.
// - Clipboard: Copy = ASCII de la selección (bytes >0x7F → '?'); Paste =
//   ASCII GetBytes (>0x7F → '?'), borra selección e inserta en pos.
//
// Divergencias documentadas (ver PLAN.md §9 / bitácora 3c):
// - `PreProcessWmKeyDown_ShiftUp` del vendor resta dos veces `_iHexMaxHBytes`
//   en la rama `sel >= 0` (produciría longitud negativa); aquí se resta una
//   vez (rama sensata). El resto de handlers es 1:1.
// - El caret visual (Win32 caret) y el caret de 1px en modo Insert se
//   represent con CSS en `HexView.svelte`.
//
// Módulo autocontenido (sin imports relativos) para poder testearse con node
// directamente (convención 3b; node ESM exige extensión en imports).

/** `HexBox` default: 16 bytes por línea (`_bytesPerLine = 16`). */
export const BYTES_PER_LINE = 16;

/** `Encoding.ASCII.GetString`: bytes 0x80-0xFF → '?' (0x3F). */
export function asciiGetString(bytes: readonly number[]): string {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b > 0x7f ? 0x3f : b);
  return s;
}

/** `Encoding.ASCII.GetBytes`: chars > 0x7F → '?' (best-fit .NET). */
export function asciiGetBytes(text: string): number[] {
  const out: number[] = [];
  for (const ch of text) {
    const c = ch.codePointAt(0) as number;
    out.push(c > 0x7f ? 0x3f : c & 0xff);
  }
  return out;
}

/** ¿`Uri.IsHexDigit`? (0-9, a-f, A-F). */
export function isHexDigit(c: string): boolean {
  return /^[0-9a-fA-F]$/.test(c);
}

/**
 * `DefaultByteCharConverter.ToByte` = `(byte)c` (trunca a 8 bits bajos; el
 * vendor usa unchecked). Espejo de `hexfmt.charToByte` — duplicado aquí para
 * que el módulo sea autocontenido (importable desde node sin extensión,
 * convención 3b de `validate.ts`).
 */
function charToByte(c: string): number {
  return c.charCodeAt(0) & 0xff;
}

export class HexBoxModel {
  bytes: number[];
  /** Caret (byte) / inicio de selección. Rango 0..bytes.length. */
  pos = 0;
  /** Nibble del caret: 0 = alto, 1 = bajo. */
  cp = 0;
  /** Longitud de la selección en bytes (`[pos, pos+sel)`). */
  sel = 0;
  /** Anchor de selección (`_bpiStart`): Shift+arrows / drag de ratón. */
  anchor: number | null = null;
  /** `InsertActive` (default false = Overwrite). */
  insertActive = false;
  /** Foco en la vista string (Tab/Shift+Tab conmutan el key interpreter). */
  stringPanel = false;
  /** `DynamicByteProvider.Changed` / `TextChanged` ⇒ form `Modified`. */
  modified = false;
  /** Mouse presionado (drag de selección). */
  mouseDown = false;

  constructor(bytes: readonly number[]) {
    this.bytes = [...bytes];
    // ByteProvider setter (non-null): SetPosition(0, 0), sel=0, scrollVpos=0.
    this.pos = 0;
    this.cp = 0;
    this.sel = 0;
  }

  get length(): number {
    return this.bytes.length;
  }

  // -- DynamicByteProvider (eventos Changed ⇒ modified) ----------------------

  writeByte(i: number, v: number): void {
    this.bytes[i] = v;
    this.modified = true;
  }

  insertBytes(i: number, bs: readonly number[]): void {
    this.bytes.splice(i, 0, ...bs);
    this.modified = true;
  }

  deleteBytes(i: number, len: number): void {
    this.bytes.splice(i, len);
    this.modified = true;
  }

  // -- selección --------------------------------------------------------------

  /** `ReleaseSelection`. */
  releaseSelection(): void {
    this.sel = 0;
  }

  /** `InternalSelect(start, length)`: pos=start, cp=0, sel=length. */
  selectRange(start: number, len: number): void {
    this.pos = start;
    this.cp = 0;
    this.sel = len;
  }

  // -- movimiento (panel hex, nibble) -----------------------------------------

  /** `PerformPosMoveLeft` (Left): colapsa selección al inicio; si no, nibble. */
  moveLeft(): void {
    if (this.sel !== 0) {
      this.cp = 0;
      this.releaseSelection();
      return;
    }
    if (this.pos === 0 && this.cp === 0) return;
    if (this.cp > 0) {
      this.cp--;
    } else {
      this.pos = Math.max(0, this.pos - 1);
      this.cp++;
    }
  }

  /** `PerformPosMoveRight` (Right): colapsa selección al final; si no, nibble. */
  moveRight(): void {
    if (this.sel !== 0) {
      this.pos += this.sel;
      this.cp = 0;
      this.releaseSelection();
      return;
    }
    if (this.pos === this.length && this.cp === 0) return;
    if (this.cp > 0) {
      this.pos = Math.min(this.length, this.pos + 1);
      this.cp = 0;
    } else {
      this.cp++;
    }
  }

  /** `PerformPosMoveLeftByte` (Left en vista string): byte, sin release. */
  moveLeftByte(): void {
    if (this.pos === 0) return;
    this.pos = Math.max(0, this.pos - 1);
    this.cp = 0;
  }

  /** `PerformPosMoveRightByte` (Right en vista string): byte, sin release. */
  moveRightByte(): void {
    if (this.pos === this.length) return;
    this.pos = Math.min(this.length, this.pos + 1);
    this.cp = 0;
  }

  /**
   * `PreProcessWmKeyDown_Up`: una línea arriba, cp se conserva. Early-return
   * exactos del vendor: (0,0) no mueve; si `pos-16 == -1` no mueve **ni
   * libera selección**.
   */
  moveUp(): void {
    if (!(this.pos === 0 && this.cp === 0)) {
      const np = Math.max(-1, this.pos - BYTES_PER_LINE);
      if (np === -1) return;
      this.pos = np; // SetPosition(pos): conserva cp
    }
    this.releaseSelection();
  }

  /** `PreProcessWmKeyDown_Down`: una línea abajo (cp=0 si aterriza en len). */
  moveDown(): void {
    if (this.pos === this.length && this.cp === 0) return;
    this.pos = Math.min(this.length, this.pos + BYTES_PER_LINE);
    if (this.pos === this.length) this.cp = 0;
    this.releaseSelection();
  }

  /**
   * `PreProcessWmKeyDown_PageUp`: `visibleBytes` bytes arriba. El vendor **no
   * mueve** si el resultado es 0 (early-return antes de SetPosition).
   */
  pageUp(visibleBytes: number): void {
    if (this.pos === 0 && this.cp === 0) return;
    const np = Math.max(0, this.pos - visibleBytes);
    if (np === 0) return;
    this.pos = np; // conserva cp
    this.releaseSelection();
  }

  /** `PreProcessWmKeyDown_PageDown`: `visibleBytes` bytes abajo. */
  pageDown(visibleBytes: number): void {
    if (this.pos === this.length && this.cp === 0) return;
    this.pos = Math.min(this.length, this.pos + visibleBytes);
    if (this.pos === this.length) this.cp = 0;
    this.releaseSelection();
  }

  /** `PreProcessWmKeyDown_Home`: (0,0) si pos ≥ 1. */
  home(): void {
    if (this.pos < 1) return;
    this.pos = 0;
    this.cp = 0;
    this.releaseSelection();
  }

  /** `PreProcessWmKeyDown_End`: (len,0) si pos < len-1. */
  end(): void {
    if (this.pos >= this.length - 1) return;
    this.pos = this.length;
    this.cp = 0;
    this.releaseSelection();
  }

  // -- selección con Shift ------------------------------------------------------

  /**
   * `PreProcessWmKeyDown_ShiftShiftKey`: al pulsar Shift (primer keydown, sin
   * ratón presionado y sin selección) el anchor pasa a ser la posición actual.
   * El componente lo invoca sólo en el keydown inicial (`!e.repeat`).
   */
  captureShiftAnchor(): void {
    if (this.mouseDown) return;
    if (this.sel > 0) return;
    this.anchor = this.pos;
  }

  /** `PreProcessWmKeyDown_ShiftLeft` (1:1 del vendor). */
  shiftLeft(): void {
    if (this.pos + this.sel < 1) return;
    const a = this.anchor ?? this.pos;
    if (this.pos + this.sel <= a) {
      if (this.pos === 0) return;
      this.pos--;
      this.sel++;
    } else {
      this.sel = Math.max(0, this.sel - 1);
    }
    // InternalSelect(start, len): pos=start, cp=0, sel=len.
    this.selectRange(this.pos, this.sel);
  }

  /** `PreProcessWmKeyDown_ShiftRight` (1:1 del vendor). */
  shiftRight(): void {
    if (this.pos + this.sel >= this.length) return;
    const a = this.anchor ?? this.pos;
    if (a <= this.pos) {
      this.sel++;
    } else {
      this.pos++;
      this.sel = Math.max(0, this.sel - 1);
    }
    this.selectRange(this.pos, this.sel);
  }

  /**
   * `PreProcessWmKeyDown_ShiftUp` (±1 línea). Divergencia documentada: la
   * rama vendor `sel -= 16; else { sel -= 16; }` resta dos veces (bug);
   * aquí una sola resta.
   */
  shiftUp(): void {
    const a = this.anchor ?? this.pos;
    if (this.pos - BYTES_PER_LINE < 0 && this.pos <= a) return;
    if (a >= this.pos + this.sel) {
      this.pos = this.pos - BYTES_PER_LINE;
      this.sel += BYTES_PER_LINE;
    } else {
      this.sel -= BYTES_PER_LINE;
      if (this.sel < 0) {
        this.pos = a + this.sel;
        this.sel = -this.sel;
      }
    }
    this.selectRange(this.pos, this.sel);
  }

  /** `PreProcessWmKeyDown_ShiftDown` (±1 línea, 1:1 del vendor). */
  shiftDown(): void {
    if (this.pos + this.sel + BYTES_PER_LINE > this.length) return;
    const a = this.anchor ?? this.pos;
    if (a <= this.pos) {
      this.sel += BYTES_PER_LINE;
    } else {
      this.sel -= BYTES_PER_LINE;
      if (this.sel < 0) {
        this.pos = a;
        this.sel = -this.sel;
      } else {
        this.pos += BYTES_PER_LINE;
      }
    }
    this.selectRange(this.pos, this.sel);
  }

  // -- ratón ---------------------------------------------------------------------

  /**
   * `OnMouseDown` + `SetCaretPosition` + `BeginMouseSelection`: clic
   * izquierdo fija pos/cp (y el panel activo). Sin Shift: anchor = posición
   * del clic y selección liberada. Con Shift: el anchor NO se toca (el vendor
   * sólo llama `UpdateMouseSelection`, arrastra desde el anchor existente).
   */
  clickAt(byte: number, nibble: number, shift: boolean, inStringPanel: boolean): void {
    this.stringPanel = inStringPanel;
    this.pos = Math.min(byte, this.length);
    this.cp = this.pos === this.length ? 0 : nibble;
    this.mouseDown = true;
    if (!shift) {
      this.anchor = this.pos;
      this.releaseSelection();
    } else {
      this.dragTo(this.pos);
    }
  }

  /** `UpdateMouseSelection` (drag): selección = [anchor, byte) en orden. */
  dragTo(byte: number): void {
    if (!this.mouseDown || this.anchor === null) return;
    const selEnd = Math.min(byte, this.length);
    if (selEnd < this.anchor) {
      this.selectRange(selEnd, this.anchor - selEnd);
    } else if (selEnd > this.anchor) {
      this.selectRange(this.anchor, selEnd - this.anchor);
    } else {
      this.selectRange(this.pos, 0);
    }
  }

  /** `EndMouseSelection`. */
  mouseUp(): void {
    this.mouseDown = false;
  }

  // -- edición --------------------------------------------------------------------

  /**
   * `KeyInterpreter.PreProcessWmChar` (panel hex): sólo dígitos hex.
   * Insert-mode si pos==len, o (InsertActive && cp==0), o había selección
   * (se borra primero). Nibble alto/bajo según cp; luego `PerformPosMoveRight`.
   */
  typeHexChar(c: string): void {
    if (!isHexDigit(c)) return; // el vendor: BasePreProcessMessage (ignora)
    let isInsertMode = this.pos === this.length;
    if (!isInsertMode && this.insertActive && this.cp === 0) isInsertMode = true;
    if (this.sel > 0) {
      this.deleteBytes(this.pos, this.sel);
      isInsertMode = true;
      this.cp = 0;
    }
    this.releaseSelection();

    const currentByte = isInsertMode ? 0 : this.bytes[this.pos];
    const sCb = currentByte.toString(16).toUpperCase().padStart(2, "0");
    let sNewCb: string;
    if (this.cp === 0) sNewCb = c + sCb[1];
    else sNewCb = sCb[0] + c;
    const newcb = parseInt(sNewCb, 16);

    if (isInsertMode) this.insertBytes(this.pos, [newcb]);
    else this.writeByte(this.pos, newcb);

    this.moveRight();
  }

  /**
   * `StringKeyInterpreter.PreProcessWmChar` (panel string): cualquier char →
   * `(byte)c`; insert-mode si pos==len o InsertActive (sin condición cp);
   * selección borrada primero; luego `PerformPosMoveRightByte`.
   */
  typeStringChar(c: string): void {
    let isInsertMode = this.pos === this.length;
    if (!isInsertMode && this.insertActive) isInsertMode = true;
    if (this.sel > 0) {
      this.deleteBytes(this.pos, this.sel);
      isInsertMode = true;
      this.cp = 0;
    }
    this.releaseSelection();

    const b = charToByte(c);
    if (isInsertMode) this.insertBytes(this.pos, [b]);
    else this.writeByte(this.pos, b);

    this.moveRightByte();
  }

  /** `PreProcessWmKeyDown_Back`: borra selección o el byte anterior al caret. */
  backspace(): void {
    const startDelete = this.cp === 0 && this.sel === 0 ? this.pos - 1 : this.pos;
    if (startDelete < 0 && this.sel < 1) return;
    const bytesToDelete = this.sel > 0 ? this.sel : 1;
    this.deleteBytes(Math.max(0, startDelete), bytesToDelete);
    if (this.sel === 0) this.moveLeftByte();
    this.releaseSelection();
  }

  /** `PreProcessWmKeyDown_Delete`: borra selección o el byte en el caret. */
  deleteKey(): void {
    if (this.pos >= this.length) return;
    const bytesToDelete = this.sel > 0 ? this.sel : 1;
    this.deleteBytes(this.pos, bytesToDelete);
    this.releaseSelection();
  }

  /** `PreProcessWmKeyUp_Insert` (key-**up**): conmuta InsertActive. */
  toggleInsert(): void {
    this.insertActive = !this.insertActive;
  }

  /** Tab/Shift+Tab: conmuta key interpreter hex ↔ string. */
  togglePanel(): void {
    this.stringPanel = !this.stringPanel;
    this.releaseSelection();
  }

  // -- clipboard --------------------------------------------------------------------

  /** `GetCopyData` + `Encoding.ASCII.GetString` (null si no hay selección). */
  copyAscii(): string | null {
    if (this.sel < 1) return null;
    const buffer: number[] = [];
    for (let i = this.pos; i < this.pos + this.sel; i++) buffer.push(this.bytes[i]);
    return asciiGetString(buffer);
  }

  /** `Cut`: copia + borra la selección (cp=0). */
  cut(): string | null {
    if (this.sel < 1) return null; // CanCut
    const text = this.copyAscii();
    this.deleteBytes(this.pos, this.sel);
    this.cp = 0;
    this.releaseSelection();
    return text;
  }

  /** `Paste`: borra selección, inserta bytes ASCII en pos, caret tras pegar. */
  pasteText(text: string): void {
    if (this.sel > 0) this.deleteBytes(this.pos, this.sel);
    const buffer = asciiGetBytes(text);
    this.insertBytes(this.pos, buffer);
    this.pos = this.pos + buffer.length;
    this.cp = 0;
    this.releaseSelection();
  }

  // -- datos -------------------------------------------------------------------------

  /** `HexView.GetRawData`: copia de los bytes del provider. */
  getRawData(): number[] {
    return [...this.bytes];
  }

  /** `HexView.SetRawData`: provider nuevo ⇒ caret a (0,0), sel 0. */
  setRawData(data: readonly number[]): void {
    this.bytes = [...data];
    this.pos = 0;
    this.cp = 0;
    this.sel = 0;
    this.anchor = null;
    // SetRawData NO dispara Changed (provider nuevo) — modified no se toca.
  }
}

// -- TextView (EditHex.cs): índice de elementos ---------------------------------

/** `TextView.IsWhiteSpace`: sólo ' ', '\n', '\r', '\t' (NO blancos .NET completos). */
function isTextViewWhiteSpace(c: string): boolean {
  return c === " " || c === "\n" || c === "\r" || c === "\t";
}

/**
 * `TextView.RebuildElementIndex`: mapa índice-de-texto → número de elemento.
 * El primer carácter no-blancco de cada corrida de blancos (o del inicio del
 * texto) marca el comienzo de un elemento (`lcw` = "last char was white").
 */
export function rebuildElementIndex(text: string): Map<number, number> {
  const m = new Map<number, number>();
  let element = 0;
  let lcw = true;
  for (let i = 0; i < text.length; i++) {
    const w = isTextViewWhiteSpace(text[i] as string);
    if (lcw && !w) m.set(i, element++);
    lcw = w;
  }
  return m;
}

/**
 * `TextView.UpdateElementLabel`: desde `SelectionStart` se camina hacia atrás
 * hasta hallar un índice mapeado; si no hay ninguno → elemento 0 (el vendor
 * deja `element` con el default de `TryGetValue` fallido).
 */
export function elementAtIndex(index: Map<number, number>, start: number): number {
  let i = start;
  while (i >= 0) {
    const e = index.get(i);
    if (e !== undefined) return e;
    i--;
  }
  return 0;
}