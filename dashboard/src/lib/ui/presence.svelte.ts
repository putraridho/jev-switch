// Presence: keeps a closing surface mounted until its exit animation ends (motion.ts).
// Create one in a component's script:
//
//   const presence = new Presence(() => open, () => panel);
//   {#if presence.mounted}<div class:leaving={presence.leaving} bind:this={panel}>…{/if}
//
// `leaving` is true from the moment `open` turns false until the animation of the node
// has finished; then `mounted` turns false.

import { tick, untrack } from "svelte";
import { waitForExit } from "./motion";

export class Presence {
  mounted = $state(false);
  leaving = $state(false);

  constructor(open: () => boolean, node: () => Element | null) {
    this.mounted = untrack(open);
    $effect(() => {
      if (open()) {
        this.mounted = true;
        this.leaving = false;
        return;
      }
      if (!untrack(() => this.mounted)) return;
      this.leaving = true;
      let cancelled = false;
      void tick()
        .then(() => waitForExit(untrack(node)))
        .then(() => {
          if (cancelled) return;
          this.mounted = false;
          this.leaving = false;
        });
      return () => {
        cancelled = true;
      };
    });
  }
}
