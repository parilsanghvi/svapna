// @vitest-environment jsdom
// Declined requests and the ways on after every kind of stop (claude5-window-tests.md T-C5-21, 22), written by the test agent.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ProviderId } from "../generated/ProviderId";
import type { StopReason } from "../generated/StopReason";
import { c } from "./claude5-copy";
import {
  BOTH,
  HELIUM,
  KEY_C,
  OPUS,
  SONNET,
  START,
  type Win,
  be,
  button,
  card,
  changed,
  click,
  declined,
  drop,
  expectBox,
  failure,
  fillBox,
  focused,
  infoOf,
  isOff,
  key,
  menu,
  message,
  modelButton,
  modelShown,
  noKey,
  pick,
  reconnect,
  refuse,
  reload,
  rowsShown,
  saveKey,
  stopText,
  stopped,
  tell,
  way,
  ways,
  win,
} from "./claude5-fixtures";
import {
  composer,
  ev,
  openChat,
  push,
  rpcError,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const WRITE = c("chat.write");
const SWITCH = c("chat.switch");
const GEMINI = c("chat.switchGemini");
const GO = c("chat.continue");
const PLAIN = c("chat.declinedPlain");
const WHY = "It asks for working exploit code against a named service.";
const WORK = [...START, ...message({ call: "read_file" })];
const now = (model: string) => c("chat.now", { model });
const tries = () => document.querySelectorAll("[data-try-again]").length;

const stop = async (
  events: ChatEvent[],
  o: Parameters<typeof win>[0] = {},
): Promise<Win> => {
  const s = await win({
    model: OPUS,
    ...o,
    info: { state: "stopped", ...o.info },
    events: [...WORK, ...events],
  });
  if (card() !== null) {
    await key("Escape");
  }
  return s;
};

describe("T-C5-21 a declined request (C3, C3 D1, D5)", () => {
  test.each<[string, boolean, ProviderId[], string[]]>([
    ["only tool results", false, BOTH, [WRITE, SWITCH]],
    ["only tool results", false, ["claude"], [WRITE, SWITCH]],
    ["the message, or nothing new", true, BOTH, [WRITE, GEMINI]],
    ["the message, or nothing new", true, ["claude"], [WRITE]],
  ])("%s (needs Gemini: %s), keys %s", async (_, needsGemini, keys, want) => {
    const events = declined({ needsGemini });
    const s = await stop(events, { keys });
    const look = () => {
      expect(stopText()).toEqual([PLAIN]);
      expect(ways()).toEqual(want);
      expect(tries()).toBe(0);
      expect(rowsShown().join()).not.toContain("own words");
    };
    look();
    await reload(s, [...WORK, ...events]);
    look();
  });

  test("Claude's own words stand there as plain text", async () => {
    await stop(declined({ explanation: WHY }));
    expect(stopText()).toEqual([c("chat.declined", { why: WHY })]);
  });

  test("5,000 letters with HTML and Markdown: all there, nothing drawn", async () => {
    const why = `<img src=x onerror=alert(1)> **b** [a](https://example.com) ${"long ".repeat(990)}end`;
    await stop(declined({ explanation: why }));
    expect(stopText()).toEqual([c("chat.declined", { why })]);
    expect(
      document.querySelector(".row.stop :is(img, strong, a, [role=link])"),
    ).toBeNull();
    expect(
      document.querySelector<HTMLElement>(".row.stop .is-cut")?.style
        .webkitLineClamp,
    ).toBe("3");
  });

  test("a decline whose record was lost offers a new message", async () => {
    await stop(stopped("declined"));
    expect(stopText()).toEqual([PLAIN]);
    expect(ways()).toEqual([WRITE]);
  });

  const HALF: ChatEvent[] = [
    { type: "messageStarted", messageId: "half", role: "model" },
    { type: "textDelta", messageId: "half", partIndex: 0, text: "I would" },
  ];

  test("half an answer is marked, also after a reload", async () => {
    const s = await stop([...HALF, ...declined()]);
    const look = () => {
      expect(rowsShown().join("\n")).toContain("I would");
      expect(rowsShown().join("\n")).toContain(c("chat.half"));
    };
    look();
    await reload(s, [...WORK, ...HALF, ...declined()]);
    look();
  });

  test("a decline with nothing on screen marks nothing", async () => {
    await stop(declined());
    expect(rowsShown().join("\n")).not.toContain(c("chat.half"));
  });

  test("Write a new message: the box has the focus with its text, also while disconnected", async () => {
    const s = await stop(declined());
    const box = fillBox(s);
    await click(way(WRITE));
    expect(focused()).toBe(composer());
    expectBox(s, box);
    await drop(s);
    expect(isOff(way(WRITE))).toBe(false);
    expect(isOff(way(GEMINI))).toBe(true);
    await click(way(GEMINI));
    expect(s.fr.requests("chat.setModel")).toEqual([]);
    await click(way(WRITE));
    expect(focused()).toBe(composer());
  });

  test("Switch model opens the menu", async () => {
    const s = await stop(declined({ needsGemini: false }));
    await click(way(SWITCH));
    expect(menu()).not.toBeNull();
    expect(menu()?.contains(focused())).toBe(true);
    expect(s.fr.requests("chat.setModel")).toEqual([]);
  });

  test("the chat has gone on: the buttons are gone, the reason stays", async () => {
    const s = await stop(declined({ explanation: WHY }));
    await tell(s, [
      {
        type: "userMessage",
        messageId: "u2",
        spans: [{ text: "Then only the test", origin: "typed" }],
      },
      { type: "taskState", taskId: "t1", state: "running" },
    ]);
    await be(s, "running");
    expect(ways()).toEqual([]);
    expect(stopText()).toEqual([c("chat.declined", { why: WHY })]);
    await tell(s, [{ type: "taskState", taskId: "t1", state: "waiting" }]);
    await be(s, "idle");
    expect(ways()).toEqual([]);
  });

  test("an old decline above a newer stop offers nothing", async () => {
    await stop([
      ...declined(),
      { type: "taskState", taskId: "t1", state: "running" },
      ...stopped("quotaExhausted"),
    ]);
    expect(ways()).toEqual([]);
  });
});

describe("T-C5-22 after a switch the way on is there (C3, C4 S5)", () => {
  test("Switch to Gemini: one change of model and nothing else; then one Continue, once", async () => {
    const s = await stop(declined({ explanation: WHY }));
    const box = fillBox(s);
    await click(way(GEMINI));
    expect(s.fr.requests("chat.setModel")).toEqual([
      { chatId: "c1", model: HELIUM },
    ]);
    expect(s.fr.requests("chat.resume")).toEqual([]);
    expect(modelShown()).toBe("Helium");
    expect(ways()).toEqual([GO]);
    expect(rowsShown().slice(-3)).toEqual([
      c("chat.declined", { why: WHY }),
      now(c("menu.gemini")),
      GO,
    ]);
    const held = s.fr.hold("chat.resume");
    act(() => {
      way(GO).click();
      way(GO).click();
    });
    await click(way(GO));
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
    held.resolve({ taskId: "t1" });
    await settle();
    expectBox(s, box);
  });

  test("the menu: Helium lets it go on; the other Claude model doesn't, and says why", async () => {
    const s = await stop(declined());
    await pick(c("menu.sonnet"));
    expect(ways()).toEqual([WRITE, GEMINI]);
    expect(stopText().at(-1)).toBe(c("chat.onlyGemini"));
    await pick(c("menu.gemini"));
    expect(ways()).toEqual([GO]);
    expect(rowsShown().filter((row) => row.startsWith("Now on"))).toEqual([
      now(c("menu.gemini")),
    ]);
    await pick(c("menu.opus"));
    expect(ways()).toEqual([WRITE, GEMINI]);
    expect(rowsShown().join("\n")).not.toContain("Now on");
    expect(s.fr.requests("chat.resume")).toEqual([]);
  });

  test("without a Gemini key the other Claude model offers only a new message", async () => {
    await stop([...declined(), changed(SONNET, OPUS)], {
      model: SONNET,
      keys: ["claude"],
    });
    expect(ways()).toEqual([WRITE]);
    expect(stopText().at(-1)).toBe(c("chat.onlyNew"));
  });

  test("declined tool results: any other model goes on, the same one doesn't", async () => {
    const s = await stop(declined({ needsGemini: false }));
    await pick(c("menu.sonnet"));
    expect(ways()).toEqual([GO]);
    await pick(c("menu.opus"));
    expect(ways()).toEqual([WRITE, SWITCH]);
    await pick(c("menu.gemini"));
    expect(ways()).toEqual([GO]);
    expect(s.fr.requests("chat.resume")).toEqual([]);
  });

  test.each<[ProviderId[], string[], string]>([
    [BOTH, [WRITE, GEMINI], c("chat.bothDeclined")],
    [["claude"], [WRITE], c("chat.bothDeclinedOnly")],
  ])(
    "both Claude models declined what a tool returned, keys %s",
    async (keys, want, words) => {
      const events: ChatEvent[] = [
        ...declined({ needsGemini: false }),
        changed(SONNET, OPUS),
        { type: "resumed", taskId: "t1", cause: "providerError" },
        { type: "taskState", taskId: "t1", state: "running" },
        ...declined({ model: SONNET, needsGemini: true }),
      ];
      const s = await stop(events, { model: SONNET, keys });
      expect(ways()).toEqual(want);
      expect(stopText().at(-1)).toBe(words);
      await reload(s, [...WORK, ...events]);
      expect(ways()).toEqual(want);
    },
  );

  test("the menu closed without a pick changes nothing", async () => {
    const s = await stop(declined());
    await click(modelButton());
    await key("Escape");
    expect(ways()).toEqual([WRITE, GEMINI]);
    expect(s.fr.requests("chat.setModel")).toEqual([]);
  });

  // What a stop by a daily limit offers is b6 R3's (b6-stops.test.tsx).
  const AFTER: Record<
    Exclude<
      StopReason,
      "declined" | "authFailed" | "dailyLimit" | "limitUnreadable"
    >,
    boolean
  > = {
    quotaExhausted: true,
    rateLimited: true,
    requestTooLarge: true,
    modelNotFound: true,
    blocked: true,
    invalidRequest: true,
    transient: true,
    userStopped: true,
    contextLimit: true,
    layer1RetriesExhausted: false,
    repeatedToolFailure: false,
    interruptedByRestart: false,
    commitFailed: false,
    onboardingLimit: false,
  };

  test.each(Object.entries(AFTER) as [StopReason, boolean][])(
    "%s: Continue after a change of model: %s; before it and back on the old one only Try again or Resume",
    async (reason, goesOn) => {
      const s = await stop(stopped(reason), { model: SONNET });
      expect(ways()).toEqual([]);
      const today = tries();
      expect(today).toBe(
        ["transient", "rateLimited", "interruptedByRestart"].includes(reason)
          ? 1
          : 0,
      );
      await pick(c("menu.opus"));
      expect(ways()).toEqual(goesOn ? [GO] : []);
      expect(tries()).toBe(goesOn ? 0 : today);
      expect(stopText()).toContain("The daemon's own words.");
      expect(s.fr.requests("chat.resume")).toEqual([]);
      if (goesOn) {
        await click(way(GO));
        expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
      }
      await pick(c("menu.sonnet"));
      expect(ways()).toEqual([]);
      expect(tries()).toBe(today);
    },
  );

  test("a missing key: Add a key before; on a provider with one the chat goes on", async () => {
    const s = await stop(noKey("claude"), { model: SONNET, keys: ["gemini"] });
    expect(stopText()).toEqual([c("chat.noKey", { provider: "Claude" })]);
    expect(ways()).toEqual([c("chat.addKey")]);
    await pick(c("menu.gemini"));
    expect(ways()).toEqual([GO]);
    expect(card()).toBeNull();
    await click(way(GO));
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
  });

  test("a rejected key: once it is replaced, the chat goes on", async () => {
    const s = await win({ model: OPUS, info: { state: "stopped" } });
    const events = [...WORK, ...noKey("claude", "keyRejected")];
    await push(
      s,
      events.map((event) => {
        const item = ev("c1", s.dae.next("c1"), event);
        return item.kind === "notification"
          ? {
              ...item,
              params: {
                ...(item.params as object),
                storedAt: "2026-12-31T09:00:00Z",
              },
            }
          : item;
      }),
    );
    await key("Escape");
    expect(ways()).toEqual([c("chat.replaceKey")]);
    await click(way(c("chat.replaceKey")));
    await saveKey(KEY_C);
    await key("Escape");
    expect(ways()).toEqual([GO]);
    expect(stopText()).toEqual([c("key.saved")]);
  });

  test("a rejected key that isn't replaced: Gemini goes on", async () => {
    await stop(noKey("claude", "keyRejected"));
    await pick(c("menu.gemini"));
    expect(ways()).toEqual([GO]);
  });

  test("Gemini's own key was rejected: the line names Google", async () => {
    await stop(noKey("gemini", "keyRejected"), { model: HELIUM });
    expect(stopText()).toEqual([
      c("chat.badKey", { who: "Google", provider: "Gemini" }),
    ]);
  });

  test("a store that can't be read: try again, or replace the key", async () => {
    const s = await stop(noKey("claude", "keyUnreadable"));
    expect(ways()).toEqual(["Try again", c("chat.replaceKey")]);
    await click(way("Try again"));
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
  });

  test("Continue refused: the line at the box says so, and it can be pressed again", async () => {
    const s = await stop([...stopped("quotaExhausted"), changed(OPUS, SONNET)]);
    refuse(s, "chat.resume", "notResumable");
    await click(way(GO));
    expect(failure()).not.toBeNull();
    expect(isOff(way(GO))).toBe(false);
    s.fr.on("chat.resume", () => ({ taskId: "t1" }));
    await click(way(GO));
    expect(s.fr.requests("chat.resume")).toHaveLength(2);
    expect(failure()).toBeNull();
  });

  test("the connection drops: Continue is off, and nothing goes out on the reconnect", async () => {
    const s = await stop([...stopped("transient"), changed(OPUS, SONNET)]);
    await drop(s);
    expect(isOff(way(GO))).toBe(true);
    await click(way(GO));
    await reconnect(s);
    expect(s.fr.requests("chat.resume")).toEqual([]);
    expect(isOff(way(GO))).toBe(false);
  });

  test("Switch to Gemini fails: the old model stands with its line, and the buttons stay", async () => {
    const s = await stop(declined());
    const held = s.fr.hold("chat.setModel");
    await click(way(GEMINI));
    held.reject(rpcError(-32603));
    await settle();
    expect(ways()).toEqual([WRITE, GEMINI]);
    expect(modelShown()).toBe("Opus 5.6");
    expect(failure()).toBe(c("fail.chat", { model: c("menu.opus") }));
  });

  test("Switch to Gemini while another pick waits: it is sent, or the button is off", async () => {
    const s = await stop(declined());
    s.fr.hold("chat.setModel");
    await pick(c("menu.sonnet"));
    const wasOff = isOff(way(GEMINI));
    await click(way(GEMINI));
    expect(wasOff || s.fr.requests("chat.setModel").length === 2).toBe(true);
  });

  test("a task that is closed has no way on", async () => {
    const s = await stop(declined());
    await tell(s, [
      {
        type: "taskFinished",
        taskId: "t1",
        by: "user",
        closedAs: "abandoned",
        filesChanged: 0,
        checks: "noneRan",
        flags: [],
      },
    ]);
    expect(ways()).toEqual([]);
  });

  test("each chat keeps its own", async () => {
    const s = await stop(declined(), {
      others: [infoOf("c2", SONNET, { state: "stopped" })],
    });
    await openChat(s, "c2");
    expect(ways()).toEqual([]);
    await openChat(s, "c1");
    expect(ways()).toEqual([WRITE, GEMINI]);
    expect(button("Send").disabled).toBe(true);
  });
});
