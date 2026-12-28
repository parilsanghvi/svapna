// @vitest-environment jsdom
// UI-3 step 4, the narrow layout and the finished dot (ui3-shared-parts-tests.md U3-51 to U3-98, the cases marked [V]); what is drawn, covered or held is in scripts/tests/ui-shots.mjs.
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import { isNarrow } from "../model/narrow";
import { must } from "./a4-fixtures";
import {
  caret,
  composer,
  conn,
  note,
  paste,
  push,
  queueChanged,
  settle,
  stateChanged,
  type,
} from "./harness";
import {
  COPY,
  HS_NAME,
  HS_NAME_SHOWN,
  START,
  type Opts,
  type Setup9,
  UP,
  button,
  byUser,
  chatPane,
  chatRow,
  click,
  drafted,
  field,
  fill,
  gear,
  key,
  next,
  o1Info,
  o9Info,
  open9,
  openC3,
  openPage,
  page,
  sent,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);

const SB2 = "Show sidebar (Ctrl+B)";
const CALL: ChatEvent = {
  type: "toolCall",
  messageId: "m1",
  partIndex: 0,
  callId: "k1",
  name: "run_shell",
  args: { command: "git push" },
};
const ASK: ChatEvent = {
  type: "permissionAsked",
  askId: "a1",
  callId: "k1",
  tool: "run_shell",
  summary: "git push",
  reasons: ["defaultAsk"],
  alwaysAllow: "run git push",
  offers: ["allowOnce", "alwaysAllow", "deny"],
  description: null,
};

const wide = window.innerWidth;

async function width(px: number): Promise<void> {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: px,
  });
  act(() => {
    window.dispatchEvent(new Event("resize"));
  });
  await settle();
}

beforeEach(() => {
  document.documentElement.style.fontSize = "14px";
  Element.prototype.scrollTo = () => undefined;
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: 1024,
  });
});

afterEach(() => {
  document.documentElement.removeAttribute("style");
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: wide,
  });
});

const nav = () => document.querySelector<HTMLElement>("nav.sidebar");
const layer = () => document.querySelector<HTMLElement>(".under-sidebar");
const main = () => must(document.querySelector<HTMLElement>("main"));
const bar = () => must(document.querySelector<HTMLElement>(".statusbar"));
const toggle = () => must(bar().querySelector<HTMLElement>("button"));
const newChat = () => button(must(nav()), "New chat Ctrl+N");
const close = () => button(must(nav()), "Close");
const openId = (s: Setup9) => s.store.getSnapshot().openChatId;

// How the sidebar stands: beside the page, over it with the page off, or gone.
function side(): "beside" | "over" | "hidden" {
  const over = layer() !== null;
  expect([main().hasAttribute("inert"), bar().hasAttribute("inert")]).toEqual([
    over,
    over,
  ]);
  if (nav() === null) {
    expect(over).toBe(false);
    return "hidden";
  }
  return over ? "over" : "beside";
}

async function press(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<boolean> {
  const kept = fireEvent.keyDown(target, { key: k, ...init });
  if (init.repeat !== true) {
    fireEvent.keyUp(target, { key: k, ...init });
  }
  await settle();
  return !kept;
}

const ctrlB = (init: KeyboardEventInit = {}) =>
  press("b", { ctrlKey: true, ...init });

function focus(el: Element | null): void {
  act(() => {
    if (el === null) {
      (document.activeElement as HTMLElement | null)?.blur();
    } else {
      (el as HTMLElement).focus();
    }
  });
}

async function slide(): Promise<void> {
  await width(720);
  expect(side()).toBe("hidden");
  await ctrlB();
  expect(side()).toBe("over");
}

const DRAFT: Opts = {
  chats: [o9Info("c1"), o9Info("c2"), o9Info("c3"), o1Info()],
  stored: { o1: drafted() },
};

const onForm = async (o: Opts = {}) => {
  const s = await open9({ ...DRAFT, open: "o1", ...o });
  await click(button(chatPane(), COPY.B5));
  return s;
};

// Three chats with a message, so none is an unused one (UI-2 UC1).
const used = () => [
  o9Info("c1", { title: "alpha" }),
  o9Info("c2"),
  o9Info("c3"),
];

const creates: Opts = {
  configure: (fr) => {
    fr.on("chat.create", () => {
      fr.chats = [...fr.chats, { ...o9Info("c3"), chatId: "c9" }];
      return { chatId: "c9" };
    });
  },
};

const withCard = () =>
  openC3([...START, CALL, ASK], "running", {}, { pendingAsk: true });

// Every card is wholly in view, so its keys may act.
function cardsInView(): void {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      return this.classList.contains("rows")
        ? new DOMRect(0, 0, 800, 600)
        : new DOMRect(0, 100, 800, 100);
    },
  );
}

const answers = (s: Setup9) =>
  sent(s, "permission.answer").map((p) => p.answer);

describe("U3-51 the exact limit (NL1)", () => {
  test.each([
    [14, 820, false],
    [14, 819.5, true],
    [14, 819, true],
    [14, 720, true],
    [21, 1230, false],
    [21, 1229.5, true],
    [21, 1229, true],
    [28, 1640, false],
    [28, 1639, true],
    [28, 1440, true],
    [28, 1000, true],
  ])("text of %i px, %f wide: narrow is %s", (size, px, narrow) => {
    expect(isNarrow(px, size)).toBe(narrow);
  });

  test("the page follows it from both sides", async () => {
    await open9();
    for (const [px, want] of [
      [820, "beside"],
      [819, "hidden"],
      [820, "beside"],
    ] as const) {
      await width(px);
      expect(side()).toBe(want);
    }
  });
});

