// @vitest-environment jsdom
// B2 K, PA: the keys and the command palette (b2-finding-things-tests.md T-B2-01 to 10, 12, 13, 15, 16); sizes, the marked row's look and contrast are in ui-checks.mjs's palette states.
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import { KEY_LIST } from "../model/keys";
import {
  CONNECTED,
  V,
  a4Info,
  click,
  modes,
  must,
  notice,
  noticeButton,
  paa,
  useA4Env,
} from "./a4-fixtures";
import {
  TASK,
  active,
  after,
  button,
  chatOf,
  choose,
  field,
  focusBox,
  group,
  groups,
  marked,
  named,
  nameOf,
  names,
  openPalette,
  out,
  palette,
  pickMode,
  press,
  rows,
  searchRow,
  sentSince,
  typeIn,
  useScrolls,
  withTask,
  win,
} from "./b2-fixtures";
import {
  type Setup,
  caret,
  composer,
  conn,
  note,
  push,
  rpcError,
  setup,
  stateChanged,
  type,
} from "./harness";
import { HS, esc1 } from "./m5-fixtures";

useA4Env();
useScrolls();

const DONE = "Mark this task done";
const CLOSE = "Close this task";
const DISCARD = "Discard this task";
const WAITING = "Go to the chat that has waited longest for you";
const KEYS = "API keys";
const SIDEBAR = "Show or hide the sidebar";
const HERE = "New chat in this folder";
const OWN = "Settings of this project";
const PICTURE = "Add a picture";

const many = (n = 400): ChatInfo[] =>
  Array.from({ length: n }, (_, i) =>
    chatOf(`c${String(i + 1)}`, n - i, {
      projectId: `p${String(i % 30)}`,
      folder: `C:\\work\\folder-${String(i % 30)}`,
      title: i % 50 === 7 ? "t".repeat(200) : `Title ${String(i + 1)}`,
    }),
  );
const three = (): ChatInfo[] => [
  chatOf("c1", 9),
  chatOf("c2", 8),
  chatOf("c3", 7),
];
const dialogs = (): number => document.querySelectorAll("dialog[open]").length;
const at = (): number =>
  rows().findIndex((r) => r.getAttribute("aria-selected") === "true");

describe("T-B2-01 one table of keys (K1)", () => {
  test("the palette shows the keys of the list of keys", async () => {
    await withTask({}, [chatOf("c2", 3, { pendingAsk: true })]);
    await openPalette();
    const listed = KEY_LIST.flatMap((g) => g.keys.map(([key]) => key));
    const shown = rows()
      .map((r) => r.querySelector(".palette-more")?.textContent ?? "")
      .filter((words) => words.startsWith("Ctrl"));
    expect(shown).toHaveLength(5);
    for (const key of shown) {
      expect(listed).toContain(key);
    }
  });

  test("no key stands twice for the window, and Ctrl+K is among them", () => {
    const keys = KEY_LIST.filter((g) => g.title !== "In a chat").flatMap((g) =>
      g.keys.map(([key]) => key).filter((key) => key.startsWith("Ctrl")),
    );
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys).toContain("Ctrl+K");
  });
});

