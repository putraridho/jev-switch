// One resizable panel as a screen sees it (docs/ui-foundation.md, Splitter): its stored
// size, the room the window leaves it, the width it shows and what its splitter does.
// The screen measures the panel (`measured`) and its container (`room`).

import type { PanelSize } from "../ipc/bindings/PanelSize";
import { panels } from "../stores/panels.svelte";
import {
  maxNow,
  nextSize,
  panelSpecs,
  shownWidth,
  type PanelKey,
  type PanelSpec,
  type SplitState,
} from "./splitter";

export class ResizablePanel {
  /** The panel's rendered width (bind:offsetWidth, borders included); its default when nothing is stored. */
  measured = $state(0);
  /** The most the panel may take now; unknown (no limit) until the container is measured. */
  room = $state(Number.POSITIVE_INFINITY);
  readonly key: PanelKey;

  constructor(key: PanelKey) {
    this.key = key;
  }

  get spec(): PanelSpec {
    return panelSpecs[this.key];
  }

  get size(): PanelSize {
    return panels.get(this.key);
  }

  /** Folded away (only a collapsible panel can be). */
  get collapsed(): boolean {
    return this.spec.collapsible && this.size.collapsed;
  }

  /** The splitter's aria-valuemax and drag limit. */
  get max(): number {
    return maxNow(this.spec, this.room);
  }

  /** The stored width brought into range, or `null` for the design's default. */
  get shown(): number | null {
    return shownWidth(this.size, this.spec, this.room);
  }

  /** The width the panel has on screen, for the splitter. */
  get width(): number {
    return this.shown ?? (this.measured > 0 ? this.measured : this.spec.min);
  }

  /** The value for the panel's width custom property (`undefined` keeps the default). */
  get css(): string | undefined {
    return this.shown === null ? undefined : `${String(this.shown)}px`;
  }

  readonly change = (next: SplitState, persist: boolean): void => {
    panels.set(this.key, nextSize(this.size, this.width, next), persist);
  };

  readonly reset = (): void => {
    panels.set(this.key, { width: null, collapsed: false });
  };
}
