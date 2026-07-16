import { expect, test } from "bun:test";
import { parseConversationSearchHints } from "./conversation-search-hints";

test("keeps three usable generated conversation hints", () => {
  expect(JSON.stringify(parseConversationSearchHints("1. Find the planning conversation\n- Review project discussion\n\"Show recent decisions\"\nextra"))).toBe(JSON.stringify([
    "Find the planning conversation",
    "Review project discussion",
    "Show recent decisions",
  ]));
});
