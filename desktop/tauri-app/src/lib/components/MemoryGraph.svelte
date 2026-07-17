<script lang="ts">
  import type { MemoryEdge, MemoryNode } from "$lib/tauri";
  import { fitKnowledgeGraph, hasMeaningfulMemoryGraph, renderedKnowledgeGraph } from "$lib/knowledge-graph";

  let {
    nodes,
    edges,
    compact = false,
    bare = false,
    path = "",
    fullscreen = false,
    focusedNodeId = null,
    onGraphReady = () => {},
  }: {
    nodes: MemoryNode[];
    edges: MemoryEdge[];
    compact?: boolean;
    bare?: boolean;
    path?: string;
    fullscreen?: boolean;
    focusedNodeId?: string | null;
    onGraphReady?: (api: { focusNode: (nodeId: string) => void; resetView: () => void }) => void;
  } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let ctx = $state<CanvasRenderingContext2D | null>(null);

  type SimNode = {
    id: string;
    label: string;
    type: string;
    x: number;
    y: number;
    vx: number;
    vy: number;
    fx: number;
    fy: number;
    pinned: boolean;
  };

  let simNodes: SimNode[] = [];
  let simEdges: { source: number; target: number }[] = [];
  let hoveredId: string | null = $state(null);
  let draggedIdx = $state(-1);
  let isPanning = $state(false);
  let panStartX = $state(0);
  let panStartY = $state(0);
  let offsetX = $state(0);
  let offsetY = $state(0);
  let scale = $state(1);
  let rafId = 0;
  let running = false;
  let energy = 0;
  let canvasW = 800;
  let canvasH = 600;
  let dpr = 1;
  let autoFit = true;
  let zoomAnim: { fromScale: number; toScale: number; fromX: number; toX: number; fromY: number; toY: number; start: number; duration: number } | null = null;

  const renderedGraph = $derived(renderedKnowledgeGraph(nodes, edges));
  const renderedNodes = $derived(renderedGraph[0]);
  const renderedEdges = $derived(renderedGraph[1]);

  const RADIUS = $derived(compact ? 10 : 16);
  const REPULSION = 12000;
  const ATTRACTION = 0.004;
  const DAMPING = 0.92;
  const CENTER = 0.005;
  const REST_DISTANCE = 140;
  const ENERGY_THRESHOLD = 0.5;

  function colorFor(t: string): string {
    const c: Record<string, string> = {
      user: "#e8e6e3", agent: "#7dd3fc", concept: "#b5b3ad",
      technology: "#b5b3ad", project: "#4ade80", memory: "#febc2e",
      feature: "#67e8f9", email: "#f472b6", task: "#b5b3ad",
      conversation: "#fb923c", document: "#a78bfa",
    };
    return c[t] || "#888";
  }

  function initSim() {
    const nodeMap = new Map<string, number>();
    const cx = canvasW / 2;
    const cy = canvasH / 2;
    simNodes = renderedNodes.map((n, i) => {
      nodeMap.set(n.id, i);
      const angle = (2 * Math.PI * i) / Math.max(renderedNodes.length, 1);
      const r = Math.min(Math.min(canvasW, canvasH) * 0.3, 40 + renderedNodes.length * 6);
      return {
        id: n.id, label: n.label, type: n.node_type,
        x: cx + r * Math.cos(angle) + (Math.random() - 0.5) * 20,
        y: cy + r * Math.sin(angle) + (Math.random() - 0.5) * 20,
        vx: 0, vy: 0, fx: 0, fy: 0, pinned: false,
      };
    });
    simEdges = renderedEdges
      .map(e => ({ source: nodeMap.get(e.source), target: nodeMap.get(e.target) }))
      .filter(e => e.source !== undefined && e.target !== undefined) as { source: number; target: number }[];
    energy = 100;
    fitGraph();
    start();
  }

  function fitGraph() {
    const fitted = fitKnowledgeGraph(simNodes, canvasW, canvasH, RADIUS);
    scale = fitted.scale;
    offsetX = fitted.offsetX;
    offsetY = fitted.offsetY;
  }

  function simulate() {
    if (!simNodes.length) return;
    const n = simNodes.length;
    const cx = canvasW / 2;
    const cy = canvasH / 2;

    for (let i = 0; i < n; i++) {
      simNodes[i].fx = 0;
      simNodes[i].fy = 0;
    }

    // Centering force — pull toward canvas center
    let gcx = 0, gcy = 0;
    for (let i = 0; i < n; i++) { gcx += simNodes[i].x; gcy += simNodes[i].y; }
    gcx /= n; gcy /= n;
    for (let i = 0; i < n; i++) {
      simNodes[i].fx += (cx - gcx) * CENTER;
      simNodes[i].fy += (cy - gcy) * CENTER;
    }

    // Repulsion — O(n²) but fine for <500 nodes
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const dx = simNodes[j].x - simNodes[i].x;
        const dy = simNodes[j].y - simNodes[i].y;
        let dist2 = dx * dx + dy * dy;
        if (dist2 < 1) dist2 = 1;
        const dist = Math.sqrt(dist2);
        const force = REPULSION / dist2;
        const fx = (dx / dist) * force;
        const fy = (dy / dist) * force;
        simNodes[i].fx -= fx;
        simNodes[i].fy -= fy;
        simNodes[j].fx += fx;
        simNodes[j].fy += fy;
      }
    }

    // Attraction along edges — spring force
    for (const e of simEdges) {
      const dx = simNodes[e.target].x - simNodes[e.source].x;
      const dy = simNodes[e.target].y - simNodes[e.source].y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 1;
      const displacement = dist - REST_DISTANCE;
      const force = ATTRACTION * displacement;
      const fx = (dx / dist) * force;
      const fy = (dy / dist) * force;
      simNodes[e.source].fx += fx;
      simNodes[e.source].fy += fy;
      simNodes[e.target].fx -= fx;
      simNodes[e.target].fy -= fy;
    }

    // Integrate — velocity Verlet style
    let totalEnergy = 0;
    for (let i = 0; i < n; i++) {
      if (simNodes[i].pinned) {
        simNodes[i].vx = 0;
        simNodes[i].vy = 0;
        continue;
      }
      simNodes[i].vx = (simNodes[i].vx + simNodes[i].fx) * DAMPING;
      simNodes[i].vy = (simNodes[i].vy + simNodes[i].fy) * DAMPING;
      // Clamp velocity to prevent explosions
      const speed = Math.sqrt(simNodes[i].vx ** 2 + simNodes[i].vy ** 2);
      if (speed > 30) {
        simNodes[i].vx = (simNodes[i].vx / speed) * 30;
        simNodes[i].vy = (simNodes[i].vy / speed) * 30;
      }
      simNodes[i].x += simNodes[i].vx;
      simNodes[i].y += simNodes[i].vy;
      totalEnergy += speed;
    }

    energy = totalEnergy;
    if (autoFit) fitGraph();
    if (energy < ENERGY_THRESHOLD && draggedIdx < 0) {
      stop();
    }
  }

  function draw() {
    if (!ctx || !canvas) return;
    ctx.clearRect(0, 0, canvas.width / dpr, canvas.height / dpr);
    ctx.save();
    ctx.translate(offsetX, offsetY);
    ctx.scale(scale, scale);

    // Edges
    for (const e of simEdges) {
      const src = simNodes[e.source];
      const tgt = simNodes[e.target];
      if (!src || !tgt) continue;
      const isHovered = hoveredId === src.id || hoveredId === tgt.id;
      ctx.beginPath();
      ctx.moveTo(src.x, src.y);
      ctx.lineTo(tgt.x, tgt.y);
      ctx.strokeStyle = isHovered ? "rgba(255,255,255,0.45)" : "rgba(255,255,255,0.1)";
      ctx.lineWidth = isHovered ? 2 : 1;
      ctx.stroke();
    }

    // Nodes
    for (const sn of simNodes) {
      const isHovered = hoveredId === sn.id;
      const isFocused = focusedNodeId === sn.id;
      const r = isHovered ? RADIUS * 1.3 : isFocused ? RADIUS * 1.5 : RADIUS;

      if (isHovered) {
        ctx.beginPath();
        ctx.arc(sn.x, sn.y, r + 8, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(255,255,255,0.06)";
        ctx.fill();
      }

      if (isFocused) {
        ctx.beginPath();
        ctx.arc(sn.x, sn.y, r + 12, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(124, 58, 237, 0.3)";
        ctx.fill();
      }

      ctx.beginPath();
      ctx.arc(sn.x, sn.y, r, 0, Math.PI * 2);
      ctx.fillStyle = colorFor(sn.type);
      ctx.fill();
      if (isHovered) {
        ctx.strokeStyle = "rgba(255,255,255,0.5)";
        ctx.lineWidth = 2;
        ctx.stroke();
      }
      if (isFocused) {
        ctx.strokeStyle = "rgba(124, 58, 237, 0.6)";
        ctx.lineWidth = 2;
        ctx.stroke();
      }

      if (!compact || isHovered || isFocused) {
        const label = sn.label.length > 20 ? sn.label.slice(0, 19) + "…" : sn.label;
        ctx.fillStyle = isHovered ? "rgba(255,255,255,0.95)" : "rgba(255,255,255,0.55)";
        ctx.font = "11px -apple-system, system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(label, sn.x, sn.y + r + 14);
      }
    }

    ctx.restore();
  }

  function loop() {
    if (!running) return;
    if (zoomAnim) {
      const elapsed = performance.now() - zoomAnim.start;
      const t = Math.min(1, elapsed / zoomAnim.duration);
      const eased = 1 - Math.pow(1 - t, 3);
      scale = zoomAnim.fromScale + (zoomAnim.toScale - zoomAnim.fromScale) * eased;
      offsetX = zoomAnim.fromX + (zoomAnim.toX - zoomAnim.fromX) * eased;
      offsetY = zoomAnim.fromY + (zoomAnim.toY - zoomAnim.fromY) * eased;
      if (t >= 1) zoomAnim = null;
      draw();
    } else {
      simulate();
      draw();
    }
    rafId = requestAnimationFrame(loop);
  }

  function start() {
    if (running) return;
    running = true;
    rafId = requestAnimationFrame(loop);
  }

  function stop() {
    running = false;
    if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
  }

  function hitTest(mx: number, my: number): number {
    const x = (mx - offsetX) / scale;
    const y = (my - offsetY) / scale;
    for (let i = simNodes.length - 1; i >= 0; i--) {
      const dx = simNodes[i].x - x;
      const dy = simNodes[i].y - y;
      if (dx * dx + dy * dy < (RADIUS + 6) ** 2) return i;
    }
    return -1;
  }

  function onPointerDown(e: PointerEvent) {
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    const idx = hitTest(mx, my);
    if (idx >= 0) {
      autoFit = false;
      draggedIdx = idx;
      simNodes[idx].pinned = true;
      simNodes[idx].vx = 0;
      simNodes[idx].vy = 0;
      canvas.style.cursor = "grabbing";
      canvas.setPointerCapture(e.pointerId);
      energy = 100;
      start();
    } else {
      autoFit = false;
      isPanning = true;
      panStartX = mx - offsetX;
      panStartY = my - offsetY;
      canvas.style.cursor = "grabbing";
      canvas.setPointerCapture(e.pointerId);
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;

    if (draggedIdx >= 0) {
      const x = (mx - offsetX) / scale;
      const y = (my - offsetY) / scale;
      simNodes[draggedIdx].x = x;
      simNodes[draggedIdx].y = y;
      return;
    }

    if (isPanning) {
      offsetX = mx - panStartX;
      offsetY = my - panStartY;
      if (!running) draw();
      return;
    }

    const idx = hitTest(mx, my);
    const newHovered = idx >= 0 ? simNodes[idx]?.id || null : null;
    if (newHovered !== hoveredId) {
      hoveredId = newHovered;
      canvas.style.cursor = idx >= 0 ? "pointer" : "";
      if (!running) draw();
    }
  }

  function onPointerUp(e: PointerEvent) {
    releaseDrag(e.pointerId);
  }

  function releaseDrag(pointerId?: number) {
    if (draggedIdx >= 0) {
      simNodes[draggedIdx].pinned = false;
      draggedIdx = -1;
    }
    isPanning = false;
    if (canvas) canvas.style.cursor = "";
    if (pointerId !== undefined && canvas?.hasPointerCapture?.(pointerId)) canvas.releasePointerCapture(pointerId);
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const delta = e.deltaY > 0 ? 0.9 : 1.1;
    autoFit = false;
    const newScale = Math.max(0.2, Math.min(5, scale * delta));
    if (canvas) {
      const rect = canvas.getBoundingClientRect();
      const mx = e.clientX - rect.left;
      const my = e.clientY - rect.top;
      const wx = (mx - offsetX) / scale;
      const wy = (my - offsetY) / scale;
      scale = newScale;
      offsetX = mx - wx * scale;
      offsetY = my - wy * scale;
    } else {
      scale = newScale;
    }
    if (!running) draw();
  }

  function onResize() {
    if (!canvas) return;
    const parent = canvas.parentElement;
    if (!parent) return;
    dpr = window.devicePixelRatio || 1;
    const w = parent.clientWidth;
    const h = parent.clientHeight;
    const pw = Math.floor(w * dpr);
    const ph = Math.floor(h * dpr);
    if (canvas.width === pw && canvas.height === ph) return;
    canvas.width = pw;
    canvas.height = ph;
    canvas.style.width = `${w}px`;
    canvas.style.height = `${h}px`;
    canvasW = w;
    canvasH = h;
    ctx = canvas.getContext("2d");
    if (ctx) {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      if (autoFit) fitGraph();
      draw();
    }
  }

  function zoomToNode(nodeId: string) {
    const sn = simNodes.find((n) => n.id === nodeId);
    if (!sn) return;
    autoFit = false;
    const toScale = 2.5;
    const toX = canvasW / 2 - sn.x * toScale;
    const toY = canvasH / 2 - sn.y * toScale;
    zoomAnim = {
      fromScale: scale,
      toScale,
      fromX: offsetX,
      toX,
      fromY: offsetY,
      toY,
      start: performance.now(),
      duration: 600,
    };
    start();
  }

  function resetView() {
    autoFit = true;
    fitGraph();
    draw();
  }

  $effect(() => {
    if (canvas && renderedNodes.length) {
      initSim();
      onGraphReady({ focusNode: zoomToNode, resetView });
    }
    return () => stop();
  });

  $effect(() => {
    if (canvas) {
      onResize();
      const ro = new ResizeObserver(onResize);
      ro.observe(canvas.parentElement!);
      return () => { ro.disconnect(); stop(); };
    }
  });
</script>

<div class={fullscreen ? "absolute inset-0 overflow-hidden" : `flex min-h-0 flex-col ${compact ? "max-h-full" : "h-full"}`}>
  {#if fullscreen}
    <canvas
      bind:this={canvas}
      aria-label="Force-directed memory graph"
      class="absolute inset-0 block touch-none"
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={(event) => releaseDrag(event.pointerId)}
      onlostpointercapture={() => releaseDrag()}
      onwheel={onWheel}
    ></canvas>
  {:else}
  {#if !bare}
    <div class="mb-1.5 flex shrink-0 items-baseline justify-between">
      <h3 class="m-0 text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--text-soft)]">Memory graph</h3>
      <span class="text-[11px] text-[var(--text-muted)]">{renderedNodes.length}{nodes.length > renderedNodes.length ? ` of ${nodes.length}` : ""} nodes · {renderedEdges.length} edges</span>
    </div>
    {#if path && !compact}
      <div class="mb-1.5 shrink-0 overflow-hidden text-ellipsis whitespace-nowrap font-[var(--mono)] text-[10px] text-[var(--text-muted)]" title={path}>{path}</div>
    {/if}
  {/if}
  {#if !hasMeaningfulMemoryGraph(nodes)}
    {#if !bare}
      <div class="rounded-[var(--radius)] border border-dashed border-[var(--border-subtle)] p-6 text-center text-[13px] text-[var(--text-muted)]">Your graph will appear after Omi has saved memories from chats, scans, or imports.</div>
    {:else}
      <div class="relative flex min-h-[280px] flex-1 items-center justify-center overflow-hidden">
        <canvas
          bind:this={canvas}
          aria-label="Force-directed memory graph"
          class="block touch-none"
          onpointerdown={onPointerDown}
          onpointermove={onPointerMove}
          onpointerup={onPointerUp}
          onpointercancel={(event) => releaseDrag(event.pointerId)}
          onlostpointercapture={() => releaseDrag()}
          onwheel={onWheel}
        ></canvas>
        {#if renderedNodes.length}
          <button class="absolute right-2 top-2 border border-[var(--border-subtle)] bg-[var(--bg)] px-2 py-1 text-[10px] text-[var(--text-muted)] hover:text-[var(--text)]" type="button" onclick={resetView}>Fit graph</button>
        {/if}
      </div>
    {/if}
  {:else}
    <div class={`relative min-h-[280px] flex-1 overflow-hidden ${bare ? "" : "rounded-[var(--radius)] border border-[var(--border-subtle)] bg-[var(--bg)]"}`}>
      <canvas
        bind:this={canvas}
        aria-label="Force-directed memory graph"
        class="block touch-none"
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={(event) => releaseDrag(event.pointerId)}
        onlostpointercapture={() => releaseDrag()}
        onwheel={onWheel}
      ></canvas>
      <button class="absolute right-2 top-2 border border-[var(--border-subtle)] bg-[var(--bg)] px-2 py-1 text-[10px] text-[var(--text-muted)] hover:text-[var(--text)]" type="button" onclick={resetView}>Fit graph</button>
    </div>
  {/if}
  {#if compact && nodes.length}
    <ul class="mt-2 flex max-h-[140px] shrink-0 list-none flex-col gap-1 overflow-auto p-0">
      {#each nodes.slice(0, 10) as n (n.id)}
        <li class="flex min-w-0 items-center gap-1.5 overflow-hidden text-ellipsis whitespace-nowrap text-[11px] text-[var(--text-soft)]"><span class="h-1.5 w-1.5 shrink-0 rounded-full" style={`background:${colorFor(n.node_type)}`}></span>{n.label}</li>
      {/each}
      {#if nodes.length > 10}
        <li class="text-[11px] text-[var(--text-muted)]">+{nodes.length - 10} more</li>
      {/if}
    </ul>
  {/if}
  {/if}
</div>
