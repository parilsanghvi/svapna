// @vitest-environment jsdom
// UI-3 step 2, cards and notices (ui3-shared-parts-tests.md U3-09, U3-16, U3-21, U3-25, U3-28 to U3-30, U3-32 to U3-34).
import { act, cleanup, fireEvent } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { must } from "./a4-fixtures";
import {
  HELLO,
  composer,
  conn,
  mockLayout,
  note,
  openChat,
  openFolds,
  push,
  queueChanged,
  rpcError,
  settle,
  type as typeIn,
} from "./harness";
import {
  CFG_A,
  COPY,
  HB,
  HC,
  HS,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  LC_F,
  LT_P,
  type Opts,
  RL,
  START,
  type Setup9,
  UP,
  asking,
  button,
  buttons,
  byUser,
  cfgStatus,
  change,
  chatPane,
  checked,
  click,
  drafted,
  field,
  fill,
  finishedG,
  gateOf,
  group,
  held,
  key,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openC3,
  openPage,
  page,
  pages,
  readRepo,
  retries,
  save,
  sent,
  status,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting", "pick_folder", "open_url"]);

const CALL: ChatEvent = {
  type: "toolCall",
  messageId: "m1",
  partIndex: 0,
  callId: "k1",
  name: "run_shell",
  args: { command: "git push" },
};
const RESULT: ChatEvent = {
  type: "toolResult",
  callId: "k1",
  name: "run_shell",
  outcome: "ok",
  display: "ran git push",
};
const ASK: ChatEvent = {
  type: "permissionAsked",
  askId: "a1",
  callId: "k1",
  tool: "run_shell",
  summary: "git push",
  reasons: ["defaultAsk"],
  alwaysAllow: "run git push",
  offers: ["allowOnce", "allowForTask", "alwaysAllow", "deny"],
  description: null,
};
const DONE = finishedG({
  commit: "abcdef1234567",
  gate: gateOf({ failedRuns: 1, last: "failed", layers: [LT_P, LC_F] }),
});
const REVIEW: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t1"],
  headCommit: "c".repeat(40),
  mode: "auto",
  level: "approve",
  reasons: [
    { row: "criticalPath", level: "approve", paths: ["src/a.ts"], omitted: 0 },
  ],
  tasks: [{ taskId: "t1", level: "approve", summary: HS, agentReview: null }],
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
const reviewed = (o: Opts = {}) =>
  openC3([...START, DONE, REVIEW], "idle", o, { pendingReviewId: "rv1" });

const live = () => document.querySelector<HTMLElement>("[data-ask-live]");
const asked = async (o: Opts = {}) => {
  const s = await openC3([...START, CALL, ASK], "running", o, {
    pendingAsk: true,
  });
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const box = this.classList.contains("rows")
        ? { top: 0, bottom: 600 }
        : { top: 100, bottom: 200 };
      return new DOMRect(0, box.top, 800, box.bottom - box.top);
    },
  );
  return s;
};

// Enter or Space on whatever has focus, as the browser does it: a held key's repeats click nothing for Space, and Enter's do.
async function pressed(k: "Enter" | " "): Promise<void> {
  await byUser(() => {
    const el = document.activeElement ?? document.body;
    const go = fireEvent.keyDown(el, { key: k });
    fireEvent.keyUp(el, { key: k });
    if (go && el instanceof HTMLButtonElement && !el.disabled) {
      fireEvent.click(el, { detail: 0 });
    }
  });
}

const focus = (el: HTMLElement) => {
  act(() => {
    el.focus();
  });
};

