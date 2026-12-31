// @vitest-environment jsdom
// Renaming a chat (pol3-6-endings-keys-rename-tests.md T-POL3-68 to 79).
import { act, createEvent, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import { must } from "./a4-fixtures";
import {
  HELLO,
  composer,
  conn,
  disconnected,
  note,
  push,
  rpcError,
  settle,
} from "./harness";
import {
  START,
  type Setup9,
  button,
  byUser,
  chatPane,
  chatRow,
  click,
  o1Info,
  o9Info,
  open9,
  sent,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  asked,
  drop,
  failure,
  fourChats,
  openFour,
  openId,
  reconnect,
} from "./pol2-fixtures";
import { ASK, CALL, stateNote } from "./ui2-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);
const wide = window.innerWidth;
beforeEach(() => {
  Element.prototype.scrollTo = () => undefined;
  Element.prototype.scrollIntoView = () => undefined;
});
afterEach(() => {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: wide,
  });
});

const FAILED = "Couldn't save the name. Press Enter to try again.";
const item = (id: string): HTMLElement =>
  must(document.querySelector<HTMLElement>(`.chat-item[data-chat="${id}"]`));
const box = (id: string): HTMLInputElement | null =>
  item(id).querySelector<HTMLInputElement>('input[type="text"]');
const field = (id: string): HTMLInputElement => must(box(id));
const more = (id: string): HTMLElement =>
  must(item(id).querySelector<HTMLElement>(".row-actions button"));
const titleOf = (id: string): string =>
  text(item(id).querySelector(".chat-title"));
const on = (): Element | null => document.activeElement;
const focusOn = (el: Element): void => {
  act(() => {
    (el as HTMLElement).focus();
  });
};

// Presses the key where the focus is; whether the browser's own action was prevented.
async function press(key: string, init: KeyboardEventInit = {}) {
  let isPrevented = false;
  await byUser(() => {
    const e = createEvent.keyDown(on() ?? document.body, { key, ...init });
    fireEvent(on() ?? document.body, e);
    isPrevented = e.defaultPrevented;
  });
  return isPrevented;
}

// A mouse press as a browser gives it: the focus moves to what takes it, or to nothing.
async function mouse(el: Element): Promise<void> {
  await byUser(() => {
    if (fireEvent.mouseDown(el)) {
      const taker = el.closest<HTMLElement>("button:enabled, textarea, input");
      if (taker === null) {
        (on() as HTMLElement | null)?.blur();
      } else {
        taker.focus();
      }
    }
    fireEvent.mouseUp(el);
    if (el.isConnected) {
      (el as HTMLElement).click();
    }
  });
}

async function write(id: string, words: string): Promise<void> {
  act(() => {
    fireEvent.change(field(id), { target: { value: words } });
  });
  await settle();
}
async function f2(id: string): Promise<HTMLInputElement> {
  focusOn(chatRow(id));
  await press("F2");
  return field(id);
}
async function menuOf(id: string): Promise<HTMLButtonElement[]> {
  act(() => {
    fireEvent.contextMenu(chatRow(id));
  });
  await settle();
  return Array.from(document.querySelectorAll('[role="menuitem"]'));
}
const renames = (s: Setup9) => sent(s, "chat.rename");

// The daemon keeps what it is given, cleaned as RN3 says, and AUTO is a chat's automatic title.
const AUTO = "Fix login";
const open = (
  patch: Parameters<typeof openFour>[0] = {},
  o: Parameters<typeof openFour>[1] = {},
): Promise<Setup9> =>
  openFour(patch, {
    ...o,
    configure: (fr, srv) => {
      fr.on("chat.rename", (p) => {
        const name = (p.name as string).trim().replace(/\s+/g, " ");
        return { title: name === "" ? AUTO : name };
      });
      o.configure?.(fr, srv);
    },
  });

