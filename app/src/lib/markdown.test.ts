import { expect, test } from "bun:test";
import { renderMarkdown } from "./markdown";

test("renders common Markdown without accepting raw HTML or unsafe links", () => {
  expect(renderMarkdown("# Hi\n\n**bold** and `code`\n\n- one\n- two")).toBe("<h1>Hi</h1><p><strong>bold</strong> and <code>code</code></p><ul><li>one</li><li>two</li></ul>");
  expect(renderMarkdown('<script>alert(1)</script> [bad](javascript:alert(1))')).toBe("<p>&lt;script&gt;alert(1)&lt;/script&gt; [bad](javascript:alert(1))</p>");
  expect(renderMarkdown("[safe](https://omi.me)")).toBe('<p><a href="https://omi.me/" target="_blank" rel="noreferrer">safe</a></p>');
});