describe("U3-09 the kinds on cards (SP1, N2)", () => {
  const kindOf = (b: Element) =>
    ["primary", "ghost", "danger", "accent", "link"].filter((k) =>
      b.classList.contains(k),
    );

  test("setup card and start screen", async () => {
    await open9({ chats: [o9Info("c1")], open: "c1" });
    const card = must(document.querySelector(".setup-card"));
    expect(kindOf(button(card, COPY.C3[0]))).toEqual(["primary"]);
    expect(kindOf(button(card, COPY.C3[1]))).toEqual(["ghost"]);
    cleanup();
    await open9({ open: null });
    expect(
      kindOf(button(must(document.querySelector(".main")), "New chat Ctrl+N")),
    ).toEqual(["primary"]);
  });

  test("Review the draft", async () => {
    await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
      open: "o1",
    });
    const all = buttons(document.body, COPY.B5);
    expect(all.length).toBeGreaterThan(0);
  });

  test("review card, and Discard", async () => {
    await reviewed();
    const card = must(document.querySelector(".review-card"));
    expect(kindOf(button(card, COPY.V10[0]))).toEqual(["primary"]);
    expect(kindOf(button(card, COPY.V10[1]))).toEqual(["ghost"]);
    cleanup();
    await openC3(START);
    await click(button(chatPane(), "Discard"));
    const q = must(asking());
    expect(buttons(q, "Discard").map(kindOf)).toEqual([["danger"]]);
    expect(buttons(q, "Cancel").map(kindOf)).toEqual([["ghost"]]);
  });

  test("the accent is on Allow once, and gone with the card", async () => {
    const s = await asked();
    const accents = () => Array.from(document.querySelectorAll(".accent"));
    expect(accents().map(text)).toEqual(["Allow once Y"]);
    expect(must(live()).contains(must(accents()[0]))).toBe(true);
    await tell(s, {
      type: "permissionAnswered",
      askId: "a1",
      answer: "allowOnce",
    });
    expect(live()).toBeNull();
    expect(accents()).toEqual([]);
    for (const b of document.querySelectorAll("button")) {
      expect(b.type).toBe("button");
    }
  });
});

