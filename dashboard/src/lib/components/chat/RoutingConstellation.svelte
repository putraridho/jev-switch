<!-- The routing constellation, an instrument set into the rail in the waffle's language.
     Providers float in a ring around you as globes of 100 dots, the filled dots the plan
     used (accent past the 80% mark, as on Usage), each in a swarm of dust denser the more
     it is used; each recent turn is a sheaf of dotted strands to the provider it routed to,
     in a deep field of dust; while a turn runs an accent stream pours into the provider
     answering. On a dark desk the light adds up. While an orchestrated turn hands work to
     workers, the panel turns to the planner: the planning provider a globe in the middle and
     each worker a cluster on an orbit around it. Drawn with WebGL on the GPU.

     Globes spring in once, their dots fill and the newest arc draws itself on; a drag turns the scene and
     settles with inertia. Otherwise it draws only when something changes, and moves only
     while a turn runs; under reduced motion it is the settled frame. Without WebGL the
     canvas is left out and the line under it says the same thing in words. -->
<script lang="ts">
  import { providerName } from "../../copy";
  import { percent } from "../../format";
  import {
    FACING,
    YOU_ANCHOR,
    constellation,
    routeCounts,
    routingSummary,
    type Star,
  } from "../../gl/constellation";
  import { project } from "../../gl/math";
  import { placeTags, type Placed } from "../../gl/night";
  import {
    DRIFT,
    ORCHESTRA_TARGET,
    ORCHESTRA_VIEW,
    orchestra,
    orchestraSummary,
    type Worker,
    type WorkerState,
  } from "../../gl/orchestra";
  import { webglAvailable } from "../../gl/renderer";
  import { openStage, type Stage } from "../../gl/stage";
  import type { ProviderKey } from "../../ipc/bindings/ProviderKey";
  import { place, type Point } from "./place";

  interface Props {
    stars: readonly Star[];
    /** The providers recent turns routed to, oldest first. */
    routes: readonly ProviderKey[];
    /** The provider answering the turn in flight. */
    live: ProviderKey | null;
    /** The workers the turn in flight handed work to, in the order spawned. */
    workers?: readonly Worker[];
  }

  const { stars, routes, live, workers = [] }: Props = $props();

  /** A label's line height and the width of one of its characters, roughly, in px. */
  const LABEL_HEIGHT = 16;
  const CHAR_WIDTH = 6.4;
  const WORKER_WORD: Record<WorkerState, string> = {
    running: "working",
    done: "done",
    failed: "failed",
  };

  let canvas = $state<HTMLCanvasElement | null>(null);
  let scene = $state<HTMLDivElement | null>(null);
  let drawn = $state(webglAvailable());
  let labels = $state<Placed[]>([]);
  let you = $state<Point | null>(null);
  let stage: Stage | null = null;

  /** Planning: a turn is running and has handed work to workers. */
  const planning = $derived(live !== null && workers.length > 0);
  const running = $derived(workers.filter((w) => w.state === "running").length);
  const counts = $derived(routeCounts(routes));
  const summary = $derived(
    planning && live !== null
      ? orchestraSummary(providerName[live], workers)
      : routingSummary(routes, live),
  );
  const starOf = (key: string): Star | undefined =>
    stars.find((s) => s.provider === key);
  const workerOf = (key: string): Worker | undefined =>
    workers[Number(key.replace("worker-", ""))];
  /** What a provider's label says after the name: the plan used, or not set up. */
  function tagDetail(key: string): string {
    const star = starOf(key);
    if (star?.ready === false) return "not set up";
    return star?.usedBp == null ? "" : percent(star.usedBp);
  }
  /** A label's text, to estimate its width. */
  function tagText(key: string): string {
    if (key === "planner") return "planner";
    if (key === "you") return "you";
    const worker = workerOf(key);
    if (worker !== undefined) return worker.brief.slice(0, 18);
    const star = starOf(key);
    return star === undefined
      ? key
      : `${providerName[star.provider]} ${tagDetail(key)}`;
  }

  // One stage per mode: the ring, or the planner and its workers.
  $effect(() => {
    const node = canvas;
    const panel = scene;
    if (node === null || panel === null) return;
    const orchestrated = planning;
    const opened = openStage(node, panel, {
      orbit: orchestrated
        ? { ...ORCHESTRA_VIEW }
        : { yaw: FACING, pitch: 0.62, distance: 26 },
      target: orchestrated ? ORCHESTRA_TARGET : [0, 1.3, 0],
      draggable: true,
      busy: () => live !== null,
      draw: (m) => {
        const built = orchestrated
          ? orchestra(
              workers,
              m.palette,
              m.view,
              m.motion,
              running > 0 ? m.moving * DRIFT : 0,
            )
          : constellation(
              stars,
              routes,
              live,
              m.palette,
              m.view,
              m.motion,
              m.moving,
            );
        labels = placeTags(
          built.tags,
          m.view,
          m.width,
          m.height,
          (key) => tagText(key).length * CHAR_WIDTH,
          LABEL_HEIGHT,
        ).filter((l) => l.key !== "you");
        const youTag = built.tags.find((t) => t.key === "you");
        you = project(
          m.view.matrix,
          youTag?.at ?? YOU_ANCHOR,
          m.width,
          m.height,
        );
        return built.picture;
      },
    });
    if (opened === null) {
      drawn = false;
      return;
    }
    stage = opened;
    return () => {
      stage = null;
      opened.close();
    };
  });

  /** Asks for a frame; its arguments are what the frame depends on, so an effect that
   * calls it runs again when any of them changes. */
  function redraw(
    _stars: readonly Star[],
    _routes: readonly ProviderKey[],
    _live: ProviderKey | null,
    _workers: readonly Worker[],
  ): void {
    stage?.request();
  }

  // A new turn, a change of plan usage, a turn starting or ending, a worker's progress.
  $effect(() => {
    redraw(stars, routes, live, workers);
  });
