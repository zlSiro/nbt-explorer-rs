<script lang="ts">
  // EditString — port de NBTExplorer.Windows.EditString (355×169,
  // _stringField **Multiline**, OK/Cancel, **sin AcceptButton**: Enter =
  // salto de línea). Solo para nodos TagString (TagStringDataNode.EditNode →
  // EditStringValue). Sin validación (asigna directo, trim al aplicar).
  import { onMount } from "svelte";
  import Dialog from "./Dialog.svelte";
  import { editor, applyString, closeEditor } from "$lib/editing.svelte";

  let text = $state("");
  let area = $state<HTMLTextAreaElement | null>(null);

  const ed = $derived(editor.current);

  $effect(() => {
    const c = editor.current;
    if (c && c.kind === "string") text = c.initial;
  });

  onMount(() => {
    area?.focus();
  });
</script>

{#if ed && ed.kind === "string"}
  <Dialog title="Edit String..." width={371} onOk={() => applyString(text)} onCancel={closeEditor}>
    <textarea
      class="field"
      rows={6}
      bind:this={area}
      bind:value={text}
      oninput={() => (editor.error = null)}
    ></textarea>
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
    resize: vertical;
  }
  .error {
    margin-top: 6px;
    color: #c00;
    font-size: 12px;
  }
</style>