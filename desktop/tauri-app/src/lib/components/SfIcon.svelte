<script lang="ts">
  /** Lightweight SF Symbol stand-ins (SVG). Names mirror common SF Symbol names. */
  let {
    name,
    size = 18,
    class: className = "",
  }: {
    name: string;
    size?: number;
    class?: string;
  } = $props();
</script>

<svg
  class={className}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.75"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === "mic.fill" || name === "mic"}
    <path d="M12 2a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" fill="currentColor" stroke="none" />
    <path d="M19 11a7 7 0 0 1-14 0" />
    <path d="M12 18v4" />
    <path d="M8 22h8" />
  {:else if name === "display" || name === "rectangle.inset.filled"}
    <rect x="3" y="4" width="18" height="12" rx="2" />
    <path d="M8 20h8" />
    <path d="M12 16v4" />
  {:else if name === "accessibility" || name === "figure.stand"}
    <circle cx="12" cy="5" r="2" fill="currentColor" stroke="none" />
    <path d="M6 10h12" />
    <path d="M12 10v5" />
    <path d="M9 22l3-7 3 7" />
  {:else if name === "folder.fill" || name === "folder"}
    <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />
  {:else if name === "checkmark" || name === "checkmark.circle.fill"}
    <circle cx="12" cy="12" r="9" />
    <path d="m8 12 2.5 2.5L16 9" />
  {:else if name === "xmark" || name === "forward"}
    {#if name === "xmark"}
      <path d="m7 7 10 10" />
      <path d="m17 7-10 10" />
    {:else}
      <path d="M5 12h12" />
      <path d="m13 6 6 6-6 6" />
    {/if}
  {:else if name === "chevron.right"}
    <path d="m9 6 6 6-6 6" />
  {:else if name === "chevron.down"}
    <path d="m6 9 6 6 6-6" />
  {:else if name === "arrow.right.circle" || name === "return"}
    <path d="M4 12h12" />
    <path d="m12 6 6 6-6 6" />
  {:else if name === "key.fill" || name === "key"}
    <circle cx="8" cy="15" r="3" />
    <path d="M10.5 13.5 20 4" />
    <path d="M16 5h3v3" />
  {:else if name === "person.crop.circle"}
    <circle cx="12" cy="9" r="3" />
    <path d="M5 20a7 7 0 0 1 14 0" />
    <circle cx="12" cy="12" r="9" />
  {:else if name === "globe"}
    <circle cx="12" cy="12" r="9" />
    <path d="M3 12h18" />
    <path d="M12 3a14 14 0 0 1 0 18" />
    <path d="M12 3a14 14 0 0 0 0 18" />
  {:else if name === "sparkles"}
    <path d="M12 3v4" />
    <path d="M12 17v4" />
    <path d="M3 12h4" />
    <path d="M17 12h4" />
    <path d="m6 6 2.5 2.5" />
    <path d="m15.5 15.5 2.5 2.5" />
    <path d="m18 6-2.5 2.5" />
    <path d="m8.5 15.5-2.5 2.5" />
  {:else if name === "link"}
    <path d="M10 13a5 5 0 0 0 7.07 0l1.41-1.41a5 5 0 0 0-7.07-7.07L10 5.93" />
    <path d="M14 11a5 5 0 0 0-7.07 0L5.5 12.43a5 5 0 0 0 7.07 7.07L14 18.07" />
  {:else if name === "doc.on.doc" || name === "square.on.square"}
    <rect x="8" y="8" width="12" height="12" rx="2" />
    <path d="M4 16V6a2 2 0 0 1 2-2h10" />
  {:else if name === "arrow.up.doc" || name === "externaldrive"}
    <path d="M12 16V7" />
    <path d="m8 10 4-4 4 4" />
    <path d="M5 19h14" />
  {:else if name === "hand.raised.fill" || name === "hand.raised"}
    <path d="M8 11V6a1.5 1.5 0 0 1 3 0v4" />
    <path d="M11 10V4.5a1.5 1.5 0 0 1 3 0V10" />
    <path d="M14 10V5.5a1.5 1.5 0 0 1 3 0V12" />
    <path d="M5 11v1a7 7 0 0 0 14 0v-2" />
    <path d="M5 11V8.5a1.5 1.5 0 0 1 3 0V11" />
  {:else if name === "magnifyingglass"}
    <circle cx="11" cy="11" r="6" />
    <path d="m16 16 4 4" />
  {:else}
    <circle cx="12" cy="12" r="8" />
  {/if}
</svg>
