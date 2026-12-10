<!-- Skills (Settings v3): instructions the agents pick up when a task fits, grouped by
     where they live. Each can be turned off; project and personal skills can be removed;
     plugin skills are turned off instead. New ones come from a folder or SKILL.md, a git
     URL or skills.sh. -->
<script lang="ts">
  import { copyText } from "../../../lib/actions";
  import type { MenuItem } from "../../../lib/components/primitives/display";
  import { settingsNav } from "../../../lib/settings/nav.svelte";
  import Dialog from "../../../lib/ui/Dialog.svelte";
  import SegmentedControl from "../../../lib/ui/SegmentedControl.svelte";
  import StatusChip from "../../../lib/ui/StatusChip.svelte";
  import Toggle from "../../../lib/ui/Toggle.svelte";
  import { toasts } from "../../../lib/ui/toasts.svelte";
  import { viewport } from "../../../lib/viewport.svelte";
  import {
    skillSource,
    validName,
    type SkillFrom,
  } from "../../../lib/workspace/forms";
  import {
    inWorkspace,
    skillFilters,
    skillFolder,
    skillGroups,
    skillScopeName,
    type SkillFilter,
  } from "../../../lib/workspace/lists";
  import { workspace } from "../../../lib/workspace/store.svelte";
  import type {
    SkillPreview,
    SkillRegistryEntry,
    SkillTarget,
    SkillView,
  } from "../../../lib/workspace/types";
  import PageHead from "../PageHead.svelte";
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

  let filter = $state<SkillFilter>("all");
  let text = $state("");
  /** The row whose menu is open (⋯, or a long press at compact). */
  let menuFor = $state<string | null>(null);
  let removing = $state<SkillView | null>(null);

  const area = workspace.skills;
  const list = $derived(area.value);
  const detail = $derived(settingsNav.detail);
  const selected = $derived(
    detail?.kind === "item"
      ? (list?.skills.find((s) => s.name === detail.key) ?? null)
      : null,
  );
  const changed = $derived(area.result?.changed ?? []);

  let autoPicked = false;
  $effect(() => {
    if (autoPicked || list === null || viewport.cls !== "wideplus") return;
    autoPicked = true;
    const first = list.skills[0];
    if (detail === null && first !== undefined)
      settingsNav.openItem("skills", first.name);
  });

  $effect(() => {
    if (detail?.kind === "item" && list !== null && selected === null)
      settingsNav.closeDetail();
  });

  // The selected skill's SKILL.md, read through the preview command.
  let body = $state<string | null>(null);
  $effect(() => {
    const skill = selected;
    body = null;
    if (skill === null) return;
    void workspace.client
      .skillsPreview({ kind: "path", path: skill.path })
      .then((result) => {
        if (selected?.name === skill.name)
          body = result.status === "ok" ? result.value.body : null;
      });
  });

  async function setEnabled(skill: SkillView, on: boolean): Promise<void> {
    const result = area.apply(
      await workspace.client.skillsSetEnabled(skill.name, on),
    );
    if (result.status === "refused")
      toasts.show({ tone: "error", message: result.reason });
  }

  async function remove(skill: SkillView): Promise<void> {
    removing = null;
    const result = area.apply(await workspace.client.skillsRemove(skill.name));
    if (result.status === "refused") {
      toasts.show({ tone: "error", message: result.reason });
      return;
    }
    settingsNav.closeDetail();
    toasts.show({ tone: "info", message: `Removed ${skill.name}.` });
  }

  function menu(skill: SkillView): MenuItem[] {
    const items: MenuItem[] = [
      { label: "Copy path", onselect: () => void copyText(skillFolder(skill)) },
      {
        label: skill.enabled ? "Turn off" : "Turn on",
        onselect: () => void setEnabled(skill, !skill.enabled),
      },
    ];
    if (skill.scope !== "plugin")
      items.push({
        label: "Remove skill…",
        destructive: true,
        separated: true,
        onselect: () => {
          removing = skill;
        },
      });
    return items;
  }

  // ---- Add form
  let from = $state<SkillFrom>("path");
  let value = $state("");
  let extra = $state("");
  let target = $state<SkillTarget>("project");
  let rename = $state("");
  let preview = $state<SkillPreview | null>(null);
  let previewNote = $state<string | null>(null);
  let registry = $state<SkillRegistryEntry[]>([]);
  let addError = $state<string | null>(null);
  let adding = $state(false);

  function startAdd(): void {
    from = "path";
    value = "";
    extra = "";
    target = "project";
    rename = "";
    preview = null;
    previewNote = null;
    addError = null;
    settingsNav.openAdd();
  }

  let timer: ReturnType<typeof setTimeout> | null = null;
  function refresh(): void {
    addError = null;
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(() => {
      if (from === "registry" && extra === "") {
        void workspace.client
          .skillsSearch(value.trim() === "" ? null : value)
          .then((result) => {
            registry = result.status === "ok" ? result.value : [];
          });
      }
      const source = skillSource(from, value, extra);
      if (source === null) {
        preview = null;
        previewNote = null;
        return;
      }
      void workspace.client.skillsPreview(source).then((result) => {
        if (result.status === "ok") {
          preview = result.value;
          previewNote = null;
        } else {
          preview = null;
          previewNote = result.reason;
        }
      });
    }, 200);
  }

  $effect(() => {
    if (detail?.kind === "add" && from === "registry") refresh();
  });

  const chosenName = $derived(
    rename.trim() !== "" ? rename.trim() : (preview?.name ?? ""),
  );
  const renameProblem = $derived(
    rename.trim() === ""
      ? preview?.name_taken === true
        ? "A skill with this name exists. Give it another name."
        : null
      : !validName(rename.trim())
        ? "Use letters, digits, - and _ only."
        : list?.skills.some((s) => s.name === rename.trim()) === true
          ? "That name is taken too."
          : null,
  );

  async function add(): Promise<void> {
    const source = skillSource(from, value, extra);
    if (source === null || preview === null) {
      addError = previewNote ?? "Say where the skill comes from first.";
      return;
    }
    if (renameProblem !== null) {
      addError = renameProblem;
      return;
    }
    adding = true;
    const result = area.apply(
      await workspace.client.skillsAdd(
        source,
        target,
        rename.trim() === "" ? null : rename.trim(),
      ),
    );
    adding = false;
    if (result.status === "refused") {
      addError = result.reason;
      return;
    }
    toasts.show({ tone: "info", message: `Added ${chosenName}.` });
    settingsNav.openItem("skills", chosenName);
  }

  const froms: readonly { value: SkillFrom; label: string; short: string }[] = [
    { value: "path", label: "Folder or SKILL.md", short: "Folder" },
    { value: "git", label: "Git URL", short: "Git" },
    { value: "registry", label: "skills.sh", short: "skills.sh" },
  ];
