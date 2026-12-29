<script lang="ts">
  // EditName — port de NBTExplorer.Windows.EditName (220×72, _nameField +
  // OK/Cancel, AcceptButton=OK). Cubre los dos usos de `FormRegistry.RenameTag`:
  // - kind "name": `TagDataNode.RenameNode` (nombre de tag; validación
  //   nonempty + duplicado contra `TagNamesInUse` del padre).
  // - kind "file-root": `NbtFileDataNode.RenameNode` (nombre del árbol
  //   raíz; **AllowEmpty = true**, sin chequeo de duplicados).
  import { onMount } from "svelte";
  import Dialog from "./Dialog.svelte";
  import { editor, applyName, applyFileRoot, closeEditor } from "$lib/editing.svelte";

  let text = $state("");
  let input = $state<HTMLInputElement | null>(null);

  const ed = $derived(editor.current);

  $effect(() => {
    const c = editor.current;
    if (c && (c.kind === "name" || c.kind === "file-root")) text = c.initial;
  });

  onMount(() => {
    input?.focus();
    input?.select();
  });

  function submit() {
    const c = editor.current;
    if (!c) return;
    if (c.kind === "name") applyName(text);
    else if (c.kind === "file-root") applyFileRoot(text);
  }
</script>

{#if ed && (ed.kind === "name" || ed.kind === "file-root")}
  <Dialog title="Edit Name..." width={236} onOk={submit} onCancel={closeEditor}>
    <input
      class="field"
      bind:this={input}
      bind:value={text}
      oninput={() => (editor.error = null)}
      onkeydown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          submit();
        }
      }}
    />
    {#if editor.error}
      <div class="error">{editor.error}</div>
    {/if}
  </Dialog>
{/if}

<style>
  .field {
    width: 100%;
    box-sizing: border-box;
    border: 1px solid #7a7a7a;
    padding: 2px 4px;
    font: inherit;
  }
  .error {
    margin-top: 6px;
    color: #c00;
    font-size: 12px;
  }
</style>