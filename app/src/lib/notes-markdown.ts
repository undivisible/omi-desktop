import { renderMarkdown } from "./markdown";

export function markdownToEditableHtml(markdown: string): string {
  return renderMarkdown(markdown);
}

export function editableHtmlToMarkdown(html: string): string {
  const root = document.createElement("div");
  root.innerHTML = html;
  const markdown = serialize(root);
  return markdown.endsWith("\n") && !markdown.endsWith("\n\n") ? markdown.slice(0, -1) : markdown;
}

function serialize(node: Node): string {
  if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? "";
  if (node.nodeType !== Node.ELEMENT_NODE) return "";
  const element = node as HTMLElement;
  const children = () => Array.from(element.childNodes, serialize).join("");
  const text = () => children().trim();
  switch (element.tagName.toLowerCase()) {
    case "div": return element.parentElement ? `${text()}\n` : children();
    case "p": return text() ? `${text()}\n` : "\n";
    case "br": return "\n";
    case "strong":
    case "b": return text() ? `**${text()}**` : "";
    case "em":
    case "i": return text() ? `*${text()}*` : "";
    case "del":
    case "s":
    case "strike": return text() ? `~~${text()}~~` : "";
    case "code": return element.parentElement?.tagName.toLowerCase() === "pre" ? element.textContent ?? "" : `\`${element.textContent ?? ""}\``;
    case "pre": return `\`\`\`\n${element.textContent?.replace(/\n$/, "") ?? ""}\n\`\`\`\n`;
    case "h1":
    case "h2":
    case "h3":
    case "h4":
    case "h5":
    case "h6": return `${"#".repeat(Number(element.tagName[1]))} ${text()}\n`;
    case "hr": return "---\n";
    case "blockquote": return text().split("\n").map((line) => `> ${line}`).join("\n") + "\n";
    case "a": {
      const href = element.getAttribute("href") ?? "";
      return /^https?:\/\//i.test(href) ? `[${text()}](${href})` : text();
    }
    case "ul":
    case "ol": return Array.from(element.children).map((item, index) => `${element.tagName === "OL" ? `${index + 1}.` : "-"} ${serialize(item).trim()}\n`).join("");
    case "li": return children();
    default: return children();
  }
}