describe("U3-57 what closes it (NL2)", () => {
  const CLOSERS: [string, () => Promise<unknown>][] = [
    ["Close", () => click(close())],
    ["Ctrl+B", () => ctrlB()],
    ["Esc", () => key("Escape")],
    ["a click on the layer", () => click(must(layer()))],
  ];

  test.each(CLOSERS)("%s: closed, and the page works again", async (_, run) => {
    cardsInView();
    const s = await withCard();
    await slide();
    await run();
    expect(side()).toBe("hidden");
    expect(openId(s)).toBe("c3");
    expect(sent(s, "chat.cancel")).toEqual([]);
    focus(null);
    await key("y", document.body);
    expect(answers(s)).toEqual(["allowOnce"]);
  });

  test("a chat's row, the open one's too, a new chat and a settings button", async () => {
    const s = await open9({ ...creates, chats: used() });
    const ENDS: [() => Element, () => void][] = [
      [
        () => chatRow("c3"),
        () => {
          expect(openId(s)).toBe("c3");
        },
      ],
      [
        () => chatRow("c3"),
        () => {
          expect(openId(s)).toBe("c3");
        },
      ],
      [
        newChat,
        () => {
          expect(openId(s)).toBe("c9");
        },
      ],
      [
        () => button(must(nav()), "New chat in alpha"),
        () => {
          expect(openId(s)).toBe("c9");
        },
      ],
      [
        () => gear("beta"),
        () => {
          expect(text(page().querySelector("h1"))).toBe(COPY.S1("beta"));
        },
      ],
    ];
    await width(720);
    for (const [from, check] of ENDS) {
      if (openId(s) === "c9") {
        act(() => {
          s.store.openChat("c1");
        });
        await settle();
      }
      await ctrlB();
      expect(side()).toBe("over");
      await click(from());
      expect(side()).toBe("hidden");
      check();
    }
  });

  test("a cancelled folder picker leaves it open, with focus on New chat", async () => {
    const s = await open9({
      configure: (fr) => {
        fr.folder = null;
      },
    });
    await slide();
    focus(newChat());
    await click(newChat());
    expect(s.fr.commands("pick_folder")).toHaveLength(1);
    expect(side()).toBe("over");
    expect(document.activeElement).toBe(newChat());
  });

  test("folding, a chat's menu, the arrows and Delete leave it open", async () => {
    const s = await open9({ chats: used() });
    await slide();
    const fold = must(
      must(nav()).querySelector<HTMLElement>(
        "[aria-expanded]:not([aria-haspopup])",
      ),
    );
    await click(fold);
    await click(fold);
    expect(side()).toBe("over");
    focus(chatRow("c1"));
    await key("ArrowDown");
    await key("ArrowUp");
    expect(side()).toBe("over");
    for (const answer of ["Cancel", "Delete"]) {
      await click(button(must(nav()), "More for beta"));
      expect(side()).toBe("over");
      await click(
        must(
          document.querySelector<HTMLElement>('[role="menuitem"]:last-child'),
        ),
      );
      await click(button(must(document.querySelector("dialog[open]")), answer));
      expect(side()).toBe("over");
    }
    expect(sent(s, "chat.delete")).toEqual([
      { chatId: "c3", memories: [], items: [] },
    ]);
    expect(openId(s)).toBe("c1");
  });
});

describe("U3-58 where focus goes when it opens (NL2)", () => {
  const at = () => document.activeElement;

  test("the open chat's row; its folded group's head, which stays folded", async () => {
    await open9({ open: "c2" });
    await slide();
    expect(at()).toBe(chatRow("c2"));
    const head = must(
      must(chatRow("c2").closest("[data-project]")).querySelector<HTMLElement>(
        "[aria-expanded]:not([aria-haspopup])",
      ),
    );
    await click(head);
    expect(head.getAttribute("aria-expanded")).toBe("false");
    await key("Escape");
    await ctrlB();
    expect(text(at())).toBe("alpha");
    expect(at()?.getAttribute("aria-expanded")).toBe("false");
  });

  test("an onboarding chat's row", async () => {
    await open9({ ...DRAFT, open: "o1" });
    await slide();
    expect(at()).toBe(chatRow("o1"));
  });

  test.each<[string, () => Promise<unknown>]>([
    ["the start screen", () => open9({ open: null })],
    ["no chats at all", () => open9({ chats: [], open: null })],
    [
      "a chat deleted elsewhere",
      async () => {
        const s = await open9({ open: "c2" });
        await push(s, [note("chat.deleted", { chatId: "c2" })]);
      },
    ],
    [
      "settings from c2",
      async () => {
        await open9({ open: "c2" });
        await openPage("beta");
      },
    ],
    ["the draft form", () => onForm()],
  ])("%s: New chat", async (_, open) => {
    await open();
    await slide();
    expect(at()).toBe(newChat());
  });
});

describe("U3-59 where focus goes when it closes (NL2, P2.6 U3)", () => {
  test("the composer, with its caret and text", async () => {
    await open9();
    type(composer(), "half a thought");
    caret(composer(), 4);
    focus(composer());
    await slide();
    await key("Escape");
    expect(document.activeElement).toBe(composer());
    expect([composer().value, composer().selectionStart]).toEqual([
      "half a thought",
      4,
    ]);
  });

  test("the status line's button that opened it", async () => {
    await open9();
    await width(720);
    focus(toggle());
    await click(toggle());
    expect(side()).toBe("over");
    await key("Escape");
    expect(document.activeElement).toBe(toggle());
    expect(toggle().getAttribute("aria-label")).toBe(SB2);
  });

  test("a card's button, nothing answered; once it is answered elsewhere, the composer", async () => {
    const s = await withCard();
    const deny = () =>
      must(
        Array.from(
          document.querySelectorAll<HTMLElement>("[data-ask-live] button"),
        ).at(-1),
      );
    focus(deny());
    await slide();
    await key("Escape");
    expect(document.activeElement).toBe(deny());
    await ctrlB();
    await tell(s, {
      type: "permissionAnswered",
      askId: "a1",
      answer: "allowOnce",
    });
    expect(side()).toBe("over");
    await key("Escape");
    expect(document.activeElement).toBe(composer());
    expect(answers(s)).toEqual([]);
  });

  test("answered elsewhere with another card waiting: never a card's button", async () => {
    const s = await withCard();
    focus(document.querySelector("[data-ask-live] button"));
    await slide();
    await tell(
      s,
      { type: "permissionAnswered", askId: "a1", answer: "allowOnce" },
      { ...CALL, callId: "k2" },
      { ...ASK, askId: "a2", callId: "k2" },
    );
    await key("Escape");
    const at = must(document.activeElement);
    expect(at).not.toBe(document.body);
    expect(at.closest("[data-ask-live] button")).toBeNull();
    expect(at.closest("nav.sidebar")).toBeNull();
    expect(answers(s)).toEqual([]);
  });

  test("a settings field, though the page re-reads", async () => {
    const s = await open9();
    await openPage("beta");
    focus(field(COPY.S10));
    await slide();
    await push(s, [
      note("projectConfig.status", {
        ...must(s.srv.configs.p2).status,
        projectId: "p2",
      }),
    ]);
    await key("Escape");
    expect(document.activeElement).toBe(field(COPY.S10));
  });

  test("nothing before: the composer, or the page's heading", async () => {
    await open9();
    focus(null);
    await slide();
    await key("Escape");
    expect(document.activeElement).toBe(composer());
    next();
    await width(1024);
    await open9();
    await openPage("beta");
    focus(null);
    await slide();
    await key("Escape");
    expect(document.activeElement).toBe(page().querySelector("h1"));
  });

  test("after choosing a chat: the composer, but not when a card waits there", async () => {
    await open9();
    await slide();
    await click(chatRow("c3"));
    expect(document.activeElement).toBe(composer());
    next();
    await width(1024);
    const s = await withCard();
    act(() => {
      s.store.openChat("c1");
    });
    await settle();
    await slide();
    await click(chatRow("c3"));
    const at = must(document.activeElement);
    expect(at).not.toBe(composer());
    expect(at.closest("[data-ask-live] button")).toBeNull();
  });
});

