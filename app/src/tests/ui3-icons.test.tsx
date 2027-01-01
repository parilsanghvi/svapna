// @vitest-environment jsdom
// UI-3 step 3, icons and motion (ui3-shared-parts-tests.md U3-35 to U3-37, U3-39, U3-41 to U3-43, U3-46, U3-50); size, colour, frames and presses are in scripts/tests/ui-shots.mjs.
import { act, fireEvent } from "@testing-library/react";
import ts from "typescript";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { must } from "./a4-fixtures";
import {
  conn,
  faceOf,
  mockLayout,
  note,
  openChat,
  push,
  queueChanged,
  settle,
} from "./harness";
import {
  START,
  type Setup9,
  UP,
  button,
  cfgStatus,
  click,
  finishedG,
  gateOf,
  LT_P,
  key,
  lastSeq,
  o9Info,
  open9,
  openC3,
  readRepo,
  sent,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting"]);

const sources = import.meta.glob<string>(
  ["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"],
  { query: "?raw", import: "default", eager: true },
);
const SET = [
  "settings",
  "plus",
  "chevron-right",
  "chevron-left",
  "chevron-down",
  "x",
  "ellipsis",
  "check",
  "panel-left",
  "book-open",
  "arrow-up",
  "arrow-down",
];
const SIGNS = "⚙ + ▸ ▾ × ⋯ ✓";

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
const GATE_CARD: ChatEvent = {
  type: "gateCard",
  taskId: "t1",
  cardId: "g1",
  failedRuns: 2,
  allowance: 2,
};
const REVIEW: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t1"],
  headCommit: "c".repeat(40),
  mode: "auto",
  level: "approve",
  reasons: [],
  tasks: [
    { taskId: "t1", level: "approve", summary: "Done.", agentReview: null },
  ],
  sections: [
    {
      id: "rest",
      kind: "rest",
      flagged: false,
      paths: [{ path: "src/a.ts", status: "modified" }],
      omitted: 0,
    },
  ],
};
const NOTE: ChatEvent = {
  type: "harnessNote",
  taskId: "t1",
  kind: "gateRetry",
  text: "Try again.",
};
const DONE = finishedG({ gate: gateOf({ layers: [LT_P] }) });

const icons = (root: ParentNode = document) =>
  Array.from(root.querySelectorAll<SVGElement>("svg"));

describe("U3-35 twelve icons, one file, no package (IC1, M5 PG1, B2 FC1, Claude C5 W3)", () => {
  test("one file draws exactly these, and a screen uses each", () => {
    const drawing = Object.entries(sources)
      .filter(([, code]) => /<(svg|path|circle|rect)\b/.test(code))
      .map(([path]) => path);
    expect(drawing).toEqual(["../ui/parts/Icon.tsx"]);
    const code = must(sources["../ui/parts/Icon.tsx"]);
    const table = /const DRAWINGS = \{([^]*?)\n\}/.exec(code)?.[1] ?? "";
    const names = Array.from(
      table.matchAll(/^ {2}"?([\w-]+)"?:/gm),
      ([, name]) => name,
    );
    expect(names.sort()).toEqual([...SET].sort());
    const users = Object.entries(sources)
      .filter(([path]) => path !== "../ui/parts/Icon.tsx")
      .map(([, text]) => text)
      .join("\n");
    for (const name of SET) {
      expect(users, name).toMatch(
        new RegExp(`<Icon\\s+name=("${name}"|\\{[^}]*"${name}")`),
      );
    }
  });

  test("no icon package", async () => {
    const { dependencies, devDependencies } = JSON.parse(
      await readRepo("app/package.json"),
    ) as Record<string, Record<string, string>>;
    for (const name of Object.keys({ ...dependencies, ...devDependencies })) {
      expect(name).not.toMatch(/lucide|icon|feather/i);
    }
  });
});

describe("U3-36 the licence ships (IC1, A3)", () => {
  test("Lucide's text and the Feather notice are in a file the build copies", async () => {
    const licence = await readRepo("app/public/lucide-license.txt");
    for (const words of [
      "ISC License",
      "Lucide Icons and Contributors",
      "Permission to use, copy, modify, and/or distribute this software",
      "IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE",
      "The MIT License (MIT)",
      "Copyright (c) 2013-present Cole Bemis",
      "The above copyright notice and this permission notice shall be included",
      "OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE",
    ]) {
      expect(licence.replace(/\s+/g, " ")).toContain(words);
    }
    expect(await readRepo("app/vite.config.ts")).not.toMatch(
      /publicDir|copyPublicDir/,
    );
  });
});

