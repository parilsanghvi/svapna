// @vitest-environment jsdom
// O8: a chat whose first record is its mode (o8-auto-default-tests.md T-O8-53, 54).
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatMode } from "../generated/ChatMode";
import { type ChatView, emptyView, modeAt } from "../model/chat";
import {
  I2,
  a4Info,
  card,
  clear,
  degradedNote,
  ind,
  indText,
  must,
  paa,
  useA4Env,
  win,
} from "./a4-fixtures";
import { push, rowTexts } from "./harness";

useA4Env();

function changed(mode: ChatMode): ChatEvent {
  return { type: "modeChanged", mode };
}

const ASKED: ChatEvent = {
  type: "userMessage",
  messageId: "u1",
  spans: [{ text: "hi", origin: "typed" }],
};

const ANSWERED: ChatEvent[] = [
  { type: "messageStarted", messageId: "m1", role: "model" },
  { type: "textDelta", messageId: "m1", partIndex: 0, text: "Hello there." },
  { type: "partEnd", messageId: "m1", partIndex: 0 },
  { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
];

function rowsHtml(): string[] {
  return Array.from(document.querySelectorAll(".row-slot")).map(
    (e) => e.innerHTML,
  );
}

async function chat(mode: ChatMode, events: ChatEvent[]) {
  return await win({
    chats: [a4Info("n1", { mode, autoNoticeVersion: 2 })],
    events,
  });
}

describe("O8 F6: the first mode record", () => {
  test("T-O8-53 a modeChanged before the first message draws nothing", async () => {
    await chat("ask", [ASKED, ...ANSWERED]);
    const plain = rowsHtml();
    const texts = rowTexts();
    expect(texts).toHaveLength(2);
    expect(texts[0]).toContain("hi");
    expect(texts[1]).toContain("Hello there.");
    clear();

    await chat("auto", [changed("auto"), ASKED, ...ANSWERED]);
    expect(rowsHtml()).toEqual(plain);
    expect(indText()).toBe("Auto");
    clear();

    await chat("ask", [changed("acceptEdits"), changed("ask"), ASKED]);
    expect(rowsHtml()).toEqual(plain.slice(0, 1));
    expect(indText()).toBe("Ask");
  });

  test("T-O8-53 a chat with only the record is drawn as an empty chat", async () => {
    await chat("ask", []);
    expect(rowTexts()).toEqual([]);
    const empty = document.body.textContent;
    expect(empty).toContain("Ask");
    clear();
    await chat("auto", [changed("auto")]);
    expect(rowTexts()).toEqual([]);
    expect(indText()).toBe("Auto");
    const masked = (t: string) => t.replace(/\+(Ask|Auto)Send/u, "+Send");
    expect(masked(document.body.textContent)).toBe(masked(empty));
  });

  test("T-O8-54 modeAt reads the first record", () => {
    const view = (modeChanges: ChatView["modeChanges"]): ChatView => ({
      ...emptyView("n1"),
      modeChanges,
    });
    const at = (v: ChatView, current: ChatMode) =>
      [1, 2, 3, 4, 5].map((seq) => modeAt(v, seq, current));
    expect(at(view([]), "ask")).toEqual(["ask", "ask", "ask", "ask", "ask"]);
    const first = { seq: 1, mode: "auto" } as const;
    expect(at(view([first]), "auto")).toEqual(Array(5).fill("auto"));
    const both = view([first, { seq: 4, mode: "ask" }]);
    expect(at(both, "ask")).toEqual(["auto", "auto", "auto", "ask", "ask"]);
  });

  test("T-O8-54 a prompt after the first record is an Auto prompt, as after a later setMode", async () => {
    const prompt = paa({
      stop: { kind: "structural", reasons: ["unpinnedRun"] },
    });
    const drawn: string[] = [];
    for (const events of [
      [changed("auto"), ...prompt],
      [changed("acceptEdits"), changed("auto"), ...prompt],
    ]) {
      const s = await chat("auto", events);
      expect(s.store.raisedInAuto("n1", events.length)).toBe(true);
      drawn.push(must(card()).innerHTML);
      clear();
    }
    expect(drawn[0]).toBe(drawn[1]);
  });

  test("T-O8-54 causes that arrive after load give the degraded label", async () => {
    const s = await chat("auto", [changed("auto")]);
    expect(indText()).toBe("Auto");
    await push(s, [degradedNote("n1", ["elevated"])]);
    const want = must(I2.elevated);
    expect(indText()).toBe(want.label);
    expect(ind().title).toContain(want.title);
  });
});
