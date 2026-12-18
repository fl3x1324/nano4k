<script lang="ts">
  let {
    options,
    value,
    onchange,
    label,
  }: {
    options: { value: string; label: string; hint?: string }[];
    value: string;
    onchange: (v: string) => void;
    label: string;
  } = $props();
</script>

<div class="flex gap-1 rounded-xl bg-black/25 p-1" role="radiogroup" aria-label={label}>
  {#each options as o (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={value === o.value}
      class="chip flex-1 rounded-lg border-transparent px-2 py-1.5 text-sm font-semibold text-ink-300"
      onclick={() => onchange(o.value)}
    >
      {o.label}
      {#if o.hint}<span class="block text-[10px] font-normal text-ink-400">{o.hint}</span>{/if}
    </button>
  {/each}
</div>
