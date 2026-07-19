import DOMPurify from "dompurify";

function escapeHtml(value: string) {
  return value.replace(/[&<>"']/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[character]!);
}

function sanitizeHtml(value: string): string {
  if (typeof window !== "undefined") {
    return DOMPurify.sanitize(value, { ALLOWED_TAGS: ["p", "br", "strong", "em", "del", "code", "pre", "a", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "blockquote", "hr"], ALLOWED_ATTR: ["href", "target", "rel"] });
  }
  return value.replace(/<script\b[^<]*(?:(?!<\/script>)<[^<]*)*<\/script>/gi, "").replace(/<[^>]+ on\w+="[^"]*"/gi, "");
}

function renderPlain(value: string) {
  return escapeHtml(value)
    .replace(/\*\*(.+?)\*\*|__(.+?)__/g, (_, bold, alternateBold) => `<strong>${bold || alternateBold}</strong>`)
    .replace(/~~(.+?)~~/g, "<del>$1</del>")
    .replace(/(?<!\*)\*([^*\n]+)\*(?!\*)|(?<!_)_([^_\n]+)_(?!_)/g, (_, emphasis, alternateEmphasis) => `<em>${emphasis || alternateEmphasis}</em>`);
}

function renderInline(value: string) {
  const token = /`([^`]+)`|\[([^\]]+)\]\(([^\s)]+)\)/g;
  let output = "";
  let index = 0;
  let match: RegExpExecArray | null;
  while ((match = token.exec(value))) {
    output += renderPlain(value.slice(index, match.index));
    if (match[1] !== undefined) {
      output += `<code>${escapeHtml(match[1])}</code>`;
    } else {
      try {
        const url = new URL(match[3]);
        output += url.protocol === "http:" || url.protocol === "https:"
          ? `<a href="${escapeHtml(url.href)}" target="_blank" rel="noreferrer">${renderPlain(match[2])}</a>`
          : renderPlain(match[0]);
      } catch {
        output += renderPlain(match[0]);
      }
    }
    index = token.lastIndex;
  }
  return output + renderPlain(value.slice(index));
}

export function renderMarkdown(markdown: string) {
  const lines = markdown.replace(/\r\n?/g, "\n").split("\n");
  const output: string[] = [];
  for (let index = 0; index < lines.length;) {
    const line = lines[index];
    if (!line.trim()) {
      index += 1;
      continue;
    }
    const fence = line.match(/^```[^`]*$/);
    if (fence) {
      const code: string[] = [];
      index += 1;
      while (index < lines.length && !/^```\s*$/.test(lines[index])) code.push(lines[index++]);
      if (index < lines.length) index += 1;
      output.push(`<pre><code>${escapeHtml(code.join("\n"))}</code></pre>`);
      continue;
    }
    if (/^-{3,}\s*$/.test(line)) {
      output.push("<hr>");
      index += 1;
      continue;
    }
    const heading = line.match(/^(#{1,6})\s+(.+)$/);
    if (heading) {
      output.push(`<h${heading[1].length}>${renderInline(heading[2])}</h${heading[1].length}>`);
      index += 1;
      continue;
    }
    if (line.startsWith("> ")) {
      const quote: string[] = [];
      while (index < lines.length && lines[index].startsWith("> ")) quote.push(lines[index++].slice(2));
      output.push(`<blockquote>${quote.map(renderInline).join("<br>")}</blockquote>`);
      continue;
    }
    const unordered = line.match(/^[-*+]\s+(.+)$/);
    const ordered = line.match(/^\d+\.\s+(.+)$/);
    if (unordered || ordered) {
      const pattern = unordered ? /^[-*+]\s+(.+)$/ : /^\d+\.\s+(.+)$/;
      const items: string[] = [];
      while (index < lines.length) {
        const item = lines[index].match(pattern);
        if (!item) break;
        items.push(`<li>${renderInline(item[1])}</li>`);
        index += 1;
      }
      output.push(`<${unordered ? "ul" : "ol"}>${items.join("")}</${unordered ? "ul" : "ol"}>`);
      continue;
    }
    const paragraph: string[] = [];
    while (index < lines.length && lines[index].trim() && !/^```|^#{1,6}\s+|^> |^[-*+]\s+|^\d+\.\s+|^-{3,}\s*$/.test(lines[index])) paragraph.push(lines[index++]);
    output.push(`<p>${paragraph.map(renderInline).join("<br>")}</p>`);
  }
  return sanitizeHtml(output.join(""));
}