describe("RN1 where", () => {
  test("T-POL3-68 the menu's first item opens the field with the name selected", async () => {
    const s = await open();
    const items = await menuOf("B");
    expect(text(must(items[0]))).toMatch(/^Rename/);
    await click(must(items[0]));
    expect(document.querySelector('[role="menu"]')).toBeNull();
    const el = field("B");
    expect(on()).toBe(el);
    expect(el.value).toBe("Add search");
    expect([el.selectionStart, el.selectionEnd]).toEqual([0, 10]);
    expect(el.getAttribute("aria-label")).toBeTruthy();
    expect(openId(s)).toBe("A");
    asked(s, {});
  });

  test("T-POL3-68 F2 on the row and on its More button", async () => {
    await open();
    expect(on()).not.toBe(await f2("C"));
    expect(on()).toBe(field("C"));
    await press("Escape");
    focusOn(more("D"));
    expect(await press("F2")).toBe(true);
    expect(on()).toBe(field("D"));
  });

  test("T-POL3-68 a held F2, or one with Ctrl, Shift or Alt: nothing", async () => {
    await open();
    focusOn(chatRow("B"));
    for (const init of [
      { repeat: true },
      { ctrlKey: true },
      { shiftKey: true },
      { altKey: true },
    ]) {
      await press("F2", init);
      expect(box("B")).toBeNull();
    }
  });

  test("T-POL3-68 not for a setup chat", async () => {
    await open({}, { chats: [...fourChats(), o1Info({ lastSeq: 0 })] });
    focusOn(chatRow("o1"));
    await press("F2");
    expect(box("o1")).toBeNull();
    expect((await menuOf("o1")).map(text).join()).not.toContain("Rename");
  });

  test.each<[string, (s: Setup9) => Promise<unknown>]>([
    ["while disconnected", (s) => drop(s)],
    [
      "with an older daemon",
      (s) =>
        push(s, [
          conn("connected", { daemon: HELLO, notice: "olderDaemonBusy" }),
        ]),
    ],
  ])("T-POL3-68 not %s", async (_, when) => {
    const s = await open();
    await when(s);
    focusOn(chatRow("B"));
    await press("F2");
    expect(box("B")).toBeNull();
    const item0 = (await menuOf("B")).find((b) => text(b).startsWith("Rename"));
    expect(item0 === undefined || item0.disabled).toBe(true);
  });

  test("T-POL3-68 on an open field it gives the focus and changes nothing; while it saves, nothing", async () => {
    const s = await open();
    s.fr.on("chat.rename", () => {
      throw failure("no");
    });
    await f2("B");
    await write("B", "Half a name");
    await press("Enter");
    focusOn(composer());
    act(() => {
      field("B").setSelectionRange(2, 4);
    });
    focusOn(more("B"));
    await press("F2");
    expect(on()).toBe(field("B"));
    expect(field("B").value).toBe("Half a name");
    expect([field("B").selectionStart, field("B").selectionEnd]).toEqual([
      2, 4,
    ]);
    s.fr.hold("chat.rename");
    await press("Enter");
    expect(field("B").readOnly).toBe(true);
    focusOn(more("B"));
    await press("F2");
    expect(on()).toBe(more("B"));
    expect(renames(s)).toHaveLength(2);
  });
});

