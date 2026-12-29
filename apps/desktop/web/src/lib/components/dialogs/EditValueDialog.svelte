<script lang="ts">
  // EditValue — port de NBTExplorer.Windows.EditValue (220×72, textBox1 +
  // OK/Cancel, AcceptButton=OK). Escalares numéricos (Byte..Double);
  // validación por tipo en `applyValue` (mensajes upstream).
  import { onMount } from "svelte";
  import Dialog from "./Dialog.svelte";
  import { editor, applyValue, closeEditor } from "$lib/editing.svelte";

  let text = $state("");
  let input = $state<HTMLInputElement | null>(null);

  const ed = $derived(editor.current);

  $effect(() => {
    const c = editor.current;
    if (c && c.kind === "value") text = c.initial;
  });

  onMount(() => {
    input?.focus();
    input?.select();
  });

  function submit() {
    applyValue(text);
  }
</script>

{#if ed && ed.kind === "value"}
  <Dialog title="Edit Value..." width={236} onOk={submit} onCancel={closeEditor}>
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