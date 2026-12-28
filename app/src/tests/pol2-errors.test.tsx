// @vitest-environment jsdom
// Errors belong to their chat, the mark and the button (pol2-window-errors-tests.md T-POL2-01 to 05, 07 to 12).
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { must, noticeButton, pickMode } from "./a4-fixtures";
import {
  composer,
  disconnected,
  note,
  openChat,
  push,
  settle,
  spans,
  type,
} from "./harness";
import {
  COPY,
  type Setup9,
  asUser,
  button,
  byUser,
  chatPane,
  chatRow,
  click,
  drafted,
  next,
  o1Info,
  openPage,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  ASSERT,
  BTN,
  BTNtext,
  DROPPED,
  type Id,
  LINE,
  MARK,
  asked,
  begun,
  deleteFromRow,
  drop,
  emptyBox,
  enter,
  failure,
  fourChats,
  hear,
  hideSidebar,
  infoOf,
  marks,
  openFour,
  openId,
  reconnect,
  sending,
  showSidebar,
  unsentIn,
  usePol2Env,
} from "./pol2-fixtures";
import { stateNote } from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePol2Env();

// Nobody in the project has read the notice of Auto.
const UNREAD = {
  A: { autoNoticeVersion: null },
  B: { autoNoticeVersion: null },
  C: { autoNoticeVersion: null },
};

const NOBODY = { A: null, B: null, C: null, D: null };

beforeEach(() => {
  Element.prototype.scrollTo = () => undefined;
});

// The stop after which an empty box's Enter resumes.
const CUT_OFF: ChatEvent[] = [
  {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "go", origin: "typed" }],
  },
  { type: "taskState", taskId: "t1", state: "running" },
  {
    type: "error",
    kind: "interruptedByRestart",
    message: "svapna was restarted while answering.",
  },
  {
    type: "taskState",
    taskId: "t1",
    state: "stopped",
    reason: "interruptedByRestart",
  },
];

const KINDS = ["send", "queue", "resume", "mode"] as const;
type Kind = (typeof KINDS)[number];

// A window whose chat A can make a request of that kind.
const ready = (kind: Kind): Promise<Setup9> =>
  openFour(
    {
      A: {
        ...(kind === "queue" ? { state: "running" } : {}),
        ...(kind === "resume"
          ? { state: "stopped", lastSeq: CUT_OFF.length }
          : {}),
      },
    },
    { stored: kind === "resume" ? { A: CUT_OFF } : {}, open: "B" },
  );

const modeWords = (): string =>
  text(document.querySelector("button.mode")).replace(/…$/u, "");

describe("T-POL2-01 two sends fail at the same time (WE1, WE3, WE4)", () => {
  test("each chat has its own error and mark, and opening one clears only its mark", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    const b = await sending(s, "B", "bb");
    await openChat(s, "C");
    act(() => {
      b.reject(failure("B broke"));
      a.reject(failure("A broke"));
    });
    await settle();
    expect(LINE()).toBeNull();
    expect(marks()).toEqual({ ...NOBODY, A: "not sent", B: "not sent" });

    await openChat(s, "A");
    expect(LINE()).toBe("A broke");
    expect(marks()).toEqual({ ...NOBODY, B: "not sent" });
    expect(composer().value).toBe("aa");
    expect(s.store.draft("A").spans()).toEqual(spans(["aa", "typed"]));

    await openChat(s, "B");
    expect(LINE()).toBe("B broke");
    expect(composer().value).toBe("bb");
    expect(marks()).toEqual(NOBODY);

    await openChat(s, "A");
    expect(LINE()).toBe("A broke");
    await openChat(s, "C");
    expect(marks()).toEqual(NOBODY);
    asked(s, { "chat.send": 2 });
  });
});

describe("T-POL2-02 a send that fails after you switched (WE1, WE4)", () => {
  test("the mark is on its own row, and nothing is under the open chat", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    type(composer(), "half a thought");
    await a.fail();
    expect(LINE()).toBeNull();
    expect(composer().value).toBe("half a thought");
    expect(marks()).toEqual({ ...NOBODY, A: "not sent" });
    asked(s, { "chat.send": 1 });
  });

  test("a failure that was on screen sets no mark when the chat is left", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await a.fail();
    expect(LINE()).toBe("A broke");
    expect(marks()).toEqual(NOBODY);
    await openChat(s, "B");
    expect(LINE()).toBeNull();
    expect(marks()).toEqual(NOBODY);
    asked(s, { "chat.send": 1 });
  });
});