describe("U3-37 the signs that go, and the ones that stay (IC1)", () => {
  test("no .tsx file and no style draws one", async () => {
    const drawn: string[] = [];
    for (const [path, code] of Object.entries(sources)) {
      if (!path.endsWith(".tsx")) {
        continue;
      }
      const walk = (node: ts.Node): void => {
        if (
          (ts.isJsxText(node) ||
            ts.isStringLiteralLike(node) ||
            ts.isTemplateHead(node)) &&
          (/[⚙▸▾×⋯✓◧]/u.test(node.text) ||
            (ts.isJsxText(node) && node.text.trim() === "+"))
        ) {
          drawn.push(`${path}: ${node.text.trim()}`);
        }
        ts.forEachChild(node, walk);
      };
      walk(
        ts.createSourceFile(
          path,
          code,
          ts.ScriptTarget.Latest,
          true,
          ts.ScriptKind.TSX,
        ),
      );
    }
    expect(drawn).toEqual([]);
    const css = await readRepo("app/src/styles.css");
    expect(css.match(/content:[^;]*[⚙▸▾×⋯✓◧+][^;]*;/gu)).toBeNull();
  });

  test("the user's own signs stay, in every place they can stand", async () => {
    const folder = `C:\\work\\a${SIGNS}`;
    const mine = {
      folder,
      projectPath: folder,
      pendingAsk: true,
      title: null,
    };
    const s = await openC3(
      [
        {
          type: "userMessage",
          messageId: "u1",
          spans: [{ text: `mine ${SIGNS}`, origin: "typed" }],
        },
        { type: "taskState", taskId: "t1", state: "running" },
        { type: "messageStarted", messageId: "m0", role: "model" },
        {
          type: "textDelta",
          messageId: "m0",
          partIndex: 0,
          text: `answer ${SIGNS}`,
        },
        { type: "partEnd", messageId: "m0", partIndex: 0 },
        { ...CALL, args: { command: `echo ${SIGNS}` } },
        { ...ASK, summary: `echo ${SIGNS}` },
      ],
      "running",
      {},
      mine,
    );
    const shown = (selector: string) =>
      text(must(document.querySelector(selector)));
    expect(shown(".bubble")).toBe(`mine ${SIGNS}`);
    expect(shown(".row.model")).toContain(`answer ${SIGNS}`);
    expect(shown("[data-ask-live]")).toContain(`echo ${SIGNS}`);
    expect(shown(".chat-path")).toBe(folder);
    expect(shown('[data-chat="c3"] .chat-title')).toBe(`a${SIGNS}`);
    for (const plain of [".composer", ".bubble", ".row.model", ".state"]) {
      for (const el of document.querySelectorAll(plain)) {
        expect(icons(el), plain).toEqual([]);
      }
    }
    expect(sent(s, "permission.answer")).toEqual([]);
  });
});

describe("U3-39 names and tooltips (IC2, N1)", () => {
  test("each icon is out of the tree and the Tab order, and each lone one keeps its button's name and tooltip", async () => {
    const s = await openC3(
      [...START, DONE, REVIEW],
      "idle",
      {},
      {
        pendingReviewId: "rv1",
      },
    );
    await push(s, [
      note("daemon.configWarning", { unreadable: false, keys: ["model.x"] }),
    ]);
    const all = icons();
    expect(all.length).toBeGreaterThan(8);
    for (const icon of all) {
      expect(icon.getAttribute("aria-hidden")).toBe("true");
      expect(icon.getAttribute("focusable")).toBe("false");
      expect(icon.hasAttribute("tabindex")).toBe(false);
      expect(icon.querySelector("title, desc")).toBeNull();
    }
    const lone = Array.from(document.querySelectorAll("button"))
      .filter((b) => icons(b).length > 0 && text(b) === "")
      .map((b) => [
        faceOf(b),
        b.getAttribute("aria-label"),
        b.getAttribute("title"),
      ]);
    for (const want of [
      ["[settings]", "Settings for beta", "Settings for beta"],
      ["[plus]", "New chat in beta", "New chat in beta"],
      ["[ellipsis]", "More for beta", null],
      [
        "[plus]",
        "Another chat in this folder",
        "New chat in this folder (Ctrl+Shift+N)",
      ],
      ["[x]", "Dismiss", null],
      ["[panel-left]", "Hide sidebar (Ctrl+B)", "Hide sidebar (Ctrl+B)"],
    ]) {
      expect(lone).toContainEqual(want);
    }
    for (const [face, name] of lone) {
      expect(name, face ?? "").toBeTruthy();
    }
    for (const b of document.querySelectorAll("button")) {
      expect(b.getAttribute("aria-label") ?? text(b)).not.toMatch(
        /chevron|\bcheck\b(?! )|ellipsis|panel-left/i,
      );
    }
  });
});

