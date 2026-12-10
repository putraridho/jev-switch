<!-- First run (DESIGN 9.5, usage-firstrun-*.png): one row per provider saying where it
     stands and what to do next, then Start at login and Continue. A centred 560 px column
     from medium up; at compact Continue is a full-width footer that stays in view. Focus
     starts on the heading, so a screen reader begins at the top. -->
<script lang="ts">
  import { tick } from "svelte";
  import { firstRunLine, providerName, providerOrder } from "../../copy";
  import type { ProviderView } from "../../ipc/bindings/ProviderView";
  import { settingNotSaved } from "../../actions";
  import { settings } from "../../stores/settings.svelte";
  import { usage } from "../../stores/usage.svelte";
  import { viewport } from "../../viewport.svelte";
  import Switch from "../primitives/Switch.svelte";

  const shown = $derived.by(() => {
    const found: ProviderView[] = [];
    for (const key of providerOrder) {
      const view = usage.snapshot?.providers.find((p) => p.provider === key);
      if (view !== undefined && !settings.value.hidden_providers.includes(key))
        found.push(view);
    }
    return found;
  });

  const rows = $derived(
    shown.map((p) => ({
      key: p.provider,
      name: providerName[p.provider],
      quiet: p.usage.state === "unsupported",
      ...firstRunLine(p.provider, p.usage),
    })),
  );

  let heading = $state<HTMLElement | null>(null);
  $effect(() => {
    heading?.focus();
  });

  async function startAtLogin(
    on: boolean,
    input: HTMLInputElement,
  ): Promise<void> {
    const result = await settings.update({ autostart: on });
    if (result.status === "error") {
      input.checked = settings.value.autostart;
      settingNotSaved("Couldn't change the start at login setting.");
    }
  }

  async function proceed(): Promise<void> {
    const result = await settings.update({ first_run_seen: true });
    if (result.status === "error") {
      settingNotSaved("Couldn't save that.", () => void proceed());
      return;
    }
    await tick();
    document.getElementById("view-title")?.focus();
  }
</script>

<section class="page usage-page" aria-label="Welcome">
  <header>
    <h1 id="view-title" tabindex="-1" bind:this={heading}>
      Usage, in one place.
    </h1>
    <p>Claude and Codex appear automatically when they're set up.</p>
  </header>

  <section class="providers" aria-labelledby="first-run-providers">
    <h2 id="first-run-providers">Providers</h2>
    <ul>
      {#each rows as row (row.key)}
        <li class:quiet={row.quiet}>
          <span class="glyph" aria-hidden="true">{row.glyph}</span>
          <div class="words">
            <p class="line">
              <strong>{row.name}</strong><span class="status">
                · {row.status}
              </span>
            </p>
            <p class="next">{row.next}</p>
          </div>
        </li>
      {/each}
    </ul>
  </section>

  <div class="login">
    <Switch
      label="Start at login"
      hint={viewport.compact
        ? "Flashboard waits in the tray."
        : "Flashboard starts with your session and waits in the tray."}
      checked={settings.value.autostart}
      onchange={startAtLogin}
    />
  </div>
  <div class="actions">
    <button type="button" class="primary" onclick={proceed}>Continue</button>
  </div>
</section>

<style>
  .page {
    box-sizing: border-box;
    max-width: calc(35rem + 2 * var(--usage-x));
    margin-inline: auto;
    padding: var(--first-run-top) var(--usage-x) var(--space-12);
    color: var(--color-text);
    font-family: var(--font-sans);

    --first-run-top: clamp(1.4375rem, 5.88vw - 0.325rem, 3.5rem);
  }

  header {
    display: grid;
    gap: var(--space-2);
    padding-block-end: var(--space-6);
    border-block-end: var(--rule) solid var(--color-rule);
  }
  @media (--compact) {
    header {
      padding-block-end: var(--space-5);
    }
  }

  h1 {
    font-family: var(--font-serif);
    font-size: clamp(2.5rem, 2vw + 1.875rem, 3rem);
    line-height: var(--title-xl-line);
    font-weight: var(--title-xl-weight);
  }
  /* The heading takes focus only so a screen reader starts there; it is not a control. */
  h1:focus {
    outline: none;
  }
  @media (--short) {
    h1 {
      font-size: var(--title-xl);
    }
  }

  header p {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .providers {
    padding-block: var(--space-5) var(--space-6);
    border-block-end: var(--rule) solid var(--color-rule);
  }

  h2 {
    margin: 0 0 var(--space-1);
    font-size: var(--text-md);
    line-height: var(--text-md-line);
    font-weight: var(--text-md-weight-strong);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: grid;
    grid-template-columns: var(--space-6) minmax(0, 1fr);
    column-gap: var(--space-1);
    padding-block: var(--space-3);
  }

  li + li {
    border-top: var(--rule) solid var(--color-rule);
  }

  .glyph {
    color: var(--color-muted);
    font-size: var(--text-sm);
    line-height: var(--text-md-line);
  }

  .words {
    display: grid;
    gap: var(--space-half);
    min-width: 0;
  }

  .line {
    color: var(--color-ink);
    font-size: var(--text-md);
    line-height: var(--text-md-line);
  }

  .line strong {
    font-weight: var(--text-md-weight-strong);
  }

  .status {
    color: var(--color-muted);
  }
  .status {
    margin-inline-start: var(--space-1);
  }

  .next {
    font-size: var(--text-sm);
    line-height: var(--text-sm-line);
  }

  .login {
    padding-block: var(--space-2) 0;
  }
  .login :global(.words) {
    flex-direction: column;
    align-items: flex-start;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-5);
  }

  /* Compact: Continue is a full-width footer that stays in view. */
  @media (--compact) {
    .page {
      padding-block-end: 0;
    }
    .actions {
      position: sticky;
      bottom: 0;
      margin-inline: calc(var(--usage-x) * -1);
      padding: var(--space-3) var(--usage-x);
      border-block-start: var(--rule) solid var(--color-rule);
      background: var(--color-bg);
    }
    .actions button {
      flex: 1 1 auto;
    }
  }
</style>