describe("T-POL2-03 which failure shows what (WE1, WE4)", () => {
  const SENT: Record<Kind, object> = {
    send: { "chat.send": 1 },
    queue: { "chat.queue": 1 },
    resume: { "chat.resume": 1 },
    mode: { "chat.setMode": 1 },
  };
  const ERRORS = [
    ["an error answer", failure("it broke"), "it broke"],
    ["a dropped connection", disconnected(), DROPPED],
  ] as const;
  const rows = KINDS.flatMap((kind) =>
    ERRORS.map(([how, error, words]) => [kind, how, error, words] as const),
  );

  test.each(rows)("%s, open, %s", async (kind, _, error, words) => {
    const s = await ready(kind);
    const h = await begun(s, "A", kind);
    await h.fail(error);
    expect(LINE()).toBe(words);
    expect(MARK("A")).not.toBe("not sent");
    expect(modeWords()).toBe("Ask");
    asked(s, SENT[kind]);
  });

  test.each(rows)("%s, not open, %s", async (kind, _, error, words) => {
    const s = await ready(kind);
    const before = MARK("A");
    const h = await begun(s, "A", kind);
    await openChat(s, "B");
    await h.fail(error);
    expect(LINE()).toBeNull();
    expect(MARK("A")).toBe(
      kind === "send" || kind === "queue" ? "not sent" : before,
    );
    expect(MARK("B")).toBeNull();
    await openChat(s, "A");
    expect(LINE()).toBe(words);
    expect(MARK("A")).toBe(before);
    expect(modeWords()).toBe("Ask");
    asked(s, SENT[kind]);
  });

  test("the dialog that turns on Auto: the old mode, the chat's own line, no mark", async () => {
    const s = await openFour(UNREAD);
    await asUser(() => pickMode("Auto"));
    const d = s.fr.hold("chat.setMode");
    await click(noticeButton("Turn on Auto"));
    await openChat(s, "B");
    act(() => {
      d.reject(failure("no Auto"));
    });
    await settle();
    expect(LINE()).toBeNull();
    expect(marks()).toEqual(NOBODY);
    await openChat(s, "A");
    expect(LINE()).toBe("no Auto");
    expect(modeWords()).toBe("Ask");
    asked(s, { "autoNotice.acknowledge": 1, "chat.setMode": 1 });
  });
});

describe("T-POL2-04 a page covers the chat (WE0, WE4)", () => {
  const nav = (): HTMLElement =>
    must(document.querySelector<HTMLElement>("nav.sidebar"));
  const PAGES: [string, () => Promise<unknown>][] = [
    ["Settings", () => openPage("beta")],
    ["Memory", () => click(button(nav(), "Memory for alpha"))],
  ];

  test.each(PAGES)("%s", async (_, go) => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await go();
    expect(document.querySelector(".composer")).toBeNull();
    await a.fail();
    expect(LINE()).toBeNull();
    expect(document.querySelector("main")?.textContent ?? "").not.toContain(
      "A broke",
    );
    expect(MARK("A")).toBe("not sent");
    await click(chatRow("A"));
    expect(LINE()).toBe("A broke");
    expect(MARK("A")).toBeNull();
    asked(s, { "chat.send": 1 });
  });

  test("the project form", async () => {
    const s = await openFour(
      {},
      { chats: [...fourChats(), o1Info()], stored: { o1: drafted() } },
    );
    await openChat(s, "A");
    const a = await sending(s, "A", "aa");
    await openChat(s, "o1");
    await click(button(chatPane(), COPY.B5));
    expect(document.querySelector(".composer")).toBeNull();
    await a.fail();
    expect(LINE()).toBeNull();
    expect(MARK("A")).toBe("not sent");
    await click(chatRow("A"));
    expect(LINE()).toBe("A broke");
    expect(MARK("A")).toBeNull();
    asked(s, { "chat.send": 1 });
  });

  test("a dialog or a menu over the chat leaves it open", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    fireEvent.contextMenu(chatRow("A"));
    await settle();
    await a.fail();
    expect(LINE()).toBe("A broke");
    expect(MARK("A")).toBeNull();
    next();

    const t = await openFour(UNREAD);
    const b = await sending(t, "A", "aa");
    await asUser(() => pickMode("Auto"));
    expect(document.querySelector("dialog[open]")).not.toBeNull();
    await b.fail();
    expect(LINE()).toBe("A broke");
    expect(MARK("A")).toBeNull();
    asked(t, { "chat.send": 1 });
  });
});

