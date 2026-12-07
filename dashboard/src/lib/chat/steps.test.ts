import { describe, expect, it } from "vitest";
import type { ChatToolCall } from "../ipc/chat-bindings/ChatToolCall";
import {
  bookkeepingLine,
  classify,
  editsLine,
  commandStatus,
  exitCode,
  groupSteps,
  isLookingCommand,
  readLine,
  readStatus,
  stepCounts,
  stepLabel,
  type StepRow,
} from "./steps";

const t = (
  summary: string,
  ok: boolean | null = true,
  output: string | null = null,
): ChatToolCall => ({ summary, ok, output_preview: output, edit: null });

describe("turn steps", () => {
  it("tells commands that only look from ones that change or test", () => {
    expect(isLookingCommand("git status")).toBe(true);
    expect(isLookingCommand("rg -n theme src | head -20")).toBe(true);
    expect(isLookingCommand("ls src 2>/dev/null && cat a.ts")).toBe(true);
    expect(isLookingCommand("sed -n 1,20p a.ts")).toBe(true);
    expect(isLookingCommand("sed -i s/a/b/ a.ts")).toBe(false);
    expect(isLookingCommand("cat a > b")).toBe(false);
    expect(isLookingCommand("git commit -m x")).toBe(false);
    expect(isLookingCommand("pnpm test")).toBe(false);
    expect(isLookingCommand("")).toBe(false);
    expect(isLookingCommand('rg -n "a|b > c" src/')).toBe(true);
    expect(isLookingCommand("which dsh || true; env | grep -i deepseek")).toBe(
      true,
    );
  });

  it("classifies by tool name, MCP tools by their last part", () => {
    expect(classify(t("Read src/a.ts"))).toEqual({
      kind: "read",
      read: "file",
    });
    expect(classify(t("Grep theme"))).toEqual({ kind: "read", read: "search" });
    expect(classify(t("Bash git diff"))).toEqual({
      kind: "read",
      read: "command",
    });
    expect(classify(t("Bash pnpm test"))).toEqual({ kind: "command" });
    expect(classify(t("Edit src/a.ts"))).toEqual({ kind: "edit" });
    expect(classify(t("mcp__jev__delegate Move x"))).toEqual({
      kind: "handoff",
    });
    expect(classify(t("mcp__github__get_pr 2598"))).toEqual({ kind: "other" });
  });

  it("groups consecutive read-only calls into one row and keeps each changing command", () => {
    const rows = groupSteps([
      t("Read a.ts"),
      t("Read b.ts"),
      t("Grep x"),
      t("Bash git status"),
      t("Bash pnpm tsc", false, "Exit code 2\nerror TS2322"),
      t("Read c.ts"),
      t("Bash pnpm test", true),
    ]);
    expect(rows.map((r) => r.kind)).toEqual([
      "read",
      "command",
      "read",
      "command",
    ]);
    const first = rows[0];
    if (first?.kind !== "read") throw new Error("expected a read row");
    expect(readLine(first)).toEqual({
      verb: "Read",
      details: ["2 files", "searched 1", "ran 1 command"],
    });
    expect(readLine(first, true).details).toContain("ran 1");
    expect(readStatus(first)).toBe("exit 0");
    const failed = rows[1];
    if (failed?.kind !== "command") throw new Error("expected a command row");
    expect(failed.exit).toBe(2);
    expect(commandStatus(failed)).toBe("exit 2");
    expect(stepCounts(rows)).toBe("read 3 · ran 3 · search 1");
  });

  it("marks a live call with no result as running, and an old one as unreported", () => {
    const live = groupSteps([t("Read a.ts", null)], true)[0];
    const old = groupSteps([t("Read a.ts", null)], false)[0];
    if (live?.kind !== "read" || old?.kind !== "read")
      throw new Error("read rows");
    expect(live.state).toBe("running");
    expect(readStatus(live)).toBe("reading 1");
    expect(old.state).toBe("plain");
    expect(readStatus(old)).toBe("");
  });

  it("takes an edit's path and line counts from its diff", () => {
    const rows = groupSteps([
      {
        summary: "Edit src/a.ts",
        ok: true,
        output_preview: null,
        edit: { path: "src/a.ts", removed: ["x"], added: ["y", "z"] },
      },
    ]);
    expect(rows[0]).toMatchObject({
      kind: "edit",
      path: "src/a.ts",
      added: 2,
      removed: 1,
    });
  });

  it("reads exit codes only from what the output says", () => {
    expect(exitCode(t("Bash x", true))).toBe(0);
    expect(exitCode(t("Bash x", false, "exit status: 1"))).toBe(1);
    expect(exitCode(t("Bash x", false, "boom"))).toBeNull();
    const row = groupSteps([t("Bash make", false, "boom")])[0];
    if (row?.kind !== "command") throw new Error("command row");
    expect(commandStatus(row)).toBe("failed");
  });

  it("names a group without files by its first kind", () => {
    const rows = groupSteps([t("Grep a"), t("Glob b")]);
    const row = rows[0];
    if (row?.kind !== "read") throw new Error("read row");
    expect(readLine(row)).toEqual({
      verb: "Searched",
      details: ["2 searches"],
    });
    const ran = groupSteps([t("Bash ls")])[0];
    if (ran?.kind !== "read") throw new Error("read row");
    expect(readLine(ran)).toEqual({ verb: "Ran", details: ["1 command"] });
  });
});

