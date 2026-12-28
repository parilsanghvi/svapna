// @vitest-environment jsdom
// UI-2 GC: the waiting gate card, its failing check, its output and its one Mark done (ui2-stage1-daemon-tests.md U2-09 to U2-17, U2-24 to U2-26, U2-29); U2-27 and U2-28 are browser checks.
import { act } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { AutoDegraded } from "../generated/AutoDegraded";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatMode } from "../generated/ChatMode";
import type { GateCheck } from "../generated/GateCheck";
import type { BatchItem } from "../relay/types";
import { must } from "./a4-fixtures";
import {
  composer,
  conn,
  disconnected,
  ev,
  push,
  settle,
  type,
} from "./harness";
import {
  COPY,
  HS,
  HS_SHOWN,
  LJ,
  START,
  type Setup9,
  UP,
  button,
  buttons,
  chatPane,
  chatRow,
  click,
  finishedG,
  gStarted,
  next,
  o9Info,
  open9,
  openC3,
  plainText,
  sent,
  tell,
  text,
  turns,
  useO9Env,
} from "./o9-fixtures";
import {
  ASK,
  BADGE,
  CALL,
  COPY2,
  ID,
  LS,
  MARK,
  REVIEW,
  SAYS_FINISHED,
  SAYS_WAITING,
  WAITING,
  answer,
  ctrlJ,
  failedRun,
  gate,
  gateCard,
  gates,
  nothingAnswered,
  openId,
  pill,
  polite,
  press,
  rowsBox,
  said,
  stateNote,
  taskActions,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);

const VIEW = 600;
const SAYS = COPY.G10[1];
const BUTTONS = COPY.G4.join("");
const HELD = { pendingGateCardId: ID };

let scrolls: number[] = [];

beforeEach(() => {
  scrolls = [];
  Element.prototype.scrollTo = function (
    this: Element,
    o?: ScrollToOptions | number,
  ) {
    const top = typeof o === "object" ? (o.top ?? 0) : 0;
    scrolls.push(top);
    this.scrollTop = top;
  };
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(100_000);
});

// Whether a card's slot lies wholly in the rows' view, once the browser has told the list of its scroll.
async function inView(find: () => Element | undefined): Promise<boolean> {
  act(() => {
    rowsBox().dispatchEvent(new Event("scroll"));
  });
  await settle();
  const card = find();
  const slot = card?.closest<HTMLElement>(".row-slot");
  if (slot == null) {
    return false;
  }
  const top = Number(
    /\d+(?=px)/.exec(slot.style.transform + slot.style.top)?.[0],
  );
  const from = rowsBox().scrollTop;
  return top >= from && top + 40 <= from + VIEW;
}

function cardWith(words: string): HTMLElement | undefined {
  return Array.from(
    chatPane().querySelectorAll<HTMLElement>("[data-card]"),
  ).find((el) => text(el).includes(words));
}

const many = (from: number, count: number): ChatEvent[] =>
  Array.from({ length: count }, (_, i) => said(`u${String(from + i)}`));

// Rows that end no card, as a message of the user would.
const later = Array.from({ length: 100 }, (_, i) =>
  answer(`l${String(i)}`, `later ${String(i)}`),
).flat();

function outOfView(): void {
  const box = rowsBox();
  act(() => {
    box.scrollTop = 0;
    box.dispatchEvent(new Event("scroll"));
  });
  scrolls = [];
}

function count(): string | null {
  const all = Array.from(document.querySelectorAll("button")).filter((b) =>
    /^\d+ chats? (waiting on|needs?) you$/.test(text(b)),
  );
  return all[0] === undefined ? null : text(all[0]);
}

