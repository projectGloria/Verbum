import { describe, expect, it } from "vitest";
import {
  conflictBadgeLabel,
  groupConflictsBySnippet,
  insertTokenAtCursor,
  normalizeTriggerList,
  snippetHasForm,
  snippetUsesScripting,
} from "../utils/templateHelpers";

describe("templateHelpers", () => {
  it("normalizes and deduplicates trigger chips", () => {
    expect(normalizeTriggerList([";hi"], " ;hello , ;hi , ;hey\n")).toEqual([
      ";hi",
      ";hello",
      ";hey",
    ]);
  });

  it("inserts template tokens at cursor selection", () => {
    const res = insertTokenAtCursor("Hello world", 6, 11, "{{clipboard}}");
    expect(res.nextBody).toBe("Hello {{clipboard}}");
    expect(res.nextCaret).toBe(6 + "{{clipboard}}".length);
  });

  it("detects form and script capabilities and maps conflicts", () => {
    expect(snippetHasForm({ body: "Hi {{form:name|type=text}}" })).toBe(true);
    expect(snippetUsesScripting({ body: "{{js:1+1}}" })).toBe(true);
    expect(snippetUsesScripting({ body: "plain text" })).toBe(false);
    expect(conflictBadgeLabel("prefix_shadow")).toBe("Prefix Shadow");

    const grouped = groupConflictsBySnippet([
      {
        kind: "duplicate_trigger",
        snippet_id: "s1",
        snippet_label: "One",
        other_snippet_id: "s2",
        other_snippet_label: "Two",
        trigger: ";x",
        message: "Dup",
      },
    ]);
    expect(grouped.s1).toHaveLength(1);
    expect(grouped.s2).toHaveLength(1);
  });
});