describe("RN2 how", () => {
  const SAVES: [string, () => Promise<unknown>][] = [
    ["Enter", () => press("Enter")],
    [
      "Tab",
      () =>
        byUser(() => {
          composer().focus();
        }),
    ],
    ["a click in the message box", () => mouse(composer())],
    [
      "a click on nothing",
      () => mouse(must(document.querySelector(".chat-header"))),
    ],
  ];
  test.each(SAVES)("T-POL3-69 %s saves", async (_, leave) => {
    const s = await open();
    await f2("B");
    await write("B", "Search box");
    await leave();
    expect(renames(s)).toEqual([{ chatId: "B", name: "Search box" }]);
    expect(box("B")).toBeNull();
    expect(titleOf("B")).toBe("Search box");
    expect((chatRow("B") as HTMLElement).title).toBe(
      `Search box\n${must(fourChats()[1]).folder}`,
    );
    expect(openId(s)).toBe("A");
  });

  test("T-POL3-69 the open chat's heading has the name too", async () => {
    await open();
    await f2("A");
    await write("A", "Login, again");
    await press("Enter");
    expect(text(chatPane().querySelector("h1"))).toBe("Login, again");
  });

  test.each(SAVES)(
    "T-POL3-69 the same text: %s sends nothing",
    async (_, leave) => {
      const s = await open();
      await f2("B");
      await write("B", "Else");
      await write("B", "Add search");
      await leave();
      expect(box("B")).toBeNull();
      expect(titleOf("B")).toBe("Add search");
      expect(renames(s)).toEqual([]);
    },
  );

  test.each(["", "   ", "\u200b\u202e", " \u200d "])(
    "T-POL3-69 %j: leaving sends nothing, Enter takes the name away",
    async (words) => {
      const s = await open();
      await f2("B");
      await write("B", words);
      await mouse(composer());
      expect(box("B")).toBeNull();
      expect(titleOf("B")).toBe("Add search");
      expect(renames(s)).toEqual([]);
      s.fr.on("chat.rename", () => ({ title: AUTO }));
      await f2("B");
      await write("B", words);
      await press("Enter");
      expect(renames(s)).toEqual([{ chatId: "B", name: words }]);
      expect(titleOf("B")).toBe(AUTO);
    },
  );

  test("T-POL3-69 a chat with no title gets an empty field, and its folder's name when the name goes", async () => {
    const s = await open({ B: { title: null } });
    const folder = titleOf("B");
    expect((await f2("B")).value).toBe("");
    await write("B", "Named");
    await press("Enter");
    expect(titleOf("B")).toBe("Named");
    s.fr.on("chat.rename", () => ({}));
    await f2("B");
    await write("B", "");
    await press("Enter");
    expect(titleOf("B")).toBe(folder);
  });

  test("T-POL3-69 Esc cancels and does nothing else, also while the chat runs", async () => {
    const s = await open({ A: { state: "running", openTask: true } });
    await f2("A");
    await write("A", "Else");
    expect(await press("Escape")).toBe(true);
    expect(box("A")).toBeNull();
    expect(titleOf("A")).toBe("Fix login");
    expect(on()).toBe(chatRow("A"));
    asked(s, {});
    expect(renames(s)).toEqual([]);
  });

  const slideOver = async (): Promise<void> => {
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 500,
    });
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    await settle();
    await press("b", { ctrlKey: true });
    expect(document.querySelector(".sidebar.over")).not.toBeNull();
  };

  test("T-POL3-69 Esc in the slid-over sidebar closes only the field", async () => {
    await open();
    await slideOver();
    await f2("B");
    await press("Escape");
    expect(box("B")).toBeNull();
    expect(document.querySelector(".sidebar.over")).not.toBeNull();
  });

  test.each([false, true])(
    "T-POL3-69 a click on another chat saves and opens it, slid over: %s",
    async (isOver) => {
      const s = await open();
      if (isOver) {
        await slideOver();
      }
      await f2("B");
      await write("B", "Search box");
      await mouse(chatRow("C"));
      expect(openId(s)).toBe("C");
      expect(renames(s)).toEqual([{ chatId: "B", name: "Search box" }]);
      expect(document.querySelector(".sidebar.over")).toBeNull();
      expect(s.store.getSnapshot().sidebar.B?.info.title).toBe("Search box");
    },
  );

  test("T-POL3-69 Enter in IME input, or held down, saves nothing", async () => {
    const s = await open();
    await f2("B");
    await write("B", "検索");
    await press("Enter", { isComposing: true });
    await press("Enter", { repeat: true });
    expect(renames(s)).toEqual([]);
    expect(field("B").value).toBe("検索");
  });

  test("T-POL3-70 another program in front: the field, its text and its focus stay", async () => {
    const s = await open();
    await f2("B");
    await write("B", "Half a na");
    const hasFocus = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    act(() => {
      fireEvent.blur(field("B"));
      window.dispatchEvent(new Event("blur"));
    });
    await settle();
    hasFocus.mockRestore();
    expect(field("B").value).toBe("Half a na");
    expect(on()).toBe(field("B"));
    expect(renames(s)).toEqual([]);
  });

  test("T-POL3-70 the list is sorted again while one types", async () => {
    const s = await open();
    await f2("C");
    await write("C", "Half a na");
    const el = field("C");
    for (const [id, day] of [
      ["B", "10"],
      ["C", "11"],
      ["D", "12"],
    ] as const) {
      await push(s, [
        stateNote(id, "running", 30, {
          lastActivityAt: `2026-12-${day}T10:00:00Z`,
        }),
      ]);
      expect(field("C")).toBe(el);
      expect(el.value).toBe("Half a na");
      expect(on()).toBe(el);
    }
    expect(renames(s)).toEqual([]);
  });
});