describe("U2-09 the pill and the count (GC2)", () => {
  const chats = (o: Partial<ChatInfo>) => [
    o9Info("c2"),
    o9Info("c3", { lastSeq: 20, ...o }),
  ];
  const badge = (chatId: string) => pill(chatId);

  test.each<[string, Partial<ChatInfo>, BatchItem[], boolean]>([
    ["idle with an id, from chat.list", HELD, [], true],
    [
      "the same from a live chat.stateChanged",
      {},
      [stateNote("c3", "idle", 21, HELD)],
      true,
    ],
    ["stopped with an id", { state: "stopped", ...HELD }, [], true],
    ["running with an id", { state: "running", ...HELD }, [], false],
    [
      "the id gone with the same state and seq",
      HELD,
      [stateNote("c3", "idle", 20)],
      false,
    ],
  ])("%s", async (_, info, notes, waits) => {
    const s = await open9({ chats: chats(info), open: null });
    await push(s, notes);
    if (waits) {
      expect(badge("c3")).toBe(BADGE);
    } else {
      expect(badge("c3")).not.toBe(BADGE);
    }
    if (info.state === "running") {
      expect(text(chatRow("c3"))).toContain("working");
    }
    await press("b", { ctrlKey: true }, document.body);
    expect(count()).toBe(waits ? "1 chat waiting on you" : null);
    nothingAnswered(s);
  });

  test("it stands before an unsent message, which counts with it as one chat", async () => {
    const s = await open9({ chats: chats({}), open: "c2" });
    const failing = s.fr.hold("chat.send");
    await click(chatRow("c3"));
    type(composer(), "x");
    await press("Enter", {}, composer());
    await click(chatRow("c2"));
    act(() => {
      failing.reject(disconnected());
    });
    await settle();
    expect(badge("c3")).toBe("not sent");
    await push(s, [stateNote("c3", "idle", 21, HELD)]);
    expect(badge("c3")).toBe(BADGE);
    await press("b", { ctrlKey: true }, document.body);
    expect(count()).toBe("1 chat needs you");
    await push(s, [stateNote("c3", "idle", 22)]);
    expect(count()).toBe("1 chat needs you");
    nothingAnswered(s);
  });

  test("a stale chat.list that still has the id brings no pill back", async () => {
    const s = await open9({ chats: chats(HELD), open: null });
    await push(s, [stateNote("c3", "idle", 25)]);
    expect(badge("c3")).toBeNull();
    s.fr.chats = chats(HELD);
    await act(async () => {
      await s.store.loadList(false);
    });
    expect(badge("c3")).toBeNull();
  });

  test("on screen it isn't counted, and a run that ends on the card leaves no finished dot", async () => {
    const s = await open9({
      chats: chats({ state: "running" }),
      stored: { c3: [...START, ...many(2, 18)] },
      open: "c2",
    });
    await push(s, [stateNote("c3", "idle", 21, HELD)]);
    expect(badge("c3")).toBe(BADGE);
    expect(text(chatRow("c3"))).not.toMatch(/finished/i);
    await click(chatRow("c3"));
    await press("b", { ctrlKey: true }, document.body);
    expect(count()).toBeNull();
    nothingAnswered(s);
  });
});

describe("U2-10 what is announced (GC2)", () => {
  test("a run that ends on the card says it waits, once, and never Finished", async () => {
    const s = await openC3(START, "running");
    const heard = polite();
    await tell(s, failedRun());
    await tell(s, gateCard());
    await tell(s, WAITING);
    await push(s, [stateNote("c3", "idle", START.length + 3, HELD)]);
    expect(heard).toEqual([SAYS_WAITING]);
    expect(document.querySelector(".working")).toBeNull();
    nothingAnswered(s);
  });

  test("all in one batch, the same", async () => {
    const s = await openC3(START, "running");
    const heard = polite();
    const n = START.length;
    await push(s, [
      ev("c3", n + 1, failedRun()),
      ev("c3", n + 2, gateCard()),
      ev("c3", n + 3, WAITING),
      stateNote("c3", "idle", n + 3, HELD),
    ]);
    expect(heard).toEqual([SAYS_WAITING]);
  });

  test("without a card it says Finished, as before", async () => {
    const s = await openC3(START, "running");
    const heard = polite();
    await tell(s, WAITING);
    await turns(s, "idle");
    expect(heard).toEqual([SAYS_FINISHED]);
  });

  test("opening a chat whose card already waits says what a waiting permission's does", async () => {
    const opened = async (events: ChatEvent[], info: Partial<ChatInfo>) => {
      await open9({
        chats: [
          o9Info("c2"),
          o9Info("c3", { lastSeq: events.length, ...info }),
        ],
        stored: { c3: events },
        open: "c2",
      });
      const heard = polite();
      await click(chatRow("c3"));
      next();
      return heard;
    };
    const asked = await opened([...START, CALL, ASK], {
      state: "running",
      pendingAsk: true,
    });
    const card = await opened([...START, failedRun(), gateCard()], HELD);
    expect(card).toEqual(asked);
  });
});

