import { expect, test } from "bun:test";
import { downsampleToTargetRate } from "./mobile-audio";

test("downsamples audio buffers to the STT sample rate", () => {
  expect(downsampleToTargetRate(new Float32Array([0, 1, 0, 1]), 32_000).join(",")).toBe("0.5,0.5");
});