describe("RN2a, RN2b saving, and a field for each chat", () => {
  test("T-POL3-71 while it saves: the text, no input, one request; then the row has the focus", async () => {
    const s = await open();
    const held = s.fr.hold("chat.rename");
    await f2("B");
    await write("B", "Search box");
    await press("Enter");
    expect(field("B").readOnly).toBe(true);
    await write("B", "Else");
    expect(field("B").value).toBe("Search box");
    await press("Enter");
    await press("Escape");
    expect(renames(s)).toHaveLength(1);
    expect(on()).toBe(field("B"));
    held.resolve({ title: "Search box" });
    await settle();
    expect(box("B")).toBeNull();
    expect(on()).toBe(chatRow("B"));
  });

  test("T-POL3-71 the focus that left before the answer stays where it is", async () => {
    const s = await open();
    const held = s.fr.hold("chat.rename");
    await f2("B");
    await write("B", "Search box");
    await mouse(composer());
    expect(field("B").value).toBe("Search box");
    held.resolve({ title: "Search box" });
    await settle();
    expect(box("B")).toBeNull();
    expect(on()).toBe(composer());
  });

  test("T-POL3-72 two chats, two fields, one failed and one open", async () => {
    const s = await open();
    const held = s.fr.hold("chat.rename");
    await f2("B");
    await write("B", "First");
    await press("Enter");
    held.reject(failure("no"));
    await settle();
    await f2("C");
    await write("C", "Second");
    expect([field("B").value, field("C").value]).toEqual(["First", "Second"]);
    await press("Enter");
    expect(box("C")).toBeNull();
    expect(field("B").value).toBe("First");
    expect(renames(s).map((p) => p.chatId)).toEqual(["B", "C"]);
  });

  test("T-POL3-72 news about the chat leaves the text, and the field goes with the chat", async () => {
    const s = await open();
    await f2("B");
    await write("B", "Half a na");
    await push(s, [stateNote("B", "running", 30, { title: "From elsewhere" })]);
    expect(field("B").value).toBe("Half a na");
    await push(s, [note("chat.deleted", { chatId: "B" })]);
    expect(document.querySelector(".name-box")).toBeNull();
    expect(on()).not.toBe(document.body);
    expect(renames(s)).toEqual([]);
  });

  test("T-POL3-76 a name given in another window shows, and one taken away there goes", async () => {
    const s = await open({ B: { title: null } });
    const folder = titleOf("B");
    await push(s, [stateNote("B", "idle", 16, { title: "From elsewhere" })]);
    expect(titleOf("B")).toBe("From elsewhere");
    await push(s, [stateNote("B", "idle", 16)]);
    expect(titleOf("B")).toBe("From elsewhere");
    await push(s, [stateNote("B", "idle", 16, { title: "" })]);
    expect(titleOf("B")).toBe(folder);
  });
});

describe("RN2c, KY6 keys in the field", () => {
  const OURS: [string, KeyboardEventInit][] = [
    ["n", { ctrlKey: true }],
    ["N", { ctrlKey: true, shiftKey: true }],
    ["j", { ctrlKey: true }],
    ["b", { ctrlKey: true }],
    ["Tab", { ctrlKey: true }],
    ["Tab", { ctrlKey: true, shiftKey: true }],
    ["l", { ctrlKey: true }],
    [",", { ctrlKey: true }],
    ["o", { ctrlKey: true }],
    ["/", { ctrlKey: true }],
    ["F1", {}],
  ];
  test.each(OURS)(
    "T-POL3-73 %s with %j does nothing of its own",
    async (key, init) => {
      const s = await open({ D: { pendingGateCardId: "g1" } });
      await f2("B");
      await write("B", "Half a na");
      expect(await press(key, init)).toBe(true);
      expect(on()).toBe(field("B"));
      expect(field("B").value).toBe("Half a na");
      expect(openId(s)).toBe("A");
      expect(document.querySelector("dialog[open], .settings")).toBeNull();
      expect(s.fr.commands("pick_folder")).toEqual([]);
      asked(s, {});
      expect(renames(s)).toEqual([]);
    },
  );

  test("T-POL3-73 arrows, Home and End are the field's own; a letter answers no card", async () => {
    const events = [...START, CALL, ASK];
    const s = await open(
      { A: { state: "running", pendingAsk: true, lastSeq: events.length } },
      { stored: { A: events } },
    );
    await f2("B");
    for (const key of ["ArrowDown", "ArrowUp", "Home", "End", "y", "a", "n"]) {
      expect(await press(key), key).toBe(false);
      expect(on()).toBe(field("B"));
    }
    asked(s, {});
  });

  test("T-POL3-62 with the field open and the focus elsewhere the keys work", async () => {
    const s = await open();
    s.fr.on("chat.rename", () => {
      throw failure("no");
    });
    await f2("B");
    await write("B", "First");
    await press("Enter");
    focusOn(chatRow("D"));
    await press("l", { ctrlKey: true });
    expect(on()).toBe(composer());
    await press("Tab", { ctrlKey: true });
    expect(openId(s)).toBe("B");
    expect(field("B").value).toBe("First");
  });
});