describe("T-B2-02 where Ctrl+K works (K2, K3)", () => {
  test("while typing, and the unsent words stay", async () => {
    await win({ chats: three() });
    focusBox();
    type(composer(), "half a thought");
    expect(await press("k", { ctrlKey: true })).toBe(false);
    expect(palette()).not.toBeNull();
    expect(composer().value).toBe("half a thought");
  });

  test.each<[string, (s: Setup) => void]>([
    [
      "Settings",
      (s) => {
        s.store.openSettings("p-c1");
      },
    ],
    [
      "Memory",
      (s) => {
        s.store.openMemory({ kind: "user" });
      },
    ],
  ])("on %s", async (_, go) => {
    const s = await win({ chats: three() });
    act(() => {
      go(s);
    });
    expect(await press("k", { ctrlKey: true })).toBe(false);
    expect(palette()).not.toBeNull();
  });

  test("with no chat at all", async () => {
    await setup();
    await press("k", { ctrlKey: true });
    expect(palette()).not.toBeNull();
  });

  test.each<[string, (s: Setup) => Promise<void>]>([
    [
      "the list of keys",
      async () => {
        await press("F1");
      },
    ],
    ["the Auto notice", () => pickMode("Auto")],
    [
      "the delete question",
      async (s) => {
        act(() => {
          s.store.askDelete("c2");
        });
        await push(s, []);
      },
    ],
  ])("not over %s", async (_, go) => {
    const s = await win({ chats: three() });
    await go(s);
    expect(dialogs()).toBe(1);
    expect(await press("k", { ctrlKey: true })).toBe(false);
    expect(palette()).toBeNull();
    expect(dialogs()).toBe(1);
  });

  test("near keys, a held key and a composing input method do nothing", async () => {
    await win({ chats: three() });
    focusBox();
    for (const init of [
      { ctrlKey: true, shiftKey: true },
      { altKey: true },
      { ctrlKey: true, altKey: true },
      { ctrlKey: true, repeat: true },
      { ctrlKey: true, isComposing: true },
      {},
    ]) {
      await press("k", init);
      expect(palette(), JSON.stringify(init)).toBeNull();
    }
  });
});

describe("T-B2-03 open, move, choose, close (PA1)", () => {
  test("the box has the focus, and the mark stays inside the list", async () => {
    await win({ chats: three() });
    await openPalette();
    expect(document.activeElement).toBe(field());
    const last = rows().length - 1;
    const steps: [string, KeyboardEventInit, number][] = [
      ["ArrowUp", {}, 0],
      ["ArrowDown", {}, 1],
      ["End", { ctrlKey: true }, last],
      ["ArrowDown", {}, last],
      ["ArrowUp", {}, last - 1],
      ["Home", { ctrlKey: true }, 0],
    ];
    expect(at()).toBe(0);
    for (const [key, init, to] of steps) {
      expect(await press(key, init)).toBe(false);
      expect(marked()).toHaveLength(1);
      expect(at(), key).toBe(to);
      expect(field().getAttribute("aria-activedescendant")).toBe(
        must(marked()[0]).id,
      );
    }
    expect(document.activeElement).toBe(field());
  });

  test("Home and End stay with the text, and typing marks the first row", async () => {
    await win({ chats: three() });
    await openPalette();
    await press("ArrowDown");
    await press("ArrowDown");
    expect(await press("Home")).toBe(true);
    expect(await press("End")).toBe(true);
    expect(at()).toBe(2);
    await typeIn("t");
    expect(at()).toBe(0);
  });

  test.each<[string, KeyboardEventInit]>([
    ["Escape", {}],
    ["k", { ctrlKey: true }],
  ])(
    "%s closes, stops nothing and gives focus and caret back",
    async (key, init) => {
      const s = await win({
        chats: [chatOf("c1", 9, { state: "running" }), chatOf("c2", 8)],
      });
      focusBox();
      type(composer(), "hello");
      caret(composer(), 2);
      await openPalette();
      await typeIn("ab");
      const from = out(s).length;
      await press(key, init);
      expect(palette()).toBeNull();
      expect(document.activeElement).toBe(composer());
      expect(composer().selectionStart).toBe(2);
      expect(sentSince(s, from)).toEqual([]);
      await openPalette();
      expect(field().value).toBe("");
    },
  );

  test("closed, the focus goes back to a row of the sidebar", async () => {
    await win({ chats: three() });
    const row = button('[data-chat="c2"] .chat-row');
    act(() => {
      row.focus();
    });
    await openPalette();
    await press("Escape");
    expect(document.activeElement).toBe(row);
  });

  test("a click chooses, and a held Enter doesn't", async () => {
    const s = await win({ chats: three() });
    await openPalette();
    await press("Enter", { repeat: true });
    expect(palette()).not.toBeNull();
    await click(must(rows()[1]));
    expect(palette()).toBeNull();
    expect(s.store.getSnapshot().openChatId).toBe("c3");
    expect(document.activeElement).toBe(composer());
  });
});

