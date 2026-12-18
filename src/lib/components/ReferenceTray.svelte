<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { fileUrl } from "../api";
  import { basename } from "../format";
  import Icon from "./Icon.svelte";

  let {
    paths,
    max,
    dragging = false,
    onadd,
    onremove,
  }: {
    paths: string[];
    max: number;
    dragging?: boolean;
    onadd: (p: string[]) => void;
    onremove: (p: string) => void;
  } = $props();

  async function browse() {
    const picked = await open({
      multiple: true,
      directory: false,
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (!picked) return;
    onadd(Array.isArray(picked) ? picked : [picked]);
  }
</script>

<div
  class="rounded-xl border border-dashed p-2 transition-colors {dragging
    ? 'border-banana/70 bg-banana/5'
    : 'border-white/10'}"
>
  <div class="flex flex-wrap gap-2">
    {#each paths as p (p)}
      <div class="group relative h-16 w-16 overflow-hidden rounded-lg ring-1 ring-white/10" title={basename(p)}>
        <img src={fileUrl(p)} alt={basename(p)} class="h-full w-full object-cover" draggable="false" />
        <button
          type="button"
          class="absolute right-0.5 top-0.5 rounded-md bg-black/70 p-0.5 text-ink-100 opacity-0 transition group-hover:opacity-100"
          aria-label="Remove reference {basename(p)}"
          onclick={() => onremove(p)}
        >
          <Icon name="x" size={14} />
        </button>
      </div>
    {/each}
    {#if paths.length < max}
      <button
        type="button"
        class="flex h-16 flex-1 min-w-16 items-center justify-center gap-2 rounded-lg text-xs text-ink-400 hover:bg-white/5 hover:text-ink-200"
        onclick={browse}
      >
        <Icon name="plus" size={16} />
        {paths.length ? "" : "Add or drop reference images"}
      </button>
    {/if}
  </div>
  {#if paths.length}
    <p class="mt-1.5 px-1 text-[11px] text-ink-400">{paths.length} / {max} references</p>
  {/if}
</div>