describe("T-POL2-05 how long it stays (WE2)", () => {
  // A's failed send, seen in A, or from B with the mark; then the row's step, and what is left of both.
  const both = (
    name: string,
    then: (s: Setup9) => Promise<void>,
    left: { line: string | null; mark: string | null },
    o: { from?: Id; state?: ChatInfo["state"]; sent?: object } = {},
  ) => {
    test.each(["open", "not open"])(`${name}, %s`, async (where) => {
      const running = o.state === "running";
      const s = await openFour(running ? { A: { state: "running" } } : {});
      const a = await sending(s, "A", "aa", running ? "queue" : "send");
      if (where === "open") {
        await a.fail();
      }
      await openChat(s, "B");
      if (where === "not open") {
        await a.fail();
        expect(MARK("A")).toBe("not sent");
      }
      await then(s);
      expect(ASSERT()).toBe(
        left.line === null
          ? ""
          : where === "open"
            ? "A broke"
            : "Fix login: not sent. A broke",
      );
      if (openId(s) !== "A") {
        expect(MARK("A")).toBe(
          where === "open" && left.mark === "not sent" ? null : left.mark,
        );
        await openChat(s, "A");
      }
      expect(LINE()).toBe(left.line);
    });
  };

  both(
    "it stays through ten switches of chats and pages",
    async (s) => {
      for (const id of ["C", "B", "D", "C", "B"] as const) {
        await openChat(s, id);
        await openPage("beta");
      }
    },
    { line: "A broke", mark: "not sent" },
  );
  both(
    "a run that starts in another window ends it",
    (s) => push(s, [stateNote("A", "running", 17)]).then(() => undefined),
    { line: null, mark: "working" },
  );
  both(
    "a request, a run and an emptied box of another chat leave it",
    async (s) => {
      await openChat(s, "C");
      type(composer(), "cc");
      await enter();
      await push(s, [stateNote("C", "running", 17)]);
      type(composer(), "x");
      await emptyBox();
    },
    { line: "A broke", mark: "not sent" },
  );
  both(
    "the list read again after a reconnect leaves it",
    async (s) => {
      await drop(s);
      await reconnect(s);
    },
    { line: "A broke", mark: "not sent" },
  );

  test("a changed text leaves it, an emptied box ends it", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await a.fail();
    type(composer(), " more");
    await settle();
    expect(LINE()).toBe("A broke");
    await emptyBox();
    expect(LINE()).toBeNull();
    asked(s, { "chat.send": 1 });
  });

  test("a box that was empty already, and stays so, leaves it", async () => {
    const s = await openFour();
    const a = await begun(s, "A", "mode");
    await a.fail();
    await openChat(s, "B");
    await openChat(s, "A");
    expect(composer().value).toBe("");
    expect(LINE()).toBe("A broke");
    asked(s, { "chat.setMode": 1 });
  });

  test("a send that works after a failed one ends it", async () => {
    const s = await openFour();
    await (await sending(s, "A", "aa")).fail();
    await (await sending(s, "A", null)).works();
    expect(LINE()).toBeNull();
    asked(s, { "chat.send": 2 });
  });

  test("a queued message that works in the same chat ends a failed one, and its mark", async () => {
    const s = await openFour({ A: { state: "running" } });
    await (await sending(s, "A", "aa", "queue")).fail();
    const again = await sending(s, "A", null, "queue");
    await openChat(s, "B");
    await again.works();
    expect(MARK("A")).toBe("working");
    await openChat(s, "A");
    expect(LINE()).toBeNull();
    asked(s, { "chat.queue": 2 });
  });

  test("sending and queueing are one kind", async () => {
    const s = await openFour({ A: { state: "running" } });
    await (await sending(s, "A", "aa", "queue")).fail();
    await push(s, [stateNote("A", "idle", 17)]);
    expect(LINE()).toBe("A broke");
    await (await sending(s, "A", null, "send")).works();
    expect(LINE()).toBeNull();
    asked(s, { "chat.queue": 1, "chat.send": 1 });
  });

  test("a changed mode leaves a failed send, and its mark", async () => {
    const s = await openFour();
    const mode = await begun(s, "A", "mode");
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    await a.fail();
    await mode.works();
    expect(MARK("A")).toBe("not sent");
    await openChat(s, "A");
    expect(LINE()).toBe("A broke");
    asked(s, { "chat.send": 1, "chat.setMode": 1 });
  });

  test("a queued message that works leaves a failed change of mode", async () => {
    const s = await openFour({ A: { state: "running" } });
    await (await begun(s, "A", "mode")).fail();
    await (await sending(s, "A", "aa", "queue")).works();
    expect(composer().value).toBe("");
    expect(LINE()).toBe("A broke");
    asked(s, { "chat.queue": 1, "chat.setMode": 1 });
  });

  test("a change of mode and a resume that work end their own kind", async () => {
    const s = await ready("mode");
    await (await begun(s, "A", "mode")).fail();
    await (await begun(s, "A", "mode")).works();
    expect(LINE()).toBeNull();
    asked(s, { "chat.setMode": 2 });
    next();
    const t = await ready("resume");
    await (await begun(t, "A", "resume")).fail();
    expect(LINE()).toBe("A broke");
    await (await begun(t, "A", "resume")).works();
    expect(LINE()).toBeNull();
    asked(t, { "chat.resume": 2 });
  });

  test("a message sent from here, whose run starts, ends a failed change of mode", async () => {
    const s = await openFour();
    await (await begun(s, "A", "mode")).fail();
    await (await sending(s, "A", "aa")).works();
    await push(s, [stateNote("A", "running", 17)]);
    expect(LINE()).toBeNull();
    asked(s, { "chat.send": 1, "chat.setMode": 1 });
  });

  test("a new failure replaces the line", async () => {
    const s = await openFour();
    await (await sending(s, "A", "aa")).fail();
    await (await sending(s, "A", null, "send", "again")).fail();
    expect(LINE()).toBe("again");
    asked(s, { "chat.send": 2 });
  });

  test("a new window starts with no error and no mark", async () => {
    const s = await openFour();
    await unsentIn(s, "B");
    await (await sending(s, "A", "aa")).fail();
    next();
    const t = await openFour();
    expect(LINE()).toBeNull();
    expect(marks()).toEqual(NOBODY);
    await openChat(t, "B");
    expect(LINE()).toBeNull();
    asked(t, {});
  });
});

