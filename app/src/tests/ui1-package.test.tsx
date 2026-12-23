// @vitest-environment jsdom
// UI-1's must nots over every new press: N1 answers no card, N5 loses nothing, N6 stores nothing, N3 escapes (ui1-app-fixes-tests.md U1-72 to U1-74, U1-76).
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { appTimerCount, composer, note, push, settle, type } from "./harness";
import { modeItems, must } from "./a4-fixtures";
import {
  ASKED,
  COPY,
  HB,
  HS,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  START,
  type Setup9,
  asking,
  button,
  buttons,
  byUser,
  cfgStatus,
  change,
  chatPane,
  chatRow,
  click,
  drafted,
  field,
  fill,
  finishedG,
  group,
  held,
  next,
  o1Info,
  o9Info,
  open9,
  openC3,
  openPage,
  page,
  paneLine,
  plainText,
  sent,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);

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
const CARDS: ChatEvent[] = [
  {
    type: "reviewCard",
    cardId: "rv1",
    taskIds: ["t0"],
    headCommit: "c".repeat(40),
    mode: "ask",
    level: "approve",
    reasons: [],
    tasks: [{ taskId: "t0", level: "approve" }],
    sections: [],
  },
  {
    type: "gateCard",
    taskId: "t1",
    cardId: "g1",
    failedRuns: 2,
    allowance: 2,
  },
  ASK,
];

function says(id: string, markdown: string): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: id, role: "model" },
    { type: "textDelta", messageId: id, partIndex: 0, text: markdown },
    { type: "partEnd", messageId: id, partIndex: 0 },
    { type: "messageEnded", messageId: id, finishReason: "STOP" },
  ];
}

// c3: a finished answer with a code block, then a new task with all three cards waiting.
const STORED: ChatEvent[] = [
  { ...ASKED, messageId: "u0" } as ChatEvent,
  { type: "taskState", taskId: "t0", state: "running" },
  ...says("m0", "Run this:\n\n```\nnpm ci\n```"),
  finishedG({ taskId: "t0" }),
  ...START,
  ...CARDS,
];
const DRAFTED: ChatEvent[] = [...drafted(), ASK];

let cardsAt = { top: -300, bottom: -100 };

beforeEach(() => {
  cardsAt = { top: -300, bottom: -100 };
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const r = this.classList.contains("rows")
        ? { top: 0, bottom: 600 }
        : this.hasAttribute("data-card")
          ? cardsAt
          : { top: 0, bottom: 0 };
      return new DOMRect(0, r.top, 800, r.bottom - r.top);
    },
  );
  Element.prototype.scrollTo = function (this: Element) {
    cardsAt = { top: 100, bottom: 300 };
    fireEvent.scroll(this);
  };
  Element.prototype.scrollIntoView = () => undefined;
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: () => Promise.resolve() },
  });
});

afterEach(() => {
  vi.restoreAllMocks();
});

// Every view this package adds a press to: c3 with its cards, c1 and c2, beta held, and alpha's draft in o1.
async function everything(open: string | null = "c3"): Promise<Setup9> {
  const n = STORED.length;
  const waits = { state: "running" as const, pendingAsk: true };
  const s = await open9({
    chats: [
      o9Info("c1"),
      o9Info("c2", { ...waits, lastSeq: START.length + 1 }),
      o9Info("c3", { ...waits, openTask: true, lastSeq: n }),
      o1Info({ ...waits, lastSeq: DRAFTED.length }),
    ],
    stored: { c2: [...START, ASK], c3: STORED, o1: DRAFTED },
    open,
    configure: (fr, srv) => {
      fr.on("chat.create", () => {
        fr.chats = [...fr.chats, { ...o9Info("c1"), chatId: "n1" }];
        return { chatId: "n1", projectId: "p1" };
      });
      srv.configs.p2 = {
        ...must(srv.configs.p2),
        status: status("p2", "changedOutside", { hash: HB }),
      };
    },
  });
  await push(s, [cfgStatus("p2", "changedOutside", { hash: HB })]);
  return s;
}

async function outOfView(): Promise<void> {
  cardsAt = { top: -300, bottom: -100 };
  act(() => {
    fireEvent.scroll(must(chatPane().querySelector(".rows")));
  });
  await settle();
}

const labelled = (words: string) =>
  must(
    Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => (b.getAttribute("aria-label") ?? text(b)) === words,
    ),
  );

// c3 with its cards scrolled out of view.
const toC3 = async () => {
  await click(chatRow("c3"));
  await outOfView();
};
const toForm = async () => {
  await click(chatRow("o1"));
  await click(button(chatPane(), COPY.B5));
};
const edited = async () => {
  const box = must(
    group(COPY.S7[0]).querySelector<HTMLInputElement>(
      ".draft-item input[type=checkbox]",
    ),
  );
  if (!box.checked) {
    await click(box);
  }
};
const toSettings = async () => {
  await openPage("beta");
};
const openMode = async () => {
  await toC3();
  await click(must(document.querySelector(".composer button.mode")));
};

type Press = [string, () => Promise<void>, () => Element];

