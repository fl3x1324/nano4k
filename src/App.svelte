<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { store } from "./lib/state.svelte";
  import ControlPanel from "./lib/components/ControlPanel.svelte";
  import Viewer from "./lib/components/Viewer.svelte";
  import HistoryStrip from "./lib/components/HistoryStrip.svelte";
  import SettingsDialog from "./lib/components/SettingsDialog.svelte";
  import Toasts from "./lib/components/Toasts.svelte";
  import TitleBar from "./lib/components/TitleBar.svelte";

  const IMAGE_EXT = /\.(png|jpe?g|webp)$/i;
  let dragging = $state(false);

  onMount(() => {
    store.init();
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") dragging = true;
        else if (p.type === "leave") dragging = false;
        else if (p.type === "drop") {
          dragging = false;
          const imgs = p.paths.filter((x) => IMAGE_EXT.test(x));
          if (imgs.length) store.addReferences(imgs);
          else store.toast("info", "Drop PNG, JPEG or WebP images to use as references.");
        }
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  });
</script>

<div class="ambient"></div>
<div class="relative flex h-full flex-col">
  {#if store.customTitleBar}
    <TitleBar onsettings={() => (store.settingsOpen = true)} needsKey={store.keyStatus?.configured === false} />
  {/if}
  <main class="flex min-h-0 flex-1 gap-3 p-3 {store.customTitleBar ? 'pt-2' : ''}">
    <ControlPanel {store} {dragging} showHeader={!store.customTitleBar} />
    <div class="flex min-w-0 flex-1 flex-col gap-3">
      <Viewer {store} />
      <HistoryStrip {store} />
    </div>
  </main>
</div>
<SettingsDialog {store} />
<Toasts toasts={store.toasts} />
