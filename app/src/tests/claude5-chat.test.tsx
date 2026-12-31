// @vitest-environment jsdom
// Changes of model, retry lines and the notices of the checks in the chat (claude5-window-tests.md T-C5-19, 23; C3 J5), written by the test agent.
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ProviderId } from "../generated/ProviderId";
import type { RetryingReason } from "../generated/RetryingReason";
import { c } from "./claude5-copy";
import {
  HELIUM,
  HYDROGEN,
  LONG_MODEL,
  OPUS,
  SONNET,
  START,
  be,
  changed,
  message,
  reload,
  rowsShown,
  tell,
  win,
} from "./claude5-fixtures";
import { openFolds, settle, useComponentEnv } from "./harness";

useComponentEnv();

const O = c("menu.opus");
const now = (model: string) => c("chat.now", { model });
const waits = (
  provider: ProviderId | null,
  reason: RetryingReason = "rateLimited",
): ChatEvent => ({
  type: "retrying",
  attempt: 1,
  waitSeconds: 12,
  reason,
  ...(provider !== null && { provider }),
});

describe("T-C5-19 one small line for a change (C1)", () => {
  const READ = message({ call: "read_file" });
  const rows: [string, ChatEvent[], string[]][] = [
    ["a change", [...START, changed(OPUS, HELIUM)], [now(O)]],
    [
      "three in a row",
      [
        ...START,
        changed(OPUS, HELIUM),
        changed(SONNET, OPUS),
        changed(OPUS, SONNET),
      ],
      [now(O)],
    ],
    [
      "there and back",
      [...START, changed(OPUS, HELIUM), changed(HELIUM, OPUS)],
      [],
    ],
    [
      "a change, a tool line, a change",
      [...START, changed(OPUS, HELIUM), ...READ, changed(HELIUM, OPUS)],
      [now(O), now(c("menu.gemini"))],
    ],
    ["the chat's first event", [changed(OPUS, HELIUM)], [now(O)]],
    [
      "a chat that had no model",
      [changed(SONNET, null)],
      [now(c("menu.sonnet"))],
    ],
    [
      "a name svapna doesn't know",
      [changed(HYDROGEN, HELIUM)],
      [now(HYDROGEN)],
    ],
  ];

  test.each(rows)("%s", async (_, events, lines) => {
    const said = () => rowsShown().filter((row) => row.startsWith("Now on"));
    const s = await win({ model: HELIUM });
    for (const event of events) {
      await tell(s, [event]);
    }
    expect(said()).toEqual(lines);
    await reload(s, events);
    expect(said()).toEqual(lines);
  });

  test("nothing of it is an answer: no copy, and no words of anybody", async () => {
    await win({
      events: [
        ...START,
        ...message({ text: "Done with it." }),
        changed(OPUS, HELIUM),
      ],
    });
    const line = [...document.querySelectorAll(".row-slot")].at(-1);
    expect(line?.textContent).toBe(now(O));
    expect(line?.querySelector("button, .answer, .model, .user")).toBeNull();
  });

  test("a name of 200 letters stands whole in its line", async () => {
    await win({ events: [...START, changed(LONG_MODEL, HELIUM)] });
    expect(rowsShown()).toContain(now(LONG_MODEL));
  });
});

describe("T-C5-23 retry lines name the provider (C4)", () => {
  test.each<[RetryingReason, string, string]>([
    ["rateLimited", "is busy, retrying in 12 s", "was busy; svapna retried"],
    [
      "quotaUnclear",
      "is limiting requests, retrying in 12 s",
      "was limiting requests; svapna retried",
    ],
    [
      "transient",
      "had a temporary problem, retrying in 12 s",
      "had a temporary problem; svapna retried",
    ],
  ])("%s", async (reason, live, over) => {
    for (const [provider, name] of [
      ["claude", "Claude"],
      ["gemini", "Gemini"],
      [null, "Gemini"],
    ] as const) {
      document.body.innerHTML = "";
      const s = await win({ model: provider === "claude" ? OPUS : HELIUM });
      const events = [...START, waits(provider, reason)];
      await tell(s, events);
      await be(s, "running");
      expect(rowsShown().at(-1)).toBe(`${name} ${live}`);
      const rest = message({ text: "Here." });
      await tell(s, rest);
      expect(rowsShown()).toContain(`${name} ${over}`);
      await reload(s, [...events, ...rest]);
      expect(rowsShown()).toContain(`${name} ${over}`);
    }
  });

  test("moved on: the countdown is replaced, and nothing says that svapna retried", async () => {
    const s = await win({ model: SONNET });
    const events = [
      ...START,
      waits("claude"),
      changed(HELIUM, SONNET),
      waits("gemini"),
    ];
    await tell(s, events.slice(0, 3));
    await be(s, "running");
    expect(rowsShown().at(-1)).toBe(c("chat.wait", { n: "12" }));
    await tell(s, events.slice(3, 4));
    expect(rowsShown().slice(-2)).toEqual([
      c("chat.moved"),
      now(c("menu.gemini")),
    ]);
    await tell(s, events.slice(4));
    await settle();
    expect(rowsShown().at(-1)).toBe("Gemini is busy, retrying in 12 s");
    const rest = message({ text: "Here." });
    await tell(s, rest);
    await reload(s, [...events, ...rest]);
    expect(rowsShown().slice(-4)).toEqual([
      c("chat.moved"),
      now(c("menu.gemini")),
      "Gemini was busy; svapna retried",
      "Here.",
    ]);
  });
});

describe("C3 J5, J6 the checks that Claude can't do yet", () => {
  test.each([
    ["notReady", c("chat.checkOff")],
    ["notMeasured", c("chat.checkUnmeasured", { model: SONNET })],
  ] as const)("%s is one line in the chat", async (cause, words) => {
    await win({
      model: OPUS,
      events: [...START, { type: "autoCheckOff", cause, model: SONNET }],
    });
    expect(rowsShown().at(-1)).toBe(words);
  });

  test.each([
    ["notReady", "svapna couldn't check this action, so it asks."],
    ["notMeasured", "svapna couldn't check this action, so it asks."],
    ["messageDeclined", c("chat.askDeclined")],
  ])("a card for %s says it, without a second reason", async (cause, words) => {
    const { judgeUnavailableCopy } = await import("../model/copy");
    expect(judgeUnavailableCopy(cause)).toBe(words);
  });

  const ended = (run: number, isReady = false): ChatEvent => ({
    type: "gateFinished",
    taskId: "t1",
    run,
    result: "passed",
    layers: [
      {
        layer: "completion",
        state: "couldNotRun",
        checks: [],
        ...(!isReady && {
          verdict: {
            result: "couldNotRun",
            model: SONNET,
            cause: "notReady",
          } as const,
        }),
      },
    ],
  });

  test("the check at the end says once that it didn't run, until the model changes", async () => {
    const s = await win({ model: OPUS });
    const words = c("chat.endNotReady");
    const count = () => rowsShown().filter((row) => row === words).length;
    await tell(s, [...START, ended(1, true)]);
    expect(count()).toBe(0);
    await tell(s, [ended(2), ended(3)]);
    expect(count()).toBe(1);
    await tell(s, [changed(SONNET, OPUS), ended(4), ended(5)]);
    await openFolds();
    expect(count()).toBe(2);
  });
});
