// The Add forms' small rules: the environment box of a new server, and the skill source a
// form describes.

import type { McpEnvVar, SkillSource } from "./types";

/** `KEY=value`, one per line; blank lines are skipped. */
export function parseEnv(
  text: string,
): { ok: true; vars: McpEnvVar[] } | { ok: false; message: string } {
  const vars: McpEnvVar[] = [];
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i += 1) {
    const line = (lines[i] ?? "").trim();
    if (line === "") continue;
    const at = line.indexOf("=");
    const key = at < 0 ? "" : line.slice(0, at).trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key))
      return {
        ok: false,
        message: `Line ${String(i + 1)} isn't KEY=value.`,
      };
    vars.push({ key, value: line.slice(at + 1) });
  }
  return { ok: true, vars };
}

/** Where a new skill comes from, as the Add form asks. */
export type SkillFrom = "path" | "git" | "registry";

/** The source the form describes, or `null` while it is incomplete. */
export function skillSource(
  from: SkillFrom,
  value: string,
  extra: string,
): SkillSource | null {
  const text = value.trim();
  if (text === "") return null;
  switch (from) {
    case "path":
      return { kind: "path", path: text };
    case "git":
      return {
        kind: "git",
        url: text,
        skill: extra.trim() === "" ? null : extra.trim(),
      };
    case "registry":
      return extra.trim() === ""
        ? null
        : { kind: "registry", source: extra.trim(), skill_id: text };
  }
}

/** Letters, digits, `-` and `_`: what a server or skill may be called. */
export function validName(name: string): boolean {
  return /^[A-Za-z0-9_-]+$/.test(name);
}