describe("U2-11 Ctrl+J in the open chat (GC2)", () => {
  const stored = [...START, ...many(2, 298), failedRun(), gateCard()];

  test.each([
    ["the composer, with text", true],
    ["the page", false],
  ])(
    "focus on %s stays there, and the card comes into view",
    async (_, typed) => {
      const s = await openC3(stored, "idle", {}, HELD);
      if (typed) {
        act(() => {
          composer().focus();
        });
        type(composer(), "half a thought");
      }
      outOfView();
      expect(await inView(() => gates()[0])).toBe(false);
      const at = document.activeElement;
      await ctrlJ();
      expect(await inView(() => gates()[0])).toBe(true);
      expect(document.activeElement).toBe(at);
      expect(composer().value).toBe(typed ? "half a thought" : "");
      await press("a");
      await press("Enter");
      expect(sent(s, "gate.answer")).toEqual([]);
      expect(sent(s, "permission.answer")).toEqual([]);
    },
  );
});

describe("U2-12 Ctrl+J from another chat (GC2, O9 V8)", () => {
  const FOLDED: ChatEvent[] = [
    gateCard({ cardId: "g0" }),
    { type: "gateCardAnswered", cardId: "g0", answer: "keepWorking" },
  ];
  const gateStory = [
    ...START,
    ...many(2, 148),
    ...FOLDED,
    ...many(150, 140),
    failedRun(),
    gateCard(),
    WAITING,
  ];
  const askStory = [
    ...START,
    ...many(2, 148),
    ...FOLDED,
    ...many(150, 140),
    CALL,
    ASK,
  ];

  // c2 open, c3's replay held back; returns how to send part `i` of 5.
  async function parts(
    story: ChatEvent[],
    info: Partial<ChatInfo>,
  ): Promise<[Setup9, (i: number) => Promise<void>]> {
    const s = await open9({
      chats: [o9Info("c2"), o9Info("c3", { lastSeq: story.length, ...info })],
      open: "c2",
      configure: (fr) => {
        fr.on("chat.subscribe", (p) => ({
          lastSeq: p.chatId === "c3" ? story.length : p.afterSeq,
        }));
      },
    });
    const cut = [0, 60, 151, 153, 200, story.length];
    return [
      s,
      async (i) => {
        const from = must(cut[i]);
        await push(
          s,
          story
            .slice(from, cut[i + 1])
            .map((e, at) => ev("c3", from + at + 1, e)),
        );
      },
    ];
  }

  const focusName = () => {
    const at = must(document.activeElement);
    return `${at.tagName}.${at.className}`;
  };

  test("nothing scrolls before the card is drawn; then it is in view, and focus is where a permission leaves it", async () => {
    const ends: string[] = [];
    for (const [story, info, words] of [
      [askStory, { state: "running", pendingAsk: true }, "npm test"],
      [gateStory, HELD, "Checks still fail"],
    ] as [ChatEvent[], Partial<ChatInfo>, string][]) {
      const [s, part] = await parts(story, info);
      scrolls = [];
      await ctrlJ(document.body);
      expect(openId(s)).toBe("c3");
      for (const i of [0, 1, 2, 3]) {
        await part(i);
        expect(scrolls, `part ${String(i + 1)}`).toEqual([]);
      }
      await part(4);
      expect(scrolls.length).toBeGreaterThan(0);
      expect(await inView(() => cardWith(words))).toBe(true);
      expect(document.activeElement?.closest("[data-card]")).toBeNull();
      ends.push(focusName());
      nothingAnswered(s);
      next();
    }
    expect(ends[1]).toBe(ends[0]);
  });

  test("answered elsewhere before it is drawn: no scroll, no error, and the next chat isn't scrolled", async () => {
    const [s, part] = await parts(
      [
        ...gateStory,
        { type: "gateCardAnswered", cardId: ID, answer: "keepWorking" },
      ],
      HELD,
    );
    scrolls = [];
    await ctrlJ(document.body);
    await part(0);
    await push(s, [stateNote("c3", "idle", gateStory.length + 1)]);
    for (const i of [1, 2, 3, 4]) {
      await part(i);
    }
    expect(gates()).toEqual([]);
    expect(scrolls).toEqual([]);
    expect(document.querySelector('[role="alert"]')?.textContent).toBe("");
    await click(chatRow("c2"));
    await push(s, [
      ...START.map((e, i) => ev("c2", 17 + i, e)),
      ev("c2", 19, gateCard({ cardId: "g9" })),
      stateNote("c2", "idle", 19, { pendingGateCardId: "g9" }),
    ]);
    expect(gates()).toHaveLength(1);
    expect(scrolls).toEqual([]);
    nothingAnswered(s);
  });
});