describe("RN7 a renamed chat is used", () => {
  const ALPHA = "C:\\work\\alpha";
  const deletes = (s: Setup9) => sent(s, "chat.delete");
  const withNew = async (): Promise<Setup9> => {
    const ids = ["n1", "n2"];
    const s = await open9({
      chats: [o9Info("c2"), o9Info("c3")],
      open: null,
      configure: (fr) => {
        fr.folder = ALPHA;
        fr.on("chat.rename", (p) => {
          const title = p.name as string;
          fr.chats = fr.chats.map((c) =>
            c.chatId === p.chatId ? { ...c, title } : c,
          );
          return { title };
        });
        fr.on("chat.create", (p) => {
          const chatId = must(ids.shift());
          const info: ChatInfo = {
            ...o9Info("c1"),
            chatId,
            folder: p.folder as string,
          };
          fr.chats = [...fr.chats, info];
          return { chatId, projectId: "p1", mode: "ask" };
        });
      },
    });
    await click(
      button(must(document.querySelector("nav.sidebar")), "New chat Ctrl+N"),
    );
    expect(openId(s)).toBe("n1");
    return s;
  };

  test("T-POL3-78 the fixture's new chat goes when it is left unnamed, also after Esc", async () => {
    const s = await withNew();
    await f2("n1");
    await write("n1", "Plans");
    await press("Escape");
    await mouse(chatRow("c2"));
    expect(deletes(s)).toHaveLength(1);
  });

  test.each(["at once", "slowly", "with an error"])(
    "T-POL3-78 renamed and left, the daemon answers %s: it stays",
    async (how) => {
      const s = await withNew();
      const held = how === "at once" ? null : s.fr.hold("chat.rename");
      await f2("n1");
      await write("n1", "Plans");
      await mouse(chatRow("c2"));
      expect(openId(s)).toBe("c2");
      expect(renames(s)).toHaveLength(1);
      expect(deletes(s)).toEqual([]);
      if (how === "slowly") {
        held?.resolve({ title: "Plans" });
      } else {
        held?.reject(failure("no"));
      }
      await settle();
      await mouse(chatRow("c3"));
      expect(deletes(s)).toEqual([]);
      if (how === "with an error") {
        expect(field("n1").value).toBe("Plans");
      } else {
        expect(titleOf("n1")).toBe("Plans");
      }
    },
  );

  test("T-POL3-78 New chat in this folder makes another one", async () => {
    const s = await withNew();
    await f2("n1");
    await write("n1", "Plans");
    await press("Enter");
    focusOn(composer());
    await press("N", { ctrlKey: true, shiftKey: true });
    expect(sent(s, "chat.create")).toHaveLength(2);
    expect(openId(s)).toBe("n2");
    expect(deletes(s)).toEqual([]);
  });

  test("T-POL3-78 the sweep at the start leaves a named chat with no message", async () => {
    const s = await open9({
      chats: [
        o9Info("c2"),
        { ...o9Info("c1"), chatId: "named", title: "Plans", lastSeq: 0 },
        { ...o9Info("c1"), chatId: "plain", title: null, lastSeq: 0 },
      ],
      open: null,
    });
    await settle();
    expect(deletes(s).map((p) => p.chatId)).not.toContain("named");
  });
});

