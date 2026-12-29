<script lang="ts">
  // Find form — port de NBTExplorer.Windows.Find ("Find...", 361×100,
  // AcceptButton=Find). Name:/Value: + checkboxes MatchName/MatchValue.
  //
  // Los checkboxes son **decorativos**: `_textName_TextChanged` los auto-marca
  // al escribir, pero MainForm NUNCA lee MatchName/MatchValue — `SearchNode`
  // pasa `form.NameToken`/`form.ValueToken` (texto crudo, nunca null) a
  // `name_value_test`. Un token vacío matchea nodos *con* nombre pero excluye
  // los sin nombre (fiel a `IndexOf(name, "")`).
  import Dialog from "./Dialog.svelte";
  import { search, doFind, closeSearchDialog } from "$lib/search.svelte";

  let name = $state("");
  let value = $state("");
  let cbName = $state(false);
  let cbValue = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);

  const d = $derived(search.dialog);

  // Foco al primer campo al abrir (como el form WinForms que recibe el foco).
  $effect(() => {
    if (d?.kind === "find") nameInput?.focus();
  });

  function onOk() {
    const cur = search.dialog;
    if (cur?.kind !== "find") return;
    void doFind(cur.root, name, value);
  }
</script>

{#if d?.kind === "find"}
  <Dialog title="Find" width={361} okLabel="Find" onOk={onOk} onCancel={closeSearchDialog}>
    <div class="form">
      <div class="row">
        <label class="cb"><input type="checkbox" bind:checked={cbName} /> Name:</label>
        <input
          type="text"
          class="txt"
          bind:this={nameInput}
          bind:value={name}
          oninput={() => (cbName = true)}
        />
      </div>
      <div class="row">
        <label class="cb"><input type="checkbox" bind:checked={cbValue} /> Value:</label>
        <input
          type="text"
          class="txt"
          bind:value={value}
          oninput={() => (cbValue = true)}
        />
      </div>
    </div>
  </Dialog>
{/if}

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 2px 0 6px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .cb {
    display: flex;
    align-items: center;
    gap: 4px;
    width: 64px;
    flex: none;
    user-select: none;
  }
  .txt {
    flex: 1;
    padding: 2px 4px;
    border: 1px solid #adadad;
    font: inherit;
  }
</style>