</script>

<section class="routing" aria-labelledby="routing-title">
  <div class="label-row">
    <h2 class="label" id="routing-title">
      Routing{#if planning}<span class="mode"> · planning</span>{/if}
    </h2>
    {#if planning && running > 0}
      <span class="live">
        <span aria-hidden="true">●</span>
        {running}
        {running === 1 ? "worker" : "workers"} running
      </span>
    {:else if live !== null}
      <span class="live">
        <span aria-hidden="true">●</span>
        {providerName[live]} answering
      </span>
    {:else if drawn}
      <span class="hint">Drag to turn</span>
    {/if}
  </div>
  {#if drawn}
    <div class="scene" bind:this={scene}>
      <canvas bind:this={canvas} aria-hidden="true"></canvas>
      {#each labels as label (label.key)}
        {#if label.key === "planner" && live !== null}
          <span class="tag below planner" aria-hidden="true" use:place={label}>
            <span class="role">planner</span>{providerName[live]}
          </span>
        {:else if label.key.startsWith("worker-")}
          {@const worker = workerOf(label.key)}
          <span
            class="tag worker"
            class:below={label.below}
            data-state={worker?.state}
            aria-hidden="true"
            use:place={label}
          >
            <span class="brief">{worker?.brief}</span><span class="pct">
              {worker === undefined ? "" : WORKER_WORD[worker.state]}
            </span>
          </span>
        {:else}
          {@const star = starOf(label.key)}
          <span
            class="tag"
            class:off={star?.ready === false}
            class:alert={star?.raised === true}
            class:below={label.below}
            aria-hidden="true"
            use:place={label}
          >
            {star === undefined ? "" : providerName[star.provider]}
            <span class="pct">{tagDetail(label.key)}</span>
          </span>
        {/if}
      {/each}
      {#if you}
        <span class="tag you" aria-hidden="true" use:place={you}>you</span>
      {/if}
    </div>
  {/if}
  <p class="counts">
    <span class="visually-hidden">{summary}</span>
    <span aria-hidden="true">
      {#if planning}{workers.length}
        {workers.length === 1
          ? "worker"
          : "workers"}{#each ["running", "done", "failed"] as const as state (state)}{@const n =
            workers.filter((w) => w.state === state).length}{#if n > 0}
            · {n} {state}{/if}{/each}{:else if counts.length === 0}No turns yet{:else}Last
        {routes.length}
        {routes.length === 1 ? "turn" : "turns"}: {counts
          .map((c) => `${providerName[c.provider]} ${String(c.count)}`)
          .join(" · ")}{/if}
    </span>
  </p>
</section>

<style>
  .routing {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .label-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .label {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .hint {
    color: var(--color-muted);
    font-size: var(--text-micro);
  }
  .live {
    color: var(--color-alert);
    font-size: var(--text-micro);
  }
  /* An instrument set into the rail, on the desk tone of the theme in use. */
  .scene {
    position: relative;
    height: calc(var(--space-12) * 5.2);
    margin-inline: calc(var(--space-2) * -1);
    overflow: hidden;
    background: var(--color-desk);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-panel);
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
  }
  canvas:active {
    cursor: grabbing;
  }
  .tag {
    position: absolute;
    translate: -50% -100%;
    pointer-events: none;
    white-space: nowrap;
    color: var(--color-ink);
    font-size: var(--text-micro);
    font-weight: var(--text-sm-weight-strong);
    line-height: var(--text-micro-line);
  }
  .tag.alert {
    color: var(--color-alert);
  }
  .tag.below,
  .tag.you {
    translate: -50% 0;
  }
  .tag.off,
  .tag.you {
    color: var(--color-muted);
  }
  .tag.you {
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .pct {
    font-family: var(--font-mono);
    font-weight: var(--text-md-weight);
    color: var(--color-muted);
  }
  /* A provider's plan used reads like Usage's big number: Instrument Serif. */
  .tag:not(.worker, .off) .pct {
    font-family: var(--font-serif);
    font-size: var(--text-md-plus);
    line-height: var(--line-1);
    color: inherit;
  }
  .mode {
    color: var(--color-muted);
  }
  .planner,
  .worker {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .role {
    color: var(--color-alert);
    font-size: var(--text-micro);
    font-weight: var(--text-md-weight);
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
  .brief {
    max-width: calc(var(--space-12) * 2);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .worker[data-state="done"] .brief {
    color: var(--color-muted);
  }
  .worker[data-state="done"] .pct {
    color: var(--color-added);
  }
  .worker[data-state="failed"] .pct {
    color: var(--color-alert);
  }
  .tag.alert .pct {
    color: var(--color-alert);
  }
  .tag.off .pct {
    font-family: inherit;
    font-style: italic;
  }
  .counts {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    canvas {
      cursor: default;
    }
  }
</style>