// One press of the mouse; `detail` counts it within a double or triple click, as the browser does.
async function mouse(el: Element, detail: number): Promise<boolean> {
  let taken = false;
  await byUser(() => {
    taken = !fireEvent.mouseDown(el, { detail });
    fireEvent.mouseUp(el, { detail });
    fireEvent.click(el, { detail });
  });
  return taken;
}

const allow = () =>
  must(document.querySelector<HTMLElement>("[data-ask-live] button"));

function presses(el: Element): string[] {
  const got: string[] = [];
  for (const kind of ["mousedown", "click"]) {
    el.addEventListener(kind, () => got.push(kind));
  }
  return got;
}

const CLOSING: [string, () => Element][] = [
  ["the waiting chat's row", () => chatRow("c3")],
  ["another chat's row", () => chatRow("c1")],
  ["a project's settings button", () => gear("beta")],
  ["the foot's Memory button", () => button(must(nav()), "Memory")],
  ["New chat", newChat],
  ["Close", close],
  ["the layer", () => must(layer())],
];

describe("U3-105 the rest of a double click that closed it (NL2, NL2a, Q24)", () => {
  test.each(CLOSING)("%s", async (_, from) => {
    const s = await openC3([...START, CALL, ASK], "running", creates, {
      pendingAsk: true,
    });
    s.fr.on("permission.answer", () => ({}));
    await slide();
    await mouse(from(), 1);
    expect(side()).toBe("hidden");
    const card = document.querySelector("[data-ask-live]") !== null;
    const under = card
      ? allow()
      : must(main().querySelector<HTMLElement>("button:enabled"));
    const got = presses(under);
    expect(await mouse(under, 2)).toBe(true);
    expect(await mouse(under, 3)).toBe(true);
    expect(got).toEqual([]);
    expect(answers(s)).toEqual([]);
    expect(side()).toBe("hidden");
    await mouse(under, 1);
    expect(got).toEqual(["mousedown", "click"]);
    expect(answers(s)).toEqual(card ? ["allowOnce"] : []);
  });
});

describe("U3-106 a second press that still counts (NL2, NL2a)", () => {
  test("a group's fold button and a chat's More button", async () => {
    await open9({ chats: used() });
    await slide();
    const fold = must(
      must(nav()).querySelector<HTMLElement>(
        "[aria-expanded]:not([aria-haspopup])",
      ),
    );
    const more = button(must(nav()), "More for beta");
    for (const [el, first, second] of [
      [fold, "false", "true"],
      [more, "true", "false"],
    ] as const) {
      await mouse(el, 1);
      expect(el.getAttribute("aria-expanded")).toBe(first);
      await mouse(el, 2);
      expect(el.getAttribute("aria-expanded")).toBe(second);
      expect(side()).toBe("over");
    }
  });

  test.each(CLOSING.filter(([name]) => /waiting|layer/.test(name)))(
    "a separate double click on the page, after %s closed it",
    async (_, from) => {
      await withCard();
      await slide();
      await mouse(from(), 1);
      expect(side()).toBe("hidden");
      const got = presses(composer());
      await mouse(composer(), 1);
      await mouse(composer(), 2);
      expect(got).toEqual(["mousedown", "click", "mousedown", "click"]);
    },
  );

  test("in a wide window, a row and then a button of the page", async () => {
    const s = await withCard();
    s.fr.on("permission.answer", () => ({}));
    expect(side()).toBe("beside");
    await mouse(chatRow("c3"), 1);
    const got = presses(allow());
    expect(await mouse(allow(), 2)).toBe(false);
    expect(got).toEqual(["mousedown", "click"]);
    expect(answers(s)).toEqual(["allowOnce"]);
  });

  test("in a wide window, the button that hides and shows it", async () => {
    await open9();
    for (const [first, second] of [
      ["hidden", "beside"],
      ["beside", "hidden"],
    ]) {
      await mouse(toggle(), 1);
      expect(side()).toBe(first);
      await mouse(toggle(), 2);
      expect(side()).toBe(second);
      await mouse(toggle(), 1);
    }
  });
});

describe("U3-107 the rest of a double click that opened it (NL2a)", () => {
  test.each<[string, () => Element]>([
    ["the foot's Memory button", () => button(must(nav()), "Memory")],
    ["another chat's row", () => chatRow("c1")],
    ["Close", close],
    ["the layer", () => must(layer())],
  ])("the second press on %s", async (_, under) => {
    const s = await withCard();
    await width(720);
    await mouse(toggle(), 1);
    expect(side()).toBe("over");
    const got = presses(under());
    expect(await mouse(under(), 2)).toBe(true);
    expect(await mouse(under(), 3)).toBe(true);
    expect(got).toEqual([]);
    expect(side()).toBe("over");
    expect(openId(s)).toBe("c3");
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    await mouse(under(), 1);
    expect(got).toEqual(["mousedown", "click"]);
    expect(side()).toBe("hidden");
    expect(answers(s)).toEqual([]);
  });
});

