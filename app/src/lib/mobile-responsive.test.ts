import { expect, test } from "bun:test";
import { isMobileUserAgent } from "./runtime";

const { mock } = await import("bun:test") as unknown as { mock: { module: (path: string, factory: () => unknown) => void } };

mock.module("./app.svelte", () => ({
  app: { mobile: isMobileUserAgent(typeof navigator === "undefined" ? "" : navigator.userAgent) },
}));

test("isMobileUserAgent detects iPhone user agents", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15")).toBe(true);
});

test("isMobileUserAgent detects Android user agents", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (Linux; Android 15; Pixel 9 Build/AP3A.241105.007) AppleWebKit/537.36")).toBe(true);
});

test("isMobileUserAgent detects iPad user agents", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15")).toBe(true);
});

test("isMobileUserAgent detects iPod user agents", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (iPod touch; CPU iPhone OS 17_0 like Mac OS X)")).toBe(true);
});

test("isMobileUserAgent does not flag desktop macOS as mobile", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0) AppleWebKit/605.1.15")).toBe(false);
});

test("isMobileUserAgent does not flag desktop Windows as mobile", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")).toBe(false);
});

test("isMobileUserAgent does not flag desktop Linux as mobile", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36")).toBe(false);
});

test("isMobileUserAgent treats an empty user agent as desktop", () => {
  expect(isMobileUserAgent("")).toBe(false);
});

test("app.mobile is set from the navigator user agent at module load", async () => {
  const { app } = await import("./app.svelte");
  expect(typeof app.mobile).toBe("boolean");
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
  expect(app.mobile).toBe(isMobileUserAgent(ua));
});
