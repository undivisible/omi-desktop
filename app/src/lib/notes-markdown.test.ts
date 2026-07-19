import { expect, test } from "bun:test";
import { markdownToEditableHtml } from "./notes-markdown";

test("renders persisted Markdown into the live editor", () => {
  expect(markdownToEditableHtml("# Heading\n\n**bold**\n\n- one\n- two")).toBe("<h1>Heading</h1><p><strong>bold</strong></p><ul><li>one</li><li>two</li></ul>");
});

test("renders block commands persisted from the live editor", () => {
  expect(markdownToEditableHtml("#### Heading\n\n---\n\n> Quoted")).toBe("<h4>Heading</h4><hr><blockquote>Quoted</blockquote>");
});
