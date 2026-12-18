<script lang="ts">
  import { parseRatio } from "../format";

  let {
    ratios,
    value,
    onchange,
  }: { ratios: string[]; value: string; onchange: (r: string) => void } = $props();

  const all = $derived(["auto", ...ratios]);

  function box(r: string): { w: number; h: number } {
    const v = r === "auto" ? 1 : (parseRatio(r) ?? 1);
    const max = 18;
    return v >= 1 ? { w: max, h: Math.max(3, max / v) } : { w: Math.max(3, max * v), h: max };
  }
</script>

<div class="grid grid-cols-6 gap-1.5" role="radiogroup" aria-label="Aspect ratio">
  {#each all as r (r)}
    {@const b = box(r)}
    <button
      type="button"
      role="radio"
      aria-checked={value === r}
      title={r === "auto" ? "Let the model decide" : r}
      class="chip flex h-14 flex-col items-center justify-center gap-1.5 rounded-lg text-[11px] text-ink-300"
      onclick={() => onchange(r)}
    >
      <span class="flex h-[18px] items-center justify-center">
        {#if r === "auto"}
          <span class="rounded-[3px] border border-dashed border-current" style="width:{b.w}px;height:{b.h}px"></span>
        {:else}
          <span class="rounded-[3px] border-[1.5px] border-current" style="width:{b.w}px;height:{b.h}px"></span>
        {/if}
      </span>
      <span class="font-medium tabular-nums">{r === "auto" ? "Auto" : r}</span>
    </button>
  {/each}
</div>