describe("U3-108 a double click on Delete in the dialog (NL2a)", () => {
  async function askDelete(title: string): Promise<Element> {
    await slide();
    await click(button(must(nav()), `More for ${title}`));
    await click(
      must(document.querySelector<HTMLElement>('[role="menuitem"]:last-child')),
    );
    return button(must(document.querySelector("dialog[open]")), "Delete");
  }

  test("the open chat: the sidebar goes, and the rest reaches nothing", async () => {
    const s = await open9({ chats: used() });
    await mouse(await askDelete("alpha"), 1);
    expect(side()).toBe("hidden");
    const under = must(main().querySelector<HTMLElement>("button:enabled"));
    const got = presses(under);
    expect(await mouse(under, 2)).toBe(true);
    expect(await mouse(under, 3)).toBe(true);
    expect(got).toEqual([]);
    await mouse(under, 1);
    expect(got).toEqual(["mousedown", "click"]);
    expect(sent(s, "chat.delete")).toEqual([
      { chatId: "c1", memories: [], items: [] },
    ]);
  });

  test("another chat: the sidebar stays, and the second press counts", async () => {
    const s = await open9({ chats: used() });
    await mouse(await askDelete("beta"), 1);
    expect(side()).toBe("over");
    const fold = must(
      must(nav()).querySelector<HTMLElement>(
        "[aria-expanded]:not([aria-haspopup])",
      ),
    );
    await mouse(fold, 2);
    expect(fold.getAttribute("aria-expanded")).toBe("false");
    expect(side()).toBe("over");
    expect(sent(s, "chat.delete")).toEqual([
      { chatId: "c3", memories: [], items: [] },
    ]);
  });
});

describe("U3-62 Esc, one thing at a time (NL2)", () => {
  const VIEWS: [string, () => Promise<Setup9>][] = [
    ["a running chat", () => openC3([...START, CALL], "running")],
    [
      "settings",
      async () => {
        const s = await openC3([...START, CALL], "running");
        await openPage("beta");
        return s;
      },
    ],
  ];

  test.each(VIEWS)("over %s", async (name, open) => {
    const s = await open();
    const heading = text(document.querySelector("main h1"));
    await slide();
    const more = () => button(must(nav()), "More for alpha");
    await click(more());
    await click(
      must(document.querySelector<HTMLElement>('[role="menuitem"]:last-child')),
    );
    await press("Escape");
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(must(nav()).contains(document.activeElement)).toBe(true);
    expect(side()).toBe("over");
    focus(more());
    await click(more());
    await press("Escape");
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(more());
    expect(side()).toBe("over");
    for (let i = 0; i < 5; i += 1) {
      await press("Escape", { repeat: true });
    }
    expect(side()).toBe("over");
    await press("Escape");
    expect(side()).toBe("hidden");
    for (let i = 0; i < 5; i += 1) {
      await press("Escape", { repeat: true });
    }
    expect(sent(s, "chat.cancel")).toEqual([]);
    expect(text(document.querySelector("main h1"))).toBe(heading);
    await press("Escape", {}, document.body);
    expect(sent(s, "chat.cancel")).toHaveLength(name === "settings" ? 0 : 1);
    expect(document.querySelector("section.settings")).toBeNull();
  });
});

describe("U3-64 card keys stand down (NL2a, N1)", () => {
  const KEYS: [string, string][] = ["y", "a", "n", "t"].flatMap((k) => [
    [k, k],
    [k.toUpperCase(), k],
    ["ж", k],
  ]);

  async function tryAll(s: Setup9): Promise<void> {
    for (const at of [() => chatRow("c1"), close, () => null]) {
      focus(at());
      for (const [k, code] of KEYS) {
        await press(k, { code: `Key${code.toUpperCase()}` });
      }
    }
    expect(answers(s)).toEqual([]);
    expect(sent(s, "chat.setMode")).toEqual([]);
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
  }

  test.each([
    ["waiting already", true],
    ["arriving while it is open", false],
  ])("a card %s", async (_, before) => {
    cardsInView();
    const s = before
      ? await withCard()
      : await openC3([...START, CALL], "running");
    await slide();
    if (!before) {
      await tell(s, ASK);
    }
    await tryAll(s);
    await key("Escape");
    focus(null);
    await key("y", document.body);
    expect(answers(s)).toEqual(["allowOnce"]);
  });
});

describe("U3-66 other keys while it is open (NL2a)", () => {
  test("Ctrl+S sends nothing and the browser's own Save is stopped", async () => {
    const s = await open9();
    await openPage("beta");
    await fill(field(COPY.S10), "lint");
    await slide();
    expect(await press("s", { ctrlKey: true })).toBe(true);
    expect(sent(s, "projectConfig.set")).toEqual([]);
    expect(side()).toBe("over");
  });

  test("Ctrl+B held changes it once; with Alt or Shift not at all", async () => {
    await open9();
    await width(720);
    fireEvent.keyDown(document.body, { key: "b", ctrlKey: true });
    await settle();
    for (let i = 0; i < 5; i += 1) {
      await ctrlB({ repeat: true });
    }
    expect(side()).toBe("over");
    await ctrlB({ altKey: true });
    await ctrlB({ shiftKey: true });
    expect(side()).toBe("over");
  });

  test("Ctrl+J and Ctrl+N work, and close it once the view changes", async () => {
    const s = await open9(creates);
    await push(s, [stateChanged("c3", "running", 17, true)]);
    await slide();
    await press("j", { ctrlKey: true });
    expect(openId(s)).toBe("c3");
    expect(side()).toBe("hidden");
    await ctrlB();
    await press("n", { ctrlKey: true });
    expect(openId(s)).toBe("c9");
    expect(side()).toBe("hidden");
  });

  test("with the Delete dialog open, Ctrl+B and Ctrl+S do nothing", async () => {
    const s = await open9(creates);
    await push(s, [stateChanged("c3", "running", 17, true)]);
    await slide();
    await click(button(must(nav()), "More for alpha"));
    await click(
      must(document.querySelector<HTMLElement>('[role="menuitem"]:last-child')),
    );
    for (const k of ["b", "s"]) {
      await press(k, { ctrlKey: true });
    }
    expect(side()).toBe("over");
    expect(openId(s)).toBe("c1");
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
  });
});