describe("T-B2-04 the empty box: the last chats first (PA2)", () => {
  test("of 400, the five last active without the open one, and back again", async () => {
    const s = await win({ chats: many(), open: "c3" });
    await openPalette();
    expect(groups()).toEqual(["Chats", "Actions"]);
    expect(group("Chats")).toEqual(
      [1, 2, 4, 5, 6].map((n) => `Title ${String(n)}`),
    );
    await press("Enter");
    expect(s.store.getSnapshot().openChatId).toBe("c1");
  }, 30_000);

  test("Ctrl+K and Enter twice is back at the first chat", async () => {
    const s = await win({ chats: three() });
    await openPalette();
    await press("Enter");
    expect(s.store.getSnapshot().openChatId).toBe("c2");
    await openPalette();
    await press("Enter");
    expect(s.store.getSnapshot().openChatId).toBe("c1");
  });

  test("only the open chat: the first action is marked", async () => {
    await win({ chats: [chatOf("c1", 9)] });
    await openPalette();
    expect(groups()).toEqual(["Actions"]);
    expect(nameOf(must(marked()[0]))).toBe("New chat");
  });

  test("on a page of its own no chat is on screen, so the last one can be chosen", async () => {
    const s = await win({ chats: three() });
    act(() => {
      s.store.openSettings("p-c1");
    });
    await openPalette();
    expect(group("Chats")).toEqual(["Title c1", "Title c2", "Title c3"]);
  });
});

describe("T-B2-05 which actions are there (PA2)", () => {
  const FEW = ["New chat", "Memory", KEYS, SIDEBAR, "Open the log"];
  const own = (...own1: string[]): string[] => [
    "New chat",
    HERE,
    ...own1,
    PICTURE,
    OWN,
    "Memory",
    KEYS,
    SIDEBAR,
    "Open the log",
  ];
  async function actions(): Promise<string[]> {
    await openPalette();
    return group("Actions");
  }

  test("no chat", async () => {
    await setup();
    expect(await actions()).toEqual(FEW);
  });

  test("dreams on", async () => {
    await setup(undefined, { dreams: true });
    expect(await actions()).toEqual([
      "New chat",
      "Memory",
      "Dreams",
      KEYS,
      SIDEBAR,
      "Open the log",
    ]);
  });

  test("a chat with no open task, and the mode it is in is left out", async () => {
    await win({ chats: [chatOf("c1", 9, { mode: "acceptEdits" })] });
    expect(await actions()).toEqual(
      own("Mode: Plan", "Mode: Ask", "Mode: Auto"),
    );
  });

  test("Auto isn't on offer", async () => {
    await win({ chats: [chatOf("c1", 9)], availability: "off" });
    expect(await actions()).toEqual(own("Mode: Plan", "Mode: Accept edits"));
  });

  test("an open task, idle", async () => {
    await withTask();
    expect(await actions()).toEqual(
      own(
        DONE,
        CLOSE,
        DISCARD,
        "Mode: Plan",
        "Mode: Accept edits",
        "Mode: Auto",
      ),
    );
  });

  test("a running task has no button in the chat, so no row here", async () => {
    const s = await withTask();
    await push(s, [stateChanged("c1", "running", 20)]);
    expect(document.querySelector(".task-actions button")).toBeNull();
    expect(await actions()).toEqual(
      own("Mode: Plan", "Mode: Accept edits", "Mode: Auto"),
    );
  });

  test("a chat waits", async () => {
    await win({
      chats: [chatOf("c1", 9), chatOf("c2", 8, { pendingAsk: true })],
    });
    expect(await actions()).toContain(WAITING);
  });

  test("a setup chat has no task and no mode to choose", async () => {
    await win({ chats: [chatOf("c1", 9, { kind: "onboarding" })] });
    expect(document.querySelector("button.mode")).toBeNull();
    const shown = await actions();
    expect(shown.filter((n) => /Mode|task|Settings/.test(n))).toEqual([]);
  });

  test("the open chat was deleted in another window", async () => {
    const s = await withTask();
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    expect(await actions()).toEqual(FEW);
  });
});