describe("U2-13 which card Ctrl+J shows (GC2)", () => {
  test.each<[string, ChatEvent[], Partial<ChatInfo>, string]>([
    [
      "a permission before a newer gate card",
      [CALL, ASK, ...many(2, 100), failedRun(), gateCard(), ...later],
      { pendingAsk: true, ...HELD },
      "npm test",
    ],
    [
      "a gate card before an older review",
      [REVIEW, ...many(2, 100), failedRun(), gateCard(), ...later],
      { pendingReviewId: "rv1", pendingReviewMode: "ask", ...HELD },
      "Checks still fail",
    ],
    [
      "the live gate card, not the folded one",
      [
        gateCard({ cardId: "g0" }),
        { type: "gateCardAnswered", cardId: "g0", answer: "tryAgain" },
        ...many(2, 100),
        failedRun(),
        gateCard(),
        ...later,
      ],
      HELD,
      "Checks still fail",
    ],
  ])("%s", async (_, events, info, words) => {
    const s = await openC3([...START, ...events], "idle", {}, info);
    outOfView();
    await ctrlJ(document.body);
    expect(await inView(() => cardWith(words))).toBe(true);
    nothingAnswered(s);
  });
});

test("U2-14 the chat that waits longest first, whatever it waits on (GC2)", async () => {
  const chat = (chatId: string) => ({
    ...o9Info("c3", { lastSeq: 3 }),
    chatId,
  });
  const s = await open9({
    chats: [o9Info("c2"), chat("a"), chat("b"), chat("c")],
    stored: {
      a: [...START, gateCard()],
      b: [...START, ASK],
      c: [...START, REVIEW],
    },
    open: "c2",
  });
  await push(s, [stateNote("a", "idle", 4, HELD)]);
  await push(s, [stateNote("b", "running", 4, { pendingAsk: true })]);
  await push(s, [
    stateNote("c", "idle", 4, {
      pendingReviewId: "rv1",
      pendingReviewMode: "ask",
    }),
  ]);
  await ctrlJ(document.body);
  expect(openId(s)).toBe("a");
  await push(s, [stateNote("a", "idle", 5)]);
  await ctrlJ(document.body);
  expect(openId(s)).toBe("b");
  await push(s, [stateNote("b", "running", 5)]);
  await ctrlJ(document.body);
  expect(openId(s)).toBe("c");
  nothingAnswered(s);
});

test("U2-15 no notification for a gate card in any mode; one for a review beside it (N4)", async () => {
  vi.spyOn(document, "hasFocus").mockReturnValue(false);
  const rows: [string, ChatMode, AutoDegraded[]][] = [
    ["a", "ask", []],
    ["b", "acceptEdits", []],
    ["c", "auto", []],
    ["d", "auto", ["noClone"]],
  ];
  const s = await open9({
    chats: rows.map(([chatId, mode, autoDegraded]) => ({
      ...o9Info("c3", { mode, autoDegraded }),
      chatId,
    })),
    open: null,
  });
  for (const seq of [17, 18]) {
    await push(
      s,
      rows.map(([chatId]) => stateNote(chatId, "idle", seq, HELD)),
    );
  }
  expect(s.fr.commands("notify_waiting")).toEqual([]);
  await push(s, [
    stateNote("c", "idle", 19, {
      ...HELD,
      pendingReviewId: "rv1",
      pendingReviewMode: "auto",
    }),
  ]);
  expect(s.fr.commands("notify_waiting").map((c) => c.params)).toEqual([
    { pendingAskId: "rv1" },
  ]);
});