describe("RN8 when it fails", () => {
  const fails = async (
    error: Error = failure("no"),
    words = "Search box",
  ): Promise<Setup9> => {
    const s = await open();
    const held = s.fr.hold("chat.rename");
    await f2("B");
    await write("B", words);
    await press("Enter");
    held.reject(error);
    await settle();
    return s;
  };
  const failed = (): boolean => {
    const el = field("B");
    const id = el.getAttribute("aria-describedby");
    const isSaid =
      id !== null && text(document.getElementById(id)).includes(FAILED);
    expect(text(item("B")).includes(FAILED)).toBe(isSaid);
    return isSaid;
  };

  test("T-POL3-79 the text, input again and the words; leaving sends and drops nothing", async () => {
    const s = await fails();
    expect(failed()).toBe(true);
    expect(field("B").value).toBe("Search box");
    expect(field("B").readOnly).toBe(false);
    expect(on()).toBe(field("B"));
    await write("B", "Search box 2");
    await mouse(composer());
    expect(field("B").value).toBe("Search box 2");
    expect(renames(s)).toHaveLength(1);
    focusOn(field("B"));
    await press("Enter");
    expect(renames(s)[1]).toEqual({ chatId: "B", name: "Search box 2" });
    expect(box("B")).toBeNull();
    expect(titleOf("B")).toBe("Search box 2");
  });

  test("T-POL3-79 Esc gives up", async () => {
    const s = await fails();
    await press("Escape");
    expect(box("B")).toBeNull();
    expect(titleOf("B")).toBe("Add search");
    expect(renames(s)).toHaveLength(1);
  });

  test("T-POL3-79 the chat is gone or being deleted: the field closes and nothing is said", async () => {
    await fails(rpcError(-32602, "unknownChat"));
    expect(box("B")).toBeNull();
    expect(document.body.textContent).not.toContain("Couldn't save");
  });

  test("T-POL3-79 a dropped connection is such a failure", async () => {
    const s = await open();
    const held = s.fr.hold("chat.rename");
    await f2("B");
    await write("B", "Search box");
    await press("Enter");
    await drop(s);
    held.reject(disconnected());
    await settle();
    expect(failed()).toBe(true);
    await reconnect(s);
    expect(field("B").value).toBe("Search box");
    focusOn(field("B"));
    await press("Enter");
    expect(titleOf("B")).toBe("Search box");
  });

  test("T-POL3-79 the connection drops while one types: the field stays with its text", async () => {
    const s = await open();
    await f2("B");
    await write("B", "Half a na");
    await drop(s);
    expect(field("B").value).toBe("Half a na");
    expect(field("B").readOnly).toBe(false);
    await reconnect(s);
    expect(field("B").value).toBe("Half a na");
    expect(renames(s)).toEqual([]);
  });

  const toggle = (): Promise<void> =>
    mouse(must(document.querySelector("nav.sidebar .group-toggle")));
  const HIDES: [string, () => Promise<unknown>][] = [
    ["its group closed", toggle],
    [
      "the sidebar hidden",
      async () => {
        await mouse(composer());
        await press("b", { ctrlKey: true });
      },
    ],
  ];
  test.each(HIDES)(
    "T-POL3-79 %s: the problem line names the chat, and the field is there after",
    async (_, hide) => {
      const s = await open();
      const held = s.fr.hold("chat.rename");
      await f2("B");
      await write("B", "Search box");
      await press("Enter");
      await hide();
      expect(document.querySelector(".name-box")).toBeNull();
      held.reject(failure("no"));
      await settle();
      expect(document.body.textContent).toContain(
        "Couldn't save the new name of Add search.",
      );
      await hide();
      expect(failed()).toBe(true);
      expect(field("B").value).toBe("Search box");
      expect(renames(s)).toHaveLength(1);
    },
  );

  test("T-POL3-72 the window made narrow while one types: the field is there, unsent, when the sidebar is", async () => {
    const s = await open();
    await f2("B");
    await write("B", "Half a na");
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 500,
    });
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    await settle();
    expect(document.querySelector("nav.sidebar")).toBeNull();
    await press("b", { ctrlKey: true });
    expect(renames(s)).toEqual([]);
    expect(field("B").value).toBe("Half a na");
  });

  test("T-POL3-79 in view: the problem line says nothing", async () => {
    await fails();
    expect(document.body.textContent).not.toContain("Couldn't save the new");
  });
});