describe("T-POL2-07 the chat is gone (WE2)", () => {
  let errors: ReturnType<typeof vi.spyOn>;
  beforeEach(() => {
    errors = vi.spyOn(console, "error");
  });
  afterEach(() => {
    expect(errors).not.toHaveBeenCalled();
  });

  const gone = (heard: { assertive: () => string[] }): void => {
    expect(LINE()).toBeNull();
    expect(document.querySelector('[data-chat="A"]')).toBeNull();
    expect(Object.values(marks())).not.toContain("not sent");
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual([]);
  };

  test.each(["here", "in another window"])(
    "deleted %s while its error shows",
    async (where) => {
      const s = await openFour();
      await (await sending(s, "A", "aa")).fail();
      expect(ASSERT()).toBe("A broke");
      const heard = hear();
      await (where === "here"
        ? deleteFromRow("A")
        : push(s, [note("chat.deleted", { chatId: "A" })]));
      gone(heard);
      await openChat(s, "B");
      gone(heard);
      asked(s, {
        "chat.send": 1,
        ...(where === "here" ? { "chat.delete": 1 } : {}),
      });
    },
  );

  test.each([
    ["the failure", "fail", "A"],
    ["the failure", "fail", "B"],
    ["the success", "works", "A"],
    ["the success", "works", "B"],
  ] as const)(
    "deleted while its send is under way, %s after (%s), %s open",
    async (_, end, open) => {
      const s = await openFour();
      const a = await sending(s, "A", "aa");
      await openChat(s, open);
      const heard = hear();
      await push(s, [note("chat.deleted", { chatId: "A" })]);
      await (end === "fail" ? a.fail() : a.works());
      gone(heard);
      await openChat(s, "C");
      gone(heard);
      await hideSidebar();
      expect(BTN()).toBeNull();
      asked(s, { "chat.send": 1 });
    },
  );

  test("deleted from its row while it has the mark", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    await a.fail();
    expect(MARK("A")).toBe("not sent");
    const heard = hear();
    await deleteFromRow("A");
    gone(heard);
    await hideSidebar();
    expect(BTN()).toBeNull();
    asked(s, { "chat.send": 1, "chat.delete": 1 });
  });

  test("deleted while the window wasn't connected", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    await a.fail();
    const heard = hear();
    await drop(s);
    s.fr.chats = fourChats().filter((c) => c.chatId !== "A");
    await reconnect(s);
    gone(heard);
    asked(s, { "chat.send": 1 });
  });
});

