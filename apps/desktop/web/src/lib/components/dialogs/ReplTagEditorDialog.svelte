<script lang="ts">
  // Editor de tags de reemplazo — port del flujo CreateNodeForm + edición de
  // valor del árbol "Replacement Tags" (FindReplace → NodeTreeController).
  //
  // Desviación documentada (3d): upstream crea el tag con valor por defecto
  // (CreateNodeForm: Name + Size) y luego edita el valor con el form de
  // edición según tipo (`EditSelection`). Aquí un solo form (Name + Value |
  // Size) produce el mismo `ReplTag` que consume `search::build_repl_tag`.
  // La normalización del valor replica el parseo del backend (fallback al
  // default del tipo), así el display coincide con el tag real.
  //
  // Validación (CreateNodeForm.ValidateInput: name primero, luego size):
  // - name vacío → "You must provide a nonempty name."
  // - name duplicado → "Duplicate name provided."
  // - array: size debe parsear como Int32 → "Size must be a valid integer value."
  //   + Math.Max(0, size). Los arrays se crean con ceros (`new T[size]`).
  import Dialog from "./Dialog.svelte";
  import { parseInt32 } from "$lib/coords";
  import { TAG_TYPE } from "$lib/types";
  import type { ReplTag } from "$lib/types";

  let {
    tagType,
    initialName = "",
    initialValue = "",
    initialSize = "",
    /** Nombres ya usados (otros entries) — check de duplicado. */
    otherNames = [],
    onSubmit,
    onCancel,
  }: {
    tagType: number;
    initialName?: string;
    initialValue?: string;
    initialSize?: string;
    otherNames?: string[];
    onSubmit: (tag: ReplTag) => void;
    onCancel: () => void;
  } = $props();

  const SIZED = new Set<number>([
    TAG_TYPE.TagByteArray,
    TAG_TYPE.TagIntArray,
    TAG_TYPE.TagShortArray,
    TAG_TYPE.TagLongArray,
  ]);
  const sized = $derived(SIZED.has(tagType));
  const isString = $derived(tagType === TAG_TYPE.TagString);
  const containerType = $derived(
    tagType === TAG_TYPE.TagList || tagType === TAG_TYPE.TagCompound,
  );

  let name = $state(initialName);
  let value = $state(initialValue);
  let size = $state(initialSize);
  let error = $state<string | null>(null);
  let nameInput = $state<HTMLInputElement | null>(null);

  $effect(() => {
    nameInput?.focus();
  });

  function elemBytes(tt: number): number {
    switch (tt) {
      case TAG_TYPE.TagShortArray: return 2;
      case TAG_TYPE.TagIntArray: return 4;
      case TAG_TYPE.TagLongArray: return 8;
      default: return 1;
    }
  }

  /** Normaliza el valor de un escalar/string al submit (mirror de
   *  `search::build_repl_tag`: parseo por tipo con fallback al default). */
  function normalizeValue(): string {
    if (isString) return value; // string: texto crudo
    const t = value.trim();
    const intOk = (lo: number, hi: number): string => {
      if (!/^[+-]?\d+$/.test(t)) return "0";
      const v = Number(t);
      if (!Number.isSafeInteger(v) || v < lo || v > hi) return "0";
      return String(v);
    };
    switch (tagType) {
      case TAG_TYPE.TagByte: return intOk(-128, 127);
      case TAG_TYPE.TagShort: return intOk(-32768, 32767);
      case TAG_TYPE.TagInt: return intOk(-2147483648, 2147483647);
      case TAG_TYPE.TagLong: return intOk(Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER);
      case TAG_TYPE.TagFloat:
      case TAG_TYPE.TagDouble: {
        if (!/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(t)) return "0";
        const f = Number(t);
        return Number.isFinite(f) ? String(f) : "0";
      }
      default: return "0";
    }
  }

  function submit() {
    const n = name.trim();
    if (n === "") {
      error = "You must provide a nonempty name.";
      return;
    }
    if (otherNames.includes(n)) {
      error = "Duplicate name provided.";
      return;
    }
    let bytes: number[] = [];
    if (sized) {
      const sz = parseInt32(size);
      if (sz === null) {
        error = "Size must be a valid integer value.";
        return;
      }
      bytes = new Array(Math.max(0, sz) * elemBytes(tagType)).fill(0);
    }
    onSubmit({ name: n, tagType, value: normalizeValue(), bytes });
  }
</script>

<Dialog
  title={initialName === "" ? "Create Tag..." : "Edit Value..."}
  width={293}
  onOk={submit}
  onCancel={onCancel}
>
  <div class="row">
    <label class="lbl" for="rt-name">Name:</label>
    <input
      id="rt-name"
      class="field"
      bind:this={nameInput}
      bind:value={name}
      oninput={() => (error = null)}
    />
  </div>
  {#if !sized && !containerType}
    <div class="row">
      <label class="lbl" for="rt-value">Value:</label>
      <input
        id="rt-value"
        class="field"
        bind:value={value}
        oninput={() => (error = null)}
      />
    </div>
  {/if}
  {#if sized}
    <div class="row">
      <label class="lbl" for="rt-size">Size:</label>
      <input
        id="rt-size"
        class="field"
        bind:value={size}
        oninput={() => (error = null)}
      />
    </div>
  {/if}
  {#if error}
    <div class="error">{error}</div>
  {/if}
</Dialog>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }
  .lbl {
    width: 42px;
    flex: none;
  }
  .field {
    flex: 1;
    box-sizing: border-box;
    border: 1px solid #7a7a7a;
    padding: 2px 4px;
    font: inherit;
  }
  .error {
    margin-top: 2px;
    color: #c00;
    font-size: 12px;
  }
</style>