const PRESSES: Press[] = [
  [
    "the waiting line",
    toC3,
    () => labelled("svapna is waiting for your permission. Show it"),
  ],
  [
    "the hidden sidebar's count",
    async () => {
      await toC3();
      await click(labelled("Hide sidebar (Ctrl+B)"));
    },
    () => labelled("2 chats waiting on you"),
  ],
  ["the sidebar button", toC3, () => labelled("Hide sidebar (Ctrl+B)")],
  ["Open settings", toC3, () => button(must(paneLine()), COPY.H10)],
  ["Back", toSettings, () => button(page(), COPY.SP1)],
  ...[COPY.S3, COPY.S4, COPY.S5, COPY.S6].map((name): Press => [
    `the link ${name}`,
    toSettings,
    () =>
      must(
        Array.from(page().querySelectorAll('header [role="link"]')).find(
          (l) => text(l) === name,
        ),
      ),
  ]),
  ["Tick all", toForm, () => button(group(COPY.S13[0]), COPY.DF1)],
  [
    "a code block's Copy",
    toC3,
    () => {
      const pre = must(chatPane().querySelector(".md pre"));
      return must(buttons(must(pre.parentElement), "Copy")[0]);
    },
  ],
  [
    "an answer's Copy",
    toC3,
    () =>
      must(buttons(chatPane(), "Copy").find((b) => b.closest(".md") === null)),
  ],
  [
    "the mode button",
    toC3,
    () => must(document.querySelector(".composer button.mode")),
  ],
  ...["Ask", "Accept edits", "Auto"].map((name): Press => [
    `the mode ${name}`,
    openMode,
    () => must(modeItems().find((i) => i.textContent.startsWith(`${name}:`))),
  ]),
  [
    "Keep editing",
    async () => {
      await toForm();
      await edited();
      await click(button(page(), COPY.F9[1]));
    },
    () => button(must(asking()), COPY.DF6),
  ],
  [
    "Leave",
    async () => {
      await toForm();
      await edited();
      await click(button(page(), COPY.F9[1]));
    },
    () => button(must(asking()), COPY.DF5),
  ],
];

const ANSWERS = [
  "permission.answer",
  "gate.answer",
  "review.answer",
  "projectConfig.acknowledge",
  "rules.acknowledge",
] as const;

function answersNothing(s: Setup9): void {
  for (const m of ANSWERS) {
    expect(sent(s, m), m).toEqual([]);
  }
}

// A key on whatever has focus: a button is clicked by it unless the key is prevented.
async function keyOnce(k: string): Promise<void> {
  await byUser(() => {
    const el = document.activeElement ?? document.body;
    const go = fireEvent.keyDown(el, { key: k });
    fireEvent.keyUp(el, { key: k });
    if (go && el instanceof HTMLButtonElement && !el.disabled) {
      fireEvent.click(el, { detail: 0 });
    }
  });
}

const HOW: [string, (el: HTMLElement) => Promise<void>][] = [
  [
    "a double click",
    async (el) => {
      await byUser(() => {
        fireEvent.click(el, { detail: 1 });
      });
      if (el.isConnected) {
        await byUser(() => {
          fireEvent.click(el, { detail: 2 });
        });
      }
    },
  ],
  ...["Enter", " "].map((k): (typeof HOW)[number] => [
    k === " " ? "Space twice" : "Enter twice",
    async (el) => {
      act(() => {
        el.focus();
      });
      await keyOnce(k);
      await keyOnce(k);
    },
  ]),
];

describe("U1-72 no new press answers a card (N1)", () => {
  test("the chat has all three cards", async () => {
    await everything();
    expect(chatPane().querySelectorAll("[data-card]")).toHaveLength(3);
  });

  test.each(PRESSES)("%s", async (_, go, control) => {
    for (const [how, act9] of HOW) {
      const s = await everything();
      await go();
      await act9(control() as HTMLElement);
      expect(
        ANSWERS.filter((m) => sent(s, m).length > 0),
        how,
      ).toEqual([]);
      answersNothing(s);
      next();
    }
  });

  test("New chat on the start screen", async () => {
    for (const [, act9] of HOW) {
      const s = await everything(null);
      await act9(
        button(must(document.querySelector(".main")), "New chat Ctrl+N"),
      );
      expect(s.fr.commands("pick_folder").length).toBeGreaterThan(0);
      answersNothing(s);
      next();
    }
  });
});

