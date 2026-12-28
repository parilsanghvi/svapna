// @vitest-environment jsdom
// UI-1 SB1 to SB5: hiding the sidebar, its focus, no idle pill, and the chats waiting while it is hidden (ui1-app-fixes-tests.md U1-65 to U1-71); the width is in scripts/tests/ui-shots.mjs.
import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import { must, notice } from "./a4-fixtures";
import {
  composer,
  disconnected,
  note,
  openChat,
  paste,
  push,
  settle,
  type,
} from "./harness";
import {
  COPY,
  START,
  type Opts,
  type Setup9,
  button,
  chatPane,
  chatRow,
  choice,
  click,
  drafted,
  field,
  fill,
  gear,
  key,
  next,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  sent,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting"]);

const SB1 = "Hide sidebar (Ctrl+B)";
const SB2 = "Show sidebar (Ctrl+B)";
const SB3 = (n: number) =>
  n === 1 ? "1 chat waiting on you" : `${String(n)} chats waiting on you`;

let scrolled: Element[] = [];

beforeEach(() => {
  scrolled = [];
  Element.prototype.scrollTo = function (this: Element) {
    scrolled.push(this);
  };
});

function shown(): boolean {
  return document.querySelector("nav.sidebar") !== null;
}

function toggle(): HTMLButtonElement {
  const first = must(document.querySelector(".statusbar button, .statusbar a"));
  expect(first.getAttribute("aria-label") ?? text(first)).toBe(
    shown() ? SB1 : SB2,
  );
  return first as HTMLButtonElement;
}

// The count's button beside the toggle, or null.
function count(): HTMLButtonElement | null {
  const all = screen
    .queryAllByRole<HTMLButtonElement>("button")
    .filter((b) => /^\d+ chats? (waiting on|needs?) you$/.test(text(b)));
  expect(all.length).toBeLessThan(2);
  if (all[0] !== undefined) {
    expect(toggle().nextElementSibling).toBe(all[0]);
  }
  return all[0] ?? null;
}

function counted(): string | null {
  const b = count();
  return b === null ? null : text(b);
}

// Whether the key's default was prevented.
async function press(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<boolean> {
  const kept = fireEvent.keyDown(target, { key: k, ...init });
  fireEvent.keyUp(target, { key: k, ...init });
  await settle();
  return !kept;
}

const ctrlB = (init: KeyboardEventInit = {}, target?: Element) =>
  press("b", { ctrlKey: true, ...init }, target);

function focus(el: Element): void {
  act(() => {
    (el as HTMLElement).focus();
  });
}

function withDraft(o: Opts = {}): Promise<Setup9> {
  return open9({
    chats: [o9Info("c1"), o9Info("c2"), o9Info("c3"), o1Info()],
    stored: { o1: drafted() },
    ...o,
  });
}

const onForm = async () => {
  const s = await withDraft({ open: "o1" });
  await click(button(chatPane(), COPY.B5));
  return s;
};

const VIEWS: [string, () => Promise<Setup9>, string | null][] = [
  ["a chat", () => withDraft(), null],
  [
    "settings",
    async () => {
      const s = await withDraft();
      await openPage("beta");
      return s;
    },
    COPY.S1("beta"),
  ],
  ["the form", onForm, COPY.F1("alpha")],
  ["the start screen", () => withDraft({ open: null }), "Start with a folder"],
  ["an onboarding chat", () => withDraft({ open: "o1" }), COPY.B1],
];

describe("U1-65 Ctrl+B (SB1)", () => {
  test.each(VIEWS)("from %s: hidden, then shown", async (_, open) => {
    const s = await open();
    expect(await ctrlB()).toBe(true);
    expect(shown()).toBe(false);
    expect(await ctrlB()).toBe(true);
    expect(shown()).toBe(true);
    nothingWritten(s);
  });

  test("in the composer and in a settings field, the text and its parts kept", async () => {
    await open9();
    const box = composer();
    type(box, "typed ");
    focus(box);
    paste(box, "pasted");
    await settle();
    const draft = box.value;
    expect(draft).toContain("typed ");
    expect(await ctrlB()).toBe(true);
    expect(shown()).toBe(false);
    expect(composer()).toBe(box);
    expect(box.value).toBe(draft);
    await ctrlB();
    expect(box.value).toBe(draft);
    await openPage("beta");
    await fill(field(COPY.S10), "my words");
    focus(field(COPY.S10));
    expect(await ctrlB()).toBe(true);
    expect(shown()).toBe(false);
    expect(field(COPY.S10).value).toBe("my words");
  });

  test("the sent message keeps its typed and pasted parts", async () => {
    const send = async (hide: boolean) => {
      const s = await open9();
      const box = composer();
      type(box, "typed ");
      paste(box, "pasted");
      if (hide) {
        await ctrlB();
        await ctrlB();
      }
      await key("Enter", box);
      const [first] = sent(s, "chat.send");
      next();
      return must(first).message;
    };
    const plain = await send(false);
    expect(plain).toEqual([
      { text: "typed ", origin: "typed" },
      { text: "pasted", origin: "pasted" },
    ]);
    expect(await send(true)).toEqual(plain);
  });

  test("other presses change nothing", async () => {
    await open9();
    for (const init of [
      { ctrlKey: true, altKey: true },
      { ctrlKey: true, shiftKey: true },
      { ctrlKey: true, metaKey: true },
      { ctrlKey: true, repeat: true },
      { ctrlKey: true, isComposing: true },
      {},
    ]) {
      await press("b", init, document.body);
      expect(shown(), JSON.stringify(init)).toBe(true);
    }
  });

  test("while the Auto notice, the key card or Delete's dialog is open: no change", async () => {
    await open9({ chats: [o9Info("c1", { autoNoticeVersion: null })] });
    await openPage("alpha");
    await click(choice(COPY.S21, COPY.S22[2]));
    expect(notice()).not.toBeNull();
    await ctrlB();
    expect(shown()).toBe(true);
    next();
    await open9({
      configure: (fr) => {
        fr.hasKey = false;
      },
    });
    expect(document.querySelector("dialog[open]")).not.toBeNull();
    await ctrlB();
    expect(shown()).toBe(true);
    next();
    await open9();
    fireEvent.contextMenu(chatRow("c3"));
    await settle();
    await click(screen.getByRole("menuitem", { name: "Delete chat" }));
    expect(document.querySelector("dialog[open]")).not.toBeNull();
    await ctrlB();
    expect(shown()).toBe(true);
  });

  test("a chat's open menu closes with it, and is closed when it is back", async () => {
    await open9();
    fireEvent.contextMenu(chatRow("c3"));
    await settle();
    expect(document.querySelector('[role="menu"]')).not.toBeNull();
    await ctrlB();
    expect(shown()).toBe(false);
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(composer());
    await ctrlB();
    expect(document.querySelector('[role="menu"]')).toBeNull();
  });

  test("a folded folder is still folded when it is back", async () => {
    await open9();
    const fold = () =>
      must(document.querySelector<HTMLElement>("nav.sidebar [aria-expanded]"));
    const was = fold().getAttribute("aria-expanded");
    await click(fold());
    const now = fold().getAttribute("aria-expanded");
    expect(now).not.toBe(was);
    await ctrlB();
    await ctrlB();
    expect(fold().getAttribute("aria-expanded")).toBe(now);
  });
});

describe("U1-66 the button (SB1)", () => {
  test("the status line's first control, named by what it does; it sends nothing", async () => {
    const s = await open9();
    const calls = s.fr.calls.length;
    await click(toggle());
    expect(shown()).toBe(false);
    expect(toggle().title).toBe(SB2);
    await click(toggle());
    expect(shown()).toBe(true);
    expect(toggle().title).toBe(SB1);
    expect(s.fr.calls).toHaveLength(calls);
  });
});

describe("U1-67 it always starts shown (SB2)", () => {
  test("nothing is stored, and a new window shows it", async () => {
    const kept = () => [
      localStorage.length,
      sessionStorage.length,
      document.cookie,
    ];
    const s = await open9();
    const before = kept();
    const calls = s.fr.calls.length;
    await ctrlB();
    expect(shown()).toBe(false);
    expect(kept()).toEqual(before);
    expect(s.fr.calls).toHaveLength(calls);
    next();
    await open9();
    expect(shown()).toBe(true);
  });
});

describe("U1-68 focus (SB3)", () => {
  test.each(VIEWS)(
    "%s: focus inside goes to the composer, or the heading; showing moves none",
    async (_, open, title) => {
      for (const from of [
        () => chatRow("c3"),
        () => gear("beta"),
        () => must(document.querySelector("nav.sidebar button")),
      ]) {
        await open();
        focus(from());
        expect(must(document.querySelector("nav.sidebar"))).toContain(
          document.activeElement,
        );
        await ctrlB();
        const at = must(document.activeElement);
        if (document.querySelector(".composer textarea") !== null) {
          expect(at).toBe(composer());
        } else {
          expect(at.tagName).toBe("H1");
          expect(text(at)).toBe(title);
        }
        await ctrlB();
        expect(document.activeElement).toBe(at);
        next();
      }
    },
  );

  test("a chat deleted elsewhere while it was open: its heading", async () => {
    const s = await open9();
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    focus(chatRow("c3"));
    await ctrlB();
    expect(document.activeElement?.tagName).toBe("H1");
  });

  test("focus in the main pane or on the button stays", async () => {
    await open9();
    focus(composer());
    await ctrlB();
    expect(document.activeElement).toBe(composer());
    await ctrlB();
    expect(document.activeElement).toBe(composer());
    await openPage("beta");
    const el = field(COPY.S10);
    focus(el);
    await ctrlB();
    expect(document.activeElement).toBe(el);
    await ctrlB();
    expect(document.activeElement).toBe(el);
    focus(toggle());
    await click(toggle());
    expect(document.activeElement).toBe(toggle());
  });
});

describe("U1-69 no idle (SB4)", () => {
  test("an idle row has no pill and no idle in its text or name; the others keep theirs", async () => {
    const at = (id: string, patch: Partial<ChatInfo>): ChatInfo => ({
      ...o9Info("c2", patch),
      chatId: id,
    });
    const s = await open9({
      chats: [
        o9Info("c1"),
        at("w", { state: "running" }),
        at("s", { state: "stopped" }),
        at("r", { state: "interrupted" }),
        at("p", { state: "running", pendingAsk: true }),
      ],
    });
    const row = (id: string) => chatRow(id);
    const words = (id: string) =>
      [
        text(row(id)),
        row(id).getAttribute("aria-label") ?? "",
        row(id).getAttribute("title") ?? "",
      ].join(" ");
    expect(row("c1").querySelector(".state")).toBeNull();
    expect(words("c1")).not.toMatch(/idle/i);
    for (const [id, label] of [
      ["w", "working"],
      ["s", "stopped"],
      ["r", "resuming"],
      ["p", "waiting on you"],
    ] as const) {
      expect(text(row(id).querySelector(".state"))).toBe(label);
      expect(
        within(must(document.querySelector("nav.sidebar"))).getAllByRole(
          "button",
          { name: new RegExp(label) },
        ),
      ).toContain(row(id));
    }
    const failing = s.fr.hold("chat.send");
    await openChat(s, "s");
    type(composer(), "x");
    await press("Enter", {}, composer());
    await openChat(s, "c1");
    expect(text(row("s").querySelector(".state"))).toBe("stopped");
    act(() => {
      failing.reject(disconnected());
    });
    await settle();
    expect(text(row("s").querySelector(".state"))).toBe("not sent");
  });
});

const REVIEW: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t0"],
  headCommit: "c".repeat(40),
  mode: "ask",
  level: "approve",
  reasons: [],
  tasks: [{ taskId: "t0", level: "approve" }],
  sections: [],
};
const ASK: ChatEvent = {
  type: "permissionAsked",
  askId: "a1",
  callId: "k1",
  tool: "run_shell",
  summary: "npm test",
  reasons: ["defaultAsk"],
  alwaysAllow: null,
  offers: ["allowOnce", "deny"],
};

const ids = ["c1", "b", "c", "d", "e"];

function moved(
  chatId: string,
  state: ChatState,
  seq: number,
  o: Partial<ChatInfo> = {},
) {
  return note("chat.stateChanged", {
    chatId,
    state,
    lastSeq: seq,
    pendingAsk: false,
    ...o,
  });
}

// A (c1) waits longest, then B's review, then C's offer; D's review runs and E is idle. The sidebar is hidden.
async function five(o: Opts = {}): Promise<Setup9> {
  const stored = {
    c1: [...START, ASK],
    b: [...START, REVIEW],
    c: [...START, ASK],
  };
  const n = START.length + 1;
  const s = await open9({
    chats: [
      ...ids.map((chatId) => ({
        ...o9Info("c3", { lastSeq: n }),
        chatId,
      })),
      o1Info(),
    ],
    stored: { ...stored, o1: drafted() },
    ...o,
  });
  const review = { pendingReviewId: "rv1", pendingReviewMode: "ask" as const };
  await push(s, [moved("c1", "running", n + 1, { pendingAsk: true })]);
  await push(s, [moved("b", "idle", n + 1, review)]);
  await push(s, [moved("c", "running", n + 1, { pendingAsk: true })]);
  await push(s, [moved("d", "running", n + 1, review)]);
  expect(count()).toBeNull();
  await ctrlB();
  return s;
}

const openId = (s: Setup9) => s.store.getSnapshot().openChatId;

describe("U1-70 who is counted (SB5)", () => {
  test("the chats that wait, but not the one on screen, and none with the sidebar shown", async () => {
    const s = await five();
    const n = START.length + 2;
    expect(counted()).toBe(SB3(2));
    await ctrlB();
    expect(count()).toBeNull();
    await ctrlB();
    await push(s, [moved("c", "running", n + 1)]);
    expect(counted()).toBe(SB3(1));
    await push(s, [moved("d", "idle", n + 1, { pendingReviewId: "rv1" })]);
    expect(counted()).toBe(SB3(2));
    await push(s, [note("chat.deleted", { chatId: "d" })]);
    expect(counted()).toBe(SB3(1));
    await push(s, [moved("c1", "idle", n + 1)]);
    expect(counted()).toBe(SB3(1));
    await click(must(count()));
    expect(openId(s)).toBe("b");
    expect(count()).toBeNull();
  });

  test("an unsent message is counted too, and changes the words", async () => {
    const s = await five();
    const failing = s.fr.hold("chat.send");
    await openChat(s, "e");
    type(composer(), "x");
    await press("Enter", {}, composer());
    await openChat(s, "c1");
    act(() => {
      failing.reject(disconnected());
    });
    await settle();
    expect(counted()).toBe("3 chats need you");
    await click(must(count()));
    expect(openId(s)).toBe("b");
  });

  test("settings, the form and the start screen: all of them", async () => {
    const s = await five();
    await ctrlB();
    await openPage("beta");
    await ctrlB();
    expect(counted()).toBe(SB3(3));
    await ctrlB();
    await click(chatRow("o1"));
    await ctrlB();
    expect(counted()).toBe(SB3(3));
    await click(button(chatPane(), COPY.B5));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(counted()).toBe(SB3(3));
    nothingWritten(s);
    next();
    await five({ open: null });
    expect(counted()).toBe(SB3(3));
  });
});

describe("U1-71 its press (SB5, N1)", () => {
  test("opens the longest-waiting it counts, its card in view; Ctrl+J picks the open one", async () => {
    const s = await five();
    await ctrlB();
    type(composer(), "half a thought");
    await openPage("beta");
    await fill(field(COPY.S10), "unsaved words");
    await click(chatRow("c1"));
    await ctrlB();
    await press("j", { ctrlKey: true }, document.body);
    expect(openId(s)).toBe("c1");
    scrolled = [];
    await click(must(count()));
    expect(openId(s)).toBe("b");
    expect(shown()).toBe(false);
    expect(chatPane().querySelectorAll("[data-card]")).toHaveLength(1);
    expect(scrolled.some((e) => e.classList.contains("rows"))).toBe(true);
    expect(counted()).toBe(SB3(2));
    await click(must(count()));
    expect(openId(s)).toBe("c1");
    expect(composer().value).toBe("half a thought");
    await ctrlB();
    await openPage("beta");
    expect(field(COPY.S10).value).toBe("unsaved words");
    nothingWritten(s);
  });

  test("from settings it opens the longest-waiting chat", async () => {
    const s = await five();
    await ctrlB();
    await openPage("beta");
    await ctrlB();
    await click(must(count()));
    expect(document.querySelector(".settings-head")).toBeNull();
    expect(openId(s)).toBe("c1");
    expect(counted()).toBe(SB3(2));
    nothingWritten(s);
  });
});
