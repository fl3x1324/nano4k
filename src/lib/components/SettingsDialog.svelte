<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { AppStore } from "../state.svelte";
  import { api, toAppError } from "../api";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";

  let { store }: { store: AppStore } = $props();

  let key = $state("");
  let saving = $state(false);
  let error = $state<string | null>(null);
  let dialog: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!dialog) return;
    if (store.settingsOpen && !dialog.open) dialog.showModal();
    if (!store.settingsOpen && dialog.open) dialog.close();
  });

  async function saveKey(e: Event) {
    e.preventDefault();
    saving = true;
    error = null;
    try {
      await store.saveApiKey(key);
      key = "";
      store.toast("success", "API key verified and saved to your keychain");
    } catch (err) {
      error = toAppError(err).message;
    } finally {
      saving = false;
    }
  }

  async function clearKey() {
    try {
      await store.clearApiKey();
      store.toast("info", "API key removed from keychain");
    } catch (err) {
      error = toAppError(err).message;
    }
  }

  async function chooseDir() {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") await store.setOutputDir(dir);
  }

  const status = $derived(store.keyStatus);
</script>

<dialog
  bind:this={dialog}
  class="m-auto w-[520px] max-w-[92vw] rounded-2xl border border-white/10 bg-ink-850 p-0 text-ink-100 shadow-2xl backdrop:bg-black/60 backdrop:backdrop-blur-sm"
  onclose={() => (store.settingsOpen = false)}
>
  <div class="flex items-center justify-between border-b border-white/5 px-6 py-4">
    <h2 class="text-base font-semibold">Settings</h2>
    <button type="button" class="rounded-lg p-1.5 text-ink-400 hover:bg-white/5 hover:text-ink-100" aria-label="Close" onclick={() => (store.settingsOpen = false)}>
      <Icon name="x" />
    </button>
  </div>

  <div class="space-y-6 px-6 py-5">
    <section>
      <div class="mb-2 flex items-center justify-between">
        <h3 class="flex items-center gap-2 text-sm font-semibold"><Icon name="key" size={16} /> Gemini API key</h3>
        {#if status?.configured}
          <span class="flex items-center gap-1 rounded-full bg-emerald-400/10 px-2 py-0.5 text-[11px] font-medium text-emerald-300">
            <Icon name="check" size={12} />
            {status.source === "env" ? "from GEMINI_API_KEY" : "saved in keychain"}
          </span>
        {:else}
          <span class="rounded-full bg-rose/10 px-2 py-0.5 text-[11px] font-medium text-rose">not set</span>
        {/if}
      </div>
      {#if !status?.configured}
        <p class="mb-3 text-xs leading-relaxed text-ink-300">
          nano4k talks to Google's API directly with your own key. Get one at
          <button type="button" class="text-banana underline-offset-2 hover:underline" onclick={() => openUrl("https://aistudio.google.com/apikey")}>aistudio.google.com/apikey</button>.
          Image models need a billing-enabled project.
        </p>
      {/if}
      {#if status?.error}
        <p class="mb-3 rounded-lg bg-peach/10 px-3 py-2 text-xs text-peach">{status.error}</p>
      {/if}
      <form class="flex gap-2" onsubmit={saveKey}>
        <input
          type="password"
          bind:value={key}
          placeholder={status?.configured ? "Replace key…" : "Paste your API key"}
          autocomplete="off"
          spellcheck="false"
          class="field flex-1 rounded-lg px-3 py-2 font-mono text-sm placeholder:font-sans placeholder:text-ink-500"
        />
        <button type="submit" class="btn-primary rounded-lg px-4 text-sm" disabled={saving || key.trim().length === 0}>
          {saving ? "Checking…" : "Save"}
        </button>
      </form>
      {#if error}<p class="mt-2 text-xs text-rose" role="alert">{error}</p>{/if}
      {#if status?.source === "keychain"}
        <button type="button" class="mt-2 text-xs text-ink-400 hover:text-rose" onclick={clearKey}>Remove saved key</button>
      {/if}
    </section>

    <section>
      <h3 class="mb-2 flex items-center gap-2 text-sm font-semibold"><Icon name="folder" size={16} /> Output folder</h3>
      <div class="flex gap-2">
        <div class="field flex-1 truncate rounded-lg px-3 py-2 font-mono text-xs text-ink-200" title={store.settings?.resolvedOutputDir}>
          {store.settings?.resolvedOutputDir ?? "…"}
        </div>
        <button type="button" class="chip rounded-lg px-3 text-xs" onclick={chooseDir}>Change</button>
        <button type="button" class="chip rounded-lg px-3 text-xs" onclick={() => api.openOutputDir()}>Open</button>
      </div>
      {#if store.settings?.outputDir}
        <button type="button" class="mt-2 text-xs text-ink-400 hover:text-ink-100" onclick={() => store.setOutputDir(null)}>Reset to default</button>
      {/if}
      <p class="mt-2 text-[11px] text-ink-500">Images are saved exactly as returned by the API (lossless), with the prompt embedded in PNG metadata.</p>
    </section>

    <section>
      <h3 class="mb-2 flex items-center gap-2 text-sm font-semibold"><Icon name="layers" size={16} /> Title bar</h3>
      <Segmented
        label="Title bar"
        options={[
          { value: "custom", label: "Custom", hint: "app-drawn" },
          { value: "system", label: "System", hint: "native" },
        ]}
        value={store.settings?.titleBar ?? "custom"}
        onchange={(v) => store.setTitleBar(v === "system" ? "system" : "custom")}
      />
    </section>
  </div>
</dialog>
