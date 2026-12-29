<script lang="ts">
  // CreateNodeForm — port de NBTExplorer.Windows.CreateNode ("Create Tag...",
  // 277×92, Name: + Size: + OK/Cancel, AcceptButton=OK).
  // - Name: habilitado (contenedores nombrados); validación nonempty +
  //   duplicado contra los nombres en uso del padre.
  // - Size: habilitado solo para arrays (IsTagSizedType: ByteArray/IntArray/
  //   ShortArray/LongArray); Int32.TryParse + Math.Max(0, size). Vacío por
  //   defecto (fiel: el form upstream arranca vacío → error hasta escribir).
  import { onMount } from "svelte";
  import Dialog from "./Dialog.svelte";
  import { editor, applyCreate, closeEditor } from "$lib/editing.svelte";
  import { TAG_TYPE } from "$lib/types";

  const SIZED = new Set<number>([
    TAG_TYPE.TagByteArray,
    TAG_TYPE.TagIntArray,
    TAG_TYPE.TagShortArray,
    TAG_TYPE.TagLongArray,
  ]);

  let name = $state("");
  let size = $state("");
  let nameInput = $state<HTMLInputElement | null>(null);

  const ed = $derived(editor.current);
  const sized = $derived(ed && ed.kind === "create" ? SIZED.has(ed.tagType) : false);

  $effect(() => {
    const c = editor.current;
    if (c && c.kind === "create") {
      name = "";
      size = "";
    }
  });

  onMount(() => {
    nameInput?.focus();
  });

  function submit() {
    applyCreate(name, size);
  }
</script>

{#if ed && ed.kind === "create"}
  <Dialog title="Create Tag..." width={293} onOk={submit} onCancel={closeEditor}>
    <div class="row">
      <label class="lbl" for="cn-name">Name:</label>
      <input
        id="cn-name"
        class="field"
        bind:this={nameInput}
        bind:value={name}
        oninput={() => (editor.error = null)}
        onkeydown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            submit();
          }
        }}
      />
    </div>
    <div class="row">
      <label class="lbl" class:disabled={!sized} for="cn-size">Size:</label>
      <input
        id="cn-size"
        class="field"
        class:disabled={!sized}
        disabled={!sized}
        bind:value={size}
        oninput={() => (editor.error = null)}
        onkeydown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            submit();
          }
        }}
      />
    </div>
    {#if editor.error}
      <div class="error">{editor.error}</div>
    {/if}
  </Dialog>
{/if}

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
  .lbl.disabled {
    color: #a0a0a0;
  }
  .field {
    flex: 1;
    box-sizing: border-box;
    border: 1px solid #7a7a7a;
    padding: 2px 4px;
    font: inherit;
  }
  .field.disabled {
    background: #e9e9e9;
    color: #a0a0a0;
  }
  .error {
    margin-top: 2px;
    color: #c00;
    font-size: 12px;
  }
</style>