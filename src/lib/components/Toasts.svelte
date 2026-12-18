<script lang="ts">
  import type { Toast } from "../state.svelte";
  let { toasts }: { toasts: Toast[] } = $props();
  const tone = {
    info: "border-white/10 text-ink-100",
    success: "border-emerald-400/30 text-emerald-200",
    error: "border-rose/40 text-rose",
  };
</script>

<div class="pointer-events-none fixed bottom-5 left-1/2 z-50 flex -translate-x-1/2 flex-col items-center gap-2" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="glass rounded-xl border px-4 py-2 text-sm shadow-xl {tone[t.kind]}">{t.message}</div>
  {/each}
</div>
