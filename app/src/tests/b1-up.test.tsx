// @vitest-environment jsdom
// B1 UP: Up in an empty message box (b1-quick-wins-tests.md T-B1-16 to T-B1-26); carets and real keys are in the browser pass.
import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatState } from "../generated/ChatState";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { must } from "./a4-fixtures";
import {
  type Call,
  type Setup,
  backspace,
  caret,
  chatInfo,
  composer,
  edit,
  ev,
  openChat,
  paste,
  push,
  queueChanged,
  sentMessage,
  settle,
  setup,
  spans,
  type,
  useComponentEnv,
} from "./harness";
import { ASK, CALL, answer, said } from "./ui2-fixtures";

useComponentEnv();

const LONG = Array.from({ length: 12 }, (_, i) => `line ${String(i + 1)}`).join(
  "\n",
);
const LONG2 = "y".repeat(801);
const chip = (n: number, lines: number): string =>
  `[Pasted text #${String(n)} +${String(lines)} ${lines === 1 ? "line" : "lines"}]`;

const sentAs = (id: string, parts: UserMessageSpan[]): ChatEvent => ({
  type: "userMessage",
  messageId: id,
  spans: parts,
});
const RUNNING: ChatEvent = {
  type: "taskState",
  taskId: "t1",
  state: "running",
};
const queued = (id: string, text: string) => ({
  queueId: id,
  spans: spans([text, "typed"]),
});

async function tell(s: Setup, ...events: ChatEvent[]): Promise<void> {
  const from = must(s.store.getSnapshot().views.c1).lastSeq + 1;
  await push(
    s,
    events.map((e, i) => ev("c1", from + i, e)),
  );
}

async function chat(
  events: ChatEvent[],
  state: ChatState = "idle",
): Promise<{ s: Setup; el: HTMLTextAreaElement }> {
  const s = await setup((fr) => {
    fr.chats = [
      chatInfo("c1", state),
      chatInfo("c2", "idle", 0, "2026-11-28T10:00:00Z"),
    ];
  });
  await openChat(s, "c1");
  await tell(s, ...events);
  const el = composer();
  act(() => {
    el.focus();
  });
  return { s, el };
}

// Presses a key; true when the box left it to the browser.
async function key(
  el: HTMLTextAreaElement,
  name: string,
  init: KeyboardEventInit = {},
): Promise<boolean> {
  let left = true;
  act(() => {
    left = fireEvent.keyDown(el, { key: name, ...init });
  });
  await settle();
  return left;
}
const up = (el: HTMLTextAreaElement, init?: KeyboardEventInit) =>
  key(el, "ArrowUp", init);
const undo = (el: HTMLTextAreaElement) => key(el, "z", { ctrlKey: true });

const out = (s: Setup): Call[] =>
  s.fr.calls.filter((c) => c.cmd !== "ack_events");
const parts = (s: Setup) => s.store.draft("c1").getSegments();
const typed = (text: string) => ({ kind: "text", text, origin: "typed" });
const pasted = (text: string) => ({ kind: "text", text, origin: "pasted" });
const folded = (text: string, label: string) => ({ kind: "chip", text, label });

test("T-B1-16 Up brings back the last message, and nothing is sent (UP1, UP3, N1)", async () => {
  const { s, el } = await chat([
    said("u1", "first"),
    ...answer("m1", "One."),
    said("u2", "second"),
    ...answer("m2", "Two."),
  ]);
  const before = out(s).length;
  const rows = must(s.store.getSnapshot().views.c1).rows;
  expect(await up(el)).toBe(false);
  expect(el.value).toBe("second");
  expect([el.selectionStart, el.selectionEnd]).toEqual([6, 6]);
  expect(document.activeElement).toBe(el);
  expect(out(s)).toHaveLength(before);
  expect(must(s.store.getSnapshot().views.c1).rows).toBe(rows);
  await key(el, "Enter");
  expect(s.fr.requests("chat.send")).toHaveLength(1);
  expect(sentMessage(s.fr)).toEqual(spans(["second", "typed"]));
  expect(el.value).toBe("");
});

