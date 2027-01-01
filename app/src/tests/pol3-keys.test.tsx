// @vitest-environment jsdom
// The window's keys and their list (pol3-6-endings-keys-rename-tests.md T-POL3-48 to 66, the A cases marked [C]).
import { act, createEvent, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { must } from "./a4-fixtures";
import { composer, ev, push, settle } from "./harness";
import {
  COPY,
  START,
  type Setup9,
  button,
  buttons,
  byUser,
  chatPane,
  chatRow,
  click,
  field,
  fill,
  next,
  o1Info,
  openPage,
  page,
  pages,
  sent,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  asked,
  failure,
  fourChats,
  hideSidebar,
  openFour,
  openId,
  showSidebar,
  usePol2Env,
} from "./pol2-fixtures";
import {
  ASK,
  CALL,
  REVIEW,
  answer,
  rowsBox,
  taskActions,
} from "./ui2-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);
usePol2Env();

let seen: Element[] = [];
const wide = window.innerWidth;
beforeEach(() => {
  seen = [];
  Element.prototype.scrollTo = () => undefined;
  Element.prototype.scrollIntoView = function (this: Element) {
    seen.push(this);
  };
});
afterEach(() => {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: wide,
  });
});

type Mods = Pick<
  KeyboardEventInit,
  "ctrlKey" | "shiftKey" | "altKey" | "metaKey" | "repeat" | "isComposing"
>;
const CTRL = { ctrlKey: true };
const SHIFT = { ctrlKey: true, shiftKey: true };
const KEYS: [string, string, Mods][] = [
  ["Ctrl+Tab", "Tab", CTRL],
  ["Ctrl+Shift+Tab", "Tab", SHIFT],
  ["Ctrl+L", "l", CTRL],
  ["Ctrl+comma", ",", CTRL],
  ["Ctrl+O", "o", CTRL],
  ["Ctrl+/", "/", CTRL],
  ["Ctrl+Shift+/", "/", SHIFT],
  ["F1", "F1", {}],
];

// Presses the key where the focus is; whether the browser's own action was prevented.
async function press(key: string, mods: Mods = {}): Promise<boolean> {
  let isOurs = false;
  await byUser(() => {
    const el = document.activeElement ?? document.body;
    const e = createEvent.keyDown(el, { key, ...mods });
    fireEvent(el, e);
    isOurs = e.defaultPrevented;
  });
  return isOurs;
}
const nextChat = (): Promise<boolean> => press("Tab", CTRL);
const lastChat = (): Promise<boolean> => press("Tab", SHIFT);

const isPage = (): boolean => pages().length > 0;
const list = (): HTMLElement | null =>
  document.querySelector<HTMLElement>('dialog[open][aria-label="Keys"]');
