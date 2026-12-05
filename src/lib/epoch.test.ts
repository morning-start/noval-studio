import { describe, expect, it } from "vitest";
import { guardEpoch } from "./epoch";

describe("epoch guard", () => {
  it("只有同一个 epoch 才允许写", () => {
    expect(guardEpoch(3, 3)).toBe(true);
    expect(guardEpoch(4, 3)).toBe(false);
  });
});
