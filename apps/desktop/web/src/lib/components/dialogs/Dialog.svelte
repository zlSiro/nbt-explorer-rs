<script module lang="ts">
  // Pila de diálogos modal (compartida entre instancias): sólo el del tope
  // responde a Esc/Enter. Los forms anidados (RuleEditor/ReplTagEditor sobre
  // FindReplace, upstream `ShowDialog()`) no pueden cerrar ambos a la vez con
  // la misma tecla.
  const stack: number[] = [];
  let nextId = 0;
</script>

<script lang="ts">
  // Shell de form modal — adaptación web de los `Form.ShowDialog()` de
  // NBTExplorer.Windows (diálogo modal + OK/Cancel; Esc = CancelButton,
  // Enter = AcceptButton).
  //
  // Upstream usa MessageBox.Show para los errores de validación (encima del
  // form, que queda abierto); aquí el error se muestra dentro del form
  // (misma conducta: el form permanece abierto hasta corregir).
  //
  // Snippets opcionales (3c, HexEditor):
  // - `buttonsStart`: botones extra al inicio del row (Import/Export a la
  //   izquierda de Cancel/OK, como `_buttonImport`/`_buttonExport`).
  // - `status`: barra de estado bajo los botones (el `StatusStrip` del form
  //   queda anclado al pie, debajo del row de botones: y=333 vs 307).
  import { onMount } from "svelte";
  import type { Snippet } from "svelte";

  let myId = -1;
  let top = $state(0);

  function syncTop() {
    top = stack.length > 0 ? stack[stack.length - 1] : 0;
  }

  onMount(() => {
    myId = ++nextId;
    stack.push(myId);
    syncTop();
    return () => {
      const i = stack.indexOf(myId);
      if (i >= 0) stack.splice(i, 1);
      syncTop();
    };
  });

  const isTop = $derived(top === myId);

  let {
    title,
    onOk,
    onCancel,
    width = 240,
    okDisabled = false,
    okLabel = "OK",
    cancelLabel = "Cancel",
    buttonsStart,
    footer,
    status,
    children,
  }: {
    title: string;
    onOk: () => void;
    onCancel: () => void;
    width?: number;
    okDisabled?: boolean;
    okLabel?: string;
    cancelLabel?: string;
    buttonsStart?: Snippet;
    /** Sustituye el row Cancel/OK por botones propios (FindReplace:
     *  Cancel a la izquierda + Find Next/Replace/Replace All a la derecha).
     *  Esc/Enter y la pila modal siguen gestionándose aquí. */
    footer?: Snippet;
    status?: Snippet;
    children: Snippet;
  } = $props();
</script>

<svelte:window
  onkeydown={(e) => {
    if (!isTop) return;
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
    } else if (e.key === "Enter") {
      // AcceptButton upstream (OK en todos los forms): Enter dispara onOk.
      // Se omite si el foco está en otro botón (ese botón maneja la tecla),
      // si el propio campo ya gestionó la tecla (preventDefault — p.ej. los
      // inputs de 3b/3c con su onkeydown Enter), o si OK está deshabilitado.
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag !== "BUTTON" && !e.defaultPrevented && !okDisabled) {
        e.preventDefault();
        onOk();
      }
    }
  }}
/>

<div class="overlay">
  <div class="dialog" style="width: {width}px" role="dialog" aria-modal="true" aria-label={title}>
    <div class="titlebar">{title}</div>
    <div class="content">
      {@render children()}
    </div>
    <div class="buttons">
      {#if footer}
        {@render footer()}
      {:else}
        {#if buttonsStart}
          {@render buttonsStart()}
          <div class="grow"></div>
        {/if}
        <button class="btn" onclick={onCancel}>{cancelLabel}</button>
        <button class="btn primary" disabled={okDisabled} onclick={onOk}>{okLabel}</button>
      {/if}
    </div>
    {#if status}
      <div class="statusbar">
        {@render status()}
      </div>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.15);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 300;
  }
  .dialog {
    background: #f0f0f0;
    border: 1px solid #a0a0a0;
    box-shadow: 3px 3px 8px rgba(0, 0, 0, 0.25);
    font-size: 13px;
  }
  .titlebar {
    background: #e4e4e4;
    border-bottom: 1px solid #d0d0d0;
    padding: 4px 10px;
    font-weight: 600;
    user-select: none;
  }
  .content {
    padding: 10px 12px 6px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    padding: 6px 12px 10px;
  }
  .grow {
    flex: 1 1 auto;
  }
  .statusbar {
    display: flex;
    gap: 14px;
    align-items: center;
    border-top: 1px solid #d0d0d0;
    background: #f0f0f0;
    padding: 2px 8px;
    min-height: 18px;
    font-size: 12px;
    user-select: none;
  }
  .btn {
    min-width: 70px;
    padding: 3px 10px;
    border: 1px solid #adadad;
    background: #e1e1e1;
    border-radius: 2px;
    font: inherit;
    cursor: default;
  }
  .btn:hover:not(:disabled) {
    background: #e5f1fb;
    border-color: #7eb4ea;
  }
  .btn:active:not(:disabled) {
    background: #cce4f7;
  }
  .btn:disabled {
    color: #a0a0a0;
  }
  .btn.primary {
    /* AcceptButton upstream: borde azul por defecto */
    border-color: #0078d7;
  }
</style>