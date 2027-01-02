// @vitest-environment jsdom
// The usage line with two providers (claude5-window-tests.md T-C5-24, 25), written by the test agent.
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ProviderUsage } from "../generated/ProviderUsage";
import {
  HELIUM,
  OPUS,
  SONNET,
  type Win,
  infoOf,
  key,
  pick,
  text,
  win,
} from "./claude5-fixtures";
import { c } from "./claude5-copy";
import { note, openChat, push, useComponentEnv } from "./harness";

useComponentEnv();

const GEMINI: ProviderUsage = {
  provider: "gemini",
  calls: 184,
  inputTokens: 2_300_000,
  cachedInputTokens: 1_100_000,
  outputTokens: 48_200,
  room: "open",
};
const CLAUDE: ProviderUsage = {
  provider: "claude",
  calls: 31,
  inputTokens: 640_000,
  cachedInputTokens: 510_000,
  cacheWriteTokens: 92_000,
  outputTokens: 12_400,
  room: "open",
};
const ofGemini = {
  calls: "184",
  in: "2.3M",
  cached: "1.1M",
  out: "48.2k",
};
const ofClaude = {
  calls: "31",
  in: "640k",
  cached: "510k",
  written: "92k",
  out: "12.4k",
};
const BOTH_G = c("use.gemini", ofGemini);
const BOTH_C = c("use.claude", ofClaude);
const ONE_G = BOTH_G.replace("Gemini ", "");

const usage = () => document.querySelector<HTMLElement>(".statusbar .usage");
// The numbers after the button's word (b6 G1).
const parts = (): string[] => {
  const [word, ...all] = [...(usage()?.children ?? [])].map(text);
  expect(word).toBe(usage() === null ? undefined : "Usage");
  return all;
};
const say = (w: Win, providers: ProviderUsage[]) =>
  push(w, [note("usage.totals", { day: "2026-12-31", providers })]);

describe("T-C5-24 one provider, two providers (U1, U2)", () => {
  test("only Gemini: today's line, whatever model the chat is on", async () => {
    for (const model of [HELIUM, OPUS, null]) {
      document.body.innerHTML = "";
      const s = await win({ model, keys: ["gemini", "claude"] });
      await say(s, [GEMINI]);
      expect(parts()).toEqual([ONE_G]);
      await say(s, [GEMINI, { ...CLAUDE, calls: 0 }]);
      expect(parts()).toEqual([ONE_G]);
    }
  });

  test("only Claude: its own numbers, with what was written", async () => {
    const s = await win({ model: OPUS });
    await say(s, [CLAUDE]);
    expect(parts()).toEqual([c("use.claudeOnly", ofClaude)]);
  });

  test("both: the open chat's provider first, each with its own numbers, and the order follows the chat", async () => {
    const s = await win({ others: [infoOf("c2", SONNET)] });
    for (const order of [
      [GEMINI, CLAUDE],
      [CLAUDE, GEMINI],
    ]) {
      await openChat(s, "c1");
      await say(s, order);
      expect(parts()).toEqual([BOTH_G, BOTH_C]);
      await openChat(s, "c2");
      expect(parts()).toEqual([BOTH_C, BOTH_G]);
    }
    await pick(c("menu.gemini"));
    await key("Escape");
    expect(parts()).toEqual([BOTH_G, BOTH_C]);
    expect(usage()?.title).toBe(`${BOTH_G}\n${BOTH_C}`);
  });

  test("nothing written, and nothing said about it", async () => {
    const s = await win({ model: OPUS });
    await say(s, [{ ...CLAUDE, cacheWriteTokens: 0 }]);
    expect(parts()).toEqual([
      c("use.claudeOnly", { ...ofClaude, written: "0" }),
    ]);
    const unsaid = { ...CLAUDE };
    delete unsaid.cacheWriteTokens;
    for (const one of [unsaid, { ...unsaid, cacheWriteTokens: null }]) {
      await say(s, [one]);
      expect(parts()).toEqual([
        c("use.claudeOnly", ofClaude).replace(", 92k written", ""),
      ]);
    }
  });

  test("no use yet, and a new day", async () => {
    const s = await win();
    expect(parts()).toEqual([]);
    await say(s, [GEMINI, CLAUDE]);
    await say(s, []);
    expect(parts()).toEqual([]);
  });
});

describe("T-C5-24 a narrow window", () => {
  const wide = window.innerWidth;
  const size = (innerWidth: number) => {
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: innerWidth,
    });
  };
  beforeEach(() => {
    size(720);
  });
  afterEach(() => {
    size(wide);
  });

  test("the tooltip holds both, the open chat's first", async () => {
    const s = await win({ model: OPUS });
    await say(s, [GEMINI, CLAUDE]);
    const bar = document.querySelector<HTMLElement>(".status-line.narrow");
    expect(bar?.title.startsWith(`${BOTH_C}\n${BOTH_G}`)).toBe(true);
  });
});

test("T-C5-25 numbers of an older daemon, and a provider the window doesn't know", async () => {
  const s = await win();
  const error = vi.spyOn(console, "error");
  await say(s, [
    { ...GEMINI, provider: "other" },
    GEMINI,
    { ...GEMINI, provider: "constructor" },
  ]);
  expect(parts()).toEqual([ONE_G]);
  expect(text(document.querySelector(".statusbar"))).not.toMatch(
    /NaN|undefined|written|other/,
  );
  expect(error).not.toHaveBeenCalled();
});