// Everything the live regions say from now on.
function heard(): () => string[] {
  const list: string[] = [];
  const watch = new MutationObserver((all) => {
    for (const { target } of all) {
      list.push(text(target as Element));
    }
  });
  for (const region of document.querySelectorAll("[aria-live]")) {
    watch.observe(region, { childList: true });
  }
  return () => list;
}

describe("U3-67 announcements still speak (NL2a, P2.6 U6)", () => {
  test("a card, the end of the run and a failed send, each once", async () => {
    const s = await openC3([...START, CALL], "running");
    await slide();
    const said = heard();
    await tell(s, ASK);
    await push(s, [stateChanged("c3", "running", 17, true)]);
    await push(s, [stateChanged("c3", "running", 18, false)]);
    await push(s, [stateChanged("c3", "idle", 19, false)]);
    act(() => {
      s.fr.on("chat.create", () => {
        throw new Error("no");
      });
      void s.store.newChatIn("C:\\work\\alpha");
    });
    await settle();
    expect(said().filter((t) => /waiting/i.test(t))).toHaveLength(1);
    expect(said().filter((t) => /finished/i.test(t))).toHaveLength(1);
    expect(said()).toHaveLength(new Set(said()).size);
    for (const region of document.querySelectorAll("[aria-live]")) {
      expect(region.closest("[inert], [aria-hidden]")).toBeNull();
    }
  });
});

describe("U3-69 something goes while it is open (NL2, N1)", () => {
  const inside = () => {
    const at = must(document.activeElement);
    expect(at.isConnected).toBe(true);
    expect(must(nav()).contains(at)).toBe(true);
    expect(at).not.toBe(nav());
  };
  const closes = async () => {
    await key("Escape");
    expect(side()).toBe("hidden");
    const at = must(document.activeElement);
    expect(at).not.toBe(document.body);
    expect(main().contains(at)).toBe(true);
  };

  test("the open chat, with focus on its row", async () => {
    const s = await open9({ open: "c2" });
    await slide();
    await push(s, [note("chat.deleted", { chatId: "c2" })]);
    inside();
    expect(
      document.body.textContent.split("This chat was deleted"),
    ).toHaveLength(2);
    await closes();
  });

  test("another chat, with focus on its row", async () => {
    const s = await open9();
    await slide();
    focus(chatRow("c3"));
    await push(s, [note("chat.deleted", { chatId: "c3" })]);
    inside();
    await closes();
  });

  test("the last chat", async () => {
    const s = await open9({ chats: [o9Info("c1")] });
    await slide();
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    inside();
    await closes();
  });

  test("the connection drops, and the list comes back without the row", async () => {
    const s = await open9({ open: "c2" });
    await slide();
    await push(s, [conn("reconnecting")]);
    s.fr.chats = [o9Info("c1"), o9Info("c3")];
    await push(s, [UP]);
    inside();
    await closes();
  });

  test("a row that moves keeps its focus", async () => {
    const s = await open9();
    await slide();
    focus(chatRow("c3"));
    await push(s, [
      note("chat.stateChanged", {
        chatId: "c3",
        state: "running",
        lastSeq: 99,
        pendingAsk: false,
        lastActiveAt: "2026-12-30T10:00:00Z",
      }),
    ]);
    expect(document.activeElement).toBe(chatRow("c3"));
    await closes();
  });
});

describe("U3-70 crossing the limit (NL3, UI-1 SB3, N4)", () => {
  const shrink = () => width(720);
  const grow = () => width(1024);
  type Step = () => Promise<unknown>;
  const ROWS: [string, Step[], string[]][] = [
    ["never touched", [shrink, grow], ["hidden", "beside"]],
    [
      "hidden by the user",
      [ctrlB, shrink, grow],
      ["hidden", "hidden", "hidden"],
    ],
    [
      "hidden by the user, opened narrow",
      [ctrlB, shrink, ctrlB, grow],
      ["hidden", "hidden", "over", "hidden"],
    ],
    [
      "never touched, opened and closed narrow",
      [shrink, ctrlB, ctrlB, grow],
      ["hidden", "over", "hidden", "beside"],
    ],
    [
      "open, still narrow",
      [shrink, ctrlB, () => width(770)],
      ["hidden", "over", "over"],
    ],
    [
      "open, over the limit and back",
      [() => width(819), ctrlB, () => width(820), () => width(819)],
      ["hidden", "over", "beside", "hidden"],
    ],
  ];

  test.each(ROWS)("%s", async (_, steps, want) => {
    await open9();
    const got: string[] = [];
    for (const step of steps) {
      await step();
      got.push(side());
    }
    expect(got).toEqual(want);
  });

  test("narrow from the start, then wide: shown", async () => {
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 720,
    });
    await open9();
    expect(side()).toBe("hidden");
    expect(toggle().getAttribute("aria-label")).toBe(SB2);
    await grow();
    expect(side()).toBe("beside");
  });

  test("focus: kept on its row, given to the composer or the heading, or never moved", async () => {
    await open9();
    await slide();
    focus(chatRow("c3"));
    await width(770);
    expect(document.activeElement).toBe(chatRow("c3"));
    await grow();
    expect(document.activeElement).toBe(chatRow("c3"));
    await shrink();
    expect(document.activeElement).toBe(composer());
    await grow();
    expect(document.activeElement).toBe(composer());
    await ctrlB();
    await shrink();
    await ctrlB();
    await grow();
    expect(side()).toBe("hidden");
    expect(document.activeElement).toBe(composer());
    await ctrlB();
    await openPage("beta");
    focus(chatRow("c3"));
    await shrink();
    expect(document.activeElement).toBe(page().querySelector("h1"));
  });

  test("nothing is stored: a new window starts as the first did", async () => {
    await open9();
    await ctrlB();
    await slide();
    expect([localStorage.length, sessionStorage.length]).toEqual([0, 0]);
    next();
    await width(1024);
    await open9();
    expect(side()).toBe("beside");
  });
});

