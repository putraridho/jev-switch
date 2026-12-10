<!-- Permissions (Settings v3): what the agents may do in this folder without asking first,
     grouped by the file each rule is in. Project rules and extra folders can be added and
     removed (removal is at once, with Undo); your own rules are read only here. -->
<script lang="ts">
  import { copyText } from "../../../lib/actions";
  import type { MenuItem } from "../../../lib/components/primitives/display";
  import { settingsNav } from "../../../lib/settings/nav.svelte";
  import SegmentedControl from "../../../lib/ui/SegmentedControl.svelte";
  import { toasts } from "../../../lib/ui/toasts.svelte";
  import { viewport } from "../../../lib/viewport.svelte";
  import {
    permissionFilters,
    permissionGroups,
    ruleMeaning,
    type PermissionFilter,
  } from "../../../lib/workspace/lists";
  import { workspace } from "../../../lib/workspace/store.svelte";
  import type {
    PermissionRequest,
    PermissionRuleView,
  } from "../../../lib/workspace/types";
  import PageHead from "../PageHead.svelte";
  import Choices from "./Choices.svelte";
  import DetailFrame from "./DetailFrame.svelte";
  import Facts from "./Facts.svelte";
  import FormField from "./FormField.svelte";
  import GroupPanel from "./GroupPanel.svelte";
  import ItemRow from "./ItemRow.svelte";
  import ListState from "./ListState.svelte";
  import RowMenu from "./RowMenu.svelte";
  import Toolbar from "./Toolbar.svelte";
  import WorkspaceLayout from "./WorkspaceLayout.svelte";

  let filter = $state<PermissionFilter>("all");
  let text = $state("");
  /** The row whose menu is open (⋯, or a long press at compact). */
  let menuFor = $state<string | null>(null);

  const area = workspace.permissions;
  const list = $derived(area.value);
  const detail = $derived(settingsNav.detail);
  const keyOf = (rule: PermissionRuleView): string =>
    `${rule.group}:${rule.rule}`;
  const selected = $derived(
    detail?.kind === "item"
      ? (list?.rules.find((r) => keyOf(r) === detail.key) ?? null)
      : null,
  );

  let autoPicked = false;
  $effect(() => {
    if (autoPicked || list === null || viewport.cls !== "wideplus") return;
    autoPicked = true;
    const first = list.rules[0];
    if (detail === null && first !== undefined)
      settingsNav.openItem("permissions", keyOf(first));
  });

  $effect(() => {
    if (detail?.kind === "item" && list !== null && selected === null)
      settingsNav.closeDetail();
  });

  async function undo(request: PermissionRequest): Promise<void> {
    const result = area.apply(await workspace.client.permissionsAdd(request));
    toasts.show(
      result.status === "ok"
        ? { tone: "info", message: "Put back." }
        : { tone: "error", message: result.reason },
    );
  }

  async function remove(rule: PermissionRuleView): Promise<void> {
    const result = await workspace.client.permissionsRemove(
      rule.rule,
      rule.group,
    );
    if (result.status === "refused") {
      toasts.show({ tone: "error", message: result.reason });
      return;
    }
    area.current = { state: "ready", value: result.value.list };
    settingsNav.closeDetail();
    const back = result.value.undo;
    toasts.show({
      tone: "info",
      message: `Removed ${rule.rule}. Chat will ask again next time.`,
      action: { label: "Undo", run: () => void undo(back) },
    });
  }

  function menu(rule: PermissionRuleView): MenuItem[] {
    return [
      { label: "Copy rule", onselect: () => void copyText(rule.rule) },
      {
        label: "Remove rule",
        destructive: true,
        separated: true,
        onselect: () => void remove(rule),
      },
    ];
  }

  // ---- Add form
  type Kind = "command" | "edits_in" | "reads_in";
  let kind = $state<Kind>("command");
  let value = $state("");
  let anyArgs = $state<"any" | "exact">("any");
  let saved = $state<string | null>(null);
  let note = $state<string | null>(null);
  let addError = $state<string | null>(null);
  let adding = $state(false);

  function request(): PermissionRequest {
    return kind === "command"
      ? { kind, command: value, any_args: anyArgs === "any" }
      : { kind, folder: value };
  }

  function startAdd(): void {
    kind = "command";
    value = "";
    anyArgs = "any";
    saved = null;
    note = null;
    addError = null;
    settingsNav.openAdd();
  }

  let timer: ReturnType<typeof setTimeout> | null = null;
  function refresh(): void {
    addError = null;
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(() => {
      if (value.trim() === "") {
        saved = null;
        note = null;
        return;
      }
      void workspace.client.permissionsPreview(request()).then((result) => {
        saved = result.status === "ok" ? result.value : null;
        note = result.status === "ok" ? null : result.reason;
      });
    }, 200);
  }

  async function add(): Promise<void> {
    if (value.trim() === "") {
      addError =
        kind === "command" ? "Enter the command to allow." : "Enter a folder.";
      return;
    }
    adding = true;
    const result = area.apply(await workspace.client.permissionsAdd(request()));
    adding = false;
    if (result.status === "refused") {
      addError = result.reason;
      return;
    }
    const added = result.value.rules.find(
      (r) => r.rule === saved && r.group === "project",
    );
    toasts.show({ tone: "info", message: `Added ${saved ?? "the rule"}.` });
    if (added !== undefined) settingsNav.openItem("permissions", keyOf(added));
    else settingsNav.closeDetail();
  }

  const projectFile = $derived(
    list?.rules.find((r) => r.group === "project")?.source ??
      ".claude/settings.local.json",
  );
