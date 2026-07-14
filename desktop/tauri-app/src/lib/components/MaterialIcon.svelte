<script lang="ts">
  /** Material Symbols Outlined via Google Fonts ligatures. */
  let {
    name,
    size = 20,
    fill = false,
    class: className = "",
  }: {
    name: string;
    size?: number;
    fill?: boolean;
    class?: string;
  } = $props();
</script>

<span
  class={`material-symbols-outlined ${className}`}
  class:fill
  style={`font-size:${size}px;width:${size}px;height:${size}px;`}
  aria-hidden="true">{name}</span
>

<style>
  .material-symbols-outlined {
    font-family: "Material Symbols Outlined", sans-serif;
    font-weight: normal;
    font-style: normal;
    line-height: 1;
    letter-spacing: normal;
    text-transform: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    white-space: nowrap;
    word-wrap: normal;
    direction: ltr;
    -webkit-font-smoothing: antialiased;
    font-variation-settings:
      "FILL" 0,
      "wght" 400,
      "GRAD" 0,
      "opsz" 24;
    user-select: none;
    flex: 0 0 auto;
  }
  .material-symbols-outlined.fill {
    font-variation-settings:
      "FILL" 1,
      "wght" 400,
      "GRAD" 0,
      "opsz" 24;
  }
</style>