describe("U3-71 crossing it with something open (NL3, UI-1 SB1)", () => {
  const there = async () => {
    await width(720);
  };

  test("a chat's menu closes; focus isn't lost", async () => {
    await open9();
    await click(button(must(nav()), "More for beta"));
    await there();
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).not.toBe(document.body);
    await width(1024);
    expect(document.querySelector('[role="menu"]')).toBeNull();
  });

  test("the Delete dialog stays, and Cancel gives focus to something in view", async () => {
    const s = await open9({ chats: used() });
    await click(button(must(nav()), "More for beta"));
    await click(
      must(document.querySelector<HTMLElement>('[role="menuitem"]:last-child')),
    );
    await there();
    const dialog = must(document.querySelector("dialog[open]"));
    await click(button(dialog, "Cancel"));
    expect(document.querySelector("dialog[open]")).toBeNull();
    const at = must(document.activeElement);
    expect(at).not.toBe(document.body);
    expect(at.isConnected).toBe(true);
    expect(sent(s, "chat.delete")).toEqual([]);
  });

  test("the mode menu stays open", async () => {
    await open9();
    await click(must(document.querySelector(".composer button.mode")));
    const menu = document.querySelector('[role="menu"]');
    expect(menu).not.toBeNull();
    await there();
    await width(1024);
    expect(document.querySelector('[role="menu"]')).toBe(menu);
  });

  test("an unsaved edit, its field and its focus stay", async () => {
    await open9();
    await openPage("beta");
    const el = field(COPY.S10);
    focus(el);
    await fill(el, "unsaved words");
    await there();
    await width(1024);
    expect(document.activeElement).toBe(el);
    expect(field(COPY.S10).value).toBe("unsaved words");
  });

  test("the composer's text, caret and chip stay", async () => {
    await open9();
    type(composer(), "half a thought");
    paste(composer(), "x".repeat(3000));
    const chips = () => text(document.querySelector(".composer"));
    const [before, value] = [chips(), composer().value];
    caret(composer(), 4);
    focus(composer());
    await there();
    await width(1024);
    expect([chips(), composer().value]).toEqual([before, value]);
    expect(composer().selectionStart).toBe(4);
    expect(document.activeElement).toBe(composer());
  });
});

describe("U3-73 waiting chats and the narrow window (NL2, UI-1 SB5)", () => {
  test("closed it counts as hidden, slid open as shown", async () => {
    const s = await open9();
    await push(s, [stateChanged("c3", "running", 17, true)]);
    const count = () =>
      Array.from(bar().querySelectorAll("button")).find((b) =>
        text(b).endsWith("waiting on you"),
      );
    expect(count()).toBeUndefined();
    await slide();
    expect(count()).toBeUndefined();
    await ctrlB();
    expect(text(must(count()))).toBe("1 chat waiting on you");
    await click(must(count()));
    expect(openId(s)).toBe("c3");
    expect(side()).toBe("hidden");
  });
});

describe("U3-79 focus when a waiting message goes (NL5)", () => {
  const waiting = (...names: string[]) =>
    names.map((name) => ({
      queueId: name,
      spans: [{ text: `message ${name}`, origin: "typed" as const }],
    }));
  const rowOf = (name: string) =>
    must(
      Array.from(document.querySelectorAll(".queued li")).find((li) =>
        text(li).includes(`message ${name}`),
      ),
    );
  const open = async (...names: string[]): Promise<Setup9> => {
    const s = await open9({
      chats: [o9Info("c1", { state: "running" })],
      open: "c1",
    });
    await push(s, [queueChanged("c1", waiting(...names), [])]);
    return s;
  };

  test.each([
    ["the first of three", "a", ["b", "c"], "b"],
    ["the middle one", "b", ["a", "c"], "c"],
    ["the last of three", "c", ["a", "b"], "b"],
  ])(
    "Enter on Remove of %s: Remove of the next one has it",
    async (_, gone, left, to) => {
      const s = await open("a", "b", "c");
      const remove = button(rowOf(gone), "Remove");
      remove.focus();
      await click(remove);
      expect(sent(s, "chat.unqueue")).toHaveLength(1);
      await push(s, [queueChanged("c1", waiting(...left), [])]);
      expect(document.activeElement).toBe(button(rowOf(to), "Remove"));
    },
  );

  test("Enter on Remove of the only one: the message box has it", async () => {
    const s = await open("a");
    const remove = button(rowOf("a"), "Remove");
    remove.focus();
    await click(remove);
    await push(s, [queueChanged("c1", [], [])]);
    expect(document.activeElement).toBe(composer());
  });

  test.each(["Edit", "Remove"])(
    "svapna takes the message while its %s has focus: the next one's has it, then the message box",
    async (name) => {
      const s = await open("a", "b");
      button(rowOf("a"), name).focus();
      await push(s, [queueChanged("c1", waiting("b"), [])]);
      expect(document.activeElement).toBe(button(rowOf("b"), name));
      await push(s, [queueChanged("c1", [], [])]);
      expect(document.activeElement).toBe(composer());
      expect(sent(s, "chat.unqueue")).toEqual([]);
    },
  );

  test("focus elsewhere never moves when a message goes", async () => {
    const s = await open("a", "b");
    button(rowOf("a"), "Remove").focus();
    composer().focus();
    await push(s, [queueChanged("c1", waiting("b"), [])]);
    expect(document.activeElement).toBe(composer());
    const stop = button(chatPane(), "Stop");
    stop.focus();
    await push(s, [queueChanged("c1", [], [])]);
    expect(document.activeElement).toBe(stop);
  });
});

describe("U3-81 the status line in a narrow window (NL5)", () => {
  test("whatever may be dropped is in a tooltip, the build id too; a wide line drops nothing", async () => {
    await open9();
    const wideText = text(bar());
    const builds = Array.from(bar().querySelectorAll("[title]"), (el) =>
      el.getAttribute("title"),
    ).join("\n");
    await width(720);
    const tips = Array.from(bar().querySelectorAll("[title]"), (el) =>
      el.getAttribute("title"),
    ).join("\n");
    const version = must(/daemon \d+\.\d+\.\d+/.exec(wideText))[0];
    expect(tips).toContain(version);
    for (const id of builds.split("\n").filter((t) => !t.includes("sidebar"))) {
      expect(tips).toContain(id);
    }
    await width(1024);
    expect(text(bar())).toBe(wideText);
  });
});