describe("step labels", () => {
  const tool = t("x");
  it("names each step in a few words", () => {
    expect(
      stepLabel({
        kind: "read",
        files: 9,
        searches: 0,
        commands: 0,
        state: "done",
        failed: 0,
        tools: [],
      }),
    ).toMatch(/^Read 9/);
    expect(
      stepLabel({
        kind: "edit",
        path: "src/lib/a.ts",
        added: 4,
        removed: 1,
        state: "done",
        tool,
      }),
    ).toBe("a.ts +4 −1");
    expect(
      stepLabel({
        kind: "command",
        command: "pnpm test",
        state: "running",
        exit: null,
        tool,
      }),
    ).toBe("pnpm test");
    expect(
      stepLabel({ kind: "handoff", brief: "Write tests", state: "done", tool }),
    ).toBe("Write tests");
    expect(
      stepLabel({
        kind: "other",
        verb: "Asked",
        detail: "",
        state: "plain",
        tool,
      }),
    ).toBe("Asked");
  });
});

describe("calm grouping of a long turn", () => {
  const edit = (path: string | null, added = 0, removed = 0): ChatToolCall => ({
    summary: path === null ? "Edit" : `Edit ${path}`,
    ok: null,
    output_preview: null,
    edit:
      path === null || added + removed === 0
        ? null
        : {
            path,
            added: Array<string>(added).fill("+"),
            removed: Array<string>(removed).fill("-"),
          },
  });

  it("folds edits between two commands into one row, even with no paths", () => {
    const rows = groupSteps([
      t("update_steps", null),
      t("view_file /w/a.ts", null),
      edit(null),
      edit(null),
      t("view_file /w/b.ts", null),
      edit(null),
      t("manage_task", null),
      edit(null),
      t("Bash cargo test", null),
    ]);
    expect(rows.map((r) => r.kind)).toEqual([
      "read",
      "edits",
      "command",
      "bookkeeping",
    ]);
    const edits = rows[1];
    if (edits?.kind !== "edits") throw new Error("edits row");
    expect(editsLine(edits)).toEqual({ verb: "Edited", details: "4 files" });
    expect(edits.files.every((f) => f.path === null)).toBe(true);
    const read = rows[0];
    if (read?.kind !== "read") throw new Error("read row");
    expect(read.files).toBe(2);
    const quiet = rows[3];
    if (quiet?.kind !== "bookkeeping") throw new Error("bookkeeping row");
    expect(bookkeepingLine(quiet).details).toBe("updated 2 times");
  });

  it("counts each named file once and sums its lines", () => {
    const rows = groupSteps([
      edit("src/a.ts", 3, 1),
      edit("src/b.ts", 2, 0),
      edit("src/a.ts", 1, 1),
    ]);
    const row = rows[0];
    if (row?.kind !== "edits") throw new Error("edits row");
    expect(row.files.map((f) => [f.path, f.added, f.removed])).toEqual([
      ["src/a.ts", 4, 2],
      ["src/b.ts", 2, 0],
    ]);
    expect([row.added, row.removed]).toEqual([6, 2]);
    expect(stepCounts(rows)).toBe("edited 2");
  });

  it("shows one live progress row, not a dot per settled call", () => {
    const rows = groupSteps(
      [t("Read a.ts", null), edit(null), edit(null), t("Read b.ts", null)],
      true,
    );
    const read: StepRow | undefined = rows[0];
    const edits: StepRow | undefined = rows[1];
    if (read?.kind !== "read" || edits?.kind !== "edits")
      throw new Error("rows");
    // Only the newest call can still be running; the edits are settled.
    expect(edits.state).toBe("plain");
    expect(read.state).toBe("running");
    expect(readStatus(read)).toBe("reading 1");
  });

  it("shows a command once however often it ran, with its latest status", () => {
    const rows = groupSteps(
      [
        t("Bash cargo clippy", false, "exit status: 1"),
        t("Read a.ts"),
        t("Bash cargo clippy", null),
        t("Bash cargo test", null),
      ],
      true,
    );
    const commands = rows.filter((r) => r.kind === "command");
    expect(commands.map((c) => [c.command, c.runs, c.state])).toEqual([
      ["cargo clippy", 2, "running"],
      ["cargo test", 1, "running"],
    ]);
  });
});