describe("T-B1-17 which message is the last (UP3)", () => {
  const HISTORY = [said("u1", "older"), ...answer("m0", "Yes.")];
  const LAST = said("u2", "the last");
  const noted = (text: string): ChatEvent => ({
    type: "harnessNote",
    taskId: "t1",
    text: `[svapna harness note, not from the user] ${text}`,
  });
  const stopped = (reason: "userStopped" | "transient"): ChatEvent => ({
    type: "taskState",
    taskId: "t1",
    state: "stopped",
    reason,
  });
  const tools = Array.from({ length: 150 }, (_, i): ChatEvent[] => [
    { ...CALL, callId: `k${String(i)}` } as ChatEvent,
    {
      type: "toolResult",
      callId: `k${String(i)}`,
      name: "run_shell",
      outcome: "ok",
      display: "ok",
    },
  ]).flat();

  test.each<[string, ChatState, ChatEvent[]]>([
    ["stopped", "stopped", [RUNNING, stopped("userStopped")]],
    [
      "failed",
      "stopped",
      [
        RUNNING,
        { type: "error", kind: "transient", message: "It broke." },
        stopped("transient"),
      ],
    ],
    ["running", "running", [RUNNING]],
    ["waiting on a card", "running", [RUNNING, CALL, ASK]],
    [
      "svapna's notes after it",
      "running",
      [
        RUNNING,
        { type: "resumed", taskId: "t1", cause: "providerError" },
        noted("Continue the task."),
        { type: "resumed", taskId: "t1" },
        noted("You were restarted."),
      ],
    ],
    ["far above the view", "running", [RUNNING, ...tools]],
    [
      "a command that isn't stored as a message",
      "idle",
      [
        {
          type: "remembered",
          itemId: "i1",
          spans: spans(["/remember tabs", "typed"]),
        },
      ],
    ],
  ])("%s", async (_, state, after) => {
    const { s, el } = await chat([...HISTORY, LAST, ...after], state);
    const before = out(s).length;
    await up(el);
    expect(el.value).toBe("the last");
    expect(out(s)).toHaveLength(before);
  });

  const stored = [...HISTORY, LAST, ...answer("m1", "Done.")];

  test("a chat opened again", async () => {
    const { s } = await chat(stored);
    await openChat(s, "c2");
    await openChat(s, "c1");
    await up(composer());
    expect(composer().value).toBe("the last");
  });

  test("while the chat's records are still coming in, never an older one", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle", stored.length)];
      fr.on("chat.subscribe", () => ({ lastSeq: stored.length }));
    });
    await openChat(s, "c1");
    const items = stored.map((e, i) => ev("c1", i + 1, e));
    await push(s, items.slice(0, HISTORY.length));
    const el = composer();
    await up(el);
    expect(el.value).toBe("");
    await push(s, items.slice(HISTORY.length));
    await up(el);
    expect(el.value).toBe("the last");
  });
});

test("T-B1-18 nothing while messages are queued (UP4)", async () => {
  const { s, el } = await chat([said("u1", "A"), RUNNING], "running");
  await push(s, [
    queueChanged("c1", [queued("q1", "B"), queued("q2", "C")], []),
  ]);
  const before = out(s).length;
  expect(await up(el)).toBe(true);
  expect(el.value).toBe("");
  expect(out(s)).toHaveLength(before);
  expect(
    must(s.store.getSnapshot().views.c1).pending.map((q) => q.queueId),
  ).toEqual(["q1", "q2"]);
  expect(screen.getAllByRole("button", { name: "Edit" })).toHaveLength(2);
  await push(s, [queueChanged("c1", [queued("q2", "C")], [])]);
  await tell(s, said("u2", "B"));
  expect(await up(el)).toBe(true);
  expect(el.value).toBe("");
  await push(s, [queueChanged("c1", [], [])]);
  await tell(s, said("u3", "C"));
  await up(el);
  expect(el.value).toBe("C");
});

describe("T-B1-19 when Up does nothing new (UP1, UP4)", () => {
  test.each([" ", "\n", "a"])("the box holds %j", async (text) => {
    const { s, el } = await chat([said("u1", "last")]);
    type(el, text);
    const before = out(s).length;
    expect(await up(el)).toBe(true);
    expect(el.value).toBe(text);
    expect(out(s)).toHaveLength(before);
  });

  test("the box holds a folded paste", async () => {
    const { el } = await chat([said("u1", "last")]);
    paste(el, LONG);
    expect(await up(el)).toBe(true);
    expect(el.value).toBe(chip(1, 12));
  });

  test.each<[string, KeyboardEventInit]>([
    ["Shift", { shiftKey: true }],
    ["Ctrl", { ctrlKey: true }],
    ["Alt", { altKey: true }],
    ["the Windows key", { metaKey: true }],
    ["Ctrl and Alt", { ctrlKey: true, altKey: true }],
    ["a held key", { repeat: true }],
    ["an input method", { isComposing: true }],
  ])("%s", async (_, init) => {
    const { s, el } = await chat([said("u1", "last")]);
    const before = out(s).length;
    expect(await up(el, init)).toBe(true);
    expect(el.value).toBe("");
    expect(out(s)).toHaveLength(before);
  });

  test("held down from the empty box", async () => {
    const { el } = await chat([said("u1", "first"), said("u2", "last")]);
    await up(el);
    for (let i = 0; i < 3; i += 1) {
      expect(await up(el, { repeat: true })).toBe(true);
    }
    expect(el.value).toBe("last");
  });
});

