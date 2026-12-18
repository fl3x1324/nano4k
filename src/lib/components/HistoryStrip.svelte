<script lang="ts">
  import type { AppStore } from "../state.svelte";
  import type { HistoryItem } from "../types";
  import { fileUrl } from "../api";
  import { relativeTime } from "../format";
  import Icon from "./Icon.svelte";

  let { store }: { store: AppStore } = $props();
  let confirmId = $state<string | null>(null);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  function onsearch(e: Event) {
    store.historyQuery = (e.currentTarget as HTMLInputElement).value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => store.loadHistory(), 250);
  }

  function thumb(h: HistoryItem) {
    return fileUrl(h.thumbPath ?? h.filePath);
  }
</script>

<section class="glass flex h-[132px] shrink-0 flex-col rounded-2xl">
  <div class="flex items-center justify-between px-4 pt-2.5">
    <h2 class="text-xs font-semibold uppercase tracking-wider text-ink-400">
      History <span class="ml-1 font-mono normal-case text-ink-500">{store.history.length}</span>
    </h2>
    <label class="field flex items-center gap-1.5 rounded-lg px-2 py-1 text-ink-400">
      <Icon name="search" size={13} />
      <input
        type="search"
        placeholder="Search prompts"
        value={store.historyQuery}
        oninput={onsearch}
        class="w-40 bg-transparent text-xs text-ink-100 placeholder:text-ink-500 focus:outline-none"
      />
    </label>
  </div>
  <div class="scroll-thin flex flex-1 items-center gap-2 overflow-x-auto px-4 pb-2">
    {#each store.history as h (h.id)}
      {@const active = store.selected?.id === h.id}
      <div class="group relative h-[84px] shrink-0" style="width:{Math.round((84 * h.width) / Math.max(1, h.height))}px">
        <button
          type="button"
          class="block h-full w-full overflow-hidden rounded-lg ring-2 transition {active
            ? 'ring-banana/80'
            : 'ring-transparent hover:ring-white/20'}"
          title="{h.prompt}\n{relativeTime(h.createdAt)} · {h.width}×{h.height}"
          onclick={() => (store.selectedId = h.id)}
        >
          <img src={thumb(h)} alt={h.prompt} loading="lazy" draggable="false" class="h-full w-full object-cover" />
        </button>
        {#if confirmId === h.id}
          <div class="absolute inset-0 flex flex-col items-center justify-center gap-1 rounded-lg bg-ink-950/90 p-1 text-[10px]">
            <button type="button" class="w-full rounded bg-rose/80 px-1 py-0.5 font-semibold text-ink-950" onclick={() => { store.deleteItem(h, true); confirmId = null; }}>Delete file</button>
            <button type="button" class="w-full rounded bg-white/10 px-1 py-0.5" onclick={() => { store.deleteItem(h, false); confirmId = null; }}>Hide only</button>
            <button type="button" class="text-ink-400" onclick={() => (confirmId = null)}>Cancel</button>
          </div>
        {:else}
          <button
            type="button"
            class="absolute right-1 top-1 rounded-md bg-black/70 p-1 text-ink-200 opacity-0 transition group-hover:opacity-100"
            aria-label="Delete"
            onclick={() => (confirmId = h.id)}
          >
            <Icon name="trash" size={12} />
          </button>
        {/if}
      </div>
    {:else}
      <p class="w-full text-center text-xs text-ink-500">
        {store.historyQuery ? "No matches." : "Generated images will appear here."}
      </p>
    {/each}
  </div>
</section>
