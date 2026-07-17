import { expect, test } from "bun:test";
import { playwrightMcpExtensionUrl } from "./browser-extension";

test("uses the native Playwright MCP extension listing", () => {
  expect(playwrightMcpExtensionUrl()).toBe(
    "https://chromewebstore.google.com/detail/playwright-mcp-bridge/mmlmfjhmonkocbjadbfplnigmagldckm",
  );
});
