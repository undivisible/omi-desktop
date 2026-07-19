<script lang="ts">
  import { availableProviderModels, type ProviderCredential } from "$lib/provider-models";

  let {
    providers,
    credentials,
    discovered,
    provider,
    model,
    loading = false,
    placeholder = "Connect a provider",
    query = $bindable(""),
    open = $bindable(false),
    highlighted = $bindable<{ provider: string; model: string } | null>(null),
    onValueChange,
    onProviderChange,
  }: {
    providers: string[];
    credentials: Record<string, ProviderCredential>;
    discovered: Record<string, string[]>;
    provider: string;
    model: string;
    loading?: boolean;
    placeholder?: string;
    query?: string;
    open?: boolean;
    highlighted?: { provider: string; model: string } | null;
    onValueChange: (provider: string, model: string) => void;
    onProviderChange?: (provider: string) => void;
  } = $props();

  let tab = $state("");

  const activeTab = $derived(tab || providers.find((item) => item === provider) || providers[0] || "");
  const models = $derived(
    activeTab
      ? availableProviderModels(activeTab, credentials[activeTab], discovered[activeTab]).filter((name) => {
          const term = query.trim().toLowerCase();
          return !term || name.toLowerCase().includes(term) || activeTab.toLowerCase().includes(term);
        })
      : [],
  );

  $effect(() => {
    if (open && providers.length && !providers.includes(tab)) {
      tab = providers.find((item) => item === provider) || providers[0] || "";
    }
  });

  $effect(() => {
    if (!open) {
      highlighted = null;
      return;
    }
    if (!models.length || !activeTab) {
      highlighted = null;
      return;
    }
    const current = highlighted;
    if (current && current.provider === activeTab && models.includes(current.model)) return;
    const preferred = provider === activeTab && models.includes(model) ? model : models[0];
    highlighted = preferred ? { provider: activeTab, model: preferred } : null;
  });

  function choose(nextProvider: string, nextModel: string) {
    onValueChange(nextProvider, nextModel);
    open = false;
    query = "";
    highlighted = null;
  }

  function selectProvider(nextProvider: string) {
    if (nextProvider === activeTab) return;
    tab = nextProvider;
    query = "";
    highlighted = null;
    onProviderChange?.(nextProvider);
  }
</script>

{#if open}
  <div class="w-full font-[system-ui,sans-serif] antialiased [font-synthesis:none]" role="listbox" aria-label="Provider models">
    {#if providers.length}
      <div class="flex flex-col gap-2.5 px-2.5 pt-2.5 pb-2">
        <div class="flex items-center justify-between gap-2">
          <span class="px-1 text-[10px] font-medium uppercase tracking-[0.12em] text-[var(--text-muted)]">Provider</span>
          <span class="text-xs text-[var(--text-muted)]">{activeTab || placeholder}</span>
        </div>
        <div class="flex flex-wrap items-start gap-1 rounded-xl bg-black/20 p-1" role="tablist" aria-label="Providers">
          {#each providers as id (id)}
            <button
              type="button"
              role="tab"
              class="m-0 shrink-0 rounded-lg border-0 bg-transparent px-2 py-1 text-xs leading-4 text-[var(--text)] capitalize cursor-pointer transition-colors {id === activeTab ? 'bg-black/45 opacity-100' : 'opacity-50 hover:bg-black/25 hover:opacity-80'}"
              aria-selected={id === activeTab}
              onclick={() => selectProvider(id)}
            >{id}</button>
          {/each}
        </div>

        <div class="flex flex-wrap items-start gap-2.5">
          {#if loading && models.length === 0}
            <span class="p-1.25 text-xs leading-4 text-[var(--text)] opacity-50">Loading models…</span>
          {:else if !models.length}
            <span class="p-1.25 text-xs leading-4 text-[var(--text)] opacity-50">{query.trim() ? "No matching models" : "No models for this provider"}</span>
          {:else}
            {#each models as name (activeTab + "\0" + name)}
              {@const selected = provider === activeTab && model === name}
              {@const active = highlighted?.provider === activeTab && highlighted?.model === name}
              <button
                type="button"
                class="m-0 flex shrink-0 flex-col items-start rounded-[10px] border-0 bg-black/30 p-1.25 text-left cursor-pointer
                  {active || selected ? 'bg-black/55 ring-1 ring-white/35' : 'hover:bg-black/45'}"
                role="option"
                aria-selected={active || selected}
                onclick={() => choose(activeTab, name)}
                onmouseenter={() => (highlighted = { provider: activeTab, model: name })}
              >
                <span class="w-fit text-xs leading-4 text-[var(--text)] {active || selected ? 'opacity-100' : 'opacity-50'}">{name}</span>
              </button>
            {/each}
          {/if}
        </div>
      </div>
    {:else}
      <div class="px-3.5 py-5 text-xs text-[var(--text-muted)]">{placeholder}</div>
    {/if}
  </div>
{/if}