// The word "finished" in an element of its own, outside the title.
function dots(chatId: string): Element[] {
  return Array.from(chatRow(chatId).querySelectorAll("*")).filter(
    (el) =>
      el.textContent === "finished" &&
      el.closest(".chat-title") === null &&
      el.querySelector(".chat-title") === null,
  );
}
const dot = (chatId = "c3") => {
  const all = dots(chatId).filter((el) => el.children.length === 0);
  expect(all.length).toBeLessThan(2);
  return all.length === 1;
};

const base = { pendingAsk: false };
const moves = (
  chatId: string,
  state: ChatState,
  seq: number,
  o: Partial<ChatInfo> = {},
) => note("chat.stateChanged", { chatId, state, lastSeq: seq, ...base, ...o });
const REVIEW = { pendingReviewId: "rv1", pendingReviewMode: "ask" as const };

describe("U3-91 what sets the dot (FD1, FD2)", () => {
  type Live = [ChatState, Partial<ChatInfo>?][];
  const ROWS: [string, Live, boolean][] = [
    ["running, idle", [["running"], ["idle"]], true],
    [
      "running, a permission waits and is answered, running, idle",
      [["running"], ["running", { pendingAsk: true }], ["running"], ["idle"]],
      true,
    ],
    ["running, idle, running", [["running"], ["idle"], ["running"]], false],
    ["running, stopped", [["running"], ["stopped"]], false],
    [
      "running, idle with a review waiting",
      [["running"], ["idle", REVIEW]],
      false,
    ],
    [
      "running, idle with a review waiting, then answered elsewhere",
      [["running"], ["idle", REVIEW], ["idle"]],
      false,
    ],
    ["stopped, then plain idle", [["running"], ["stopped"], ["idle"]], false],
    ["resuming, idle", [["interrupted"], ["idle"]], false],
    ["resuming, running, idle", [["interrupted"], ["running"], ["idle"]], true],
    [
      "idle again, a mode change",
      [["idle"], ["idle", { mode: "auto" }]],
      false,
    ],
  ];

  test.each(ROWS)("%s: %s", async (_, live, want) => {
    const s = await open9();
    let seq = 20;
    for (const [state, o] of live) {
      seq += 1;
      await push(s, [moves("c3", state, seq, o)]);
    }
    expect(dot()).toBe(want);
  });

  test("twice in one batch", async () => {
    const s = await open9();
    await push(s, [
      moves("c3", "running", 21),
      moves("c3", "idle", 22),
      moves("c3", "running", 23),
      moves("c3", "idle", 24),
    ]);
    expect(dot()).toBe(true);
  });

  test("listed as running when the window opened, then live idle", async () => {
    const s = await open9({
      chats: [o9Info("c1"), o9Info("c3", { state: "running" })],
    });
    expect(dot()).toBe(false);
    await push(s, [moves("c3", "idle", 21)]);
    expect(dot()).toBe(true);
  });

  test("an older notification, and a chat the window doesn't know, set none", async () => {
    const s = await open9();
    await push(s, [moves("c3", "running", 30)]);
    await push(s, [moves("c3", "idle", 29)]);
    expect(dot()).toBe(false);
    s.fr.chats = [...s.fr.chats, { ...o9Info("c3"), chatId: "c8" }];
    await push(s, [moves("c8", "idle", 40)]);
    await settle();
    expect(document.querySelector('[data-chat="c8"]')).not.toBeNull();
    expect(dot("c8")).toBe(false);
  });
});

describe("U3-92 which chat is shown (FD1)", () => {
  const start = (open: string | null) =>
    open9({
      ...DRAFT,
      chats: [
        o9Info("c1"),
        o9Info("c2", { state: "running" }),
        o9Info("c3"),
        o1Info(),
      ],
      open,
    });
  const ends = (s: Setup9) => push(s, [moves("c2", "idle", 40)]);

  test("c2 itself, under a slid-over sidebar, or in a hidden window: none", async () => {
    await ends(await start("c2"));
    expect(dot("c2")).toBe(false);
    next();
    const s = await start("c2");
    await slide();
    await ends(s);
    expect(dot("c2")).toBe(false);
    next();
    await width(1024);
    const t = await start("c2");
    const seen = vi
      .spyOn(document, "visibilityState", "get")
      .mockReturnValue("hidden");
    await ends(t);
    seen.mockRestore();
    expect(dot("c2")).toBe(false);
  });

  test("another chat, the start screen and the form: yes", async () => {
    await ends(await start("c1"));
    expect(dot("c2")).toBe(true);
    next();
    await ends(await start(null));
    expect(dot("c2")).toBe(true);
    next();
    const s = await start("o1");
    await click(button(chatPane(), COPY.B5));
    await ends(s);
    expect(dot("c2")).toBe(true);
  });

  test("settings opened from it: yes, and gone after Back", async () => {
    const s = await start("c2");
    await openPage("beta");
    await ends(s);
    expect(dot("c2")).toBe(true);
    await click(button(page(), "Back"));
    expect(openId(s)).toBe("c2");
    expect(dot("c2")).toBe(false);
  });
});

describe("U3-93 reconnects (FD2, FD3)", () => {
  const withDot = async (s: Setup9) => {
    await push(s, [moves("c3", "running", 21), moves("c3", "idle", 22)]);
    expect(dot()).toBe(true);
  };
  const again = async (s: Setup9, state: ChatState, seq = 30) => {
    await push(s, [conn("reconnecting")]);
    s.fr.chats = [
      o9Info("c1"),
      o9Info("c2"),
      o9Info("c3", { state, lastSeq: seq }),
    ];
    await push(s, [UP]);
  };

  test("a dot survives an idle list", async () => {
    const s = await open9();
    await withDot(s);
    await again(s, "idle");
    expect(dot()).toBe(true);
  });

  test("a run that ended meanwhile sets none; one that goes on and ends live does", async () => {
    const s = await open9();
    await push(s, [moves("c3", "running", 21)]);
    await again(s, "idle");
    expect(dot()).toBe(false);
    next();
    const t = await open9();
    await push(t, [moves("c3", "running", 21)]);
    await again(t, "running");
    expect(dot()).toBe(false);
    await push(t, [moves("c3", "idle", 31)]);
    expect(dot()).toBe(true);
  });

  test("live idle before the list's answer: none", async () => {
    const s = await open9();
    await push(s, [moves("c3", "running", 21)]);
    await push(s, [conn("reconnecting")]);
    const list = s.fr.hold("chat.list");
    await push(s, [UP]);
    await push(s, [moves("c3", "idle", 31)]);
    act(() => {
      list.resolve({
        chats: [
          o9Info("c1"),
          o9Info("c2"),
          o9Info("c3", { state: "idle", lastSeq: 31 }),
        ],
      });
    });
    await settle();
    expect(dot()).toBe(false);
  });

  test("a new run meanwhile clears it, and its live end sets it again", async () => {
    const s = await open9();
    await withDot(s);
    await again(s, "running");
    expect(dot()).toBe(false);
    await push(s, [moves("c3", "idle", 31)]);
    expect(dot()).toBe(true);
  });

  test("stopped meanwhile: the pill, and none once it is idle again; deleted: no row", async () => {
    const s = await open9();
    await withDot(s);
    await again(s, "stopped");
    expect(dot()).toBe(false);
    await push(s, [moves("c3", "idle", 31)]);
    expect(dot()).toBe(false);
    next();
    const t = await open9();
    await withDot(t);
    await push(t, [conn("reconnecting")]);
    t.fr.chats = [o9Info("c1"), o9Info("c2")];
    await push(t, [UP]);
    expect(document.querySelector('[data-chat="c3"]')).toBeNull();
    t.fr.chats = [o9Info("c1"), o9Info("c2"), o9Info("c3")];
    await push(t, [conn("reconnecting")]);
    await push(t, [UP]);
    expect(dot()).toBe(false);
  });
});

