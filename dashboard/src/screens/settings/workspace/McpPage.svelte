<!-- MCP servers (Settings v3): the servers the agents in Chat can use in this folder,
     grouped by where they are set up, with status, sign-in, reload, add and remove. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { copyText } from "../../../lib/actions";
  import type { MenuItem } from "../../../lib/components/primitives/display";
  import { settingsNav } from "../../../lib/settings/nav.svelte";
  import StatusChip from "../../../lib/ui/StatusChip.svelte";
  import { toasts } from "../../../lib/ui/toasts.svelte";
  import { viewport } from "../../../lib/viewport.svelte";
  import { parseEnv, validName } from "../../../lib/workspace/forms";
  import {
    mcpFilters,
    mcpGroups,
    mcpSource,
    mcpStatus,
    mcpSummary,
    mcpUsedBy,
    scopeFile,
    scopeName,
    type McpFilter,
  } from "../../../lib/workspace/lists";
  import { workspace } from "../../../lib/workspace/store.svelte";
  import type {
    McpScope,
    McpServerView,
    McpTargetPreview,
  } from "../../../lib/workspace/types";
  import Dialog from "../../../lib/ui/Dialog.svelte";
  import Banner from "./Banner.svelte";
  import Choices from "./Choices.svelte";
  import DetailFrame from "./DetailFrame.svelte";
  import Facts from "./Facts.svelte";
  import FormField from "./FormField.svelte";
  import GroupPanel from "./GroupPanel.svelte";
  import ItemRow from "./ItemRow.svelte";
  import ListState from "./ListState.svelte";
  import RowMenu from "./RowMenu.svelte";
  import Tag from "./Tag.svelte";
  import Toolbar from "./Toolbar.svelte";
  import WorkspaceLayout from "./WorkspaceLayout.svelte";
  import PageHead from "../PageHead.svelte";

  let filter = $state<McpFilter>("all");
  let text = $state("");
  /** The row whose menu is open (⋯, or a long press at compact). */
  let menuFor = $state<string | null>(null);
  let removing = $state<McpServerView | null>(null);
  /** Where the remove dialog takes the server out of, when it is in several places. */
  let removeFrom = $state<McpScope | null>(null);
  /** The server whose sign-in is waiting for the browser. */
  let signing = $state<string | null>(null);
  let signNote = $state<string | null>(null);

  const area = workspace.mcp;
  const list = $derived(area.value);
  const detail = $derived(settingsNav.detail);
  const selected = $derived(
    detail?.kind === "item"
      ? (list?.servers.find((s) => s.name === detail.key) ?? null)
      : null,
  );
  const changed = $derived(area.result?.changed ?? []);

  // Opening the page asks the providers for each server's health once.
  $effect(() => {
    untrack(() => {
      void workspace.checkMcp();
    });
  });

  // Wide+ shows the first server's detail until one is picked (or the detail is closed).
  let autoPicked = false;
  $effect(() => {
    if (autoPicked || list === null || viewport.cls !== "wideplus") return;
    autoPicked = true;
    const first = list.servers[0];
    if (detail === null && first !== undefined)
      settingsNav.openItem("mcp", first.name);
  });

  // A detail whose server is gone (removed, another folder) closes.
  $effect(() => {
    if (detail?.kind === "item" && list !== null && selected === null)
      settingsNav.closeDetail();
  });

  function open(name: string): void {
    signing = null;
    settingsNav.openItem("mcp", name);
  }

  function shownHealth(server: McpServerView): McpServerView {
    return area.reloading && server.group !== "built_in"
      ? { ...server, health: "checking" }
      : server;
  }

  async function signIn(server: McpServerView): Promise<void> {
    settingsNav.openItem("mcp", server.name);
    signNote = null;
    const result = await workspace.client.mcpLogin(
      server.name,
      server.login_scopes[0] ?? null,
    );
    if (result.status === "refused") {
      signing = null;
      toasts.show({ tone: "error", message: result.reason });
      return;
    }
    signing = server.name;
  }

  async function approve(name: string | null): Promise<void> {
    const refusedWhy = await workspace.approveMcp(name);
    if (refusedWhy !== null)
      toasts.show({ tone: "error", message: refusedWhy });
  }

  /** Where a plugin's or connector's server is changed, in a sentence. */
  function managedNote(server: McpServerView): string | null {
    if (server.origin === "connector")
      return "A claude.ai connector: sign in to it or remove it in claude.ai's connector settings.";
    if (server.origin === "plugin")
      return "Comes from a Claude plugin: turn the plugin off in Claude Code to remove it.";
    return null;
  }

  async function checkAgain(name: string): Promise<void> {
    await workspace.reloadMcp();
    const after = workspace.mcp.value?.servers.find((s) => s.name === name);
    if (after?.health === "connected") {
      signing = null;
      toasts.show({ tone: "info", message: `${name} is connected.` });
    } else {
      signNote =
        "Still not signed in. Finish in the browser, then check again.";
    }
  }

  function askRemove(server: McpServerView): void {
    removing = server;
    removeFrom = server.removable_from[0] ?? null;
  }

  async function remove(server: McpServerView): Promise<void> {
    removing = null;
    const result = await workspace.client.mcpRemove(server.name, removeFrom);
    area.apply(result);
    if (result.status === "refused") {
      toasts.show({ tone: "error", message: result.reason });
      return;
    }
    settingsNav.closeDetail();
    toasts.show({ tone: "info", message: `Removed ${server.name}.` });
  }

  function menu(server: McpServerView): MenuItem[] {
    const items: MenuItem[] = [
      {
        label: server.health === "failed" ? "↻ Retry" : "↻ Reload",
        onselect: () => void workspace.reloadMcp(),
      },
      {
        label: server.transport === "stdio" ? "Copy command" : "Copy URL",
        onselect: () => void copyText(server.target),
      },
    ];
    if (server.login_scopes.length > 0)
      items.push({ label: "Sign in", onselect: () => void signIn(server) });
    if (server.removable_from.length > 0)
      items.push({
        label: "Remove server…",
        destructive: true,
        separated: true,
        onselect: () => {
          askRemove(server);
        },
      });
    return items;
  }

  function definedIn(server: McpServerView, projectFile: string): string {
    const scopes =
      server.removable_from.length > 0
        ? server.removable_from
        : server.presences.map((p) => p.scope);
    const first = scopes[0];
    return first === undefined ? "Built in" : scopeFile(first, projectFile);
  }

  function ownerNote(server: McpServerView): string {
    if (server.group === "project") return "This project";
    if (server.group === "built_in") return "Flashboard";
    const scope = server.presences[0]?.scope;
    return scope === undefined ? "" : `${scopeName[scope]}, for you`;
  }

  function kindName(server: McpServerView): string {
    if (server.group === "built_in") return "Built in";
    return server.transport === "stdio"
      ? "Command server"
      : server.transport === "sse"
        ? "HTTP server (SSE)"
        : "HTTP server";
  }

  // ---- Add form
  let target = $state("");
  let name = $state("");
  let nameEdited = $state(false);
  let env = $state("");
  let preview = $state<McpTargetPreview | null>(null);
  let previewNote = $state<string | null>(null);
  let addError = $state<string | null>(null);
  let adding = $state(false);

  function startAdd(): void {
    target = "";
    name = "";
    nameEdited = false;
    env = "";
    preview = null;
    previewNote = null;
    addError = null;
    settingsNav.openAdd();
  }

  let timer: ReturnType<typeof setTimeout> | null = null;
  function typedTarget(value: string): void {
    target = value;
    addError = null;
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(() => {
      void workspace.client.mcpPreview(value).then((result) => {
        if (result.status === "ok") {
          preview = result.value;
          previewNote = null;
          if (!nameEdited) name = result.value.suggested_name;
        } else {
          preview = null;
          previewNote = value.trim() === "" ? null : result.reason;
        }
      });
    }, 200);
  }

  const nameProblem = $derived(
    name === ""
      ? null
      : !validName(name)
        ? "Use letters, digits, - and _ only."
        : list?.servers.some((s) => s.name === name) === true
          ? "That name is taken; pick another."
          : null,
  );
  const envCheck = $derived(parseEnv(env));

  async function add(): Promise<void> {
    if (target.trim() === "" || name === "" || nameProblem !== null) {
      addError =
        target.trim() === ""
          ? "Paste an https:// URL or the command that starts it."
          : (nameProblem ?? "Give the server a name.");
      return;
    }
    if (!envCheck.ok) {
      addError = envCheck.message;
      return;
    }
    adding = true;
    const result = await workspace.client.mcpAdd({
      name,
      target: target.trim(),
      env: preview?.transport === "stdio" ? envCheck.vars : [],
    });
    adding = false;
    area.apply(result);
    if (result.status === "refused") {
      addError = result.reason;
      return;
    }
    toasts.show({ tone: "info", message: `Added ${name}. Checking it…` });
    settingsNav.openItem("mcp", name);
    void workspace.reloadMcp();
  }
