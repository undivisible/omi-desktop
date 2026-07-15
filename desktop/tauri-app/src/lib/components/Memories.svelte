<script lang="ts">
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import MemoryGraph from "$lib/components/MemoryGraph.svelte";
  import { searchMemories, type MemoryNode, type MemorySearchHit } from "$lib/tauri";

  type MemoryMessage =
    | { id: string; role: "user"; text: string }
    | { id: string; role: "assistant"; text: string; results: Array<MemorySearchHit | MemoryNode> };

  let query = $state("");
  let searching = $state(false);
  let messages = $state<MemoryMessage[]>([]);

  const recent = $derived(
    app.nodes
      .filter((node) => !["user", "omi"].includes(node.id))
      .slice(0, 18),
  );

  function toneFor(type: string) {
    const key = type.toLowerCase();
    if (key.includes("person") || key.includes("people") || key.includes("contact")) return "bg-[#3b2a32] text-[#ffc4d4]";
    if (key.includes("project") || key.includes("task")) return "bg-[#2a3b2f] text-[#b8f0c8]";
    if (key.includes("tech") || key.includes("feature") || key.includes("concept")) return "bg-[#2a3440] text-[#b7dbff]";
    if (key.includes("email") || key.includes("conversation") || key.includes("meeting")) return "bg-[#3b3424] text-[#ffe0a3]";
    if (key.includes("memory")) return "bg-[#3a2f40] text-[#e6c8ff]";
    return "bg-[#2f3338] text-[#d7dde5]";
  }

  function labelFor(item: MemorySearchHit | MemoryNode) {
    return "label" in item ? item.label : item.title;
  }

  function typeFor(item: MemorySearchHit | MemoryNode) {
    return "node_type" in item ? item.node_type : "memory";
  }

  function resultKey(item: MemorySearchHit | MemoryNode) {
    return item.id;
  }

  async function runSearch(force = false) {
    const text = query.trim();
    if (!text && !force) return;
    if (!text) {
      messages = [{
        id: `a-${Date.now()}`,
        role: "assistant",
        text: recent.length ? "Recent memories from your local graph." : "No memories yet. Chat, scan files, or import notes to build context.",
        results: recent,
      }];
      return;
    }
    searching = true;
    const user: MemoryMessage = { id: `u-${Date.now()}`, role: "user", text };
    messages = [...messages, user];
    query = "";
    try {
      const hits = await searchMemories(text, 24);
      const fallback = recent.filter((node) =>
        node.label.toLowerCase().includes(text.toLowerCase()) || node.node_type.toLowerCase().includes(text.toLowerCase()),
      );
      const results = hits.length ? hits : fallback;
      messages = [
        ...messages,
        {
          id: `a-${Date.now()}`,
          role: "assistant",
          text: results.length
            ? `Found ${results.length} memory match${results.length === 1 ? "" : "es"} for “${text}”.`
            : `No local matches for “${text}”. Try a person, project, company, or note fragment.`,
          results,
        },
      ];
    } catch {
      messages = [
        ...messages,
        {
          id: `a-${Date.now()}`,
          role: "assistant",
          text: "Could not search memories right now.",
          results: [],
        },
      ];
    } finally {
      searching = false;
    }
  }

  $effect(() => {
    if (!messages.length && recent.length) {
      messages = [{
        id: "seed",
        role: "assistant",
        text: "Search memories, people, companies…",
        results: recent,
      }];
    }
  });
</script>

<div class="mx-auto flex h-full min-h-0 w-full max-w-[760px] flex-col">
  <div class="min-h-0 flex-1 overflow-auto px-1 pb-4 pt-2">
    {#if !messages.length}
      <div class="mx-auto flex min-h-[48vh] max-w-[760px] flex-col items-center justify-center gap-3 text-center">
        <div class="grid h-12 w-12 place-items-center rounded-[14px] bg-[#2a3440] text-[#b7dbff]">
          <MaterialIcon name="psychology" size={22} />
        </div>
        <div class="text-[22px] font-semibold tracking-[-0.02em] text-[var(--text)]">Memories</div>
        <p class="m-0 text-[14px] leading-relaxed text-[var(--text-muted)]">
          Search people, companies, projects, and notes. Results show up as chat bubbles with pastel type chips.
        </p>
        <div class="mt-4 h-[42vh] w-full overflow-hidden rounded-[14px] border border-[var(--border-subtle)] bg-black/20">
          <MemoryGraph nodes={app.nodes} edges={app.edges} />
        </div>
      </div>
    {:else}
      <div class="flex flex-col gap-3">
        {#each messages as message (message.id)}
          {#if message.role === "user"}
            <div class="max-w-[88%] self-end rounded-[14px] bg-[#2a3440] px-3.5 py-3 text-[#dcecff]">
              <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[#9ec2ef]">You</div>
              <div class="text-[14px] leading-snug">{message.text}</div>
            </div>
          {:else}
            <div class="max-w-[92%] self-start rounded-[14px] bg-[#2f3338] px-3.5 py-3 text-[var(--text)]">
              <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">Memories</div>
              <div class="text-[14px] leading-snug text-[var(--text-soft)]">{message.text}</div>
              {#if message.results.length}
                <div class="mt-2.5 flex flex-col gap-1.5">
                  {#each message.results as item (resultKey(item))}
                    <div class="rounded-[12px] bg-black/20 px-2.5 py-2">
                      <div class="flex items-center gap-2">
                        <span class="rounded-full px-2 py-0.5 text-[10px] font-semibold capitalize {toneFor(typeFor(item))}">{typeFor(item)}</span>
                        <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap text-[13px] text-[var(--text)]">{labelFor(item)}</span>
                        {#if "score" in item}
                          <span class="text-[10px] text-[var(--text-muted)]">{Math.round(item.score * 100)}%</span>
                        {/if}
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>

  <form
    class="mt-auto shrink-0 overflow-hidden rounded-[14px] bg-[#223041] p-2"
    onsubmit={(event) => {
      event.preventDefault();
      void runSearch();
    }}
  >
    <div class="rounded-[12px] bg-[#1a2430] px-3.5 py-3">
      <input
        class="w-full border-0 bg-transparent text-[15px] leading-6 text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]"
        bind:value={query}
        placeholder="Search memories, people, companies…"
        aria-label="Search memories, people, companies"
        disabled={searching}
      />
    </div>
    <div class="flex h-8 items-center justify-between gap-2 px-1 pt-1">
      <div class="text-[11px] text-[#9db4cf]">{app.nodes.length} local nodes · enter to search</div>
      <button
        type="submit"
        class="inline-flex items-center gap-1 border-0 bg-transparent p-0 text-[12px] text-[#dcecff] cursor-pointer disabled:opacity-40"
        disabled={searching || !query.trim()}
        aria-label="Search memories"
      >
        <MaterialIcon name={searching ? "progress_activity" : "arrow_upward"} size={15} />
        Search
      </button>
    </div>
  </form>
</div>