describe("U3-94 what clears it (FD3)", () => {
  const dotted = async () => {
    const s = await open9();
    await push(s, [moves("c3", "running", 21), moves("c3", "idle", 22)]);
    expect(dot()).toBe(true);
    return s;
  };

  test("opening it, then leaving it", async () => {
    const s = await dotted();
    await click(chatRow("c3"));
    expect(dot()).toBe(false);
    await click(chatRow("c1"));
    expect(dot()).toBe(false);
    expect(openId(s)).toBe("c1");
  });

  test("Ctrl+J and the count's button", async () => {
    for (const open of [
      () => press("j", { ctrlKey: true }),
      async () => {
        await ctrlB();
        await click(
          must(
            Array.from(bar().querySelectorAll("button")).find((b) =>
              text(b).endsWith("waiting on you"),
            ),
          ),
        );
        await ctrlB();
      },
    ]) {
      const s = await dotted();
      await push(s, [moves("c3", "idle", 23, REVIEW)]);
      await open();
      expect(openId(s)).toBe("c3");
      await click(chatRow("c1"));
      await push(s, [moves("c3", "idle", 24)]);
      expect(dot()).toBe(false);
      next();
    }
  });

  test("a new run, and the chat's deletion", async () => {
    const s = await dotted();
    await push(s, [moves("c3", "running", 23)]);
    expect(dot()).toBe(false);
    await push(s, [moves("c3", "idle", 24)]);
    await push(s, [note("chat.deleted", { chatId: "c3" })]);
    expect(document.querySelector('[data-chat="c3"]')).toBeNull();
    expect(s.store.getSnapshot().finished).toEqual({});
  });

  test("looking at the row, its menu, its folder, the sidebar and a resize keep it", async () => {
    await dotted();
    fireEvent.mouseOver(chatRow("c3"));
    focus(chatRow("c3"));
    await click(button(must(nav()), "More for beta"));
    await key("Escape");
    const head = must(
      must(chatRow("c3").closest("[data-project]")).querySelector<HTMLElement>(
        "[aria-expanded]:not([aria-haspopup])",
      ),
    );
    await click(head);
    await click(head);
    await ctrlB();
    await ctrlB();
    await width(720);
    await width(1024);
    expect(dot()).toBe(true);
  });
});

describe("U3-95 the row's name (FD1)", () => {
  test.each([
    ["Fix the build", true, "finished Fix the build"],
    ["finished", false, "finished"],
    ["finished", true, "finished finished"],
    [HS_NAME, true, `finished ${HS_NAME_SHOWN}`],
  ])("%s, dot %s", async (title, ends, name) => {
    const s = await open9({
      chats: [o9Info("c1"), o9Info("c3", { title })],
    });
    if (ends) {
      await push(s, [moves("c3", "running", 21), moves("c3", "idle", 22)]);
    }
    expect(dot()).toBe(ends);
    const row = chatRow("c3");
    expect(row.hasAttribute("aria-label")).toBe(false);
    expect(text(row).startsWith(name)).toBe(true);
    if (ends) {
      const word = must(dots("c3").at(-1));
      expect(word.closest(".sr-only")).not.toBeNull();
      expect(word.closest("[aria-hidden]")).toBeNull();
      expect(
        word.compareDocumentPosition(must(row.querySelector(".chat-title"))) &
          Node.DOCUMENT_POSITION_FOLLOWING,
      ).toBeTruthy();
      await push(s, [moves("c3", "running", 23)]);
      expect(dots("c3")).toEqual([]);
    }
  });
});

describe("U3-97, U3-98 quiet, and only in this window's memory (FD3, FD4, N4)", () => {
  test("ten ends say nothing, notify nothing, count nothing and store nothing", async () => {
    const ids = Array.from({ length: 10 }, (_, i) => `d${String(i)}`);
    const s = await open9({
      chats: [
        o9Info("c1"),
        ...ids.map((chatId) => ({ ...o9Info("c3"), chatId })),
      ],
    });
    const said = heard();
    const title = document.title;
    const run = async (list: string[]) => {
      await push(
        s,
        list.map((id) => moves(id, "running", 21)),
      );
      await push(
        s,
        list.map((id) => moves(id, "idle", 22)),
      );
    };
    await run(ids.slice(0, 5));
    await ctrlB();
    await run(ids.slice(5));
    expect(text(bar())).not.toContain("waiting on you");
    await press("j", { ctrlKey: true }, document.body);
    expect(openId(s)).toBe("c1");
    await ctrlB();
    expect(ids.filter((id) => dot(id))).toEqual(ids);
    expect(said()).toEqual([]);
    expect(s.fr.commands("notify_waiting")).toEqual([]);
    expect(document.title).toBe(title);
    await slide();
    expect([localStorage.length, sessionStorage.length]).toEqual([0, 0]);
    next();
    await width(1024);
    await open9();
    expect(dot()).toBe(false);
  });
});
