<!-- The running turn's steps as a path through space (Lunagraph "Flashboard · 3D v2",
     frame 3), in the same dark panel as the routing view: each step a bead on a track that
     comes toward you, a hand-off branching up to its worker. Drawn with WebGL on the GPU;
     it moves only while a step runs and is the settled frame under reduced motion. Without
     WebGL it is left out: the step counts beside it say what it shows. -->
<script lang="ts">
  import { stepLabel, type StepRow } from "../../chat/steps";
  import { placeTags, type Placed } from "../../gl/night";
  import { webglAvailable } from "../../gl/renderer";
  import { openStage, type Stage } from "../../gl/stage";
  import { PATH_TARGET, PATH_VIEW, stepPath } from "../../gl/steppath";
  import { place } from "./place";

  interface Props {
    rows: readonly StepRow[];
  }

  const { rows }: Props = $props();

  const LABEL_HEIGHT = 14;
  const CHAR_WIDTH = 6.4;
  /** Labels longer than this are cut with an ellipsis. */
  const MAX_CHARS = 18;

  let canvas = $state<HTMLCanvasElement | null>(null);
  let scene = $state<HTMLDivElement | null>(null);
  let drawn = $state(webglAvailable());
  let labels = $state<Placed[]>([]);
  let stage: Stage | null = null;

  const rowOf = (key: string): StepRow | undefined =>
    rows[Number(key.replace("step-", ""))];
  const textOf = (key: string): string => {
    const row = rowOf(key);
    return row === undefined ? "" : stepLabel(row);
  };

  $effect(() => {
    const node = canvas;
    const panel = scene;
    if (node === null || panel === null) return;
    const opened = openStage(node, panel, {
      orbit: { ...PATH_VIEW },
      target: PATH_TARGET,
      draggable: false,
      busy: () => rows.some((r) => r.state === "running"),
      draw: (m) => {
        const built = stepPath(rows, m.palette, m.view, m.motion);
        labels = placeTags(
          built.tags,
          m.view,
          m.width,
          m.height,
          (key) => Math.min(MAX_CHARS, textOf(key).length) * CHAR_WIDTH,
          LABEL_HEIGHT,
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

  /** Asks for a frame when the steps change. */
  function redraw(_rows: readonly StepRow[]): void {
    stage?.request();
  }

  $effect(() => {
    redraw(rows);
  });
</script>

{#if drawn && rows.length > 0}
  <div
    class="path"
    data-theme-scope="dark"
    bind:this={scene}
    aria-hidden="true"
  >
    <canvas bind:this={canvas}></canvas>
    {#each labels as label (label.key)}
      {@const row = rowOf(label.key)}
      <span
        class="tag"
        class:below={label.below}
        class:code={row?.kind === "command" || row?.kind === "edit"}
        data-state={row?.state}
        use:place={label}>{textOf(label.key)}</span
      >
    {/each}
  </div>
{/if}

<style>
  .path {
    position: relative;
    height: calc(var(--space-12) * 3.6);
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
  }
  .tag {
    position: absolute;
    translate: -50% -100%;
    max-width: calc(var(--space-12) * 2.2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
    color: var(--color-muted);
    /* A halo of the panel's own ground keeps a label readable where it crosses a bead. */
    text-shadow:
      0 0 var(--space-1) var(--color-desk),
      0 0 var(--space-1) var(--color-desk);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  .tag.below {
    translate: -50% 0;
  }
  .tag.code {
    font-family: var(--font-mono);
  }
  .tag[data-state="running"] {
    color: var(--color-ink);
    font-weight: var(--text-sm-weight-strong);
  }
  .tag[data-state="failed"] {
    color: var(--color-alert);
  }
</style>
