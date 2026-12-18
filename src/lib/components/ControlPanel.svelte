<script lang="ts">
  import type { AppStore } from "../state.svelte";
  import { approxDims, formatCost, formatDims, formatDuration, sizeLabel } from "../format";
  import AspectPicker from "./AspectPicker.svelte";
  import Segmented from "./Segmented.svelte";
  import ReferenceTray from "./ReferenceTray.svelte";
  import Icon from "./Icon.svelte";

  let {
    store,
    dragging = false,
    showHeader = true,
  }: { store: AppStore; dragging?: boolean; showHeader?: boolean } = $props();

  let now = $state(Date.now());
  $effect(() => {
    if (!store.generating) return;
    const t = setInterval(() => (now = Date.now()), 250);
    return () => clearInterval(t);
  });

  const elapsed = $derived(store.genStartedAt ? Math.max(0, now - store.genStartedAt) : 0);
  const dims = $derived(approxDims(store.size || "1K", store.aspect === "auto" ? "1:1" : store.aspect));
  const sizeOptions = $derived(
    store.sizes.map((s) => ({ value: s, label: sizeLabel(s) })),
  );
  const formatOptions = [
    { value: "png", label: "PNG", hint: "lossless" },
    { value: "jpeg", label: "JPEG", hint: "smaller" },
  ];
  const bigPng = $derived(store.size === "8K" && store.outputFormat === "png");

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      store.generate();
    }
  }
</script>

<aside class="glass flex h-full w-[380px] shrink-0 flex-col rounded-2xl">
  {#if showHeader}
  <header class="flex items-center justify-between px-5 pt-5 pb-3">
    <div class="flex items-center gap-2.5">
      <div class="grid h-8 w-8 place-items-center rounded-lg bg-gradient-to-br from-banana via-peach to-rose text-ink-950">
        <Icon name="sparkles" size={18} />
      </div>
      <div>
        <h1 class="text-[15px] font-bold tracking-tight">nano<span class="text-gradient">4k</span></h1>
        <p class="text-[11px] text-ink-400">Nano Banana, full resolution</p>
      </div>
    </div>
    <button
      type="button"
      class="relative rounded-lg p-2 text-ink-300 hover:bg-white/5 hover:text-ink-100"
      aria-label="Settings"
      onclick={() => (store.settingsOpen = true)}
    >
      <Icon name="settings" />
      {#if store.keyStatus && !store.keyStatus.configured}
        <span class="absolute right-1.5 top-1.5 h-2 w-2 rounded-full bg-rose"></span>
      {/if}
    </button>
  </header>

  {/if}

  <div class="scroll-thin flex-1 space-y-5 overflow-y-auto px-5 pb-4 {showHeader ? '' : 'pt-5'}">
    <section>
      <label for="prompt" class="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-ink-400">Prompt</label>
      <div class="field rounded-xl">
        <textarea
          id="prompt"
          bind:value={store.prompt}
          {onkeydown}
          rows="6"
          placeholder="A misty pine forest at dawn, volumetric light, ultra-detailed, 35mm film…"
          class="scroll-thin block w-full resize-none bg-transparent px-3.5 py-3 text-[14px] leading-relaxed text-ink-100 placeholder:text-ink-500 focus:outline-none"
        ></textarea>
        <div class="flex items-center justify-between border-t border-white/5 px-3 py-1.5 text-[11px] text-ink-500">
          <span>{store.prompt.length} chars</span>
          <span><kbd class="font-mono">Ctrl</kbd> + <kbd class="font-mono">Enter</kbd> to generate</span>
        </div>
      </div>
    </section>

    <section>
      <label for="model" class="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-ink-400">Model</label>
      <div class="field relative rounded-xl">
        <select
          id="model"
          class="w-full appearance-none bg-transparent px-3.5 py-2.5 pr-9 text-sm font-medium text-ink-100 focus:outline-none"
          value={store.model}
          onchange={(e) => store.setModel((e.currentTarget as HTMLSelectElement).value)}
        >
          {#each store.models as m (m.id)}
            <option value={m.id} class="bg-ink-850">{m.displayName}</option>
          {/each}
          {#if !store.models.length}
            <option value={store.model} class="bg-ink-850">{store.model}</option>
          {/if}
        </select>
        <span class="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-ink-400">▾</span>
      </div>
      <p class="mt-1 px-1 font-mono text-[11px] text-ink-500">
        {store.model}
        {#if !store.modelsLive}<span class="text-peach/80" title={store.modelsError ?? ""}> · offline list</span>{/if}
      </p>
    </section>

    {#if store.sizes.length}
      <section>
        <div class="mb-1.5 flex items-baseline justify-between">
          <span class="text-xs font-semibold uppercase tracking-wider text-ink-400">Resolution</span>
          <span class="font-mono text-[11px] text-ink-400">≈ {formatDims(dims)}</span>
        </div>
        <Segmented label="Resolution" options={sizeOptions} value={store.size} onchange={(v) => store.setSize(v)} />
        {#if !store.sizes.includes("8K")}
          <p class="mt-1.5 px-1 text-[11px] text-ink-500">
            Need 8K? Pick <button type="button" class="text-banana/90 hover:underline" onclick={() => store.setModel("gemini-nano-banana-3")}>Nano Banana 3</button>.
          </p>
        {/if}
      </section>
    {/if}

    <section>
      <span class="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-ink-400">Format</span>
      <Segmented
        label="Format"
        options={formatOptions}
        value={store.outputFormat}
        onchange={(v) => store.setOutputFormat(v === "jpeg" ? "jpeg" : "png")}
      />
      {#if bigPng}
        <p class="mt-1.5 px-1 text-[11px] text-peach/90">8K PNGs can exceed 100 MB; JPEG is ~10× smaller.</p>
      {/if}
    </section>

    <section>
      <span class="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-ink-400">Aspect ratio</span>
      <AspectPicker ratios={store.ratios} value={store.aspect} onchange={(r) => store.setAspect(r)} />
    </section>

    <section>
      <span class="mb-1.5 block text-xs font-semibold uppercase tracking-wider text-ink-400">References</span>
      <ReferenceTray
        paths={store.references}
        max={store.maxRefs}
        {dragging}
        onadd={(p) => store.addReferences(p)}
        onremove={(p) => store.removeReference(p)}
      />
    </section>
  </div>

  <footer class="space-y-2.5 border-t border-white/5 px-5 py-4">
    {#if store.lastError}
      <div class="flex gap-2 rounded-lg border border-rose/25 bg-rose/10 px-3 py-2 text-xs text-rose" role="alert">
        <Icon name="alert" size={16} class="mt-px shrink-0" />
        <span class="select-text">{store.lastError.message}</span>
      </div>
    {/if}
    <button
      type="button"
      class="btn-primary flex h-12 w-full items-center justify-center gap-2 rounded-xl text-[15px]"
      disabled={!store.canGenerate}
      onclick={() => store.generate()}
    >
      {#if store.generating}
        <span class="h-4 w-4 animate-spin rounded-full border-2 border-ink-950/30 border-t-ink-950"></span>
        Generating… {formatDuration(elapsed)}
      {:else}
        <Icon name="sparkles" />
        Generate {store.size ? sizeLabel(store.size) : ""}
      {/if}
    </button>
    <div class="flex justify-between text-[11px] text-ink-400">
      <span>Est. {formatCost(store.estimatedCost)} / image</span>
      <span>Session {formatCost(store.sessionCost)}</span>
    </div>
  </footer>
</aside>
