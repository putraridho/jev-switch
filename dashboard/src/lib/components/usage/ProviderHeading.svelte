<!-- A provider's heading on the overview: name and plan, as a button that opens the
     provider's detail. Both names stay on one line and end in an ellipsis (full text in the
     tooltip). The arrow is drawn in CSS with empty alt text, so the accessible name is the
     visible text ("Claude Max 5x"); at compact it always shows, wider it slides in on hover
     and focus. -->
<script lang="ts">
  import { planName, providerName } from "../../copy";
  import type { ProviderKey } from "../../ipc/bindings/ProviderKey";
  import { router } from "../../router.svelte";
  import TruncatedText from "../../ui/TruncatedText.svelte";
  import PlanTag from "../primitives/PlanTag.svelte";

  interface Props {
    provider: ProviderKey;
    /** The plan label from the reading ("max_5x"), when there is one. */
    plan: string | null;
    level: "h2" | "h3";
    /** Quiet: a provider with no source (no link, muted). */
    quiet?: boolean;
  }

  const { provider, plan, level, quiet = false }: Props = $props();
</script>

<svelte:element this={level} class="heading" class:quiet>
  {#if quiet}
    <span class="name"><TruncatedText text={providerName[provider]} /></span>
  {:else}
    <button
      type="button"
      class="provider-link text"
      onclick={() => {
        router.go({ name: "provider", provider });
      }}
    >
      <span class="name"><TruncatedText text={providerName[provider]} /></span>
      {#if plan}<PlanTag plan={planName(plan)} />{/if}
    </button>
  {/if}
</svelte:element>

<style>
  .heading {
    display: flex;
    min-width: 0;
    margin: 0;
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    font-weight: var(--text-md-weight-strong);
  }
  .quiet {
    color: var(--color-muted);
  }
  .provider-link {
    display: inline-flex;
    justify-content: flex-start;
    gap: var(--space-2);
    align-items: baseline;
    min-width: 0;
    max-width: 100%;
    min-height: var(--space-6);
    padding: 0;
    border: none;
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
  }
  /* The name keeps its width; the plan gives way first, then the name itself. */
  .name {
    display: inline-flex;
    flex: 0 0 auto;
    min-width: 0;
    max-width: 100%;
  }
  .provider-link :global(.plan) {
    flex: 0 1 auto;
  }
  .provider-link .name {
    text-decoration: underline var(--rule) transparent;
    text-underline-offset: var(--space-1);
    transition: text-decoration-color var(--duration-fast) var(--ease);
  }
  /* The heading opens the detail view, so it reads as a link: on hover the name underlines
     and the arrow slides in (its space is always kept, so nothing shifts). No tint box. */
  .provider-link:hover:not(:disabled),
  .provider-link:active:not(:disabled) {
    background: none;
  }
  .provider-link:hover .name {
    text-decoration-color: currentColor;
  }
  .provider-link::after {
    content: "→" / "";
    flex-shrink: 0;
    color: var(--color-muted);
    opacity: 0;
    translate: calc(var(--space-1) * -1.5) 0;
    transition:
      opacity var(--duration-exit) var(--ease-in),
      translate var(--duration-exit) var(--ease-in);
  }
  .provider-link:hover::after,
  .provider-link:focus-visible::after {
    opacity: 1;
    translate: 0 0;
    transition:
      opacity var(--duration-fast) var(--ease),
      translate var(--duration-spring-firm) var(--ease-spring-firm);
  }
  @media (--compact) {
    .provider-link::after {
      opacity: 1;
      translate: 0 0;
    }
  }
</style>