describe("T-POL2-08 failures and successes that cross (WE1, WE2)", () => {
  test("a change of mode that fails after a send: its text, and the message's mark", async () => {
    const s = await openFour();
    const mode = await begun(s, "A", "mode", "no such mode");
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    await a.fail();
    await mode.fail();
    expect(MARK("A")).toBe("not sent");
    await openChat(s, "A");
    expect(LINE()).toBe("no such mode");
    expect(MARK("A")).toBeNull();
    asked(s, { "chat.send": 1, "chat.setMode": 1 });
  });

  test("when the mode is then changed, its line goes and the mark stays", async () => {
    const s = await openFour();
    const mode = await begun(s, "A", "mode");
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    await a.fail();
    await mode.fail();
    await byUser(() => {
      void s.store.chooseMode("A", "acceptEdits");
    });
    expect(s.store.getSnapshot().composerErrors).toEqual({});
    expect(MARK("A")).toBe("not sent");
    await openChat(s, "A");
    expect(LINE()).toBeNull();
    expect(MARK("A")).toBeNull();
    asked(s, { "chat.send": 1, "chat.setMode": 2 });
  });

  test("a queued message that fails stands in place of working, and stays when the run ends", async () => {
    const s = await openFour({ B: { state: "running" } });
    expect(MARK("B")).toBe("working");
    await unsentIn(s, "B", "A", "queue");
    expect(MARK("B")).toBe("not sent");
    await push(s, [stateNote("B", "idle", 17)]);
    expect(MARK("B")).toBe("not sent");
    asked(s, { "chat.queue": 1 });
  });

  test("the connection drops under a send: the error once, also after the reconnect", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    const heard = hear();
    await drop(s);
    await a.fail(disconnected());
    await reconnect(s);
    expect(LINE()).toBe(DROPPED);
    expect(composer().value).toBe("aa");
    expect(heard.assertive()).toEqual([DROPPED]);
    asked(s, { "chat.send": 1 });
  });

  test.each([
    ["the reconnect", false],
    ["the drop", true],
  ])(
    "the daemon did get the message, and the window sees the run at %s: the error goes",
    async (_, isSeen) => {
      const s = await openFour();
      const a = await sending(s, "A", "aa");
      if (isSeen) {
        await push(s, [stateNote("A", "running", 17)]);
      }
      await drop(s);
      await a.fail(disconnected());
      s.fr.chats = fourChats({ A: { state: "running", lastSeq: 18 } });
      await reconnect(s);
      expect(LINE()).toBeNull();
      expect(ASSERT()).toBe("");
      asked(s, { "chat.send": 1 });
    },
  );
});

const HELD_REVIEW = { pendingReviewId: "rv1", pendingReviewMode: "ask" };
const HELD_GATE = { pendingGateCardId: "g1" };

describe("T-POL2-09 one mark at a time (WE4, WE5)", () => {
  test("nothing else, and stopped", async () => {
    const s = await openFour({ C: { state: "stopped" } });
    expect(MARK("C")).toBe("stopped");
    await unsentIn(s, "B");
    await unsentIn(s, "C");
    expect(marks()).toEqual({ ...NOBODY, B: "not sent", C: "not sent" });
    asked(s, { "chat.send": 2 });
  });

  test.each<[string, Partial<ChatInfo>, ChatInfo["state"]]>([
    ["a permission", { pendingAsk: true, pendingAskId: "a1" }, "running"],
    ["a review", HELD_REVIEW as Partial<ChatInfo>, "idle"],
    ["a gate card", HELD_GATE, "idle"],
  ])("%s that waits comes first", async (_, waits, state) => {
    const s = await openFour({ B: { state } });
    await unsentIn(s, "B", "A", state === "running" ? "queue" : "send");
    await push(s, [stateNote("B", state, 17, waits)]);
    expect(MARK("B")).toBe("waiting on you");
    expect(text(chatRow("B"))).not.toContain("not sent");
    await push(s, [stateNote("B", state, 18)]);
    expect(MARK("B")).toBe("not sent");
    expect(text(chatRow("B"))).not.toContain("waiting on you");
  });

  test("the dot of a run that just finished stands beside it", async () => {
    const s = await openFour({ B: { state: "running" } });
    await unsentIn(s, "B", "A", "queue");
    await push(s, [stateNote("B", "idle", 17)]);
    expect(MARK("B")).toBe("not sent");
    expect(chatRow("B").querySelector(".finished-dot")).not.toBeNull();
  });

  test("the style is the one of waiting on you", async () => {
    const s = await openFour({ C: HELD_GATE });
    await unsentIn(s, "B");
    const look = (id: Id) =>
      must(chatRow(id).querySelector(".state")).className;
    expect(MARK("C")).toBe("waiting on you");
    expect(look("B")).toBe(look("C"));
  });
});

