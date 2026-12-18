<script lang="ts">
  import type { AppStore } from "../state.svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, fileUrl, toAppError } from "../api";
  import { basename, formatBytes, formatCost, formatDuration, megapixels } from "../format";
  import Icon from "./Icon.svelte";

  let { store }: { store: AppStore } = $props();

  const item = $derived(store.selected);

  let container: HTMLDivElement | undefined = $state();
  let cw = $state(0);
  let ch = $state(0);
  let scale = $state(1);
  let tx = $state(0);
  let ty = $state(0);
  let fitMode = $state(true);
  let loaded = $state(false);
  let drag = $state<{ x: number; y: number; tx: number; ty: number } | null>(null);

  const fitScale = $derived(
    item && cw && ch ? Math.min((cw - 48) / item.width, (ch - 48) / item.height, 1) : 1,
  );

  // Reset view when the image changes.
  $effect(() => {
    void item?.id;
    loaded = false;
    fitMode = true;
  });

  $effect(() => {
    if (fitMode) {
      scale = fitScale;
      tx = 0;
      ty = 0;
    }
  });

  function zoomAt(factor: number, cx: number, cy: number) {
    const next = Math.min(8, Math.max(fitScale * 0.5, scale * factor));
    const k = next / scale;
    // keep the point under the cursor fixed (coords relative to centre)
    tx = cx - (cx - tx) * k;
    ty = cy - (cy - ty) * k;
    scale = next;
    fitMode = false;
  }

  function onwheel(e: WheelEvent) {
    if (!container) return;
    e.preventDefault();
    const r = container.getBoundingClientRect();
    zoomAt(Math.exp(-e.deltaY * 0.0015), e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2);
  }

  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    // Don't start a pan (and capture the pointer) from overlay controls,
    // or the capture swallows their click.
    if ((e.target as HTMLElement | null)?.closest("button, [role='toolbar']")) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, tx, ty };
  }
  function onpointermove(e: PointerEvent) {
    if (!drag) return;
    tx = drag.tx + e.clientX - drag.x;
    ty = drag.ty + e.clientY - drag.y;
    fitMode = false;
  }
  function onpointerup() {
    drag = null;
  }

  function actualSize() {
    scale = 1;
    tx = 0;
    ty = 0;
    fitMode = false;
  }

  function toggleZoom(e: MouseEvent) {
    if (fitMode && container) {
      const r = container.getBoundingClientRect();
      const cx = e.clientX - r.left - r.width / 2;
      const cy = e.clientY - r.top - r.height / 2;
      zoomAt(1 / scale, cx, cy);
    } else {
      fitMode = true;
    }
  }

  async function copyPrompt() {
    if (!item) return;
    await navigator.clipboard.writeText(item.prompt);
    store.toast("success", "Prompt copied");
  }

  let copying = $state(false);
  async function copyImage() {
    if (!item || copying) return;
    copying = true;
    try {
      await api.copyImage(item.filePath);
      store.toast("success", `Image copied (${item.width}×${item.height})`);
    } catch (e) {
      store.toast("error", toAppError(e).message);
    } finally {
      copying = false;
    }
  }

  async function saveAs() {
    if (!item) return;
    const ext = item.filePath.split(".").pop() ?? "png";
    const dest = await save({
      defaultPath: basename(item.filePath),
      filters: [
        { name: ext.toUpperCase(), extensions: [ext] },
        { name: "PNG", extensions: ["png"] },
        { name: "JPEG", extensions: ["jpg", "jpeg"] },
        { name: "WebP", extensions: ["webp"] },
      ],
    });
    if (!dest) return;
    try {
      await api.exportImage(item.filePath, dest);
      store.toast("success", `Saved ${basename(dest)}`);
    } catch (e) {
      store.toast("error", toAppError(e).message);
    }
  }

  function onwindowkey(e: KeyboardEvent) {
    if (!item || !(e.ctrlKey || e.metaKey)) return;
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
    if (e.key.toLowerCase() === "s") {
      e.preventDefault();
      saveAs();
    } else if (e.key.toLowerCase() === "c" && !window.getSelection()?.toString()) {
      e.preventDefault();
      copyImage();
    }
  }

  const stop = (e: Event) => e.stopPropagation();

  let now = $state(Date.now());
  $effect(() => {
    if (!store.generating) return;
    const t = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(t);
  });
</script>

<svelte:window onkeydown={onwindowkey} />