describe("T-B1-20 the list of commands (UP4, UP5)", () => {
  const options = () => screen.queryAllByRole("option");

  test("Up moves in the open list; closed and emptied, it brings the message", async () => {
    const { el } = await chat([said("u1", "last")]);
    type(el, "/");
    expect(options().length).toBeGreaterThan(0);
    await up(el);
    expect(options().at(-1)?.getAttribute("aria-selected")).toBe("true");
    expect(el.value).toBe("/");
    await key(el, "Escape");
    expect(options()).toEqual([]);
    backspace(el);
    await up(el);
    expect(el.value).toBe("last");
  });

  test.each(["/", "/rem", "/tmp is full"])(
    "%s comes back with the list shut",
    async (text) => {
      const { el } = await chat([said("u1", text)]);
      await up(el);
      expect(el.value).toBe(text);
      expect(options()).toEqual([]);
      expect(await up(el)).toBe(true);
      expect(el.value).toBe(text);
      await undo(el);
      expect(el.value).toBe("");
      type(el, "/");
      expect(options().length).toBeGreaterThan(0);
    },
  );
});

describe("T-B1-21 no message to bring back (UP4)", () => {
  test("a new chat beside one with messages", async () => {
    const { s } = await chat([said("u1", "of c1")]);
    await openChat(s, "c2");
    expect(await up(composer())).toBe(true);
    expect(composer().value).toBe("");
  });

  test("only notes, then only a queued message", async () => {
    const { s, el } = await chat(
      [{ type: "harnessNote", taskId: "t1", text: "A note." }],
      "running",
    );
    expect(await up(el)).toBe(true);
    await push(s, [queueChanged("c1", [queued("q1", "queued")], [])]);
    expect(await up(el)).toBe(true);
    expect(el.value).toBe("");
  });
});

test.each([
  "one\ntwo\n\nthree",
  "  spaces\tand a tab  ",
  "é \u{1F600} <b>&amp;",
  LONG,
  LONG2,
])("T-B1-22 typed text comes back exactly %#", async (text) => {
  const { s, el } = await chat([said("u1", text)]);
  await up(el);
  expect(el.value).toBe(text);
  expect(parts(s)).toEqual([typed(text)]);
});

describe("T-B1-23 typed and pasted parts keep their origin (UP2)", () => {
  const CRLF = LONG.replaceAll("\n", "\r\n");

  test.each<[string, UserMessageSpan[], object[], string]>([
    [
      "a long paste",
      spans([LONG, "pasted"]),
      [folded(LONG, chip(1, 12))],
      chip(1, 12),
    ],
    ["a short paste", spans(["short", "pasted"]), [pasted("short")], "short"],
    [
      "a long paste between typed words",
      spans(["Fix this: ", "typed"], [LONG, "pasted"], [" and go", "typed"]),
      [typed("Fix this: "), folded(LONG, chip(1, 12)), typed(" and go")],
      `Fix this: ${chip(1, 12)} and go`,
    ],
    [
      "two long pastes",
      spans([LONG, "pasted"], ["\n", "typed"], [LONG2, "pasted"]),
      [folded(LONG, chip(1, 12)), typed("\n"), folded(LONG2, chip(2, 1))],
      `${chip(1, 12)}\n${chip(2, 1)}`,
    ],
    [
      "a short paste between typed words",
      spans(["a", "typed"], ["b", "pasted"], ["c", "typed"]),
      [typed("a"), pasted("b"), typed("c")],
      "abc",
    ],
    [
      "Windows line ends",
      spans(["a", "typed"], [CRLF, "pasted"]),
      [typed("a"), folded(CRLF, chip(1, 12))],
      `a${chip(1, 12)}`,
    ],
  ])("%s", async (_, message, shown, value) => {
    const { s, el } = await chat([sentAs("u1", message)]);
    await up(el);
    expect(parts(s)).toEqual(shown);
    expect(el.value).toBe(value);
    expect(el.selectionStart).toBe(value.length);
    await key(el, "Enter");
    expect(sentMessage(s.fr)).toEqual(message);
  });

  test("typing around and inside it adds only typed text", async () => {
    const { s, el } = await chat([
      sentAs(
        "u1",
        spans(
          ["a", "typed"],
          ["bcd", "pasted"],
          [" ", "typed"],
          [LONG, "pasted"],
        ),
      ),
    ]);
    await up(el);
    type(el, "z");
    caret(el, 2);
    type(el, "x");
    caret(el, 0);
    type(el, "s");
    await key(el, "Enter");
    expect(sentMessage(s.fr)).toEqual(
      spans(
        ["sa", "typed"],
        ["b", "pasted"],
        ["x", "typed"],
        ["cd", "pasted"],
        [" ", "typed"],
        [LONG, "pasted"],
        ["z", "typed"],
      ),
    );
  });
});