const WAITS: Partial<ChatInfo> = HELD_GATE;

describe("T-POL2-10 a closed group, and the hidden sidebar (WE6)", () => {
  const groupOf = (project: string): HTMLElement =>
    must(
      document.querySelector<HTMLElement>(
        `.chat-group[data-project="${project}"]`,
      ),
    );
  const toggle = (project: string) =>
    click(must(groupOf(project).querySelector(".group-toggle")));

  test("a closed group shows no mark, an opened one its row's", async () => {
    const s = await openFour();
    await unsentIn(s, "D");
    await toggle("p2");
    expect(text(groupOf("p2"))).not.toContain("not sent");
    await toggle("p2");
    expect(MARK("D")).toBe("not sent");
    await toggle("p2");
    await hideSidebar();
    expect(BTNtext()).toBe("1 chat needs you");
  });

  test.each<[string, Id[], Id[], string]>([
    ["B waits", ["B"], [], "1 chat waiting on you"],
    ["B and C wait", ["B", "C"], [], "2 chats waiting on you"],
    ["B unsent", [], ["B"], "1 chat needs you"],
    ["B waits, C unsent", ["B"], ["C"], "2 chats need you"],
    ["B waits and is unsent", ["B"], ["B"], "1 chat needs you"],
    ["B and C wait, D unsent", ["B", "C"], ["D"], "3 chats need you"],
  ])("%s", async (_, waiting, unsent, words) => {
    const s = await openFour();
    for (const id of unsent) {
      await unsentIn(s, id);
    }
    await push(
      s,
      waiting.map((id) => stateNote(id, "idle", 17, WAITS)),
    );
    expect(BTN()).toBeNull();
    await hideSidebar();
    expect(BTNtext()).toBe(words);
  });

  test("the open chat isn't counted, but it is while a page covers it", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await a.fail();
    await hideSidebar();
    expect(BTN()).toBeNull();
    await showSidebar();
    const again = await sending(s, "A", null);
    await openPage("beta");
    await again.fail();
    await hideSidebar();
    expect(BTNtext()).toBe("1 chat needs you");
  });

  test("a failed change of mode isn't counted", async () => {
    const s = await openFour();
    const b = await begun(s, "B", "mode");
    await openChat(s, "A");
    await b.fail();
    await hideSidebar();
    expect(BTN()).toBeNull();
  });

  test("once the last unsent one goes, the words are the old ones", async () => {
    const s = await openFour({ B: { state: "running" } });
    await unsentIn(s, "B", "A", "queue");
    await push(s, [stateNote("C", "idle", 17, WAITS)]);
    await hideSidebar();
    expect(BTNtext()).toBe("2 chats need you");
    await push(s, [note("chat.deleted", { chatId: "B" })]);
    expect(BTNtext()).toBe("1 chat waiting on you");
  });
});

