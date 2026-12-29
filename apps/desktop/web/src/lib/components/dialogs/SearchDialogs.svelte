<script lang="ts">
  // Dispatcher de los forms de búsqueda (3d): monta el form según
  // `search.dialog.kind`. Análogo a EditDialogs.svelte, pero con montaje
  // condicional (cada form inicializa su estado —scope, grupos de coords— de
  // forma perezosa al montar, así se resetea en cada apertura).
  import { search } from "$lib/search.svelte";
  import FindDialog from "./FindDialog.svelte";
  import ChunkFinderDialog from "./ChunkFinderDialog.svelte";
  import FindReplaceDialog from "./FindReplaceDialog.svelte";
</script>

{#if search.dialog?.kind === "find"}
  <FindDialog />
{:else if search.dialog?.kind === "chunkfinder"}
  <ChunkFinderDialog />
{:else if search.dialog?.kind === "findreplace"}
  <FindReplaceDialog />
{/if}

{#if search.message}
  <!-- MessageBox upstream ("End of results", "Chunk not found.", …) como
       toast auto-limpio (search.showMessage). -->
  <div class="toast" role="status">{search.message}</div>
{/if}

<style>
  .toast {
    position: fixed;
    bottom: 40px;
    left: 50%;
    transform: translateX(-50%);
    background: #333;
    color: #fff;
    padding: 6px 14px;
    border-radius: 3px;
    font-size: 13px;
    z-index: 400;
    box-shadow: 2px 2px 8px rgba(0, 0, 0, 0.3);
    user-select: none;
  }
</style>