const focusOn = (el: Element): void => {
  act(() => {
    (el as HTMLElement).focus();
  });
};
const blur = (): void => {
  act(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
};

async function foldGroup(at: number): Promise<void> {
  const heads = document.querySelectorAll<HTMLElement>(
    "nav.sidebar .group-toggle",
  );
  await click(must(heads[at]));
}

const setupInfo = (patch: Partial<ChatInfo> = {}): ChatInfo =>
  o1Info({ lastSeq: 0, createdAt: "2026-11-29T10:00:00Z", ...patch });
const withSetup = (open: string | null = "A"): Promise<Setup9> =>
  openFour({}, { chats: [...fourChats(), setupInfo()], open });

async function walk(
  s: Setup9,
  step: () => Promise<boolean>,
  times: number,
): Promise<(string | null)[]> {
  const went: (string | null)[] = [];
  for (let i = 0; i < times; i += 1) {
    expect(await step()).toBe(true);
    went.push(openId(s));
  }
  return went;
}

describe("KY1 the next and the previous chat", () => {
  const drawn = (): string[] =>
    Array.from(
      document.querySelectorAll("nav.sidebar [data-chat]"),
      (el) => el.getAttribute("data-chat") ?? "",
    );

  test("T-POL3-48 the sidebar's order, a setup chat too, round at both ends", async () => {
    const s = await withSetup();
    const order = drawn();
    expect([...order].sort()).toEqual(["A", "B", "C", "D", "o1"]);
    const from = order.indexOf("A");
    const down = [...order.slice(from + 1), ...order.slice(0, from + 1)];
    expect(await walk(s, nextChat, 5)).toEqual(down);
    const up = [...down.slice(0, -1).reverse(), "A"];
    expect(await walk(s, lastChat, 5)).toEqual(up);
    asked(s, {});
  });

  test("T-POL3-48 the order follows the newest activity", async () => {
    const s = await openFour({
      C: { lastActivityAt: "2026-11-30T10:00:00Z" },
      D: { lastActivityAt: "2026-12-01T10:00:00Z" },
    });
    expect(drawn()).toEqual(["D", "C", "A", "B"]);
    expect(await walk(s, nextChat, 4)).toEqual(["B", "D", "C", "A"]);
  });

  test("T-POL3-49 a closed group is passed over", async () => {
    const s = await openFour({}, { open: "D" });
    await foldGroup(0);
    expect(await walk(s, nextChat, 2)).toEqual(["D", "D"]);
  });

  test("T-POL3-49 from an open chat in a closed group, on from its place", async () => {
    const s = await openFour({}, { open: "B" });
    await foldGroup(0);
    expect(await walk(s, nextChat, 2)).toEqual(["D", "D"]);
    await foldGroup(0);
    await click(chatRow("B"));
    await foldGroup(0);
    expect(await walk(s, lastChat, 1)).toEqual(["D"]);
  });

  test("T-POL3-50 the row comes into view; with the sidebar hidden the same order", async () => {
    const s = await openFour();
    seen = [];
    await nextChat();
    expect(seen).toContain(chatRow("B"));
    await hideSidebar();
    expect(await walk(s, nextChat, 3)).toEqual(["C", "D", "A"]);
  });

  test("T-POL3-51 from a page: on from the chat behind it", async () => {
    const s = await openFour({}, { open: "B" });
    await openPage("beta");
    await nextChat();
    expect([isPage(), openId(s)]).toEqual([false, "C"]);
    await openPage("beta");
    await lastChat();
    expect([isPage(), openId(s)]).toEqual([false, "B"]);
    expect(document.activeElement).toBe(composer());
  });

  test.each([CTRL, SHIFT])(
    "T-POL3-51 the only chat: back to it from a page, %j",
    async (mods) => {
      const s = await openFour({}, { chats: fourChats().slice(0, 1) });
      await openPage("alpha");
      await press("Tab", mods);
      expect([isPage(), openId(s)]).toEqual([false, "A"]);
      await press("Tab", mods);
      expect(openId(s)).toBe("A");
      expect(document.activeElement).toBe(composer());
    },
  );

  test.each<[Mods, string]>([
    [CTRL, "A"],
    [SHIFT, "D"],
  ])(
    "T-POL3-51 no chat behind: %j opens %s, from a page and from the start screen",
    async (mods, to) => {
      const s = await openFour({}, { open: null });
      await press("Tab", mods);
      expect(openId(s)).toBe(to);
      next();
      const t = await openFour({}, { open: null });
      await openPage("alpha");
      await press("Tab", mods);
      expect([isPage(), openId(t)]).toEqual([false, to]);
    },
  );

  test("T-POL3-51 no chats at all: nothing", async () => {
    const s = await openFour({}, { chats: [], open: null });
    expect(await nextChat()).toBe(true);
    expect(await lastChat()).toBe(true);
    expect(openId(s)).toBeNull();
  });

  test("T-POL3-52 a waiting permission: the box has the focus, a letter answers nothing, Tab reaches the card", async () => {
    const events = [...START, CALL, ASK];
    const s = await openFour(
      { B: { state: "running", pendingAsk: true, lastSeq: events.length } },
      { stored: { B: events } },
    );
    focusOn(chatRow("A"));
    await nextChat();
    expect(openId(s)).toBe("B");
    const card = must(document.querySelector("[data-ask-live]"));
    expect(document.activeElement).toBe(composer());
    for (const letter of ["a", "y", "t", "n"]) {
      expect(await press(letter)).toBe(false);
    }
    asked(s, {});
    await press("Tab");
    expect(card.contains(document.activeElement)).toBe(true);
  });
});

describe("KY2 the message box", () => {
  test("T-POL3-53 from a row, with a waiting card, and from a page", async () => {
    const events = [...START, CALL, ASK];
    const s = await openFour(
      { A: { state: "running", pendingAsk: true, lastSeq: events.length } },
      { stored: { A: events } },
    );
    focusOn(chatRow("C"));
    expect(await press("l", CTRL)).toBe(true);
    expect(document.activeElement).toBe(composer());
    await openPage("beta");
    expect(await press("L", CTRL)).toBe(true);
    expect([isPage(), openId(s)]).toEqual([false, "A"]);
    expect(document.activeElement).toBe(composer());
    asked(s, {});
  });

  test("T-POL3-53 with no open chat: nothing", async () => {
    const s = await openFour({}, { open: null });
    await openPage("alpha");
    const on = document.activeElement;
    expect(await press("l", CTRL)).toBe(true);
    expect([isPage(), openId(s)]).toEqual([true, null]);
    expect(document.activeElement).toBe(on);
  });
});

describe("KY3 settings", () => {
  const shown = (): string | null =>
    isPage() ? text(page().querySelector("h1")) : null;

  test("T-POL3-54 the open chat's project, from the chat and from another project's page", async () => {
    const s = await openFour({}, { open: "D" });
    expect(await press(",", CTRL)).toBe(true);
    expect(shown()).toContain("beta");
    await openPage("alpha");
    await press(",", CTRL);
    expect(shown()).toContain("beta");
    expect(openId(s)).toBe("D");
  });

  test("T-POL3-54 on that page already: nothing", async () => {
    const s = await openFour({}, { open: "D" });
    await press(",", CTRL);
    const box = field(COPY.S10);
    await fill(box, "Half a thought");
    focusOn(box);
    const asks = sent(s, "projectConfig.get").length;
    expect(await press(",", CTRL)).toBe(true);
    expect(sent(s, "projectConfig.get")).toHaveLength(asks);
    expect(field(COPY.S10).value).toBe("Half a thought");
    expect(document.activeElement).toBe(box);
  });

  test("T-POL3-54 no open chat, or a setup chat: nothing", async () => {
    await openFour({}, { open: null });
    expect(await press(",", CTRL)).toBe(true);
    expect(isPage()).toBe(false);
  });

  test("T-POL3-54 a setup chat: nothing", async () => {
    await withSetup("o1");
    expect(await press(",", CTRL)).toBe(true);
    expect(isPage()).toBe(false);
  });
});

const used = (
  id: string,
  outcome: "ok" | "error" | "notRun" = "ok",
): ChatEvent[] => [
  {
    type: "toolCall",
    messageId: `m-${id}`,
    partIndex: 0,
    callId: id,
    name: "read_file",
    args: { path: `${id}.txt` },
  },
  {
    type: "toolResult",
    callId: id,
    name: "read_file",
    outcome,
    display: `read ${id}.txt`,
  },
];

describe("KY4 tool details", () => {
  const GROUPS = [
    ...START,
    ...used("a1"),
    ...used("a2"),
    ...answer("m1", "Between."),
    ...used("b1"),
    ...answer("m2", "Then one that never ran."),
    ...used("c1", "notRun"),
    ...answer("m3", "The end."),
  ];
  const openWith = (
    events: ChatEvent[],
    info: Partial<ChatInfo> = {},
  ): Promise<Setup9> =>
    openFour(
      { A: { lastSeq: events.length, ...info } },
      { stored: { A: events } },
    );
  const toggles = (selector: string): HTMLElement[] =>
    Array.from(rowsBox().querySelectorAll<HTMLElement>(selector));
  const groups = (): boolean[] =>
    toggles(".tool-group [aria-expanded]").map(
      (el) => el.getAttribute("aria-expanded") === "true",
    );
  const callOf = (id: string): HTMLElement | undefined =>
    toggles(".row.tool [aria-expanded]").find((el) =>
      text(el).includes(`read ${id}.txt`),
    );
  const isOpen = (id: string): boolean | null => {
    const el = callOf(id);
    return el === undefined
      ? null
      : el.getAttribute("aria-expanded") === "true";
  };
  const toggleGroup = (at: number): Promise<void> =>
    click(must(toggles(".tool-group [aria-expanded]")[at]));
  const ctrlO = (): Promise<boolean> => press("o", CTRL);

  test("T-POL3-55 all closed: the groups open, each call one line, no result asked for", async () => {
    const s = await openWith(GROUPS);
    expect(groups()).toEqual([false, false]);
    expect(await ctrlO()).toBe(true);
    expect(groups()).toEqual([true, true]);
    expect(["a1", "a2", "b1", "c1"].map(isOpen)).toEqual([
      false,
      false,
      false,
      false,
    ]);
    expect(sent(s, "chat.toolResult")).toEqual([]);
    await ctrlO();
    expect(groups()).toEqual([false, false]);
  });

  test("T-POL3-55 one group open, a call open in it: all close", async () => {
    await openWith(GROUPS);
    await toggleGroup(0);
    await click(must(callOf("a1")));
    expect(isOpen("a1")).toBe(true);
    await ctrlO();
    expect(groups()).toEqual([false, false]);
    await ctrlO();
    expect(groups()).toEqual([true, true]);
    expect(isOpen("a1")).toBe(false);
  });

  test("T-POL3-55 only a call outside a group open: it closes and no group opens", async () => {
    await openWith(GROUPS);
    await click(must(callOf("c1")));
    expect(isOpen("c1")).toBe(true);
    await ctrlO();
    expect(isOpen("c1")).toBe(false);
    expect(groups()).toEqual([false, false]);
  });

  test("T-POL3-56 a call left open in a closed group doesn't count, and closes too", async () => {
    await openWith(GROUPS);
    await toggleGroup(0);
    await click(must(callOf("a1")));
    await toggleGroup(0);
    expect(groups()).toEqual([false, false]);
    await ctrlO();
    expect(groups()).toEqual([true, true]);
    expect(isOpen("a1")).toBe(false);
  });

  test("T-POL3-55 a call opened while it ran shows its result in the opened group", async () => {
    const events = [...START, ...used("a1").slice(0, 1)];
    const s = await openWith(events, { state: "running", openTask: true });
    s.fr.on("chat.toolResult", () => ({ modelCopy: { output: "its words" } }));
    await click(
      must(rowsBox().querySelector<HTMLElement>(".row.tool [aria-expanded]")),
    );
    await push(s, [ev("A", events.length + 1, must(used("a1")[1]))]);
    await toggleGroup(0);
    if (isOpen("a1") === false) {
      await click(must(callOf("a1")));
    }
    expect(rowsBox().textContent).toContain("its words");
  });

  test("T-POL3-57 a chat with no tool call stays as it is", async () => {
    const s = await openWith([...START, ...answer("m1", "Only words.")]);
    const before = rowsBox().innerHTML;
    expect(await ctrlO()).toBe(true);
    expect(rowsBox().innerHTML).toBe(before);
    asked(s, {});
  });

  test("T-POL3-57 a review section and a permission card keep their state", async () => {
    const review = {
      ...REVIEW,
      sections: [
        {
          id: "rest",
          kind: "rest",
          flagged: false,
          paths: [{ path: "src/a.ts", status: "modified" }],
          omitted: 0,
        },
      ],
    } as ChatEvent;
    await openWith([...GROUPS, review]);
    const section = (): string | null =>
      must(
        rowsBox().querySelector(".review-section [aria-expanded]"),
      ).getAttribute("aria-expanded");
    await click(
      must(rowsBox().querySelector(".review-section [aria-expanded]")),
    );
    await ctrlO();
    expect([section(), groups()]).toEqual(["true", [true, true]]);
    await ctrlO();
    expect([section(), groups()]).toEqual(["true", [false, false]]);
  });

  test("T-POL3-57 a waiting permission card stays", async () => {
    const s = await openWith([...GROUPS, CALL, ASK], {
      state: "running",
      pendingAsk: true,
    });
    const card = (): string =>
      must(document.querySelector("[data-ask-live]")).outerHTML;
    const before = card();
    await ctrlO();
    expect(groups().slice(0, 2)).toEqual([true, true]);
    expect(card()).toBe(before);
    asked(s, {});
  });

  test("T-POL3-57 from a page: nothing", async () => {
    const s = await openWith(GROUPS);
    await openPage("alpha");
    expect(await ctrlO()).toBe(true);
    expect(isPage()).toBe(true);
    await press("l", CTRL);
    expect(openId(s)).toBe("A");
    expect(groups()).toEqual([false, false]);
  });
});

describe("KY5 the list", () => {
  const rows = (): [string, string][] =>
    Array.from(must(list()).querySelectorAll("tbody tr"), (tr) => [
      text(tr.querySelector("th")),
      text(tr.querySelector("td")),
    ]);

  test.each<[string, () => Promise<unknown>]>([
    ["Esc", () => press("Escape")],
    ["Close", () => click(button(must(list()), "Close"))],
    ["Ctrl+/", () => press("/", CTRL)],
    ["Ctrl+Shift+/", () => press("/", SHIFT)],
    ["F1", () => press("F1")],
  ])("T-POL3-59 %s closes it and gives the focus back", async (_, close) => {
    const s = await openFour({ A: { state: "running" } });
    for (const [key, mods] of [
      ["/", CTRL],
      ["F1", {}],
    ] as const) {
      focusOn(chatRow("C"));
      expect(await press(key, mods)).toBe(true);
      expect(list()).not.toBeNull();
      expect(must(list()).contains(document.activeElement)).toBe(true);
      await close();
      expect(list()).toBeNull();
      expect(document.activeElement).toBe(chatRow("C"));
    }
    asked(s, {});
  });

  test("T-POL3-60 its groups, and every key the spec names", async () => {
    await openFour();
    await press("F1");
    expect(Array.from(must(list()).querySelectorAll("caption"), text)).toEqual([
      "Chats",
      "Message box",
      "In a chat",
      "Window",
    ]);
    const names = rows().map(([key]) => key);
    expect([...names].sort()).toEqual(
      [
        "A",
        "Ctrl+,",
        "Ctrl+/ or F1",
        "Ctrl+B",
        "Ctrl+F",
        "Ctrl+J",
        "Ctrl+K",
        "Ctrl+L",
        "Ctrl+N",
        "Ctrl+O",
        "Ctrl+S",
        "Ctrl+Shift+N",
        "Ctrl+Shift+Tab",
        "Ctrl+Tab",
        "Enter",
        "Esc",
        "Esc",
        "F2",
        "F3, Shift+F3",
        "N",
        "Shift+Enter",
        "Shift+Tab",
        "T",
        "Tab",
        "Up, Down, Home, End",
        "Y",
      ].sort(),
    );
    expect(rows().every(([, does]) => does !== "")).toBe(true);
  });

  test("T-POL3-60 each Ctrl or function key the window takes is in it, and no other", async () => {
    await openFour(
      {},
      {
        configure: (fr) => {
          fr.folder = null;
          fr.on("chat.create", () => {
            throw failure("not today");
          });
        },
      },
    );
    await press("F1");
    const listed = rows()
      .flatMap(([key]) => key.split(/ or |, (?=Shift\+)/))
      .filter((key) => /^(Ctrl\+|(Shift\+)?F\d)/.test(key));
    await press("Escape");
    const letters = Array.from("abcdefghijklmnopqrstuvwxyz0123456789,./;'[]-=");
    const others = ["Tab", "Enter", "F1", "F2", "F3", "F4", "F5", "F6", "F12"];
    const taken: string[] = [];
    for (const key of [...letters, ...others]) {
      for (const ctrlKey of [true, false]) {
        for (const shiftKey of [false, true]) {
          const isFunctionKey = /^F\d/.test(key);
          if (!ctrlKey && !isFunctionKey) {
            continue;
          }
          await showSidebar();
          const target = key === "F2" ? chatRow("B") : document.body;
          const e = createEvent.keyDown(target, {
            key,
            ctrlKey,
            shiftKey,
          });
          act(() => {
            fireEvent(target, e);
          });
          await settle();
          if (e.defaultPrevented) {
            const name = key.length === 1 ? key.toUpperCase() : key;
            taken.push(
              `${ctrlKey ? "Ctrl+" : ""}${shiftKey ? "Shift+" : ""}${name}`,
            );
          }
          if (
            list() !== null ||
            document.querySelector(".chat-rename, .palette, .find-bar") !== null
          ) {
            await press("Escape");
          }
        }
      }
    }
    const twins = ["Ctrl+Shift+/", "Ctrl+Shift+S"];
    expect(taken.filter((k) => !twins.includes(k)).sort()).toEqual(
      listed.sort(),
    );
  });
});

describe("KY6 when they stand down", () => {
  const EVENTS = [...START, ...used("a1"), ...answer("m1", "So far.")];
  const openStopped = (): Promise<Setup9> =>
    openFour(
      { A: { state: "stopped", openTask: true, lastSeq: EVENTS.length + 1 } },
      {
        stored: {
          A: [
            ...EVENTS,
            {
              type: "taskState",
              taskId: "t1",
              state: "stopped",
              reason: "userStopped",
            },
          ],
        },
      },
    );
  const menuOf = async (id: string): Promise<void> => {
    fireEvent.contextMenu(chatRow(id));
    await settle();
  };
  const slide = async (): Promise<void> => {
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 500,
    });
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    await settle();
    await press("b", CTRL);
  };
  const COVERS: [string, string, () => Promise<void>][] = [
    [
      "a dialog",
      "dialog[open]",
      async () => {
        await menuOf("C");
        await click(
          must(
            Array.from(document.querySelectorAll('[role="menuitem"]')).find(
              (b) => text(b) === "Delete chat",
            ),
          ),
        );
      },
    ],
    ["a menu", '[role="menu"]', () => menuOf("C")],
    [
      "a confirmation",
      '[role="alertdialog"]',
      () => click(must(taskActions().find((b) => text(b) === "Discard"))),
    ],
    ["the slid-over sidebar", ".sidebar.over", slide],
  ];
  const now = (s: Setup9): unknown[] => [
    openId(s),
    isPage(),
    list() === null,
    rowsBox().querySelectorAll('.tool-group [aria-expanded="true"]').length,
    document.querySelectorAll("dialog[open]").length,
  ];

  test.each(
    COVERS.flatMap(([what, selector, cover]) =>
      KEYS.map(([name, key, mods]) => ({
        name,
        what,
        key,
        mods,
        selector,
        cover,
      })),
    ),
  )(
    "T-POL3-62 $name under $what: nothing, and not the browser's",
    async ({ key, mods, selector, cover }) => {
      const s = await openStopped();
      await cover();
      const on = document.activeElement;
      const before = now(s);
      expect(document.querySelectorAll(selector)).toHaveLength(1);
      expect(await press(key, mods)).toBe(true);
      expect(document.querySelectorAll(selector)).toHaveLength(1);
      expect(now(s)).toEqual(before);
      expect(document.activeElement).toBe(on);
    },
  );

  test("T-POL3-62 Ctrl+Tab from the last button of the slid-over sidebar moves no focus", async () => {
    await openStopped();
    await slide();
    const stops = document.querySelectorAll<HTMLElement>(
      "nav.sidebar.over button:enabled",
    );
    const last = must(stops[stops.length - 1]);
    focusOn(last);
    await nextChat();
    expect(document.activeElement).toBe(last);
    const first = must(stops[0]);
    focusOn(first);
    await lastChat();
    expect(document.activeElement).toBe(first);
  });

  test.each(KEYS)(
    "T-POL3-62 %s under the API key card",
    async (_, key, mods) => {
      const s = await openFour(
        {},
        {
          configure: (fr) => {
            fr.hasKey = false;
          },
        },
      );
      expect(document.querySelectorAll("dialog[open]")).toHaveLength(1);
      expect(await press(key, mods)).toBe(true);
      expect(openId(s)).toBe("A");
      expect([isPage(), list()]).toEqual([false, null]);
      expect(document.querySelectorAll("dialog[open]")).toHaveLength(1);
    },
  );

  test("T-POL3-63 held down: only the two chat keys go on", async () => {
    const s = await openStopped();
    const held = { repeat: true };
    focusOn(chatRow("A"));
    for (const [name, key, mods] of KEYS) {
      if (key !== "Tab") {
        const before = now(s);
        expect(await press(key, { ...mods, ...held }), name).toBe(true);
        expect(now(s), name).toEqual(before);
        expect(document.activeElement).toBe(chatRow("A"));
      }
    }
    await press("Tab", { ...CTRL, ...held });
    await press("Tab", { ...CTRL, ...held });
    expect(openId(s)).toBe("C");
    await press("Tab", { ...SHIFT, ...held });
    expect(openId(s)).toBe("B");
  });

  test("T-POL3-63 held F1 opens the list once and doesn't flicker", async () => {
    await openFour();
    await press("F1");
    await press("F1", { repeat: true });
    await press("F1", { repeat: true });
    expect(list()).not.toBeNull();
  });

  const NOT_OURS: [string, string, Mods][] = [
    ...KEYS.flatMap(([name, key, mods]): [string, string, Mods][] => [
      [`${name} in IME input`, key, { ...mods, isComposing: true }],
      [`Alt with ${name}`, key, { ...mods, altKey: true }],
      [`Windows with ${name}`, key, { ...mods, metaKey: true }],
    ]),
    ["Ctrl+Shift+L", "L", SHIFT],
    ["Ctrl+Shift+O", "O", SHIFT],
    ["Ctrl+Shift+comma", ",", SHIFT],
    ["Ctrl+Shift+comma as <", "<", SHIFT],
    ["Ctrl+F1", "F1", CTRL],
    ["Shift+F1", "F1", { shiftKey: true }],
    ["L", "l", {}],
    ["O", "o", {}],
    ["/", "/", {}],
  ];
  test.each(NOT_OURS)("T-POL3-64 %s isn't ours", async (_, key, mods) => {
    const s = await openStopped();
    blur();
    const before = now(s);
    expect(await press(key, mods)).toBe(false);
    expect(now(s)).toEqual(before);
  });

  test("T-POL3-64 Ctrl+Shift+/ opens the list, and capital letters count", async () => {
    await openStopped();
    await press("/", SHIFT);
    expect(list()).not.toBeNull();
    await press("Escape");
    expect(await press("O", CTRL)).toBe(true);
    expect(
      rowsBox().querySelectorAll('.tool-group [aria-expanded="true"]'),
    ).toHaveLength(1);
  });
});