describe("U3-21 a problem says so in words (SP2)", () => {
  test("the unreadable card starts by saying svapna can't read the settings", async () => {
    const s = await open9();
    s.srv.configs.p2 = {
      status: must(
        (
          cfgStatus("p2", "unreadable", {
            problem: { kind: "syntax" },
          }) as unknown as { params: never }
        ).params,
      ),
      config: null,
    };
    await push(s, [
      cfgStatus("p2", "unreadable", { problem: { kind: "syntax" } }),
    ]);
    await openPage("beta");
    const card = must(held());
    expect(card.classList.contains("problem")).toBe(true);
    expect(text(card)).toMatch(/^svapna can't read /);
  });
});

describe("U3-25 Fold (SP1, N1)", () => {
  const strip = () =>
    must(
      document.querySelector<HTMLButtonElement>(
        ".task-divider .task-meta button[aria-expanded]",
      ),
    );
  const toolLine = () =>
    must(document.querySelector<HTMLButtonElement>(".row.tool .fold"));
  const file = () =>
    must(
      Array.from(
        document.querySelectorAll<HTMLButtonElement>(".review-card .fold"),
      ).find((b) => text(b).includes("src/a.ts")),
    );

  test.each<[string, () => Promise<Setup9>, () => HTMLButtonElement]>([
    [
      "a tool line",
      async () => {
        const s = await openC3([...START, CALL, RESULT, DONE]);
        await openFolds();
        return s;
      },
      toolLine,
    ],
    ["a check strip", () => openC3([...START, DONE]), strip],
    [
      "a review file",
      async () => {
        const s = await reviewed();
        await click(
          must(
            document.querySelector(
              '.review-card .review-section button[aria-expanded="false"]',
            ),
          ),
        );
        return s;
      },
      file,
    ],
  ])("%s", async (_, open, line) => {
    await open();
    const is = () => line().getAttribute("aria-expanded");
    focus(line());
    const start = is();
    const other = start === "true" ? "false" : "true";
    await click(line());
    expect(is()).toBe(other);
    await pressed("Enter");
    expect(is()).toBe(start);
    await pressed(" ");
    expect(is()).toBe(other);
    expect(document.activeElement).toBe(line());
    expect(line().querySelectorAll("button")).toHaveLength(0);
  });

  test("an open line in an open group stays open as more calls come", async () => {
    const s = await openC3([...START, CALL, RESULT], "running");
    await openFolds();
    await click(toolLine());
    expect(toolLine().getAttribute("aria-expanded")).toBe("true");
    await tell(
      s,
      { ...CALL, callId: "k2", partIndex: 1 },
      { ...RESULT, callId: "k2" },
    );
    expect(toolLine().getAttribute("aria-expanded")).toBe("true");
  });

  test("scrolled out of the drawn rows and back, it is closed, as at base", async () => {
    mockLayout(40, 200);
    const many = Array.from({ length: 60 }, (_, i): ChatEvent => ({
      type: "harnessNote",
      taskId: "t1",
      kind: "gateRetry",
      text: `Note ${String(i)}`,
    }));
    await openC3([...START, DONE, ...many]);
    const rows = must(document.querySelector<HTMLElement>(".rows"));
    const to = async (top: number) => {
      act(() => {
        rows.scrollTop = top;
        fireEvent.scroll(rows);
      });
      await settle();
    };
    await to(0);
    await click(strip());
    expect(strip().getAttribute("aria-expanded")).toBe("true");
    await to(2400);
    expect(document.querySelector(".task-divider")).toBeNull();
    await to(0);
    expect(strip().getAttribute("aria-expanded")).toBe("false");
  });
});

interface Shown {
  kind: "quiet" | "needs" | "problem";
  show: (s: Setup9) => Promise<unknown>;
  words: string;
  dismiss: boolean;
  buttons: string[];
  heard: number;
}

const deleteC2 =
  (answer: unknown) =>
  async (s: Setup9): Promise<void> => {
    s.fr.on("chat.delete", () => answer);
    act(() => {
      s.store.askDelete("c2");
    });
    await settle();
    await click(
      button(must(document.querySelector('[role="dialog"]')), "Delete"),
    );
  };

const rules = (state: string, n: number) =>
  note("rules.status", {
    projectId: "p1",
    state,
    hash: HC,
    file: "C:\\tmp\\home\\projects\\p1.rules.toml",
    changes: Array.from({ length: n }, (_, i) => ({
      change: "added",
      ruleId: `n${String(i)}`,
      rule: `allow tool-${String(i)}`,
    })),
    ignoredRuleIds: [],
  });

const NOTICES: Record<string, Shown> = {
  "rules changed outside": {
    kind: "needs",
    show: (s) => push(s, [rules("changedOutside", 2)]),
    words: "were changed outside svapna",
    dismiss: false,
    buttons: ["Acknowledge"],
    heard: 0,
  },
  "rules unreadable": {
    kind: "problem",
    show: (s) => push(s, [rules("unreadable", 0)]),
    words: "p1.rules.toml",
    dismiss: false,
    buttons: [],
    heard: 0,
  },
  "config warning": {
    kind: "quiet",
    show: (s) =>
      push(s, [
        note("daemon.configWarning", { unreadable: false, keys: ["model.x"] }),
      ]),
    words: "model.x",
    dismiss: true,
    buttons: [],
    heard: 0,
  },
  "kept private copy": {
    kind: "quiet",
    show: deleteC2({
      cloneDeleted: false,
      keptPath: "C:\\tmp\\w\\c2",
      keptReason: "unbroughtWork",
    }),
    words: "C:\\tmp\\w\\c2",
    dismiss: true,
    buttons: ["Copy"],
    heard: 0,
  },
  "a delete that finishes later": {
    kind: "quiet",
    show: deleteC2({ cloneDeleted: false }),
    words: "next time it starts",
    dismiss: true,
    buttons: [],
    heard: 0,
  },
  "an older daemon": {
    kind: "quiet",
    show: (s) =>
      push(s, [
        conn("connected", { daemon: HELLO, notice: "olderDaemonBusy" }),
      ]),
    words: "An older svapna daemon",
    dismiss: true,
    buttons: [],
    heard: 0,
  },
  "messages set aside": {
    kind: "quiet",
    show: (s) => push(s, [queueChanged("c1", [], [], "queueUnreadable")]),
    words: "were set aside",
    dismiss: true,
    buttons: [],
    heard: 0,
  },
  "the held line, changed": {
    kind: "needs",
    show: (s) => push(s, [cfgStatus("p2", "changedOutside")]),
    words: "beta",
    dismiss: false,
    buttons: [COPY.H10],
    heard: 0,
  },
  "the held line, unreadable": {
    kind: "problem",
    show: (s) =>
      push(s, [cfgStatus("p2", "unreadable", { problem: { kind: "syntax" } })]),
    words: "beta",
    dismiss: false,
    buttons: [COPY.H10],
    heard: 0,
  },
  "the reconnect line": {
    kind: "quiet",
    show: (s) => push(s, [conn("reconnecting")]),
    words: "Reconnecting…",
    dismiss: false,
    buttons: [],
    heard: 0,
  },
  "a refused request": {
    kind: "problem",
    show: async (s) => {
      s.fr.on("chat.create", () => {
        throw rpcError(-32602, "folderNotFound");
      });
      await click(button(document.body, "New chat Ctrl+N"));
    },
    words: "",
    dismiss: true,
    buttons: [],
    heard: 1,
  },
};
const CASES = Object.entries(NOTICES);

const lines = () =>
  Array.from(document.querySelectorAll<HTMLElement>(".notice"));

async function shown(name: string): Promise<{ s: Setup9; el: HTMLElement }> {
  const n = must(NOTICES[name]);
  const s = await open9();
  expect(lines()).toEqual([]);
  await n.show(s);
  const all = lines();
  expect(all).toHaveLength(1);
  return { s, el: must(all[0]) };
}

describe("U3-28 a notice's kind (SP1, N1)", () => {
  test.each(CASES)("%s", async (name, n) => {
    const { el } = await shown(name);
    expect(
      ["quiet", "needs", "problem"].filter((k) => el.classList.contains(k)),
    ).toEqual([n.kind]);
    expect(text(el)).toContain(n.words);
    const dismiss = Array.from(
      el.querySelectorAll('button[aria-label="Dismiss"]'),
    );
    expect(dismiss).toHaveLength(n.dismiss ? 1 : 0);
    const rest = Array.from(el.querySelectorAll("button")).filter(
      (b) => !dismiss.includes(b),
    );
    expect(rest.map(text)).toEqual(n.buttons);
    expect(
      el.closest('[role="status"], [role="alert"], [aria-live]'),
    ).toBeNull();
    expect(
      el.querySelector('[role="status"], [role="alert"], [aria-live]'),
    ).toBeNull();
    if (n.dismiss) {
      await click(must(dismiss[0]));
      expect(lines()).toEqual([]);
    }
  });
});

describe("U3-29 a notice is heard as often as at base (SP1, N1, P2.6 U6)", () => {
  test.each(CASES)("%s", async (name, n) => {
    const s = await open9();
    const regions = Array.from(document.querySelectorAll("[aria-live]"));
    expect(regions).toHaveLength(2);
    const said: string[] = [];
    const seen = new MutationObserver((records) => {
      for (const r of records) {
        said.push(r.target.textContent ?? "");
      }
    });
    for (const r of regions) {
      seen.observe(r, { childList: true, characterData: true, subtree: true });
    }
    await n.show(s);
    const words = text(
      must(lines()[0]).querySelector(".notice-text") ?? must(lines()[0]),
    );
    const about = () =>
      said.filter((t) => t !== "" && words.includes(t.trim()));
    expect(about()).toHaveLength(n.heard);
    await openChat(s, "c3");
    await openChat(s, "c1");
    if (name !== "the reconnect line") {
      await push(s, [conn("reconnecting")]);
    }
    await push(s, [UP]);
    await settle();
    expect(about()).toHaveLength(n.heard);
    seen.disconnect();
  });
});

describe("U3-30 focus when a notice goes (N1)", () => {
  const onSomethingShown = () => {
    const el = document.activeElement;
    expect(el).not.toBeNull();
    expect(el?.isConnected).toBe(true);
    expect(el?.closest("[hidden], [inert], .notice")).toBeNull();
  };

  test.each(CASES.filter(([, n]) => n.dismiss))(
    "%s, dismissed",
    async (name) => {
      const { el } = await shown(name);
      typeIn(composer(), "half a thought");
      const dismiss = must(
        el.querySelector<HTMLElement>('button[aria-label="Dismiss"]'),
      );
      focus(dismiss);
      await pressed("Enter");
      expect(lines()).toEqual([]);
      onSomethingShown();
      expect(composer().value).toBe("half a thought");
    },
  );

  test("the held line, once the settings are fine", async () => {
    const { s, el } = await shown("the held line, changed");
    typeIn(composer(), "half a thought");
    focus(button(el, COPY.H10));
    await push(s, [cfgStatus("p2", "ok", { hash: HB })]);
    expect(lines()).toEqual([]);
    onSomethingShown();
    expect(composer().value).toBe("half a thought");
  });

  test("the rules line, once acknowledged", async () => {
    const { s, el } = await shown("rules changed outside");
    typeIn(composer(), "half a thought");
    focus(button(el, "Acknowledge"));
    await pressed("Enter");
    expect(sent(s, "rules.acknowledge")).toEqual([
      { projectId: "p1", hash: HC },
    ]);
    await push(s, [rules("ok", 0)]);
    expect(lines()).toEqual([]);
    onSomethingShown();
    expect(composer().value).toBe("half a thought");
  });
});

describe("U3-32 confirmations inside the page (SP1, SP2, P2.6 T4, N1)", () => {
  type Ask = [
    string,
    () => Promise<{ s: Setup9; opener: () => HTMLElement }>,
    string,
    string,
    boolean,
  ];
  const onForm = async (chats = [o9Info("c1"), o9Info("c3"), o1Info()]) => {
    const s = await open9({ chats, stored: { o1: drafted() }, open: "o1" });
    await click(button(chatPane(), COPY.B5));
    await click(must(page().querySelector('.entry input[type="checkbox"]')));
    return s;
  };
  const ASKS: Ask[] = [
    [
      "Discard",
      async () => {
        const s = await openC3(START);
        return { s, opener: () => button(chatPane(), "Discard") };
      },
      "Cancel",
      "Discard",
      true,
    ],
    [
      "a rule's Remove",
      async () => {
        const s = await open9({
          configure: (_, srv) => {
            srv.rules.p1 = RL;
          },
        });
        await openPage("alpha");
        return {
          s,
          opener: () => button(must(page().querySelector("table")), COPY.R5, 0),
        };
      },
      COPY.R8[1],
      COPY.R8[0],
      true,
    ],
    [
      "Skip on the draft form",
      async () => {
        const s = await onForm();
        return { s, opener: () => button(page(), COPY.F9[1]) };
      },
      COPY.DF6,
      COPY.DF5,
      true,
    ],
    [
      "Close on the draft form",
      async () => {
        const s = await onForm();
        s.srv.configs.p1 = {
          ...must(s.srv.configs.p1),
          status: {
            ...must(s.srv.configs.p1).status,
            exists: true,
            hash: HB,
          },
        };
        await push(s, [cfgStatus("p1", "ok", { hash: HB })]);
        return {
          s,
          opener: () =>
            must(
              [
                ...buttons(page(), COPY.F9[2]),
                ...buttons(page(), COPY.F9[1]),
              ][0],
            ),
        };
      },
      COPY.DF6,
      "",
      false,
    ],
  ];

  test.each(ASKS)("%s", async (_, open, safe, sends, needsDaemon) => {
    const { s, opener } = await open();
    const ask = async () => {
      focus(opener());
      await pressed("Enter");
      return must(asking());
    };
    const q = await ask();
    expect(q.classList.contains("needs")).toBe(true);
    expect(document.activeElement).toBe(button(q, safe));
    await pressed("Enter");
    expect(asking()).toBeNull();
    expect(document.activeElement).toBe(opener());

    const view = pages().length;
    await ask();
    await key("Escape");
    expect(asking()).toBeNull();
    expect(pages()).toHaveLength(view);
    expect(document.activeElement).toBe(opener());
    nothingWritten(s);

    if (needsDaemon) {
      const again = await ask();
      await push(s, [conn("reconnecting")]);
      expect(button(again, sends).disabled).toBe(true);
      expect(button(again, safe).disabled).toBe(false);
    }
  });
});

describe("U3-33 one Menu (SP1, SP4)", () => {
  test("both menus come from the one part", async () => {
    for (const file of ["Chrome", "Composer"]) {
      expect(await readRepo(`app/src/ui/${file}.tsx`)).toMatch(
        /import \{[^}]*\bMenu\b[^}]*\} from "\.\/parts\/Menu"/,
      );
    }
    const files = import.meta.glob<string>("../ui/**/*.tsx", {
      query: "?raw",
      import: "default",
      eager: true,
    });
    const makers = Object.entries(files)
      .filter(([, code]) => /(?<!\[)role="menu"/.test(code))
      .map(([path]) => path);
    expect(makers).toEqual(["../ui/parts/Menu.tsx"]);
  });
});