describe("T-B2-06 an action does what its button does (PA3, N1)", () => {
  const two =
    (patch: Partial<ChatInfo> = {}) =>
    (): Promise<Setup> =>
      withTask({ ...patch }, [chatOf("c2", 3, { pendingAsk: true })]);
  const refusing = async (): Promise<Setup> => {
    const s = await withTask();
    s.fr.on("task.markDone", () => {
      throw rpcError(-32602, "chatBusy");
    });
    return s;
  };
  const CASES: [
    string,
    () => Promise<Setup>,
    string,
    () => Promise<unknown>,
  ][] = [
    ["New chat", two(), "New chat", () => click(button(".new-chat"))],
    [HERE, two(), HERE, () => click(button(".chat-header .new-here"))],
    [WAITING, two(), WAITING, () => press("j", { ctrlKey: true })],
    [DONE, two(), DONE, () => click(named("Mark done"))],
    [`${DONE}, refused`, refusing, DONE, () => click(named("Mark done"))],
    [CLOSE, two(), CLOSE, () => click(named("Close task"))],
    [DISCARD, two(), DISCARD, () => click(named("Discard"))],
    ["Ask", two({ mode: "acceptEdits" }), "Mode: Ask", () => pickMode("Ask")],
    [
      "Accept edits",
      two(),
      "Mode: Accept edits",
      () => pickMode("Accept edits"),
    ],
    ["Auto", two(), "Mode: Auto", () => pickMode("Auto")],
    [OWN, two(), OWN, () => click(button(".group-settings"))],
    ["Memory", two(), "Memory", () => click(button(".memory-open"))],
    ["the sidebar", two(), SIDEBAR, () => press("b", { ctrlKey: true })],
  ];
  test.each(CASES)("%s", async (_, make, row, byButton) => {
    const theirs = await after(make, async () => {
      await byButton();
    });
    const ours = await after(make, () => choose(row));
    expect(ours.sent).toEqual(theirs.sent);
    expect(ours.page).toBe(theirs.page);
    expect(theirs.sent.map((c) => c.method)).not.toContain("permission.answer");
  });

  test("Discard asks first, with the focus in the question, and Esc leaves all as it was", async () => {
    const s = await withTask();
    focusBox();
    const from = out(s).length;
    await choose(DISCARD);
    expect(sentSince(s, from)).toEqual([]);
    const asked = must(
      document.querySelector('[role="alertdialog"], .confirm'),
    );
    expect(asked.contains(document.activeElement)).toBe(true);
    await press("Escape");
    expect(sentSince(s, from)).toEqual([]);
    expect(named("Discard").disabled).toBe(false);
    expect(document.activeElement).not.toBe(document.body);
  });

  test("a task that ends while the palette is open takes its rows along", async () => {
    const s = await withTask();
    await openPalette();
    await typeIn("discard");
    expect(names()).toEqual([DISCARD]);
    await push(s, [stateChanged("c1", "running", 20)]);
    expect(names()).toEqual([]);
    const from = out(s).length;
    await press("Enter");
    expect(sentSince(s, from)).not.toContain("task.discard");
    expect(document.querySelector('[role="alertdialog"], .confirm')).toBeNull();
  });
});

