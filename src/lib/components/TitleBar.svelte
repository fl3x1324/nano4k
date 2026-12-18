<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Icon from "./Icon.svelte";

  let { onsettings, needsKey = false }: { onsettings: () => void; needsKey?: boolean } = $props();

  // macOS keeps its native traffic lights (overlay title bar) on the left.
  const isMac = typeof navigator !== "undefined" && /Macintosh|Mac OS X/.test(navigator.userAgent);
  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    let unlisten: (() => void) | undefined;
    const sync = () => win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    sync();
    win
      .onResized(sync)
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  });
</script>

<header
  class="titlebar relative z-40 flex h-10 shrink-0 items-center select-none"
  class:pl-20={isMac}
  data-tauri-drag-region
>
  <div class="flex items-center gap-2 pl-3" data-tauri-drag-region>
    <div class="grid h-6 w-6 place-items-center rounded-md bg-gradient-to-br from-banana via-peach to-rose text-ink-950" data-tauri-drag-region>
      <Icon name="sparkles" size={14} />
    </div>
    <span class="text-[13px] font-bold tracking-tight" data-tauri-drag-region>nano<span class="text-gradient">4k</span></span>
    <span class="text-[11px] text-ink-500" data-tauri-drag-region>Nano Banana, full resolution</span>
  </div>

  <div class="flex-1 self-stretch" data-tauri-drag-region></div>

  <button
    type="button"
    class="tb-btn relative"
    aria-label="Settings"
    title="Settings"
    onclick={onsettings}
  >
    <Icon name="settings" size={16} />
    {#if needsKey}<span class="absolute right-3 top-2.5 h-1.5 w-1.5 rounded-full bg-rose"></span>{/if}
  </button>

  {#if !isMac}
    <span class="mx-1 h-4 w-px bg-white/10"></span>
    <button type="button" class="tb-btn" aria-label="Minimize" title="Minimize" onclick={() => win.minimize()}>
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5h10" stroke="currentColor" stroke-width="1.1" /></svg>
    </button>
    <button
      type="button"
      class="tb-btn"
      aria-label={maximized ? "Restore" : "Maximize"}
      title={maximized ? "Restore" : "Maximize"}
      onclick={() => win.toggleMaximize()}
    >
      {#if maximized}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true"><path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" stroke="currentColor" stroke-width="1.1" /></svg>
      {:else}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true"><rect x=".5" y=".5" width="9" height="9" stroke="currentColor" stroke-width="1.1" /></svg>
      {/if}
    </button>
    <button type="button" class="tb-btn tb-close" aria-label="Close" title="Close" onclick={() => win.close()}>
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M.5.5l9 9M9.5.5l-9 9" stroke="currentColor" stroke-width="1.1" /></svg>
    </button>
  {/if}
</header>