describe("U3-34 card keys after the move (N1, P2.6 P3)", () => {
  const answers = (s: Setup9) =>
    sent(s, "permission.answer").map((p) => p.answer);

  test.each([
    ["y", "allowOnce"],
    ["a", "alwaysAllow"],
    ["n", "deny"],
    ["t", "allowForTask"],
  ])("%s", async (k, answer) => {
    const s = await asked();
    expect(live()).not.toBeNull();
    act(() => {
      (document.activeElement as HTMLElement | null)?.blur();
    });
    await key(k, document.body);
    await key(k, document.body);
    expect(answers(s)).toEqual([answer]);
  });

  test("Enter on the card with no button focused does nothing", async () => {
    const s = await asked();
    const card = must(live());
    card.tabIndex = -1;
    focus(card);
    await pressed("Enter");
    expect(answers(s)).toEqual([]);
  });

  test("y in a field of any kind types and sends nothing", async () => {
    const s = await asked();
    await openPage("beta");
    const [tests] = COPY.S7;
    const boxes = [
      field(COPY.S8[0], group(tests)),
      field(COPY.S10),
      field(COPY.S23),
      field(COPY.S27),
    ];
    for (const el of boxes) {
      focus(el);
      await key("y", el);
    }
    await openChat(s, "c3");
    focus(composer());
    await key("y", composer());
    expect(answers(s)).toEqual([]);
  });
});

