// @vitest-environment jsdom
// Claude C1 window: totals of more than one provider (T-C1-19, 20), written by the test agent from claude1-neutral-tests.md.
import { describe, expect, test } from "vitest";
import {
  chatInfo,
  note,
  openChat,
  push,
  setup,
  useComponentEnv,
} from "./harness";

useComponentEnv();

function totals(provider: string, calls: number) {
  return {
    provider,
    calls,
    inputTokens: calls * 1000,
    cachedInputTokens: 0,
    outputTokens: 7,
  };
}

const gemini = totals("gemini", 4);

describe("the status line's usage (N13, NN2)", () => {
  test("T-C1-20 a provider the window doesn't know changes nothing", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle", 0)];
    });
    await openChat(s, "c1");
    const line = () => document.querySelector(".statusbar")?.textContent ?? "";
    const say = async (providers: ReturnType<typeof totals>[]) => {
      await push(s, [note("usage.totals", { day: "2026-12-31", providers })]);
      return line();
    };

    const alone = await say([gemini]);
    expect(alone).toContain("4 calls · 4k in (0 cached) · 7 out");
    const future = totals("future", 900);
    const claude = totals("claude", 60);
    for (const providers of [
      [future, gemini],
      [gemini, future, future],
    ]) {
      expect(await say(providers)).toBe(alone);
    }

    // Claude C5 U1: a known provider shows beside Gemini, still without the unknown one.
    const both = await say([gemini, claude]);
    expect(both).toContain("Gemini 4 calls");
    expect(both).toContain("Claude 60 calls");
    expect(await say([future, claude, gemini, future])).toBe(both);

    const without = await say([future]);
    expect(without).not.toContain("calls");
    expect(without).toContain("Connected");
    expect(await say([gemini])).toBe(alone);
  });

  test("one call is not called calls", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle", 0)];
    });
    await openChat(s, "c1");
    const providers = [totals("gemini", 1), totals("claude", 1)];
    await push(s, [note("usage.totals", { day: "2026-12-31", providers })]);
    const line = document.querySelector(".statusbar")?.textContent ?? "";
    expect(line).toContain("Gemini 1 call ·");
    expect(line).toContain("Claude 1 call ·");
  });
});