describe("T-B2-07 Auto through the palette (PA3)", () => {
  const chat = (acked: number | null): Promise<Setup> =>
    win({ chats: [a4Info("c1", { autoNoticeVersion: acked })] });

  test.each([
    ["never accepted", null],
    ["an older notice accepted", V - 1],
  ])("%s: the notice comes and nothing is sent", async (_, acked) => {
    const s = await chat(acked);
    const from = out(s).length;
    await choose("Mode: Auto");
    expect(notice()).not.toBeNull();
    expect(sentSince(s, from)).toEqual([]);
    await click(noticeButton("Not now"));
    expect(notice()).toBeNull();
    expect(sentSince(s, from)).toEqual([]);
    await choose("Mode: Auto");
    await press("Escape");
    expect(sentSince(s, from)).toEqual([]);
  });

  test("Turn on Auto: the acknowledge, then the mode, once each", async () => {
    const s = await chat(null);
    const from = out(s).length;
    await choose("Mode: Auto");
    await click(noticeButton("Turn on Auto"));
    expect(sentSince(s, from)).toEqual([
      "autoNotice.acknowledge",
      "chat.setMode",
    ]);
    expect(modes(s.fr)).toEqual(["auto"]);
  });

  test("accepted before: only the mode", async () => {
    const s = await chat(V);
    const from = out(s).length;
    await choose("Mode: Auto");
    expect(notice()).toBeNull();
    expect(sentSince(s, from)).toEqual(["chat.setMode"]);
  });

  test("Auto goes away while the palette is open", async () => {
    const s = await chat(V);
    await openPalette();
    await typeIn("auto");
    s.fr.availability = "off";
    await push(s, [conn("reconnecting")]);
    await push(s, [CONNECTED]);
    await press("Enter");
    expect(modes(s.fr)).toEqual([]);
  });
});

test("T-B2-08 the palette over a waiting card answers nothing (K3, PA3, N1)", async () => {
  const s = await win({
    chats: [
      chatOf("c1", 9, { state: "running", pendingAsk: true }),
      chatOf("c2", 8),
    ],
    events: paa(),
  });
  expect(document.querySelector("[data-ask-live]")).not.toBeNull();
  await openPalette();
  for (const letter of ["y", "a", "n", "t"]) {
    expect(await press(letter)).toBe(true);
  }
  await press("Enter", { ctrlKey: true });
  await press("Enter", { repeat: true });
  await press("Escape");
  expect(s.fr.requests("permission.answer")).toEqual([]);
  expect(s.fr.requests("chat.cancel")).toEqual([]);
  expect(document.querySelector("[data-ask-live]")).not.toBeNull();
  await press("y", {}, document.body);
  expect(s.fr.requests("permission.answer")).toHaveLength(1);
});

describe("T-B2-09 filtering (PA4, PA6)", () => {
  const titled = (...titles: string[]): Promise<Setup> =>
    win({
      chats: [
        chatOf("c1", 99, { title: "The open one" }),
        ...titles.map((title, i) =>
          chatOf(`c${String(i + 2)}`, 50 - i, { title }),
        ),
      ],
    });
  async function found(words: string): Promise<string[]> {
    await openPalette();
    await typeIn(words);
    return group("Chats");
  }

  const ids = (): (string | undefined)[] =>
    rows()
      .filter((r) => r !== searchRow())
      .map((r) => r.id.split("-").at(-1));

  test("every word, in title or folder, in any order and letter case", async () => {
    await win({
      chats: [
        chatOf("c1", 9),
        chatOf("c2", 8, { title: "Fix the retry", folder: "C:\\work\\svapna" }),
        chatOf("c3", 7, { title: "Fix the retry", folder: "C:\\work\\other" }),
        chatOf("c4", 6, { title: "Svapna's look" }),
      ],
    });
    await openPalette();
    await typeIn("RETRY  svap ");
    expect(ids()).toEqual(["c2"]);
    await typeIn("svap retry");
    expect(ids()).toEqual(["c2"]);
  });

  test("actions and chats together, but no name made of both", async () => {
    await titled("Zebra mode");
    expect(await found("mode")).toEqual(["Zebra mode"]);
    expect(group("Actions")).toEqual([
      "Mode: Plan",
      "Mode: Accept edits",
      "Mode: Auto",
    ]);
    await typeIn("new zebra");
    expect(names()).toEqual([]);
  });

  test("names that begin with the text first, then newest first", async () => {
    await titled("Fix ret", "Retry B", "Turret", "Retry A");
    expect(await found("ret")).toEqual([
      "Retry B",
      "Retry A",
      "Fix ret",
      "Turret",
    ]);
  });

  test("the group with the best match first", async () => {
    await titled("Task list", "The mark");
    await openPalette();
    await typeIn("task");
    expect(groups()).toEqual(["Chats", "Actions"].slice(0, groups().length));
    await typeIn("mode");
    expect(groups()[0]).toBe("Actions");
    await typeIn("the");
    expect(groups()[0]).toBe("Chats");
    await typeIn("new");
    expect(groups()[0]).toBe("Actions");
  });

  test.each([
    ["É", "crème brûlée"],
    ["дом", "ДОМ и сад"],
    ["ΣΟΦΟ", "σοφος"],
    ["ΣΟΦΟΣ", "ΣΟΦΟΣΑ"],
    ["a.b*(", "Pattern a.b*( here"],
    ["\\d", "Regex \\d+"],
  ])("%s finds %s", async (words, title) => {
    await titled(title, "Something else");
    expect(await found(words)).toEqual([title]);
  });

  test("only spaces is an empty box", async () => {
    await titled("One", "Two");
    await openPalette();
    const before = names();
    await typeIn("   ");
    expect(names()).toEqual(before);
  });
});