describe("U1-73 nothing is lost by the other presses (N5, SP3)", () => {
  // Text in c3's composer, an unsaved edit on alpha's page, and a tick and words on alpha's draft form.
  async function filled(): Promise<Setup9> {
    const s = await everything();
    type(composer(), "half a thought");
    await openPage("alpha");
    await fill(field(COPY.S10), "unsaved words");
    await toForm();
    await edited();
    await fill(field(COPY.S10), "form words");
    return s;
  }

  async function allThere(s: Setup9): Promise<void> {
    if (document.querySelector("nav.sidebar") === null) {
      await click(labelled("Show sidebar (Ctrl+B)"));
    }
    const menu = document.querySelector('[role="menu"]');
    if (menu !== null) {
      fireEvent.keyDown(menu, { key: "Escape" });
      await settle();
    }
    await toC3();
    expect(composer().value).toBe("half a thought");
    await openPage("alpha");
    expect(field(COPY.S10).value).toBe("unsaved words");
    await toForm();
    expect(asking()).toBeNull();
    expect(field(COPY.S10).value).toBe("form words");
    expect(
      must(
        group(COPY.S7[0]).querySelector<HTMLInputElement>(
          ".draft-item input[type=checkbox]",
        ),
      ).checked,
    ).toBe(true);
    expect(sent(s, "projectConfig.set")).toEqual([]);
  }

  test.each(PRESSES.filter(([name]) => name !== "Leave"))(
    "%s",
    async (_, go, control) => {
      const s = await filled();
      await go();
      await click(control());
      await allThere(s);
    },
  );

  test("New chat on the start screen", async () => {
    const s = await filled();
    await click(chatRow("c1"));
    await openPage("beta");
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    await click(button(page(), COPY.SP1));
    await click(
      button(must(document.querySelector(".main")), "New chat Ctrl+N"),
    );
    expect(sent(s, "chat.create")).toHaveLength(1);
    await allThere(s);
  });
});

// The app's timers once the list's scroll-end timer is over; the scrollTo above fires a scroll.
async function timers(): Promise<number> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(1000);
  });
  return appTimerCount();
}

describe("U1-74 no new reach (N6)", () => {
  test("no source file uses the browser's storage", () => {
    const sources = import.meta.glob<string>(
      ["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"],
      { query: "?raw", import: "default", eager: true },
    );
    expect(Object.keys(sources).length).toBeGreaterThan(20);
    for (const [file, code] of Object.entries(sources)) {
      expect(code, file).not.toMatch(
        /localStorage|sessionStorage|indexedDB|document\.cookie|caches\.open/,
      );
    }
  });

  test("the mode menu, the waiting line and the held line add no timer", async () => {
    vi.useFakeTimers();
    await openC3([...START, ASK], "running", {}, { pendingAsk: true });
    cardsAt = { top: 100, bottom: 300 };
    fireEvent.scroll(must(document.querySelector(".rows")));
    const plain = await timers();
    next();
    const s = await openC3(
      [...START, ASK],
      "running",
      {},
      { pendingAsk: true },
    );
    await push(s, [cfgStatus("p2", "changedOutside")]);
    expect(paneLine()).not.toBeNull();
    await outOfView();
    labelled("svapna is waiting for your permission. Show it");
    await click(must(document.querySelector(".composer button.mode")));
    expect(modeItems()).toHaveLength(3);
    expect(await timers()).toBe(plain);
    expect(modeItems()).toHaveLength(3);
  });

  test("the draft form adds no timer", async () => {
    vi.useFakeTimers();
    await open9({ open: "c3" });
    const idle = await timers();
    next();
    await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
      open: "o1",
    });
    await click(button(chatPane(), COPY.B5));
    expect(await timers()).toBe(idle);
  });
});

describe("U1-76 escaping in the new places (N3)", () => {
  test("HTML in an answer's heading or code block makes no element", async () => {
    const html =
      '<script>window.__u76=1</script><img src=x onerror="window.__u76=2">';
    const s = await openC3([
      ASKED,
      ...says("m1", `# Title ${html}\n\n\`\`\`html\n${html}\n\`\`\``),
    ]);
    const md = must(chatPane().querySelector(".md"));
    expect(md.querySelector("script, img")).toBeNull();
    expect(text(md.querySelector("pre"))).toBe(html);
    expect(must(md.querySelector("h1, h2, h3, h4, h5, h6"))).toBeTruthy();
    expect((window as unknown as { __u76?: number }).__u76).toBeUndefined();
    expect(s.fr.commands("open_url")).toEqual([]);
  });

  test("a hostile folder and change list open nothing on a click", async () => {
    const folder = `C:\\work\\${HS_NAME}`;
    const s = await open9({
      chats: [o9Info("c1", { folder, projectPath: folder })],
    });
    const o = {
      hash: HB,
      changes: [
        change({ check: HS, attribute: "command", before: HS, after: HS }),
        change({ field: "criteria", before: HS, after: HS }),
      ],
    };
    s.srv.configs.p1 = {
      ...must(s.srv.configs.p1),
      status: status("p1", "changedOutside", o),
    };
    await push(s, [cfgStatus("p1", "changedOutside", o)]);
    expect(text(chatPane())).toContain(
      `It works in its own copy of ${HS_NAME_SHOWN}.`,
    );
    const path = must(
      document.querySelector<HTMLElement>(".chat-header .chat-path"),
    );
    expect(path.title).toContain(HS_NAME_SHOWN);
    for (const el of chatPane().querySelectorAll("p, code, .chat-path")) {
      await click(el);
    }
    await openPage(HS_NAME_SHOWN);
    const card = must(held());
    expect(text(card)).toContain(HS_SHOWN);
    plainText(card);
    for (const el of card.querySelectorAll("li, code, p")) {
      await click(el);
    }
    expect(s.fr.commands("open_url")).toEqual([]);
  });
});