// The card's parts from top to bottom, as text.
function parts(card = gate()): string[] {
  return Array.from(card.children).map((el) => text(el));
}

const TITLE = COPY.G3("3");
const LINE = "lint · failed (exit code 1) · 12 s";

function cardOf(...events: ChatEvent[]): Promise<Setup9> {
  return openC3([...START, ...events], "idle", {}, HELD);
}

describe("U2-16 the failing check's line (GC3)", () => {
  const one = (check: Partial<GateCheck>, before: GateCheck[] = []) => {
    const name = check.name ?? "e2e";
    return failedRun(name, {
      layers: [
        {
          layer: "tests",
          state: "failed",
          checks: [
            ...before,
            { name, result: "failed", durationMs: 0, ...check },
          ],
        },
      ],
      failed: { layer: "tests", name },
    });
  };
  test.each<[string, ChatEvent, string]>([
    ["failed", failedRun(), LINE],
    [
      "timed out",
      one({ result: "timedOut", durationMs: 600_000 }),
      "e2e · timed out · 10 min 0 s",
    ],
    [
      "couldn't start",
      one({ result: "couldNotStart" }),
      "e2e · couldn't start · 0 s",
    ],
    [
      "a passed one before it",
      one({ exitCode: 2, durationMs: 3000 }, [
        { name: "unit", result: "passed", durationMs: 1000 },
      ]),
      "e2e · failed (exit code 2) · 3 s",
    ],
    [
      "its name not in the layers",
      failedRun("lint", { failed: { layer: "constraints", name: "types" } }),
      "types",
    ],
    ["no layers", failedRun("lint", { layers: [] }), "lint"],
    [
      "the judge",
      failedRun("lint", {
        layers: [LJ("failed", { result: "notDone" })],
        failed: { layer: "completion" },
      }),
      "Judge: not done",
    ],
    [
      "a hostile name",
      one({ name: HS, exitCode: 1, durationMs: 1000 }),
      `${HS_SHOWN} · failed (exit code 1) · 1 s`,
    ],
    [
      "a name of 200 characters",
      one({ name: LS, exitCode: 1, durationMs: 1000 }),
      `${LS} · failed (exit code 1) · 1 s`,
    ],
  ])("%s", async (_, run, line) => {
    const s = await cardOf(run, gateCard());
    expect(parts()).toEqual([TITLE, line, BUTTONS]);
    plainText(gate());
    nothingAnswered(s);
  });
});

describe("U2-17 which run a card is about (GC3)", () => {
  const story: ChatEvent[] = [
    gStarted(1),
    failedRun("unit"),
    gStarted(2),
    {
      type: "gateFinished",
      taskId: "t1",
      run: 2,
      result: "stopped",
      layers: [
        {
          layer: "tests",
          state: "stopped",
          checks: [{ name: "slow", result: "stopped", durationMs: 1000 }],
        },
      ],
    },
    gStarted(3),
    failedRun("lint", { run: 3 }),
    gStarted(4),
    gateCard({ cardId: "g1" }),
  ];
  const more: ChatEvent[] = [
    { type: "gateCardAnswered", cardId: "g1", answer: "tryAgain" },
    gStarted(5),
    failedRun("e2e", { run: 5 }),
    gateCard({ cardId: "g2" }),
  ];

  test("live", async () => {
    const s = await openC3(START, "running");
    await tell(s, ...story);
    expect(parts()[1]).toBe(LINE);
    await tell(s, ...more);
    expect(gates()).toHaveLength(1);
    expect(parts()[1]).toBe("e2e · failed (exit code 1) · 12 s");
  });

  test("as one replay", async () => {
    await cardOf(...story);
    expect(parts()[1]).toBe(LINE);
    next();
    await cardOf(...story, ...more);
    expect(gates()).toHaveLength(1);
    expect(parts()[1]).toBe("e2e · failed (exit code 1) · 12 s");
  });

  test("another task's failed run is not this card's", async () => {
    await cardOf(failedRun("unit", { taskId: "t0" }), gateCard());
    expect(parts()).toEqual([TITLE, BUTTONS]);
  });
});