describe("T-B2-10 at most eight, and a list that changes (PA6)", () => {
  test("eight, three, none", async () => {
    await win({ chats: many(60) });
    await openPalette();
    await typeIn("title");
    expect(group("Chats")).toHaveLength(8);
    await typeIn("title 33");
    expect(group("Chats")).toEqual(["Title 33"]);
    await typeIn("title 33 zebra");
    expect(rows()).toEqual([searchRow()]);
    expect(marked()).toEqual([searchRow()]);
    expect(must(palette()).textContent).toContain("Nothing matches");
    await typeIn("\u00e6");
    expect(rows()).toEqual([]);
    expect(field().getAttribute("aria-activedescendant")).toBeNull();
    await press("Enter");
    expect(palette()).not.toBeNull();
  });

  test("the mark stays on its chat when another becomes active", async () => {
    const s = await win({ chats: three() });
    await openPalette();
    expect(nameOf(must(marked()[0]))).toBe("Title c2");
    await push(s, [active("c3", 60)]);
    expect(names().slice(0, 2)).toEqual(["Title c3", "Title c2"]);
    await press("Enter");
    expect(s.store.getSnapshot().openChatId).toBe("c2");
  });

  test("the mark stays on its action when a chat goes", async () => {
    const s = await withTask({}, [chatOf("c2", 8), chatOf("c3", 7)]);
    await openPalette();
    while (nameOf(must(marked()[0])) !== CLOSE) {
      await press("ArrowDown");
    }
    await push(s, [note("chat.deleted", { chatId: "c3" })]);
    expect(names()).not.toContain("Title c3");
    expect(nameOf(must(marked()[0]))).toBe(CLOSE);
  });
});

