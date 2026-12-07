<!-- One attachment as a chip (C1 attachments, ChatFluid Chip): a picture's preview or a
     type tag, the name in mono and a second line (size, "84 lines", "Reading · 2.4 MB", or
     what's wrong). In the composer it ends with ×. -->
<script lang="ts">
  import type { Action } from "svelte/action";

  interface Props {
    name: string;
    meta: string;
    /** The type tag ("CSS", "PDF", "¶" for pasted text) when there's no preview. */
    tag: string;
    status?: "ready" | "reading" | "refused";
    /** A picture's preview, drawn on a canvas. */
    preview?: ImageBitmap | null;
    /** The larger picture of a sent message. */
    large?: boolean;
    onremove?: (() => void) | undefined;
  }

  const {
    name,
    meta,
    tag,
    status = "ready",
    preview = null,
    large = false,
    onremove,
  }: Props = $props();

  /** Draws `bitmap` to fill the canvas (cropped to cover), sharp at the screen's density. */
  const draw: Action<HTMLCanvasElement, ImageBitmap> = (canvas, bitmap) => {
    function paint(image: ImageBitmap): void {
      const ratio = window.devicePixelRatio || 1;
      const w = Math.round(canvas.clientWidth * ratio);
      const h = Math.round(canvas.clientHeight * ratio);
      if (w === 0 || h === 0) return;
      canvas.width = w;
      canvas.height = h;
      const scale = Math.max(w / image.width, h / image.height);
      const sw = w / scale;
      const sh = h / scale;
      canvas
        .getContext("2d")
        ?.drawImage(
          image,
          (image.width - sw) / 2,
          (image.height - sh) / 2,
          sw,
          sh,
          0,
          0,
          w,
          h,
        );
    }
    paint(bitmap);
    return { update: paint };
  };
</script>

{#if large && preview}
  <figure class="sent-image">
    <canvas class="sent-canvas" use:draw={preview} aria-hidden="true"></canvas>
    <figcaption>{name} · {meta}</figcaption>
  </figure>
{:else}
  <span class="chip" data-status={status} class:image={preview !== null}>
    {#if preview}
      <canvas class="thumb" use:draw={preview} aria-hidden="true"></canvas>
    {:else}
      <span class="tag" aria-hidden="true">{tag}</span>
    {/if}
    <span class="text">
      <span class="name">{name}</span>
      <span class="meta">
        {meta}
      </span>
    </span>
    {#if onremove}
      <button
        type="button"
        class="remove"
        aria-label={`Remove ${name}`}
        onclick={onremove}
      >
        <span aria-hidden="true">×</span>
      </button>
    {/if}
  </span>
{/if}

<style>
  /* ChatFluid Chip: 56 tall, 4 / 8 / 4 / 4 padded, a 48 px picture or type tag, the name in
     13 px mono over a 12 px line, × at the end. A refused chip is outlined in alert. */
  .chip {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2-5);
    box-sizing: border-box;
    width: var(--attach-chip-max);
    max-width: 100%;
    height: var(--attach-h);
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-1);
    border: var(--rule) solid transparent;
    border-radius: var(--radius-control);
    background: var(--color-chip);
    animation: chip-in var(--duration-spring-firm) var(--ease-spring-firm) both;
  }
  .chip[data-status="refused"] {
    border-color: var(--color-alert);
    background: transparent;
  }
  @media (--compact) {
    :global(.tray) .chip {
      width: 100%;
    }
  }
  .tag {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: var(--attach-tag);
    height: var(--attach-tag);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-small);
    background: var(--color-paper);
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-axis);
  }
  [data-status="refused"] .tag {
    border-color: var(--color-alert);
    color: var(--color-alert);
  }
  .thumb {
    flex: none;
    width: var(--attach-thumb-w);
    height: var(--attach-tag);
    border-radius: var(--radius-small);
  }
  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-half);
    min-width: 0;
  }
  .name {
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    line-height: var(--line-normal);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--line-normal);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  [data-status="refused"] .name,
  [data-status="refused"] .meta {
    color: var(--color-alert);
  }
  .remove {
    flex: none;
    width: var(--control-sm-h);
    min-width: 0;
    height: var(--control-sm-h);
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: var(--radius-small);
    color: var(--color-muted);
    font-size: var(--text-base);
    font-weight: var(--text-md-weight);
  }
  .remove:hover:not(:disabled) {
    color: var(--color-ink);
  }
  .sent-image {
    display: inline-flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
  }
  .sent-canvas {
    width: var(--attach-sent-w);
    height: var(--attach-sent-h);
    border-radius: var(--radius-control);
    box-shadow: inset 0 0 0 var(--rule) var(--color-rule);
  }
  figcaption {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }
  @keyframes chip-in {
    from {
      opacity: 0;
      scale: 0.92;
      translate: 0 var(--space-1);
    }
    to {
      opacity: 1;
      scale: 1;
      translate: 0 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .chip {
      animation: none;
    }
  }
</style>