describe("T-POL2-11 the button's press (WE6)", () => {
  test("the waiting chat first, then the longest unsent; Ctrl+J only the waiting", async () => {
    const s = await openFour();
    await unsentIn(s, "B");
    await push(s, [stateNote("C", "idle", 17, WAITS)]);
    await unsentIn(s, "D");
    type(composer(), "half a thought");
    await hideSidebar();
    expect(BTNtext()).toBe("3 chats need you");
    const ctrlJ = async () => {
      fireEvent.keyDown(document.body, { key: "j", ctrlKey: true });
      await settle();
    };
    await ctrlJ();
    expect(openId(s)).toBe("C");
    await openChat(s, "A");
    await click(must(BTN()));
    expect(openId(s)).toBe("C");
    expect(BTNtext()).toBe("2 chats need you");
    await push(s, [stateNote("C", "idle", 18)]);
    await ctrlJ();
    expect(openId(s)).toBe("C");
    await click(must(BTN()));
    expect(openId(s)).toBe("B");
    expect(LINE()).toBe("B broke");
    expect(BTNtext()).toBe("1 chat needs you");
    await click(must(BTN()));
    expect(openId(s)).toBe("D");
    expect(BTN()).toBeNull();
    await openChat(s, "A");
    expect(composer().value).toBe("half a thought");
    asked(s, { "chat.send": 2 });
  });

  test("a press from a page leads to the unsent chat", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await openPage("beta");
    await a.fail();
    await hideSidebar();
    await click(must(BTN()));
    expect(LINE()).toBe("A broke");
    expect(BTN()).toBeNull();
    asked(s, { "chat.send": 1 });
  });
});

describe("T-POL2-12 each failure is said once (WE7)", () => {
  const AWAY: Record<Kind, string> = {
    send: "Fix login: not sent. A broke",
    queue: "Fix login: not sent. A broke",
    resume: "Fix login: A broke",
    mode: "Fix login: A broke",
  };

  test.each(KINDS)("%s, open: the error, as today", async (kind) => {
    const s = await ready(kind);
    const a = await begun(s, "A", kind);
    const heard = hear();
    await a.fail();
    expect(heard.assertive()).toEqual(["A broke"]);
  });

  test.each(KINDS)("%s, not open: the title first", async (kind) => {
    const s = await ready(kind);
    const a = await begun(s, "A", kind);
    await openChat(s, "B");
    const heard = hear();
    await a.fail();
    expect(heard.assertive()).toEqual([AWAY[kind]]);
    await openChat(s, "A");
    await openChat(s, "B");
    await openChat(s, "A");
    await drop(s);
    await reconnect(s);
    expect(LINE()).toBe("A broke");
    expect(heard.assertive()).toEqual([AWAY[kind]]);
  });

  test("covered by a page: the title first", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    await openPage("beta");
    const heard = hear();
    await a.fail();
    expect(heard.assertive()).toEqual([AWAY.send]);
    await click(chatRow("A"));
    expect(heard.assertive()).toEqual([AWAY.send]);
  });

  test("the same words twice in a row are said twice", async () => {
    const s = await openFour();
    const heard = hear();
    await (await sending(s, "A", "aa")).fail();
    await (await sending(s, "A", null)).fail();
    expect(heard.assertive()).toEqual(["A broke", "A broke"]);
    heard.forget();
    for (let i = 0; i < 2; i += 1) {
      const again = await sending(s, "A", null);
      await openChat(s, "B");
      await again.fail();
    }
    expect(heard.assertive()).toEqual([AWAY.send, AWAY.send]);
    asked(s, { "chat.send": 4 });
  });

  test("two chats that fail at once are both said", async () => {
    const s = await openFour();
    const a = await sending(s, "A", "aa");
    const b = await sending(s, "B", "bb");
    await openChat(s, "C");
    const heard = hear();
    act(() => {
      a.reject(failure("A broke"));
      b.reject(failure("B broke"));
    });
    await settle();
    const all = heard.assertive().join(" ");
    expect(all).toContain("Fix login: not sent. A broke");
    expect(all).toContain("Add search: not sent. B broke");
    expect(all.match(/not sent/g)).toHaveLength(2);
  });

  test.each([
    ["200 characters", "x".repeat(200), "x".repeat(200)],
    ["markup and a hidden character", "<b>x</b>\u202Ey", "<b>x</b><U+202E>y"],
    ["no title", null, "alpha"],
  ])("a title with %s", async (_, title, shown) => {
    const s = await openFour(
      {},
      {
        chats: fourChats().map((c) =>
          c.chatId === "A" ? infoOf("A", { title }) : c,
        ),
      },
    );
    const a = await sending(s, "A", "aa");
    await openChat(s, "B");
    const heard = hear();
    await a.fail();
    expect(heard.assertive()).toEqual([`${shown}: not sent. A broke`]);
    expect(text(chatRow("A").querySelector(".chat-title"))).toBe(shown);
    expect(document.querySelector("[aria-live] b")).toBeNull();
  });
});
