<script lang="ts">
  // Diálogo About — port de `NBTExplorer.Windows.About` (2.8.0).
  //
  // Especificación (About.Designer.cs + texto **verificado byte a byte** del
  // exe shipped, 203 chars con `{ver}`, CRLF — idem resx master):
  // - Form 380×144 `FixedDialog`, título "About NBTExplorer", **sin botones**
  //   (se cierra con la X del title bar).
  // - pictureBox1 78×78 en (12,12), `SizeMode.StretchImage` (origen 150×150).
  // - linkLabel1 272×133 en (96,12), Segoe UI 9pt (≈12px).
  // - `About.cs`: `{ver}` → `Version.Major.Minor.Build` ("2.8.0"); el
  //   `LinkArea(171,32)` cubre effectively la última línea ("NBTExplorer
  //   Github Project Page", adj=0 porque "{ver}" y "2.8.0" miden 5).
  // - Link → `Process.Start("https://github.com/jaquadro/NBTExplorer")`.
  //
  // Divergencias: no hay botón X en el shell web → **Esc cierra** (upstream:
  // Esc no hace nada, sólo la X del title bar). El link usa `xdg-open` vía
  // backend (un `<a href>` navegaría el webview entero).
  import { onMount } from "svelte";
  import * as ipc from "$lib/ipc";
  import { showMessage } from "$lib/search.svelte";

  let { onClose }: { onClose: () => void } = $props();

  // `typeof(About).Assembly.GetName().Version` → Major.Minor.Build.
  let version = $state("0.0.0");
  onMount(async () => {
    try {
      const info = await ipc.appInfo();
      const m = info.version.match(/^\d+\.\d+\.\d+/);
      version = m ? m[0] : info.version;
    } catch {
      /* app_info falla → versión placeholder */
    }
  });

  const GITHUB_URL = "https://github.com/jaquadro/NBTExplorer";

  function onLinkClick() {
    ipc
      .openExternal(GITHUB_URL)
      .catch((e) => showMessage(`Can't open link: ${e}`));
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  }}
/>

<div class="overlay">
  <div class="dialog" role="dialog" aria-modal="true" aria-label="About NBTExplorer">
    <div class="titlebar">About NBTExplorer</div>
    <div class="content">
      <img class="logo" src="/icons/about.png" alt="" width="78" height="78" />
      <div class="text">
        <div>NBTExplorer {version}</div>
        <div>Copyright ©2011-2017 Justin Aquadro</div>
        <div>&nbsp;</div>
        <div>NBTExplorer is based on NBTEdit by copygirl</div>
        <div>Fugue icon set: p.yusukekamiyamane.com</div>
        <div>&nbsp;</div>
        <div>Email: jaquadro@gmail.com</div>
        <button class="link" onclick={onLinkClick}>NBTExplorer Github Project Page</button>
      </div>
    </div>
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
    width: 380px;
    background: #f0f0f0;
    border: 1px solid #a0a0a0;
    box-shadow: 3px 3px 8px rgba(0, 0, 0, 0.25);
    font-size: 12px; /* Segoe UI 9pt upstream */
  }
  .titlebar {
    background: #e4e4e4;
    border-bottom: 1px solid #d0d0d0;
    padding: 4px 10px;
    font-weight: 600;
    font-size: 13px;
    user-select: none;
  }
  .content {
    /* pictureBox (12,12) 78×78 + linkLabel (96,12) 272×133 */
    display: flex;
    gap: 6px;
    padding: 12px;
    height: 102px; /* 12 + 78 + 12 ≈ client 144 − titlebar */
  }
  .logo {
    width: 78px;
    height: 78px;
    flex: none;
    /* StretchImage: el origen 150×150 se estira al box */
    object-fit: fill;
  }
  .text {
    width: 272px;
    line-height: 1.25;
  }
  .link {
    border: none;
    background: transparent;
    padding: 0;
    font: inherit;
    color: #00f;
    text-decoration: underline;
    cursor: pointer;
    text-align: left;
  }
</style>