const OUT = "line 1\nline 2";
const run = (failedOutput?: { text: string; cut?: boolean }) =>
  failedRun("lint", failedOutput === undefined ? {} : { failedOutput });
const judged = (reasons: string) =>
  failedRun("lint", {
    layers: [LJ("failed", { result: "notDone", reasons })],
    failed: { layer: "completion" },
  });

describe("U2-24 the order on the card (GC5)", () => {
  test.each<[string, ChatEvent[], string]>([
    [
      "output, cut",
      [run({ text: OUT, cut: true }), gateCard()],
      `${TITLE}${LINE}${COPY2.GC1}${COPY2.GC2}line 1 line 2${BUTTONS}`,
    ],
    [
      "output with no plan",
      [run({ text: OUT }), gateCard({ plan: "unavailable" })],
      `${TITLE}${LINE}${COPY.G5}${COPY2.GC1}line 1 line 2${BUTTONS}`,
    ],
    [
      "the judge's reasons",
      [judged("The page is empty."), gateCard()],
      `${TITLE}Judge: not done${SAYS}The page is empty.${BUTTONS}`,
    ],
    ["no output", [run(), gateCard()], `${TITLE}${LINE}${BUTTONS}`],
    ["an older record", [gateCard()], `${TITLE}${BUTTONS}`],
    [
      "20 lines without the mark",
      [
        run({ text: Array.from({ length: 20 }, () => "x").join("\n") }),
        gateCard(),
      ],
      `${TITLE}${LINE}${COPY2.GC1}${Array.from({ length: 20 }, () => "x").join(" ")}${BUTTONS}`,
    ],
    [
      "2,000 characters without the mark",
      [run({ text: "y".repeat(2000) }), gateCard()],
      `${TITLE}${LINE}${COPY2.GC1}${"y".repeat(2000)}${BUTTONS}`,
    ],
    [
      "one line with the mark",
      [run({ text: "z", cut: true }), gateCard()],
      `${TITLE}${LINE}${COPY2.GC1}${COPY2.GC2}z${BUTTONS}`,
    ],
  ])("%s", async (_, events, whole) => {
    const s = await cardOf(...events);
    expect(text(gate())).toBe(whole);
    expect(gate().querySelectorAll("pre")).toHaveLength(
      whole.includes(COPY2.GC1) ? 1 : 0,
    );
    nothingAnswered(s);
  });

  test("a plan stands above the card as the agent's message", async () => {
    await cardOf(
      run({ text: OUT }),
      ...answer("m9", "Plan: fix the import."),
      gateCard({ plan: "shown" }),
    );
    expect(text(gate())).toBe(
      `${TITLE}${LINE}${COPY2.GC1}line 1 line 2${BUTTONS}`,
    );
    const plan = must(
      Array.from(document.querySelectorAll(".row.model")).find((el) =>
        text(el).includes("Plan: fix the import."),
      ),
    );
    expect(
      plan.compareDocumentPosition(gate()) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
  });
});

describe("U2-25 output and reasons are plain text (N1, GC5)", () => {
  const typed = [
    `${HS} **b**`,
    "```js",
    "# h https://e.example <img src=x onerror=1>\tend",
    "Mark done anyway",
  ].join("\n");
  const drawn = typed.replace(HS, HS_SHOWN);

  test.each([
    ["the output", run({ text: typed })],
    ["the judge's reasons", judged(typed)],
  ])("%s", async (_, failed) => {
    const s = await cardOf(failed, gateCard());
    const holder = must(
      Array.from(gate().querySelectorAll("*")).find(
        (el) => el.textContent === drawn,
      ),
    );
    plainText(gate());
    expect(gate().querySelectorAll("h1, h3, h4, h5, h6, code")).toHaveLength(0);
    expect(gate().querySelectorAll("h2")).toHaveLength(1);
    expect(buttons(gate(), "Mark done anyway")).toHaveLength(1);
    for (const el of [holder, ...holder.querySelectorAll("*")]) {
      await click(el);
    }
    expect(s.fr.commands("open_url")).toEqual([]);
    nothingAnswered(s);
  });
});

describe("U2-26 a card that is over is one line (GC5, O9 G6)", () => {
  const ENDS: [string, ChatEvent[], string][] = [
    [
      "an answer",
      [{ type: "gateCardAnswered", cardId: ID, answer: "markDone" }],
      COPY.G6[1],
    ],
    ["the task's end", [finishedG({ by: "user" })], COPY.G6[3]],
    ["a new run", [gStarted(4)], COPY.G6[3]],
    ["a message", [said("u9")], COPY.G6[3]],
  ];
  const runs: [string, ChatEvent][] = [
    ["output", run({ text: "ZqOutput", cut: true })],
    ["reasons", judged("ZqReasons")],
  ];
  const gone = (line: string) => {
    expect(gates()).toEqual([]);
    const folded = Array.from(document.querySelectorAll(".row.quiet"));
    expect(folded.map((el) => text(el))).toContain(line);
    const shown = text(chatPane());
    for (const words of [LINE, TITLE, COPY2.GC1, COPY2.GC2, SAYS]) {
      expect(shown).not.toContain(words);
    }
    expect(shown).not.toMatch(/Zq(Output|Reasons)/);
  };

  test.each(ENDS)("%s, live and by replay", async (_, end, line) => {
    for (const [, failed] of runs) {
      const s = await cardOf(failed, gateCard());
      expect(text(gate())).toMatch(/Zq(Output|Reasons)/);
      await tell(s, ...end);
      gone(line);
      next();
      await openC3([...START, failed, gateCard(), ...end]);
      gone(line);
      next();
    }
  });
});

describe("U2-29 one Mark done (GC6)", () => {
  const names = () => taskActions().map((b) => text(b));

  test("the card hides it, and Keep working brings it back", async () => {
    const s = await cardOf(failedRun(), gateCard());
    expect(names()).toEqual([MARK[1], MARK[2]]);
    expect(taskActions().map((b) => b.disabled)).toEqual([false, false]);
    await tell(s, {
      type: "gateCardAnswered",
      cardId: ID,
      answer: "keepWorking",
    });
    await turns(s, "idle");
    expect(names()).toEqual(MARK);
    nothingAnswered(s);
  });

  test("after a message whose run ends with no card", async () => {
    const s = await cardOf(failedRun(), gateCard());
    await tell(s, said("u9"), {
      type: "taskState",
      taskId: "t1",
      state: "running",
    });
    await turns(s, "running");
    await tell(s, WAITING);
    await turns(s, "idle");
    expect(names()).toEqual(MARK);
  });

  test("after Let it try again, while the checks run", async () => {
    const s = await cardOf(failedRun(), gateCard());
    await tell(
      s,
      { type: "gateCardAnswered", cardId: ID, answer: "tryAgain" },
      gStarted(4),
    );
    await turns(s, "running");
    expect(names()).toEqual([MARK[0]]);
  });

  test("a permission or a review alone leaves the task actions as they were", async () => {
    for (const [events, state, info] of [
      [[CALL, ASK], "running", { pendingAsk: true }],
      [[REVIEW], "idle", { pendingReviewId: "rv1" }],
    ] as [ChatEvent[], "running" | "idle", Partial<ChatInfo>][]) {
      await openC3([...START, ...events], state, {}, info);
      expect(names()).toEqual(state === "idle" ? MARK : []);
      next();
    }
  });

  test("while disconnected the two that stay are disabled", async () => {
    const s = await cardOf(failedRun(), gateCard());
    await push(s, [conn("reconnecting")]);
    expect(names()).toEqual([MARK[1], MARK[2]]);
    expect(taskActions().every((b) => b.disabled)).toBe(true);
    await push(s, [UP]);
    expect(names()).toEqual([MARK[1], MARK[2]]);
    expect(taskActions().map((b) => b.disabled)).toEqual([false, false]);
    expect(button(gate(), COPY.G4[1]).disabled).toBe(false);
    await settle();
    nothingAnswered(s);
  });
});