describe("T-B2-12 not connected (PA7)", () => {
  const isOff = (r: Element): boolean =>
    r.getAttribute("aria-disabled") === "true";

  test("the rows stay, greyed, and do nothing", async () => {
    const s = await withTask({}, [chatOf("c2", 8)]);
    await openPalette();
    const before = names();
    await push(s, [conn("reconnecting")]);
    expect(names()).toEqual(before);
    const line = must(document.querySelector(".palette-note"));
    expect(line.textContent).toBe("Not connected");
    expect(line.getAttribute("role")).toBe("status");
    expect(
      rows()
        .filter((r) => !isOff(r))
        .map(nameOf),
    ).toEqual([SIDEBAR, "Open the log"]);
    const from = out(s).length;
    for (const row of rows().filter(isOff)) {
      await click(row);
    }
    await press("Enter");
    await press("Enter", { ctrlKey: true });
    expect(palette()).not.toBeNull();
    expect(sentSince(s, from)).toEqual([]);
    expect(s.store.getSnapshot().openChatId).toBe("c1");
  });

  test("the sidebar and the log still work", async () => {
    const s = await win({ chats: three() });
    await push(s, [conn("reconnecting")]);
    await choose(SIDEBAR);
    expect(document.querySelector("nav.sidebar")).toBeNull();
    await choose("Open the log");
    expect(s.fr.commands("open_diagnostics_log")).toHaveLength(1);
  });

  test("back again: text, mark and focus stay, and nothing is made up for", async () => {
    const s = await win({ chats: three() });
    await openPalette();
    await typeIn("title");
    await press("ArrowDown");
    await push(s, [conn("reconnecting")]);
    await press("Enter");
    await push(s, [CONNECTED]);
    expect(field().value).toBe("title");
    expect(nameOf(must(marked()[0]))).toBe("Title c3");
    expect(document.activeElement).toBe(field());
    expect(document.querySelector(".palette-note")).toBeNull();
    expect(s.store.getSnapshot().openChatId).toBe("c1");
    await press("Enter");
    expect(s.store.getSnapshot().openChatId).toBe("c3");
  });
});

test("T-B2-13 odd names are shown as in the sidebar (PA8)", async () => {
  const long = "x".repeat(200);
  await win({
    chats: [
      chatOf("c1", 9),
      chatOf("c2", 8, {
        title: HS,
        folder: `C:\\work\\${HS.replaceAll("/", "")}`,
      }),
      chatOf("c3", 7, { title: "**bold** [a](http://x)" }),
      chatOf("c4", 6, { title: long }),
      chatOf("c5", 5, { title: "😀".repeat(100) }),
    ],
  });
  await openPalette();
  expect(group("Chats")).toEqual([
    esc1(HS),
    "**bold** [a](http://x)",
    long,
    "😀".repeat(100),
  ]);
  const list = must(palette());
  expect(list.querySelectorAll("a, b, img, script")).toHaveLength(0);
  expect(must(list.querySelector(".palette-folder")).textContent).toBe(
    esc1(HS.replaceAll("/", "")),
  );
  for (const row of rows().slice(0, 4)) {
    expect(
      row.querySelector(".palette-more")?.lastElementChild?.textContent,
    ).toMatch(/\S/);
  }
});

test("T-B2-15 no row replaces a key or renames a chat at once (PA10)", async () => {
  await win({ chats: three() });
  await openPalette();
  expect(names().join()).not.toMatch(/replace|rename/i);
  await typeIn("Replace API key");
  expect(names()).toEqual([]);
  await typeIn("API key");
  expect(names()).toEqual([KEYS]);
});

describe("T-B2-16 the rows with no button today (PA2)", () => {
  test("the chat that waits longest, its card in view and unanswered", async () => {
    const s = await win({
      chats: [
        chatOf("c1", 9),
        chatOf("c2", 8, { pendingAsk: true }),
        chatOf("c3", 7),
      ],
    });
    await push(s, [stateChanged("c3", "running", 5, true)]);
    await choose(WAITING);
    expect(s.store.getSnapshot().openChatId).toBe("c2");
    expect(s.fr.requests("permission.answer")).toEqual([]);
  });

  test("the open chat is the only one that waits", async () => {
    const s = await win({
      chats: [chatOf("c1", 9, { state: "running", pendingAsk: true })],
      events: paa(),
    });
    await choose(WAITING);
    expect(s.store.getSnapshot().openChatId).toBe("c1");
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    expect(s.fr.requests("permission.answer")).toEqual([]);
  });

  test("the log", async () => {
    const s = await win({ chats: three(), events: TASK });
    await choose("Open the log");
    expect(s.fr.commands("open_diagnostics_log")).toHaveLength(1);
    fireEvent.keyUp(document.body, { key: "Enter" });
    expect(s.fr.requests("chat.send")).toEqual([]);
  });
});