describe("T-B1-24 a part without a mark counts as pasted (UP2)", () => {
  const unmarked = (text: string, origin?: string): UserMessageSpan =>
    (origin === undefined ? { text } : { text, origin }) as UserMessageSpan;

  test.each<[string, UserMessageSpan[], UserMessageSpan[]]>([
    ["short", [unmarked("rm it")], spans(["rm it", "pasted"])],
    ["long", [unmarked(LONG)], spans([LONG, "pasted"])],
    [
      "after a typed part",
      [...spans(["a", "typed"]), unmarked("b")],
      spans(["a", "typed"], ["b", "pasted"]),
    ],
    ["an unknown mark", [unmarked("b", "dictated")], spans(["b", "pasted"])],
    ["an empty mark", [unmarked("b", "")], spans(["b", "pasted"])],
  ])("%s", async (_, stored, resent) => {
    const { s, el } = await chat([sentAs("u1", stored)]);
    await up(el);
    await key(el, "Enter");
    expect(sentMessage(s.fr)).toEqual(resent);
  });
});

describe("T-B1-25 undo and redo (UP6, UP2)", () => {
  const MESSAGE = spans(["see ", "typed"], [LONG, "pasted"]);

  test("Ctrl+Z empties the box, and Up works again", async () => {
    const { s, el } = await chat([sentAs("u1", MESSAGE)]);
    await up(el);
    expect(await undo(el)).toBe(false);
    expect(el.value).toBe("");
    expect(parts(s)).toEqual([]);
    await up(el);
    expect(el.value).toBe(`see ${chip(1, 12)}`);
  });

  test("what is typed after it is typed", async () => {
    const { s, el } = await chat([sentAs("u1", MESSAGE)]);
    await up(el);
    await undo(el);
    type(el, "hello");
    await key(el, "Enter");
    expect(sentMessage(s.fr)).toEqual(spans(["hello", "typed"]));
  });

  test("Ctrl+Y brings it back with its marks", async () => {
    const { s, el } = await chat([sentAs("u1", MESSAGE)]);
    await up(el);
    await undo(el);
    await key(el, "y", { ctrlKey: true });
    await key(el, "Enter");
    expect(sentMessage(s.fr)).toEqual(MESSAGE);
  });

  test("a letter typed and taken back first", async () => {
    const { s, el } = await chat([sentAs("u1", MESSAGE)]);
    await up(el);
    const end = el.value.length;
    type(el, "x");
    expect(await undo(el)).toBe(true);
    edit(el, "", "historyUndo", [end, end + 1]);
    expect(s.store.draft("c1").spans()).toEqual(MESSAGE);
    await undo(el);
    expect(el.value).toBe("");
  });
});

test("T-B1-26 Up again moves the caret, no walk through older ones (UP5)", async () => {
  const { el } = await chat([said("u1", "first"), said("u2", "a\nb\nc")]);
  await up(el);
  for (let i = 0; i < 3; i += 1) {
    expect(await up(el)).toBe(true);
    expect(el.value).toBe("a\nb\nc");
  }
  edit(el, "", "deleteContentBackward", [0, el.value.length]);
  await up(el);
  expect(el.value).toBe("a\nb\nc");
});
