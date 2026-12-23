// @vitest-environment jsdom
// UI-1 LY4: one level 1 heading per view, cards and dividers at level 2, the model's below (ui1-app-fixes-tests.md U1-05, U1-06).
import { within } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { must } from "./a4-fixtures";
import { note, push, raEvents } from "./harness";
import {
  ASKED,
  COPY,
  START,
  button,
  chatPane,
  click,
  drafted,
  finishedG,
  next,
  o1Info,
  o9Info,
  open9,
  openC3,
  openPage,
  setupCard,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting"]);

function headings(level: number, root: HTMLElement = document.body): string[] {
  return within(root)
    .queryAllByRole("heading", { level })
    .map((h) => text(h));
}

function says(markdown: string): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: "m1", role: "model" },
    { type: "textDelta", messageId: "m1", partIndex: 0, text: markdown },
    { type: "partEnd", messageId: "m1", partIndex: 0 },
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
  ];
}

const REVIEW: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t1"],
  headCommit: "c".repeat(40),
  mode: "auto",
  level: "approve",
  reasons: [],
  tasks: [{ taskId: "t1", level: "approve" }],
  sections: [],
};

const GATE: ChatEvent = {
  type: "gateCard",
  taskId: "t1",
  cardId: "k1",
  failedRuns: 2,
  allowance: 2,
};

describe("U1-05 one level 1 heading per view (LY4)", () => {
  test("a chat with history and a new chat: the chat's title", async () => {
    const s = await open9();
    expect(headings(1)).toEqual(["alpha"]);
    await push(s, raEvents("c1"));
    expect(headings(1)).toEqual(["alpha"]);
  });

  test("an onboarding chat", async () => {
    await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
      open: "o1",
    });
    expect(headings(1)).toEqual([COPY.B1]);
  });

  test("the settings page", async () => {
    await open9();
    await openPage("alpha");
    expect(headings(1)).toEqual(["Settings for alpha"]);
  });

  test("the draft form", async () => {
    await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
      open: "o1",
    });
    await click(button(chatPane(), COPY.B5));
    expect(headings(1)).toEqual(["Settings drafted for alpha"]);
  });

  test("the start screen, with chats and with none", async () => {
    for (const chats of [[], [o9Info("c1")]]) {
      await open9({ chats, open: null });
      expect(headings(1)).toEqual(["Start with a folder"]);
      next();
    }
  });

  test("a chat deleted from another window", async () => {
    const s = await open9();
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    expect(headings(1)).toEqual(["This chat was deleted"]);
  });

  test("the setup, gate and review cards and the dividers have level 2 titles", async () => {
    await open9();
    expect(headings(2, must(setupCard()))).toEqual([COPY.C1]);
    next();
    await openC3([...START, GATE]);
    expect(headings(2, chatPane())).toEqual([COPY.G3("2")]);
    next();
    await openC3([...START, finishedG({ checks: "noneRan" }), REVIEW]);
    expect(headings(2, chatPane()).map((h) => h.replace("✓ ", ""))).toEqual([
      "Task finished",
      COPY.V1[0]("C:\\work\\beta"),
    ]);
    expect(headings(1)).toEqual(["beta"]);
    next();
    await openC3([
      ...START,
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 2, flags: [] },
    ]);
    expect(headings(2, chatPane())).toHaveLength(1);
  });
});

describe("U1-06 the model's headings (LY4)", () => {
  test("levels 1 to 6 render at 3, 4, 5, 6, 6, 6", async () => {
    const all = [1, 2, 3, 4, 5, 6].map((n) => `${"#".repeat(n)} H${String(n)}`);
    await openC3([ASKED, ...says(all.join("\n\n"))]);
    expect([1, 2, 3, 4, 5, 6].map((n) => headings(n, chatPane()))).toEqual([
      ["beta"],
      [],
      ["H1"],
      ["H2"],
      ["H3"],
      ["H4", "H5", "H6"],
    ]);
  });

  test("a user's # makes no heading", async () => {
    const s = await openC3([ASKED]);
    await tell(s, {
      type: "userMessage",
      messageId: "u2",
      spans: [{ text: "# x\n\n## y", origin: "typed" }],
    });
    expect(headings(1)).toEqual(["beta"]);
    expect(headings(2, chatPane())).toEqual([]);
    expect(text(chatPane())).toContain("# x");
  });
});