</script>

{#snippet actions()}
  {#if !viewport.compact}
    <button
      type="button"
      disabled={area.reloading || list === null}
      onclick={() => void workspace.reloadMcp()}
    >
      {area.reloading ? "Reloading…" : "↻ Reload all"}
    </button>
  {/if}
  <button
    type="button"
    class="primary"
    disabled={detail?.kind === "add" || list === null}
    onclick={startAdd}
  >
    {viewport.compact ? "+ Add" : "+ Add server"}
  </button>
{/snippet}

{#snippet itemDetail(server: McpServerView)}
  {@const projectFile = list?.project_file ?? ".mcp.json"}
  {@const status = mcpStatus(shownHealth(server))}
  <DetailFrame
    title={server.name}
    onclose={() => {
      settingsNav.closeDetail();
    }}
  >
    {#if signing === server.name}
      <StatusChip kind="stale" label="Needs sign-in" />
      <div class="well">
        <h3>Sign in to {server.name}</h3>
        <p class="waiting">
          <StatusChip kind="checking" label="" />
          Opened {server.name}'s sign-in page in your browser. Waiting for you
          to finish there…
        </p>
        {#if signNote !== null}<p class="alert" role="alert">{signNote}</p>{/if}
        <button
          type="button"
          class="text again"
          onclick={() => void signIn(server)}
        >
          Open the page again
        </button>
      </div>
      <Facts
        rows={[
          { term: "Runs", value: server.target, mono: true },
          {
            term: "Defined in",
            value: definedIn(server, projectFile),
            mono: true,
            note: ownerNote(server),
          },
        ]}
      />
      <p class="small">
        Only HTTP servers configured for Claude or Codex can sign in. Command
        servers use keys in their environment instead.
      </p>
    {:else}
      <div class="status">
        <StatusChip kind={status.kind} label={status.word} />
        <span class="small">
          {list?.checked === true
            ? "checked just now"
            : "read from the configs, not checked yet"}
        </span>
      </div>
      {#if server.health === "needs_approval"}
        <p class="small">
          Claude starts a server from this project's file only once you approve
          it. Approving saves it in <span class="mono">
            .claude/settings.local.json
          </span>, on this computer only.
        </p>
      {/if}
      {@const managed = managedNote(server)}
      {#if managed !== null}<p class="small">{managed}</p>{/if}
      <Facts
        rows={[
          { term: "Runs", value: server.target, mono: true },
          { term: "Type", value: kindName(server) },
          {
            term: "Defined in",
            value: definedIn(server, projectFile),
            mono: server.group !== "built_in",
            note: ownerNote(server),
          },
          { term: "Used by", value: mcpUsedBy(server) },
        ]}
      />
      {#if server.tool_count !== null}
        <div class="tools">
          <span class="small">Tools · {server.tool_count}</span>
          <p>{server.tool_count} tools offered to the agents.</p>
        </div>
      {/if}
    {/if}
    {#snippet footer()}
      {#if signing === server.name}
        <button
          type="button"
          class="text"
          onclick={() => {
            signing = null;
          }}
        >
          Cancel
        </button>
        <button
          type="button"
          class="primary"
          disabled={area.reloading}
          onclick={() => void checkAgain(server.name)}
        >
          {area.reloading ? "Checking…" : "I've signed in · check again"}
        </button>
      {:else}
        {#if server.removable_from.length > 0}
          <button
            type="button"
            class="danger lead"
            onclick={() => {
              askRemove(server);
            }}
          >
            Remove server…
          </button>
        {/if}
        {#if server.login_scopes.length > 0 && server.health === "needs_login"}
          <button type="button" onclick={() => void signIn(server)}>
            Sign in
          </button>
        {/if}
        {#if server.health === "needs_approval"}
          <button type="button" onclick={() => void approve(server.name)}>
            Approve for Claude
          </button>
        {/if}
        <button
          type="button"
          disabled={area.reloading}
          onclick={() => void workspace.reloadMcp()}
        >
          ↻ Reload
        </button>
      {/if}
    {/snippet}
  </DetailFrame>
{/snippet}

{#snippet addForm()}
  <DetailFrame
    title="Add an MCP server"
    mono={false}
    onclose={() => {
      settingsNav.closeDetail();
    }}
  >
    <FormField
      label="URL or command"
      for="mcp-target"
      help={previewNote ??
        "Paste an https:// URL (HTTP server) or the command that starts it."}
      confirm={previewNote === null && preview !== null
        ? `Detected: ${preview.transport === "stdio" ? "command server" : "HTTP server"}.`
        : undefined}
      tone={previewNote !== null ? "alert" : "muted"}
    >
      <input
        id="mcp-target"
        type="text"
        data-autofocus
        autocomplete="off"
        spellcheck="false"
        placeholder="https://… or npx …"
        value={target}
        aria-describedby="mcp-target-help"
        oninput={(event) => {
          typedTarget(event.currentTarget.value);
        }}
      />
    </FormField>
    <FormField
      label="Name"
      for="mcp-name"
      help={nameProblem ??
        "Filled in from what you pasted. Letters, digits and - only."}
      tone={nameProblem === null ? "muted" : "alert"}
    >
      <input
        id="mcp-name"
        type="text"
        autocomplete="off"
        spellcheck="false"
        value={name}
        aria-invalid={nameProblem !== null}
        aria-describedby="mcp-name-help"
        oninput={(event) => {
          name = event.currentTarget.value;
          nameEdited = true;
        }}
      />
    </FormField>
    <Choices
      legend="Add to"
      value="project"
      options={[
        {
          value: "project",
          label: "This project",
          detail: `${list?.project_file ?? ".mcp.json"} · shared with this folder`,
        },
      ]}
      onchange={() => undefined}
    />
    {#if preview === null || preview.transport === "stdio"}
      <FormField
        label="Environment (optional)"
        for="mcp-env"
        help={envCheck.ok
          ? envCheck.vars.length > 0
            ? "With keys, the server is saved in Claude's local config for this folder, so they never go into the shared .mcp.json."
            : "KEY=value, one per line."
          : envCheck.message}
        tone={envCheck.ok ? "muted" : "alert"}
      >
        <textarea
          id="mcp-env"
          rows="2"
          spellcheck="false"
          placeholder="NOTES_ROOT=~/notes"
          aria-describedby="mcp-env-help"
          bind:value={env}></textarea>
      </FormField>
    {/if}
    {#if addError !== null}<p class="alert" role="alert">{addError}</p>{/if}
    <p class="small">
      After saving, Flashboard checks it. Turns that are running keep their
      current tools.
    </p>
    {#snippet footer()}
      <button
        type="button"
        class="text"
        onclick={() => {
          settingsNav.closeDetail();
        }}
      >
        Cancel
      </button>
      <button
        type="button"
        class="primary"
        disabled={adding}
        onclick={() => void add()}
      >
        {adding ? "Adding…" : "Add server"}
      </button>
    {/snippet}
  </DetailFrame>
{/snippet}

{#snippet detailSlot()}
  {#if detail?.kind === "add"}
    {@render addForm()}
  {:else if selected !== null}
    {@render itemDetail(selected)}
  {/if}
{/snippet}

{#snippet pageHead()}
  <PageHead page="mcp" scope {actions} />
{/snippet}

<WorkspaceLayout
  head={pageHead}
  detail={detail?.kind === "add" || selected !== null ? detailSlot : null}
>
  {#if area.current.state === "ready" && list !== null}
    {#if list.servers.length === 0}
      <ListState
        page="mcp"
        state="empty"
        noun="MCP servers"
        about="MCP servers give the agents tools such as GitHub, a browser or your database. Add one for this project, or add it in Claude or Codex and press Reload."
      >
        {#snippet actions()}
          <button type="button" class="primary" onclick={startAdd}>
            + Add server
          </button>
          <button type="button" onclick={() => void workspace.reloadMcp()}>
            ↻ Reload
          </button>
        {/snippet}
      </ListState>
    {:else}
      <Toolbar
        placeholder="Filter servers"
        {text}
        chips={mcpFilters(list)}
        value={filter}
        compactKeep={["all", "needs"]}
        ontext={(next: string) => {
          text = next;
        }}
        onfilter={(next: McpFilter) => {
          filter = next;
        }}
      />
      {#if !list.project_checkable && !area.reloading}
        <Banner tone="alert">
          This project's servers aren't checked until you approve them: checking
          starts their commands on this computer.
          {#snippet action()}
            <button
              type="button"
              class="small"
              onclick={() => void approve(null)}
            >
              Approve and check
            </button>
          {/snippet}
        </Banner>
      {/if}
      {#if area.reloading}
        <Banner>
          <StatusChip kind="checking" label="" /> Reloading. Re-reading {list.project_file}
          and the Claude, Codex and Antigravity configs, then checking each server.
          Running turns keep their tools until they end.
        </Banner>
      {:else if area.checking}
        <Banner>
          <StatusChip kind="checking" label="" /> Asking Claude, Codex and Antigravity
          how each server is doing. This can take up to a minute.
        </Banner>
      {:else if area.result !== null}
        <Banner tone={area.result.ok ? "added" : "alert"}>
          {#if area.result.ok}<span class="ok-mark" aria-hidden="true">
              ✓
            </span>{/if}{area.result.message}
          {#snippet action()}
            <button
              type="button"
              class="small text"
              onclick={() => {
                workspace.dismiss("mcp");
              }}
            >
              Dismiss
            </button>
          {/snippet}
        </Banner>
      {/if}
      {@const groups = mcpGroups(list, filter, text)}
      {#if groups.length === 0}
        <p class="none">
          No servers match. <button
            type="button"
            class="text small"
            onclick={() => {
              text = "";
              filter = "all";
            }}
          >
            Show all
          </button>
        </p>
      {/if}
      {#each groups as group (group.key)}
        <GroupPanel
          title={group.title}
          file={group.file}
          purpose={viewport.compact ? "" : group.purpose}
        >
          {#each group.items as server (server.name)}
            {@const shown = shownHealth(server)}
            {@const status = mcpStatus(shown)}
            {@const source = mcpSource(server)}
            <ItemRow
              name={server.name}
              mark={status.kind}
              markLabel={status.word}
              selected={selected?.name === server.name}
              onopen={() => {
                open(server.name);
              }}
              onmenu={() => {
                menuFor = server.name;
              }}
            >
              {#snippet sub()}
                {#if changed.includes(server.name)}<Tag tone="stale">
                    ◆ Changed
                  </Tag>{/if}
                {#if source !== null}<Tag>{source}</Tag>{/if}
                <span
                  class="reason"
                  class:alert={shown.health === "failed"}
                  class:stale={shown.health === "needs_login" ||
                    shown.health === "needs_approval"}
                >
                  {mcpSummary(shown)}
                </span>
              {/snippet}
              {#snippet actions()}
                {#if !viewport.compact && !area.reloading}
                  {#if server.health === "needs_login" && server.login_scopes.length > 0}
                    <button
                      type="button"
                      class="small"
                      aria-label="Sign in to {server.name}"
                      onclick={() => void signIn(server)}
                    >
                      Sign in
                    </button>
                  {:else if server.health === "needs_approval"}
                    <button
                      type="button"
                      class="small"
                      aria-label="Approve {server.name} for Claude"
                      onclick={() => void approve(server.name)}
                    >
                      Approve
                    </button>
                  {:else if server.health === "failed"}
                    <button
                      type="button"
                      class="small"
                      aria-label="Retry {server.name}"
                      onclick={() => void workspace.reloadMcp()}
                    >
                      ↻ Retry
                    </button>
                  {/if}
                {/if}
                <RowMenu
                  name={server.name}
                  items={menu(server)}
                  strong={selected?.name === server.name}
                  trigger={!viewport.compact}
                  bind:open={
                    () => menuFor === server.name,
                    (next: boolean) => {
                      menuFor = next ? server.name : null;
                    }
                  }
                />
              {/snippet}
            </ItemRow>
          {/each}
        </GroupPanel>
      {/each}
    {/if}
  {:else if area.current.state === "error"}
    <ListState
      page="mcp"
      state={area.current.unsupported ? "unsupported" : "error"}
      noun="MCP servers"
      onretry={() => void area.load()}
    />
  {:else}
    <ListState page="mcp" state="loading" noun="MCP servers" />
  {/if}
</WorkspaceLayout>

{#if removing !== null}
  {@const server = removing}
  {@const scope = removeFrom ?? undefined}
  <Dialog
    v3
    title="Remove {server.name}?"
    role="alertdialog"
    onclose={() => {
      removing = null;
    }}
  >
    <p>
      {#if scope === undefined || scope === "project"}
        It's taken out of this project's <span class="mono">
          {list?.project_file ?? ".mcp.json"}
        </span>.
      {:else}
        It's taken out of {scopeName[scope]}'s config (<span class="mono">
          {scopeFile(scope, "")}
        </span>).
      {/if}
      A turn that is running keeps it until the turn ends. The rest of the file is
      left as it is.
    </p>
    {#if server.removable_from.length > 1}
      <Choices
        legend="It's set up in more than one place. Remove it from"
        value={removeFrom ?? server.removable_from[0] ?? "project"}
        options={server.removable_from.map((from) => ({
          value: from,
          label: from === "project" ? "This project" : scopeName[from],
          detail: scopeFile(from, list?.project_file ?? ".mcp.json"),
        }))}
        onchange={(next: McpScope) => {
          removeFrom = next;
        }}
      />
    {/if}
    {#snippet actions()}
      <button
        type="button"
        data-autofocus
        onclick={() => {
          removing = null;
        }}
      >
        Cancel
      </button>
      <button
        type="button"
        class="primary danger-fill"
        onclick={() => void remove(server)}
      >
        Remove server
      </button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }

  .small {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }

  .tools {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .well {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-3);
    background: var(--color-desk);
    border-radius: var(--radius-tile);
  }

  h3 {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--text-md-weight-strong);
  }

  .waiting {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
  }

  .again {
    padding-inline: 0;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .reason {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .alert {
    color: var(--color-alert);
  }

  .stale {
    color: var(--color-stale);
  }

  .ok-mark {
    color: var(--color-added);
    font-weight: var(--text-md-weight-strong);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .none {
    color: var(--color-muted);
  }
</style>