</script>

{#snippet actions()}
  {#if !viewport.compact}
    <button
      type="button"
      disabled={area.reloading || list === null}
      onclick={() => void workspace.reloadSkills()}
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
    {viewport.compact ? "+ Add" : "+ Add skill"}
  </button>
{/snippet}

{#snippet itemDetail(skill: SkillView)}
  <DetailFrame
    title={skill.name}
    onclose={() => {
      settingsNav.closeDetail();
    }}
  >
    <div class="well row">
      <span class="text">
        <span class="strong" id="offer-label">Offered to models</span>
        <span class="small" id="offer-help">Off skills are never offered.</span>
      </span>
      <Toggle
        labelId="offer-label"
        helperId="offer-help"
        checked={skill.enabled}
        onchange={(on: boolean) => void setEnabled(skill, on)}
      />
    </div>
    {#if skill.problem !== null}
      <p class="alert"><span aria-hidden="true">✗ </span>{skill.problem}</p>
    {/if}
    {#if skill.description !== ""}<p class="lead">{skill.description}</p>{/if}
    <Facts
      rows={[
        { term: "Lives in", value: skillFolder(skill), mono: true },
        { term: "Scope", value: skillScopeName(skill) },
      ]}
    />
    <div class="file">
      <span class="small">SKILL.md</span>
      <pre class="body">{body ?? "Reading…"}</pre>
    </div>
    {#snippet footer()}
      {#if skill.scope !== "plugin"}
        <button
          type="button"
          class="danger lead"
          onclick={() => {
            removing = skill;
          }}
        >
          Remove skill…
        </button>
      {/if}
      <button type="button" onclick={() => void copyText(skillFolder(skill))}>
        Copy path
      </button>
    {/snippet}
  </DetailFrame>
{/snippet}

{#snippet addForm()}
  <DetailFrame
    title="Add a skill"
    mono={false}
    onclose={() => {
      settingsNav.closeDetail();
    }}
  >
    <div class="from">
      <span class="label-strong" id="skill-from">From</span>
      <SegmentedControl
        legend="From"
        stretch
        options={froms}
        value={from}
        onchange={(next: SkillFrom) => {
          from = next;
          value = "";
          extra = "";
          preview = null;
          previewNote = null;
        }}
      />
    </div>
    {#if from === "path"}
      <FormField
        label="Folder or file"
        for="skill-value"
        help={previewNote ??
          (preview === null
            ? "A folder that holds SKILL.md, or the file itself."
            : "Found SKILL.md with a name and a description.")}
        tone={previewNote !== null
          ? "alert"
          : preview === null
            ? "muted"
            : "added"}
      >
        <input
          id="skill-value"
          type="text"
          data-autofocus
          spellcheck="false"
          placeholder="~/Downloads/strict-review"
          aria-describedby="skill-value-help"
          {value}
          oninput={(event) => {
            value = event.currentTarget.value;
            refresh();
          }}
        />
      </FormField>
    {:else if from === "git"}
      <FormField
        label="Git URL"
        for="skill-value"
        help={previewNote ??
          "https://, ssh:// or git@ address of a repository."}
        tone={previewNote !== null ? "alert" : "muted"}
      >
        <input
          id="skill-value"
          type="text"
          spellcheck="false"
          placeholder="https://github.com/you/skills.git"
          aria-describedby="skill-value-help"
          {value}
          oninput={(event) => {
            value = event.currentTarget.value;
            refresh();
          }}
        />
      </FormField>
      <FormField
        label="Skill folder (optional)"
        for="skill-extra"
        help="When the repository holds several skills."
      >
        <input
          id="skill-extra"
          type="text"
          spellcheck="false"
          aria-describedby="skill-extra-help"
          value={extra}
          oninput={(event) => {
            extra = event.currentTarget.value;
            refresh();
          }}
        />
      </FormField>
    {:else}
      <FormField
        label="Search skills.sh"
        for="skill-search"
        help={previewNote ?? "The most installed show first."}
        tone={previewNote !== null ? "alert" : "muted"}
      >
        <input
          id="skill-search"
          type="text"
          spellcheck="false"
          aria-describedby="skill-search-help"
          value={extra === "" ? value : value}
          oninput={(event) => {
            value = event.currentTarget.value;
            extra = "";
            refresh();
          }}
        />
      </FormField>
      {#if registry.length > 0}
        <Choices
          legend="Pick one"
          value={extra === "" ? "" : `${extra}|${value}`}
          options={registry.map((entry) => ({
            value: `${entry.source}|${entry.skill_id}`,
            label: entry.name,
            detail: `${entry.source} · ${entry.installs.toLocaleString("en-US")} installs`,
          }))}
          onchange={(next: string) => {
            const [source = "", id = ""] = next.split("|");
            extra = source;
            value = id;
            refresh();
          }}
        />
      {/if}
    {/if}
    {#if preview?.name_taken === true}
      <FormField
        label="Name"
        for="skill-name"
        help={renameProblem ?? "Letters, digits, - and _ only."}
        tone={renameProblem === null ? "muted" : "alert"}
      >
        <input
          id="skill-name"
          type="text"
          spellcheck="false"
          aria-describedby="skill-name-help"
          value={rename}
          oninput={(event) => {
            rename = event.currentTarget.value;
          }}
        />
      </FormField>
    {/if}
    <Choices
      legend="Add to"
      value={target}
      options={[
        {
          value: "project",
          label: "This project",
          detail: `${inWorkspace(list?.project_dir ?? ".jev/skills", list?.workspace ?? "")}/${chosenName || "…"}`,
        },
        ...(list?.user_dir === null || list === null
          ? []
          : [
              {
                value: "user" as const,
                label: "You, every project",
                detail: `${list.user_dir}/${chosenName || "…"}`,
              },
            ]),
      ]}
      onchange={(next: SkillTarget) => {
        target = next;
      }}
    />
    {#if preview !== null}
      <div class="file">
        <span class="small">Preview · SKILL.md</span>
        <div class="well">
          <span class="mono strong">{chosenName}</span>
          <span class="small">{preview.description}</span>
          <span class="small">
            {preview.files}
            {preview.files === 1 ? "file" : "files"}{preview.skipped > 0
              ? `, ${String(preview.skipped)} left out (not text)`
              : ""}
          </span>
        </div>
      </div>
    {/if}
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
        {adding ? "Adding…" : "Add skill"}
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
  <PageHead page="skills" scope {actions} />
{/snippet}

<WorkspaceLayout
  head={pageHead}
  detail={detail?.kind === "add" || selected !== null ? detailSlot : null}
>
  {#if area.current.state === "ready" && list !== null}
    {#if list.skills.length === 0}
      <ListState
        page="skills"
        state="empty"
        noun="skills"
        about="Skills are instructions an agent picks up when a task fits, such as how to review a pull request. Add one from a folder, a git URL or skills.sh."
      >
        {#snippet actions()}
          <button type="button" class="primary" onclick={startAdd}>
            + Add skill
          </button>
          <button type="button" onclick={() => void workspace.reloadSkills()}>
            ↻ Reload
          </button>
        {/snippet}
      </ListState>
    {:else}
      <Toolbar
        placeholder="Filter skills"
        {text}
        chips={skillFilters(list)}
        value={filter}
        compactKeep={["all", "on", "problems"]}
        ontext={(next: string) => {
          text = next;
        }}
        onfilter={(next: SkillFilter) => {
          filter = next;
        }}
      />
      {#if area.reloading}
        <Banner>
          <StatusChip kind="checking" label="" /> Reading every skill from disk again…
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
                workspace.dismiss("skills");
              }}
            >
              Dismiss
            </button>
          {/snippet}
        </Banner>
      {/if}
      {@const groups = skillGroups(list, filter, text)}
      {#if groups.length === 0}
        <p class="none">No skills match.</p>
      {/if}
      {#each groups as group (group.key)}
        <GroupPanel
          title={group.title}
          file={viewport.compact ? "" : group.file}
          purpose={viewport.compact ? "" : group.purpose}
        >
          {#each group.items as skill (skill.name)}
            <ItemRow
              name={skill.name}
              selected={selected?.name === skill.name}
              onopen={() => {
                settingsNav.openItem("skills", skill.name);
              }}
              onmenu={() => {
                menuFor = skill.name;
              }}
            >
              {#snippet sub()}
                {#if changed.includes(skill.name)}<Tag tone="stale">
                    ◆ Changed
                  </Tag>{:else if skill.scope === "plugin" && skill.plugin !== null}<Tag>
                    {skill.plugin}
                  </Tag>{/if}
                {#if skill.problem !== null}
                  <span class="reason alert">
                    <span aria-hidden="true">✗ </span>{skill.problem}
                  </span>
                {:else}
                  <span class="reason">{skill.description}</span>
                {/if}
              {/snippet}
              {#snippet actions()}
                <Toggle
                  label="Offer {skill.name} to models"
                  checked={skill.enabled}
                  onchange={(on: boolean) => void setEnabled(skill, on)}
                />
                <RowMenu
                  name={skill.name}
                  items={menu(skill)}
                  strong={selected?.name === skill.name}
                  trigger={!viewport.compact}
                  bind:open={
                    () => menuFor === skill.name,
                    (next: boolean) => {
                      menuFor = next ? skill.name : null;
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
      page="skills"
      state={area.current.unsupported ? "unsupported" : "error"}
      noun="skills"
      onretry={() => void area.load()}
    />
  {:else}
    <ListState page="skills" state="loading" noun="skills" />
  {/if}
</WorkspaceLayout>

{#if removing !== null}
  {@const skill = removing}
  <Dialog
    v3
    title="Remove {skill.name}?"
    role="alertdialog"
    onclose={() => {
      removing = null;
    }}
  >
    <p>
      Its folder is deleted: <span class="mono">{skillFolder(skill)}</span>.
      Turns that already started keep it.
    </p>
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
        onclick={() => void remove(skill)}
      >
        Remove skill
      </button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .well {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-3);
    background: var(--color-desk);
    border-radius: var(--radius-tile);
  }

  .well.row {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-2-5) var(--space-3);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: var(--rule);
  }

  .strong {
    font-size: var(--text-sm);
    font-weight: var(--text-sm-weight-strong);
  }

  .label-strong {
    font-size: var(--text-sm);
    font-weight: var(--text-md-weight-strong);
  }

  .from {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
  }

  .small {
    color: var(--color-muted);
    font-size: var(--text-micro);
    line-height: var(--text-micro-line);
  }

  .lead {
    color: var(--color-text);
    font-size: var(--text-md);
    line-height: var(--line-21);
  }

  .file {
    display: flex;
    flex-direction: column;
    gap: var(--space-1-5);
  }

  .body {
    margin: 0;
    padding: var(--space-2-5) var(--space-3);
    overflow-x: auto;
    color: var(--color-muted);
    border: var(--rule) solid var(--color-rule);
    border-radius: var(--radius-tile);
    font-family: var(--font-mono);
    font-size: var(--text-micro);
    line-height: var(--line-18);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .reason {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .alert {
    color: var(--color-alert);
  }

  .ok-mark {
    color: var(--color-added);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .none {
    color: var(--color-muted);
  }
</style>