<section class="glass relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl">
  <div
    bind:this={container}
    bind:clientWidth={cw}
    bind:clientHeight={ch}
    class="checker relative min-h-0 flex-1 overflow-hidden {drag ? 'cursor-grabbing' : 'cursor-grab'}"
    role="img"
    aria-label={item ? item.prompt : "No image yet"}
    {onwheel}
    {onpointerdown}
    {onpointermove}
    {onpointerup}
    ondblclick={toggleZoom}
  >
    {#if item}
      <img
        src={fileUrl(item.filePath)}
        alt={item.prompt}
        draggable="false"
        onload={() => (loaded = true)}
        class="absolute left-1/2 top-1/2 max-w-none origin-center shadow-2xl shadow-black/60 transition-opacity duration-300 {loaded
          ? 'opacity-100'
          : 'opacity-0'}"
        style="width:{item.width}px;height:{item.height}px;transform:translate(calc(-50% + {tx}px), calc(-50% + {ty}px)) scale({scale});image-rendering:{scale >= 2 ? 'pixelated' : 'auto'}"
      />
      {#if !loaded && item.thumbPath}
        <img
          src={fileUrl(item.thumbPath)}
          alt=""
          class="absolute left-1/2 top-1/2 max-w-none -translate-x-1/2 -translate-y-1/2 blur-sm"
          style="width:{item.width * fitScale}px;height:{item.height * fitScale}px"
        />
      {/if}
    {:else if !store.generating}
      <div class="absolute inset-0 grid place-items-center">
        <div class="text-center">
          <div class="mx-auto mb-4 grid h-16 w-16 place-items-center rounded-2xl bg-white/5 text-ink-400">
            <Icon name="image" size={30} />
          </div>
          <p class="text-lg font-semibold text-ink-200">Your 4K canvas awaits</p>
          <p class="mt-1 text-sm text-ink-400">Write a prompt and hit <span class="text-gradient font-semibold">Generate</span>.</p>
        </div>
      </div>
    {/if}

    {#if store.generating}
      <div class="absolute inset-0 grid place-items-center bg-ink-950/60 backdrop-blur-sm">
        <div class="shimmer absolute inset-0"></div>
        <div class="relative text-center">
          <div class="relative mx-auto h-24 w-24">
            <div class="orb absolute inset-0 rounded-full opacity-80"></div>
            <div class="absolute inset-3 grid place-items-center rounded-full bg-ink-900/80 text-banana">
              <Icon name="sparkles" size={30} />
            </div>
          </div>
          <p class="mt-5 text-base font-semibold">Rendering {store.size} image…</p>
          <p class="mt-1 font-mono text-sm text-ink-300">
            {formatDuration(store.genStartedAt ? now - store.genStartedAt : 0)}
          </p>
          <p class="mt-2 text-xs text-ink-400">4K renders with Pro usually take 30–90 seconds.</p>
        </div>
      </div>
    {/if}

    {#if item}
      <div
        class="absolute right-3 top-3 flex gap-1 rounded-xl bg-ink-950/70 p-1 backdrop-blur"
        role="toolbar"
        aria-label="Zoom"
        tabindex="-1"
        onpointerdown={stop}
        ondblclick={stop}
      >
        <button type="button" class="rounded-lg px-2.5 py-1.5 text-xs font-medium hover:bg-white/10 {fitMode ? 'text-banana' : 'text-ink-200'}" onclick={() => (fitMode = true)}>Fit</button>
        <button type="button" class="rounded-lg px-2.5 py-1.5 text-xs font-medium text-ink-200 hover:bg-white/10" onclick={actualSize}>1:1</button>
        <span class="self-center px-1.5 font-mono text-[11px] text-ink-400">{Math.round(scale * 100)}%</span>
      </div>

      {#if !store.generating}
        <div
          class="ribbon absolute bottom-4 left-1/2 flex -translate-x-1/2 items-center gap-0.5 rounded-2xl border border-white/10 bg-ink-950/75 p-1.5 shadow-2xl shadow-black/50 backdrop-blur-xl"
          role="toolbar"
          aria-label="Image actions"
          tabindex="-1"
          onpointerdown={stop}
          ondblclick={stop}
        >
          <button type="button" class="ribbon-btn ribbon-primary" title="Save a copy… (Ctrl+S)" onclick={saveAs}>
            <Icon name="download" size={16} /> Save as…
          </button>
          <button type="button" class="ribbon-btn" title="Copy full-resolution image (Ctrl+C)" onclick={copyImage} disabled={copying}>
            {#if copying}
              <span class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-white/20 border-t-white"></span>
            {:else}
              <Icon name="copy" size={16} />
            {/if}
            Copy image
          </button>
          <button type="button" class="ribbon-btn" title="Copy prompt text" onclick={copyPrompt}>
            <Icon name="text" size={16} /> Copy prompt
          </button>
          <span class="mx-1 h-5 w-px bg-white/10"></span>
          <button type="button" class="ribbon-btn px-2" title="Open in default viewer" aria-label="Open in default viewer" onclick={() => api.openPath(item.filePath)}>
            <Icon name="external" size={16} />
          </button>
          <button type="button" class="ribbon-btn px-2" title="Show in folder" aria-label="Show in folder" onclick={() => api.revealInFolder(item.filePath)}>
            <Icon name="folder" size={16} />
          </button>
        </div>
      {/if}
    {/if}
  </div>

  {#if item}
    <div class="flex items-center gap-4 border-t border-white/5 px-4 py-3">
      <div class="min-w-0 flex-1">
        <p class="truncate text-sm text-ink-100 select-text" title={item.prompt}>{item.prompt}</p>
        <p class="mt-0.5 flex flex-wrap gap-x-3 font-mono text-[11px] text-ink-400">
          <span class="text-ink-200">{item.width}×{item.height}</span>
          <span>{megapixels(item.width, item.height)}</span>
          <span>{formatBytes(item.bytes)}</span>
          <span>{item.model}</span>
          {#if item.aspectRatio}<span>{item.aspectRatio}</span>{/if}
          <span>{formatDuration(item.durationMs)}</span>
          <span>{formatCost(item.costUsd)}</span>
        </p>
        {#if item.modelText}
          <p class="mt-1 truncate text-xs italic text-ink-400" title={item.modelText}>“{item.modelText}”</p>
        {/if}
      </div>
      <div class="flex shrink-0 gap-1">
        <button type="button" class="chip flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs" title="Load prompt and settings" onclick={() => store.reuse(item)}>
          <Icon name="refresh" size={15} /> Reuse
        </button>
        <button type="button" class="chip flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs" title="Use this image as a reference" onclick={() => store.addReferences([item.filePath])}>
          <Icon name="layers" size={15} /> Edit
        </button>
      </div>
    </div>
  {/if}
</section>