describe("U3-16 escaping on cards and notices (N1)", () => {
  const folder = `C:\\work\\${HS_NAME}`;
  const mine = { folder, projectPath: folder };
  const clean = () => {
    const copy = document.body.cloneNode(true) as Element;
    for (const box of copy.querySelectorAll("textarea, input")) {
      box.remove();
    }
    expect(copy.textContent).not.toMatch(/[\u202E\u200B]/);
    expect(copy.querySelectorAll("b, img, script")).toHaveLength(0);
    expect(
      copy.querySelectorAll('a[href="x"], a[href="http://x"]'),
    ).toHaveLength(0);
  };

  test("a tool's argument, a check's name, a reason and the card", async () => {
    const s = await openC3(
      [
        ...START,
        { ...CALL, args: { command: HS } },
        { ...ASK, summary: HS, description: HS, alwaysAllow: HS },
      ],
      "running",
      {},
      { pendingAsk: true },
    );
    expect(text(must(live()))).toContain(HS_SHOWN);
    clean();
    cleanup();
    expect(s.fr.requests("permission.answer")).toEqual([]);
    await openC3([
      ...START,
      finishedG({
        gate: gateOf({
          layers: [{ layer: "tests", state: "passed", checks: [checked(HS)] }],
          changedByChecks: [{ path: HS, status: "modified" }],
        }),
      }),
      {
        ...REVIEW,
        reasons: [
          { row: "criticalPath", level: "approve", paths: [HS], omitted: 0 },
        ],
      },
    ]);
    await click(must(document.querySelector(".task-divider .fold.inline")));
    expect(text(must(document.querySelector(".gate-detail")))).toContain(
      HS_SHOWN,
    );
    expect(text(must(document.querySelector(".review-card")))).toContain(
      HS_SHOWN,
    );
    clean();
  });

  test("a notice's path and the held card", async () => {
    const s = await open9({ chats: [o9Info("c1", mine), o9Info("c2", mine)] });
    await deleteC2({
      cloneDeleted: false,
      keptPath: folder,
      keptReason: "unbroughtWork",
    })(s);
    const o = {
      changes: [change({ field: "testFiles", change: "added", after: HS })],
    };
    s.srv.configs.p1 = {
      ...must(s.srv.configs.p1),
      status: status("p1", "changedOutside", o),
    };
    await push(s, [
      cfgStatus("p1", "changedOutside", o),
      rules("changedOutside", 1),
    ]);
    for (const line of lines()) {
      expect(text(line)).toContain(HS_NAME_SHOWN);
    }
    expect(lines()).toHaveLength(3);
    clean();
    await openPage(HS_NAME_SHOWN);
    expect(text(must(held()))).toContain(HS_SHOWN);
    clean();
  });
});

describe("U3-04 typing on a page with a held card (SP4, N1)", () => {
  test("an acknowledged card leaves an unsaved edit alone", async () => {
    const s = await open9();
    await push(s, [cfgStatus("p2", "changedOutside")]);
    await openPage("beta");
    await fill(field(COPY.S10), "my words");
    await retries(3);
    await push(s, [cfgStatus("p2", "ok")]);
    expect(held()).toBeNull();
    expect(field(COPY.S10).value).toBe("my words");
    expect(save()).not.toBeNull();
    expect(CFG_A.criteria).not.toBe("my words");
  });
});