</script>

{#snippet actions()}
  <button
    type="button"
    class="primary"
    disabled={detail?.kind === "add" || list === null}
    onclick={startAdd}
  >
    {viewport.compact ? "+ Add" : "+ Add rule"}
  </button>
{/snippet}

{#snippet itemDetail(rule: PermissionRuleView)}
  {@const meaning = ruleMeaning(rule, list?.workspace ?? "")}
  <DetailFrame
    title={rule.rule}
    onclose={() => {
      settingsNav.closeDetail();
    }}
  >
    <p class="well">
      Agents may <strong>{meaning.plain.toLowerCase()}</strong>
      {rule.group === "user" ? "in every project" : "in this project"} without asking
      you first.
    </p>
    <Facts
      rows={[
        { term: "Kind", value: meaning.kind },
        { term: "Matches", value: meaning.matches },
        { term: "Saved in", value: rule.source, mono: true },
      ]}
    />
    <p class="small">
      {rule.editable
        ? "Removing it means Chat asks again next time."
        : `Read only here. Edit it in ${rule.source}.`}
    </p>
    {#snippet footer()}
      {#if rule.editable}
        <button
          type="button"
          class="danger lead"
          onclick={() => void remove(rule)}
        >
          Remove rule
        </button>
      {/if}
      <button type="button" onclick={() => void copyText(rule.rule)}>
        Copy rule
      </button>
    {/snippet}
  </DetailFrame>
{/snippet}

{#snippet addForm()}
  <DetailFrame
    title={viewport.compact ? "New rule" : "New rule for this project"}
    mono={false}
    onclose={() => {
      settingsNav.closeDetail();
    }}
  >
    <div class="kind">
      <span class="label-strong">Allow without asking</span>
      <SegmentedControl
        legend="Allow without asking"
        stretch
        options={[
          { value: "command", label: "A command", short: "Command" },
          {
            value: "edits_in",
            label: "Edits in a folder",
            short: "Edit folder",
          },
          {
            value: "reads_in",
            label: "Reading a folder",
            short: "Read folder",
          },
        ]}
        value={kind}
        onchange={(next: Kind) => {
          kind = next;
          refresh();
        }}
      />
    </div>
    <FormField
      label={kind === "command" ? "Command" : "Folder"}
      for="perm-value"
      help={note ??
        (kind === "command" ? "" : "Absolute, ~/… or inside this folder.")}
      tone={note === null ? "muted" : "alert"}
    >
      <input
        id="perm-value"
        type="text"
        data-autofocus
        spellcheck="false"
        placeholder={kind === "command" ? "npm test" : "dashboard/src"}
        aria-describedby="perm-value-help"
        {value}
        oninput={(event) => {
          value = event.currentTarget.value;
          refresh();
        }}
      />
    </FormField>
    {#if kind === "command"}
      <Choices
        legend="Match"
        value={anyArgs}
        options={[
          {
            value: "any",
            label: "Any arguments",
            detail: `${value.trim() || "npm test"}, ${value.trim() || "npm test"} -- --watch, …`,
          },
          {
            value: "exact",
            label: "Exactly this command",
            detail: value.trim() || "npm test",
          },
        ]}
        onchange={(next: "any" | "exact") => {
          anyArgs = next;
          refresh();
        }}
      />
    {/if}
    <div class="well saved">
      <span class="small">Saved as</span>
      <span class="mono">{saved ?? "…"}</span>
      <span class="small">in <span class="mono">{projectFile}</span></span>
    </div>
    {#if addError !== null}<p class="alert" role="alert">{addError}</p>{/if}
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
        {adding ? "Adding…" : "Add rule"}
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
  <PageHead page="permissions" scope {actions} />
{/snippet}

<WorkspaceLayout
  head={pageHead}
  detail={detail?.kind === "add" || selected !== null ? detailSlot : null}
>
  {#if area.current.state === "ready" && list !== null}
    {#if list.rules.length === 0}
      <ListState
        page="permissions"
        state="empty"
        noun="rules"
        about="When you choose Always allow in Chat, the rule lands here. You can also add one yourself: a command, or a folder agents may edit or read."
      >
        {#snippet actions()}
          <button type="button" class="primary" onclick={startAdd}>
            + Add rule
          </button>
        {/snippet}
      </ListState>
    {:else}
      {#each list.problems as problem (problem)}
        <p class="alert" role="alert">{problem}</p>
      {/each}
      <Toolbar
        placeholder="Filter rules"
        {text}
        chips={permissionFilters(list)}
        value={filter}
        compactKeep={["all", "editable", "readonly"]}
        ontext={(next: string) => {
          text = next;
        }}
        onfilter={(next: PermissionFilter) => {
          filter = next;
        }}
      />
      {@const groups = permissionGroups(list, filter, text)}
      {#if groups.length === 0}<p class="none">No rules match.</p>{/if}
      {#each groups as group (group.key)}
        <GroupPanel
          title={group.title}
          file={viewport.compact ? "" : group.file}
          purpose={group.purpose}
          {...group.key === "user" ? { tag: "Read only" } : {}}
        >
          {#each group.items as rule (keyOf(rule))}
            {@const meaning = ruleMeaning(rule, list.workspace)}
            <ItemRow
              name={rule.rule}
              dimmed={!rule.editable}
              selected={selected !== null && keyOf(selected) === keyOf(rule)}
              onopen={() => {
                settingsNav.openItem("permissions", keyOf(rule));
              }}
              onmenu={rule.editable
                ? () => {
                    menuFor = keyOf(rule);
                  }
                : undefined}
            >
              {#snippet sub()}
                <span class="reason">
                  {meaning.plain}{#if !rule.editable}<span class="faint">
                      {` · Edit in ${rule.source}`}
                    </span>{:else if meaning.note !== null}<span class="faint">
                      {` · ${meaning.note}`}
                    </span>{/if}
                </span>
              {/snippet}
              {#snippet actions()}
                {#if rule.editable}
                  <RowMenu
                    name={rule.rule}
                    items={menu(rule)}
                    strong={selected !== null &&
                      keyOf(selected) === keyOf(rule)}
                    trigger={!viewport.compact}
                    bind:open={
                      () => menuFor === keyOf(rule),
                      (next: boolean) => {
                        menuFor = next ? keyOf(rule) : null;
                      }
                    }
                  />
                {/if}
              {/snippet}
            </ItemRow>
          {/each}
        </GroupPanel>
      {/each}
    {/if}
  {:else if area.current.state === "error"}
    <ListState
      page="permissions"
      state={area.current.unsupported ? "unsupported" : "error"}
      noun="rules"
      onretry={() => void area.load()}
    />
  {:else}
    <ListState page="permissions" state="loading" noun="rules" />
  {/if}
</WorkspaceLayout>

<style>
  .well {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-3) var(--space-3-5);
    color: var(--color-text);
    background: var(--color-desk);
    border-radius: var(--radius-tile);
    font-size: var(--text-md);
    line-height: var(--line-21);
  }

  p.well {
    display: block;
  }

  strong {
    font-weight: var(--text-md-weight-strong);
  }

  .saved {
    padding: var(--space-2-5) var(--space-3);
    font-size: var(--text-sm);
    line-height: var(--line-normal);
  }

  .saved .small {
    line-height: var(--line-normal);
  }

  .kind {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
  }

  .label-strong {
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
  }

  .small {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .reason {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .faint {
    color: var(--color-muted);
  }

  .alert {
    color: var(--color-alert);
  }

  .none {
    color: var(--color-muted);
  }
</style>