describe("U3-41 the chevron and the tick tell the truth (IC1, N1)", () => {
  const signOf = (b: Element) =>
    must(b.querySelector("svg")).getAttribute("data-icon");
  const truth = () => {
    const folds = Array.from(document.querySelectorAll("[aria-expanded]"));
    const signed = folds.filter((b) => b.querySelector("svg") !== null);
    for (const b of signed) {
      const open = b.getAttribute("aria-expanded") === "true";
      if (signOf(b) !== "ellipsis") {
        expect(signOf(b), text(b)).toBe(
          open ? "chevron-down" : "chevron-right",
        );
      }
    }
    return signed.length;
  };

  test("folds and project groups, open, closed and after a reconnect", async () => {
    const s = await openC3([...START, DONE]);
    const strip = () =>
      must(document.querySelector<HTMLElement>(".task-divider .fold"));
    const head = () =>
      must(
        document.querySelector<HTMLElement>(
          "nav.sidebar button[aria-expanded]:not([aria-haspopup])",
        ),
      );
    expect(truth()).toBeGreaterThan(1);
    expect([signOf(strip()), signOf(head())]).toEqual([
      "chevron-right",
      "chevron-down",
    ]);
    await click(strip());
    await click(head());
    truth();
    expect([signOf(strip()), signOf(head())]).toEqual([
      "chevron-down",
      "chevron-right",
    ]);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    truth();
    expect(signOf(strip())).toBe("chevron-down");
  });

  test("the mode menu ticks the current mode only", async () => {
    await openC3(START);
    await click(must(document.querySelector(".composer button.mode")));
    const items = Array.from(document.querySelectorAll('[role^="menuitem"]'));
    expect(items.length).toBeGreaterThan(1);
    for (const item of items) {
      expect(icons(item).map((i) => i.getAttribute("data-icon"))).toEqual(
        item.getAttribute("aria-checked") === "true" ? ["check"] : [],
      );
    }
    expect(
      items.filter((i) => i.getAttribute("aria-checked") === "true"),
    ).toHaveLength(1);
  });
});