describe("KY7, KY8", () => {
  test.each<[string, () => Promise<unknown>]>([
    ["Ctrl+Tab", () => nextChat()],
    ["Ctrl+L", () => press("l", CTRL)],
  ])("T-POL3-65 %s keeps what was typed on a page", async (_, leave) => {
    const s = await openFour();
    await openPage("alpha");
    await fill(field(COPY.S10), "Half a thought");
    await leave();
    expect(isPage()).toBe(false);
    await press(",", CTRL);
    expect(field(COPY.S10).value).toBe("Half a thought");
    expect(sent(s, "projectConfig.set")).toEqual([]);
  });

  test("T-POL3-66 the start screen says it after New chat", async () => {
    await openFour({}, { open: null });
    const start = must(document.querySelector<HTMLElement>(".start"));
    const hint = must(
      Array.from(start.querySelectorAll("p")).find(
        (p) => text(p) === "Ctrl+/ lists every key.",
      ),
    );
    const add = must(
      buttons(start, "New chat Ctrl+N")[0] ??
        start.querySelector<HTMLButtonElement>("button"),
    );
    expect(
      add.compareDocumentPosition(hint) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(document.querySelector("section.chat")).toBeNull();
  });

  test("T-POL3-66 not in a chat", async () => {
    await openFour();
    expect(chatPane().textContent).not.toContain("lists every key");
  });
});
