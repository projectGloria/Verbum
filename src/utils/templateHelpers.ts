import type { ConflictIssue, ConflictKind, Snippet } from "../types";

export const VARIABLE_TOKENS: Array<{
  label: string;
  token: string;
  hint: string;
}> = [
  { label: "Date", token: "{{date:%Y-%m-%d}}", hint: "Current date (ISO)" },
  { label: "Time", token: "{{time:%H:%M}}", hint: "Current 24h time" },
  { label: "Clipboard", token: "{{clipboard}}", hint: "Latest clipboard text" },
  { label: "Cursor $|$", token: "$|$", hint: "Move caret here after paste" },
  {
    label: "Form Field",
    token: "{{form:field|type=text|label=Field}}",
    hint: "Interactive prompt field",
  },
  {
    label: "Nested",
    token: "{{snippet:;date}}",
    hint: "Embed another snippet",
  },
  {
    label: "JS",
    token: "{{js:clipboard.trim().toUpperCase()}}",
    hint: "Sandboxed JavaScript",
  },
  {
    label: "Shell",
    token: "{{shell:git branch --show-current}}",
    hint: "Opt-in PowerShell output",
  },
  {
    label: "HTTP",
    token: "{{http:GET https://api.github.com/zen}}",
    hint: "Opt-in HTTP GET",
  },
];

export function normalizeTriggerList(
  existing: string[],
  rawInput: string
): string[] {
  const parts = rawInput
    .split(/[\n,]+/)
    .map((t) => t.trim())
    .filter((t) => t.length > 0);
  const next = [...existing];
  for (const part of parts) {
    if (!next.includes(part)) {
      next.push(part);
    }
  }
  return next;
}

export function insertTokenAtCursor(
  body: string,
  selectionStart: number,
  selectionEnd: number,
  token: string
): { nextBody: string; nextCaret: number } {
  const start = Math.max(0, Math.min(selectionStart, body.length));
  const end = Math.max(start, Math.min(selectionEnd, body.length));
  const nextBody = body.slice(0, start) + token + body.slice(end);
  return {
    nextBody,
    nextCaret: start + token.length,
  };
}

export function snippetHasForm(snippet: Pick<Snippet, "body">): boolean {
  return snippet.body.includes("{{form:");
}

export function snippetUsesScripting(snippet: Pick<Snippet, "body">): boolean {
  return (
    snippet.body.includes("{{js:") ||
    snippet.body.includes("{{shell:") ||
    snippet.body.includes("{{http:")
  );
}

export function conflictBadgeLabel(kind: ConflictKind): string {
  switch (kind) {
    case "duplicate_trigger":
      return "Duplicate";
    case "prefix_shadow":
      return "Prefix Shadow";
    case "invalid_regex":
      return "Bad Regex";
    case "circular_snippet":
      return "Cycle";
  }
}

export function groupConflictsBySnippet(
  conflicts: ConflictIssue[]
): Record<string, ConflictIssue[]> {
  const map: Record<string, ConflictIssue[]> = {};
  for (const issue of conflicts) {
    if (!map[issue.snippet_id]) map[issue.snippet_id] = [];
    map[issue.snippet_id].push(issue);
    if (issue.other_snippet_id) {
      if (!map[issue.other_snippet_id]) map[issue.other_snippet_id] = [];
      map[issue.other_snippet_id].push(issue);
    }
  }
  return map;
}