describe("motion (IC3, IC4)", () => {
  let fades: { el: Element; frames: unknown; options: unknown }[] = [];
  let reduced = false;
  let visible: DocumentVisibilityState = "visible";

  beforeEach(() => {
    fades = [];
    reduced = false;
    visible = "visible";
    Object.defineProperty(Element.prototype, "animate", {
      configurable: true,
      writable: true,
      value: function (this: Element, frames: unknown, options: unknown) {
        fades.push({ el: this, frames, options });
        return {};
      },
    });
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query.includes("reduce") && reduced,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }));
    vi.spyOn(document, "visibilityState", "get").mockImplementation(
      () => visible,
    );
  });
  afterEach(() => {
    Reflect.deleteProperty(Element.prototype, "animate");
    vi.unstubAllGlobals();
  });

  // What faded since the last look; each may move opacity alone, over 120 ms.
  const faded = () =>
    fades.splice(0).map(({ el, frames, options }) => {
      expect(options).toMatchObject({ duration: 120 });
      expect((frames as object[]).flatMap((f) => Object.keys(f))).toEqual([
        "opacity",
      ]);
      return el;
    });

  const running = () =>
    openC3([...START, CALL], "running", {}, { pendingAsk: false });
  const setAside = queueChanged("c3", [], [], "queueUnreadable");
  const heldNow = cfgStatus("p2", "changedOutside");
  const ARRIVALS: [string, (s: Setup9) => Promise<unknown>, string][] = [
    ["a permission card", (s) => tell(s, ASK), "[data-ask-live]"],
    ["a gate card", (s) => tell(s, GATE_CARD), "[data-card]"],
    ["a review card", (s) => tell(s, DONE, REVIEW), ".review-card"],
    ["a note in the chat", (s) => tell(s, NOTE), ".row"],
    ["messages set aside", (s) => push(s, [setAside]), ".notice"],
    ["the held line", (s) => push(s, [heldNow]), ".held-line"],
  ];

  test.each(ARRIVALS)("U3-42 %s fades in once", async (_, arrive, what) => {
    const s = await running();
    fades = [];
    await arrive(s);
    const now = faded();
    expect(now).toHaveLength(1);
    expect(
      must(now[0]).matches(what) || must(now[0]).querySelector(what) !== null,
    ).toBe(true);
    await tell(s, {
      type: "retrying",
      attempt: 1,
      waitSeconds: 1,
      reason: "rateLimited",
    });
    expect(faded()).toEqual([]);
  });

  test.each(ARRIVALS)(
    "U3-43 %s: another chat and back, and a reconnect, fade nothing",
    async (_, arrive) => {
      const s = await running();
      await arrive(s);
      faded();
      await openChat(s, "c1");
      await openChat(s, "c3");
      expect(faded()).toEqual([]);
      await push(s, [conn("reconnecting")]);
      await push(s, [UP]);
      await settle();
      expect(faded()).toEqual([]);
    },
  );

  test.each(ARRIVALS)(
    "U3-49 %s: none under reduced motion",
    async (_, arrive) => {
      const s = await running();
      fades = [];
      reduced = true;
      await arrive(s);
      expect(fades).toEqual([]);
    },
  );

  test.each(ARRIVALS)(
    "U3-50 %s that comes while the window is hidden never fades",
    async (_, arrive, what) => {
      const s = await running();
      fades = [];
      visible = "hidden";
      await arrive(s);
      expect(document.querySelector(what)).not.toBeNull();
      visible = "visible";
      act(() => {
        document.dispatchEvent(new Event("visibilitychange"));
      });
      await settle();
      expect(fades).toEqual([]);
    },
  );

  test("U3-42 a menu and a fold's content fade on opening, and nothing on closing", async () => {
    await openC3([...START, DONE]);
    fades = [];
    const strip = must(
      document.querySelector<HTMLElement>(".task-divider .fold"),
    );
    await click(strip);
    const content = faded();
    expect(content).toHaveLength(1);
    expect(must(content[0]).querySelector(".gate-detail")).not.toBeNull();
    expect(must(content[0]).contains(strip)).toBe(false);
    await click(strip);
    expect(faded()).toEqual([]);
    for (const opener of [
      must(document.querySelector<HTMLElement>(".composer button.mode")),
      button(document.body, "More for beta"),
    ]) {
      await click(opener);
      expect(faded().map((el) => el.getAttribute("role"))).toEqual(["menu"]);
      await key("Escape");
      expect(document.querySelector('[role="menu"]')).toBeNull();
      expect(faded()).toEqual([]);
    }
  });

  test("U3-47 opening a chat with a card and notes, and streaming an answer, move nothing", async () => {
    const s = await openC3(
      [...START, NOTE, CALL, ASK],
      "running",
      {},
      {
        pendingAsk: true,
      },
    );
    expect(faded()).toEqual([]);
    const part = (t: string): ChatEvent => ({
      type: "textDelta",
      messageId: "m9",
      partIndex: 0,
      text: t,
    });
    await tell(s, { type: "messageStarted", messageId: "m9", role: "model" });
    for (let i = 0; i < 20; i += 1) {
      await tell(s, part(`piece ${String(i)} `));
    }
    expect(faded()).toEqual([]);
  });

  test("U3-43 a card that came while the window had fallen behind doesn't fade", async () => {
    const s = await running();
    fades = [];
    const seq = lastSeq(s) + 1;
    s.fr.on("chat.subscribe", () => ({ lastSeq: seq }));
    await push(s, [
      note("chat.subscriptionEnded", { chatId: "c3", reason: "slow" }),
    ]);
    await push(s, [note("chat.event", { chatId: "c3", seq, event: ASK })]);
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    expect(faded()).toEqual([]);
  });

  test("U3-43 scrolled out of the drawn rows and back, a card fades no second time", async () => {
    mockLayout(40, 200);
    const many = Array.from({ length: 60 }, (_, i): ChatEvent => ({
      ...NOTE,
      text: `Note ${String(i)}`,
    }));
    const s = await openC3([...START, ...many, CALL], "running");
    const rows = must(document.querySelector<HTMLElement>(".rows"));
    const to = async (top: number) => {
      act(() => {
        rows.scrollTop = top;
        fireEvent.scroll(rows);
      });
      await settle();
    };
    await to(100_000);
    fades = [];
    await tell(s, ASK);
    await to(100_000);
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    expect(faded()).toHaveLength(1);
    await new Promise((done) => setTimeout(done, 150));
    await to(0);
    expect(document.querySelector("[data-ask-live]")).toBeNull();
    await to(100_000);
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    expect(faded()).toEqual([]);
  });

  test("U3-44 a card for another chat fades neither now nor when that chat opens", async () => {
    const s = await open9({ chats: [o9Info("c1"), o9Info("c3")], open: "c1" });
    fades = [];
    await push(s, [
      note("chat.stateChanged", {
        chatId: "c3",
        state: "running",
        lastSeq: 1,
        pendingAsk: true,
      }),
    ]);
    await openChat(s, "c3");
    expect(faded()).toEqual([]);
  });

  test("U3-46 y straight after the card arrives, with no timer run, allows once", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "setInterval"] });
    try {
      const s = await running();
      vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
        function (this: Element) {
          return this.classList.contains("rows")
            ? new DOMRect(0, 0, 800, 600)
            : new DOMRect(0, 100, 800, 100);
        },
      );
      await tell(s, ASK);
      act(() => {
        (document.activeElement as HTMLElement | null)?.blur();
      });
      await key("y", document.body);
      expect(sent(s, "permission.answer").map((p) => p.answer)).toEqual([
        "allowOnce",
      ]);
    } finally {
      vi.useRealTimers();
    }
  });
});
