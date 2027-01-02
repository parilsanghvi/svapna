// @vitest-environment jsdom
// O9c PR2: the review card and the gate prompt's line (o9-app-tests.md T-O9-97, 108 to 119, 131 to 134, and the review's rows of 03, 04, 41, 124, 126, 127 and 129).
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import type { GateChange } from "../generated/GateChange";
import type { GateLayer } from "../generated/GateLayer";
import type { ReviewAnswer } from "../generated/ReviewAnswer";
import type { ReviewCardTask } from "../generated/ReviewCardTask";
import type { ReviewDiffResult } from "../generated/ReviewDiffResult";
import type { ReviewReason } from "../generated/ReviewReason";
import type { ReviewSection } from "../generated/ReviewSection";
import type { ReviewSectionKind } from "../generated/ReviewSectionKind";
import type { BatchItem } from "../relay/types";
import {
  card as askCard,
  askedA,
  before,
  cardButtons,
  key as press,
  must,
  paHead,
} from "./a4-fixtures";
import {
  Deferred,
  type FakeRelay,
  RelayFailure,
  appTimerCount,
  conn,
  disconnected,
  ev,
  note,
  push,
  rowTexts,
  rpcError,
  settle,
  shownText,
} from "./harness";
import {
  COPY,
  HS,
  HSL,
  HSL_SHOWN,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  LJ,
  LT_P,
  type Opts,
  START,
  type Setup9,
  UP,
  button,
  buttons,
  chatRow,
  click,
  esc,
  exact,
  finishedG,
  gateOf,
  key,
  lastSeq,
  next,
  nothingWritten,
  o9Info,
  open9,
  openC3,
  openPage,
  plainText,
  randomStrings,
  sent,
  tell,
  text,
  turns,
  useO9Env,
} from "./o9-fixtures";

type Rv = Extract<ChatEvent, { type: "reviewCard" }>;
type Diff = Partial<ReviewDiffResult>;

const screen9 = vi.hoisted(() => {
  const state = { near: true, tell: new Set<(near: boolean) => void>() };
  class Observer {
    private report: ((near: boolean) => void) | null = null;
    constructor(private readonly done: (e: object[]) => void) {}
    observe(el: Element) {
      this.report = (isIntersecting) => {
        this.done([
          { isIntersecting, boundingClientRect: el.getBoundingClientRect() },
        ]);
      };
      state.tell.add(this.report);
      this.report(state.near);
    }
    disconnect() {
      if (this.report !== null) {
        state.tell.delete(this.report);
      }
    }
  }
  Object.defineProperty(window, "IntersectionObserver", { value: Observer });
  return state;
});

useO9Env(["notify_waiting"]);

const [BRING, KEEP] = COPY.V10;
const NOW = "Bring back now";
const PLAIN_NOT = "Not brought back";
const FOLDER = "C:\\work\\beta";
const PILL = "waiting on you";
const [CRITICAL, WEAKENED, TESTS, RISKY, CHANGED, REST, WHOLE] = COPY.V5;
const ONLY = "Changed files";
const [BINARY, HIDDEN, SHOW, CUT, NOT_IN, FAILED] = COPY.V8;
const CANARY = "+TOKEN=zq-revealed-canary";

const PATCH = [
  "diff --git a/src/b.ts b/src/b.ts",
  "index 1111111..2222222 100644",
  "--- a/src/b.ts",
  "+++ b/src/b.ts",
  "@@ -1,3 +1,3 @@",
  " same",
  "-old",
  "+new",
  "",
].join("\n");

function sec(
  kind: ReviewSectionKind,
  paths: (string | GateChange)[],
  o: Partial<ReviewSection> = {},
): ReviewSection {
  return {
    id: kind,
    kind,
    flagged: false,
    paths: paths.map((p) =>
      typeof p === "string" ? { path: p, status: "modified" } : p,
    ),
    omitted: 0,
    ...o,
  };
}

const T1: ReviewCardTask = {
  taskId: "t1",
  level: "approve",
  summary: "Fixed the login bug.",
  agentReview: { level: "approve", reason: "Touches auth." },
};
const CRIT: ReviewReason = {
  row: "criticalPath",
  level: "inspect",
  paths: ["src/auth/a.ts"],
  omitted: 0,
};
const SEC_CRITICAL = sec("criticalPaths", ["src/auth/a.ts"], { flagged: true });
const SEC_WEAKENED = sec("weakenedTests", ["tests/a.test.ts"], {
  flagged: true,
});

function rcEv(o: Partial<Rv> = {}): Rv {
  return {
    type: "reviewCard",
    cardId: "rv1",
    taskIds: ["t1"],
    headCommit: "c".repeat(40),
    mode: "auto",
    level: "approve",
    reasons: [CRIT],
    tasks: [T1],
    sections: [sec("rest", ["src/a.ts"])],
    ...o,
  };
}

const RC_AP = rcEv();
const RC_IN = rcEv({
  level: "inspect",
  sections: [SEC_CRITICAL, SEC_WEAKENED, sec("rest", ["src/b.ts"])],
});
const RC_IN0 = rcEv({
  level: "inspect",
  sections: [
    sec("testsAndCheckConfig", ["jest.config.js"]),
    sec("rest", ["src/c.ts"]),
  ],
});

function rcAnswered(answer: ReviewAnswer, cardId = "rv1"): ChatEvent {
  return { type: "reviewCardAnswered", cardId, answer };
}

function done(
  taskId = "t1",
  o: Partial<Extract<ChatEvent, { type: "taskFinished" }>> = {},
): ChatEvent {
  return finishedG({
    taskId,
    commit: "abcdef1234567",
    gate: gateOf(),
    ...o,
  });
}

const DONE = [...START, done()];

function held(taskIds: string[]): ChatEvent {
  return {
    type: "taskBringBackHeld",
    taskIds,
    reason: "changedSince",
    paths: ["src/a.ts"],
  };
}

function stateChangedR(
  chatId: string,
  state: ChatState,
  seq: number,
  o: Partial<ChatInfo> = {},
): BatchItem {
  return note("chat.stateChanged", {
    chatId,
    state,
    lastSeq: seq,
    pendingAsk: false,
    ...o,
  });
}

function diffOf(o: Diff = {}): Diff {
  return {
    path: "src/b.ts",
    status: "modified",
    text: PATCH,
    binary: false,
    secret: false,
    cut: false,
    ...o,
  };
}

// `review.diff` answered by path; a path not listed gets PATCH.
function diffs(
  by: Record<string, (reveal: boolean) => unknown> = {},
): (fr: FakeRelay) => void {
  return (fr) => {
    fr.on("review.diff", (p) =>
      (by[p.path as string] ?? (() => diffOf({ path: p.path as string })))(
        p.reveal === true,
      ),
    );
  };
}

interface Asked {
  path: string;
  cardId: string;
  answer: Deferred<unknown>;
}

// `review.diff` held until the test answers; `inFlight` is what waits now.
class HeldDiffs {
  inFlight: Asked[] = [];
  readonly configure = (fr: FakeRelay): void => {
    fr.on("review.diff", (p) => {
      const answer = new Deferred<unknown>();
      this.inFlight.push({
        path: p.path as string,
        cardId: p.cardId as string,
        answer,
      });
      return answer.promise;
    });
  };

  paths(): string[] {
    return this.inFlight.map((a) => a.path);
  }

  private take(path?: string): Asked[] {
    const now = this.inFlight.filter(
      (a) => path === undefined || a.path === path,
    );
    expect(now.length).toBeGreaterThan(0);
    this.inFlight = this.inFlight.filter((a) => !now.includes(a));
    return now;
  }

  // Answers what is in flight now, or one path of it.
  async arrive(path?: string, o: Diff = {}): Promise<void> {
    for (const a of this.take(path)) {
      a.answer.resolve(diffOf({ path: a.path, ...o }));
    }
    await settle();
  }

  async fail(path?: string, e: Error = new RelayFailure(-32603, "x")) {
    for (const a of this.take(path)) {
      a.answer.reject(e);
    }
    await settle();
  }

  async arriveAll(): Promise<void> {
    while (this.inFlight.length > 0) {
      await this.arrive();
    }
  }
}

function asked(s: Setup9): string[] {
  return sent(s, "review.diff").map((p) => p.path as string);
}

function once(s: Setup9, paths: string[]): void {
  expect(asked(s).slice().sort()).toEqual(paths.slice().sort());
}

function names(prefix: string, n: number): string[] {
  return Array.from({ length: n }, (_, i) => `${prefix}/f${String(i)}.ts`);
}

async function review(
  rc: Rv = RC_AP,
  o: Opts = {},
  first: ChatEvent[] = DONE,
): Promise<Setup9> {
  return openC3([...first, rc], "idle", { configure: diffs(), ...o });
}

function cards(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(".review-card"));
}

function card(): HTMLElement {
  return must(cards()[0]);
}

function dividers(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(".task-divider"));
}

function divider(at = 0): HTMLElement {
  return must(dividers()[at]);
}

function lineOf(b: Element): string {
  return text(b);
}

function parts(): HTMLElement[] {
  return Array.from(card().querySelectorAll<HTMLElement>(".review-section"));
}

function head(root: Element): HTMLButtonElement {
  return must(root.querySelector<HTMLButtonElement>("button[aria-expanded]"));
}

function heads(): string[] {
  return parts().map((p) => lineOf(head(p)));
}

function part(name: string): HTMLElement {
  return must(parts().find((p) => lineOf(head(p)).startsWith(name)));
}

function isOpen(b: Element): boolean {
  return b.getAttribute("aria-expanded") === "true";
}

async function openPart(name: string): Promise<HTMLElement> {
  if (!isOpen(head(part(name)))) {
    await click(head(part(name)));
  }
  return part(name);
}

function files(name: string): HTMLLIElement[] {
  return Array.from(part(name).querySelectorAll("li"));
}

async function openFile(name: string, path: string): Promise<HTMLLIElement> {
  await openPart(name);
  const row = () =>
    must(files(name).find((li) => lineOf(head(li)).startsWith(path)));
  if (!isOpen(head(row()))) {
    await click(head(row()));
  }
  return row();
}

// What a file's row shows under its name.
function under(row: Element): string {
  return text(row)
    .slice(text(head(row)).length)
    .replace(/^\s*Open in Changes/, "")
    .trim();
}

// Opens every section and every file.
async function readAll(): Promise<void> {
  for (let i = 0; i < 200; i += 1) {
    const closed = card().querySelector(
      '.review-section button[aria-expanded="false"]',
    );
    if (closed === null) {
      return;
    }
    await click(closed);
  }
}

function left(): string | null {
  const line = Array.from(card().querySelectorAll("p"))
    .map((p) => text(p))
    .filter((t) => /^Open .* to bring this back\.$/.test(t));
  expect(line.length).toBeLessThanOrEqual(1);
  return line[0] ?? null;
}

// Every V-7b line, in document order: a section's own, then the one beside Bring back.
function leftOut(root: Element = card()): string[] {
  return Array.from(root.querySelectorAll("*"))
    .filter((e) => e.children.length === 0)
    .map((e) => text(e))
    .filter((t) => t.includes("listed here"));
}

function off(name: string): boolean {
  return button(card(), name).disabled;
}

function answers(s: Setup9): Record<string, unknown>[] {
  return sent(s, "review.answer");
}

function error(root: Element = card()): string {
  return text(root.querySelector(".ask-error"));
}

// Some element's whole text is exactly `s`.
function reads(root: Element, s: string): boolean {
  return Array.from(root.querySelectorAll("*")).some((e) => text(e) === s);
}

function reasonLines(): string[] {
  return Array.from(card().querySelectorAll(".review-reasons > li")).map((li) =>
    text(li),
  );
}

// The whole state as text, its Maps and Sets included.
function stateText(s: Setup9): string {
  return JSON.stringify(s.store.getSnapshot(), (_, v: unknown) =>
    v instanceof Map || v instanceof Set
      ? Array.from(v as Iterable<unknown>)
      : v,
  );
}

function gone(s: Setup9, secret: string): void {
  expect(document.documentElement.outerHTML).not.toContain(secret);
  expect(stateText(s)).not.toContain(secret);
}

let scrolls: number[] = [];

function cardTop(): number {
  const slot = must(card().closest<HTMLElement>(".row-slot"));
  return Number(/translateY\((\d+)px\)/.exec(slot.style.transform)?.[1]);
}

beforeEach(() => {
  scrolls = [];
  Object.defineProperty(Element.prototype, "scrollTo", {
    configurable: true,
    writable: true,
    value: (o: ScrollToOptions) => {
      scrolls.push(must(o.top));
    },
  });
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(100_000);
});

afterEach(() => {
  Reflect.deleteProperty(Element.prototype, "scrollTo");
});

describe("G3: a gate check's prompt", () => {
  const prompt = (check?: { layer: "tests" | "constraints"; name: string }) =>
    [
      ...paHead(),
      { ...askedA(), ...(check === undefined ? {} : { gateCheck: check }) },
    ] as ChatEvent[];
  const lines = () =>
    Array.from(must(askCard()).querySelectorAll(".ask-reason")).map((e) =>
      text(e),
    );

  test("T-O9-97, 124 names the check after the reason lines, escaped", async () => {
    await openC3(prompt(), "running");
    const plain = lines();
    expect(plain.length).toBeGreaterThan(0);
    next();
    for (const [layer, name, shown] of [
      ["tests", "unit", "unit"],
      ["constraints", "types", "types"],
      ["tests", HS, HS_SHOWN],
    ] as const) {
      await openC3(prompt({ layer, name }), "running");
      expect(lines()).toEqual([...plain, COPY.G2(shown, layer)]);
      plainText(
        must(Array.from(document.querySelectorAll(".ask-reason")).at(-1)),
      );
      next();
    }
  });

  test("T-O9-97 the card is otherwise the same prompt: its text, buttons, key and folded line", async () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
      function (this: Element) {
        return new DOMRect(
          0,
          0,
          800,
          this.classList.contains("rows") ? 600 : 100,
        );
      },
    );
    const story = async (check?: { layer: "tests"; name: string }) => {
      const s = await openC3(prompt(check), "running");
      const c = must(askCard());
      const shown = text(c).replace(COPY.G2("unit", "tests"), "");
      const names = cardButtons();
      await key("y", document.body);
      const answered = sent(s, "permission.answer");
      await tell(s, {
        type: "permissionAnswered",
        askId: "a1",
        answer: "allowOnce",
      });
      expect(askCard()).toBeNull();
      const folded = rowTexts();
      next();
      return { shown, names, answered, folded };
    };
    const plain = await story();
    expect(plain.answered).toHaveLength(1);
    expect(await story({ layer: "tests", name: "unit" })).toEqual(plain);
  });
});

describe("V1, V2: the card, its header and reasons", () => {
  test("T-O9-108 a newer card folds the older one, live and replayed", async () => {
    const s = await review();
    expect(cards()).toHaveLength(1);
    const newer = rcEv({ cardId: "rv2" });
    await tell(s, newer);
    for (const replayed of [false, true]) {
      expect(cards(), String(replayed)).toHaveLength(1);
      expect(rowTexts().filter((t) => t === COPY.V12[2])).toHaveLength(1);
      if (!replayed) {
        await click(button(card(), KEEP));
        expect(answers(s)).toEqual([
          { chatId: "c3", cardId: "rv2", answer: "keep" },
        ]);
        next();
        await openC3([...DONE, RC_AP, newer]);
      }
    }
  });

  test("T-O9-108 a card isn't answerable until the replay reached the chat's last event", async () => {
    const s = await openC3([...DONE, RC_AP], "idle", {
      configure: (fr) => {
        fr.on("chat.subscribe", () => ({ lastSeq: 9 }));
      },
    });
    await push(
      s,
      [...DONE, RC_AP].map((event, i) =>
        note("chat.event", { chatId: "c3", seq: i + 1, event }),
      ),
    );
    expect(cards()).toEqual([]);
    expect(buttons(document.body, BRING)).toEqual([]);
  });

  test("T-O9-109, 124 the header names the folder, escaped, for one task and for two", async () => {
    const both = rcEv({
      taskIds: ["t1", "t2"],
      tasks: [T1, { taskId: "t2", level: "approve" }],
    });
    const folder = `C:\\work\\${HS_NAME}`;
    const shown = `C:\\work\\${HS_NAME_SHOWN}`;
    for (const [rc, line] of [
      [RC_AP, COPY.V1[0]],
      [both, COPY.V1[1]],
    ] as const) {
      await review(rc);
      expect(reads(card(), line(FOLDER))).toBe(true);
      next();
      await openC3([...DONE, rc], "idle", {}, { folder });
      expect(card().textContent).toContain(line(shown));
      expect(card().getAttribute("aria-label")).toBe(line(shown));
      expect(
        must(card().querySelector("h2")).querySelector("a, b, em"),
      ).toBeNull();
      next();
    }
    for (const [rc, line, never] of [
      [RC_IN, COPY.V2, COPY.V2a],
      [RC_IN0, COPY.V2a, COPY.V2],
    ] as const) {
      await review(rc);
      expect(reads(card(), line)).toBe(true);
      expect(text(card())).not.toContain(never);
      expect(text(card())).not.toContain(FOLDER);
      next();
    }
  });

  const V3 = COPY.V3;
  const REASONS: [string, string | undefined, string][] = [
    ["criticalPath", undefined, V3.criticalPath],
    ["testChange", undefined, V3.testChange],
    ["testChange", "agentWrite", V3.agentWrite],
    ["testChange", "outside", V3.outside],
    ["riskyPath", undefined, V3.riskyPath],
    ["copiedPathLeftOut", undefined, V3.copiedPathLeftOut],
    ["judge", "disputed", V3.disputed],
    ["judge", "couldNotRun", V3.couldNotRun],
    ["layerNotRun", "tests", V3.layerNotRun("tests")],
    ["layerNotRun", "constraints", V3.layerNotRun("constraints")],
    ["configHeld", "changedOutside", V3.configHeld],
    ["configHeld", "unreadable", V3.configHeld],
    ["struggle", "judgeNotDone", V3.judgeNotDone],
    ["struggle", "judgeUnsure", V3.judgeUnsure],
    ["struggle", "thirdBlock", V3.thirdBlock],
    ["agent", "approve", V3.agent],
    ["agent", "inspect", V3.agent],
    ["minimum", "approve", V3.minimum.approve],
    ["minimum", "inspect", V3.minimum.inspect],
    ["zzz", undefined, V3.other],
    ["testChange", "zzz", V3.other],
    ["struggle", "zzz", V3.other],
  ];

  test("T-O9-109, 127 one line per reason, a general one for a reason it doesn't know", async () => {
    await review(
      rcEv({
        reasons: REASONS.map(
          ([row, detail]) =>
            ({ row, detail, level: "approve" }) as unknown as ReviewReason,
        ),
      }),
    );
    expect(reasonLines()).toEqual(REASONS.map(([, , line]) => line));
    expect(shownText()).not.toContain("zzz");
  });

  test("T-O9-109 the failed runs are the sum over the card's tasks, and never a count under 2", async () => {
    for (const [counts, line] of [
      [[3, 2], V3.failedRuns("5")],
      [[2, 1], V3.failedRuns("3")],
      [[2, null], V3.failedRuns("2")],
      [[1, 0], V3.other],
      [[null, null], V3.other],
    ] as [(number | null)[], string][]) {
      const ids = ["t1", "t2"];
      await review(
        rcEv({
          taskIds: ids,
          tasks: ids.map((taskId) => ({ taskId, level: "approve" })),
          reasons: [
            { row: "struggle", detail: "failedRuns", level: "approve" },
          ],
        }),
        {},
        [
          ...START,
          ...counts.map((n, i) =>
            done(`t${String(i + 1)}`, {
              gate: n === null ? null : gateOf({ failedRuns: n }),
            }),
          ),
        ],
      );
      expect(reasonLines(), String(counts)).toEqual([line]);
      next();
    }
  });

  test("T-O9-109, 124, 129 a reason names up to 100 paths, escaped, and says how many more at least", async () => {
    const paths = [
      `src/${HS}.ts`,
      ...Array.from({ length: 99 }, (_, i) => `src/p${String(i)}.ts`),
    ];
    for (const [omitted, more] of [
      [7, COPY.V7a("7")],
      [1, COPY.V7a("1")],
      [0, null],
    ] as const) {
      await review(rcEv({ reasons: [{ ...CRIT, paths, omitted }] }));
      const row = must(card().querySelector(".review-reasons > li"));
      const items = Array.from(row.querySelectorAll("li")).map((li) =>
        text(li),
      );
      expect(items).toEqual([
        `src/${HS_SHOWN}.ts`,
        ...paths.slice(1),
        ...(more === null ? [] : [more]),
      ]);
      plainText(row);
      next();
    }
  });
});

describe("V3: each task's strip, the judge, then the agent", () => {
  const judged = (reasons: string): GateLayer[] => [
    LT_P,
    LJ("disputed", { result: "notDone", reasons }),
  ];

  test("T-O9-110, 124, 126 svapna's strip, the judge's words, then the agent's, escaped, line breaks kept", async () => {
    const [j, summary, agent] = [`J ${HSL}`, `S ${HSL}\n${HS}`, `R ${HSL}`];
    await review(
      rcEv({
        tasks: [
          { ...T1, summary, agentReview: { level: "approve", reason: agent } },
        ],
      }),
      {},
      [...START, done("t1", { gate: gateOf({ layers: judged(j) }) })],
    );
    const strip = must(card().querySelector(".fold.inline"));
    expect(text(strip)).toContain(COPY.G9.testsPassed);
    const order = [
      strip,
      exact(card(), COPY.G10[1]),
      exact(card(), `J ${HSL_SHOWN}`),
      exact(card(), COPY.V4),
      exact(card(), `S ${HSL_SHOWN}\n${HS_SHOWN}`),
      exact(card(), `R ${HSL_SHOWN}`),
    ];
    for (const [i, el] of order.slice(1).entries()) {
      expect(before(must(order[i]), el), text(el)).toBe(true);
    }
    for (const words of [must(order[2]), must(order[4]), must(order[5])]) {
      for (const mark of words.querySelectorAll("*")) {
        expect(mark.textContent).toMatch(/^<U\+[0-9A-F]{4,6}>$/);
      }
    }
  });

  test("T-O9-110 a label with nothing under it is left out, and a task without checks says so", async () => {
    await review(rcEv({ tasks: [{ taskId: "t1", level: "approve" }] }));
    expect(text(card())).not.toContain(COPY.V4);
    expect(text(card())).not.toContain(COPY.G10[1]);
    next();
    for (const only of [
      { summary: "Fixed." },
      { agentReview: { level: "approve", reason: "Fixed." } },
    ] as const) {
      await review(
        rcEv({ tasks: [{ taskId: "t1", level: "approve", ...only }] }),
      );
      expect(before(exact(card(), COPY.V4), exact(card(), "Fixed."))).toBe(
        true,
      );
      next();
    }
    await review(RC_AP, {}, [
      ...START,
      done("t1", { checks: "noneRan", gate: null }),
    ]);
    expect(text(card())).toContain("No checks ran");
    expect(card().querySelector(".fold.inline")).toBeNull();
  });

  test("T-O9-110 the whole card in order: svapna's statements, each task, then what it asks (E2, N8)", async () => {
    await review(
      rcEv({
        ...RC_IN,
        taskIds: ["t1", "t2"],
        tasks: [
          T1,
          {
            taskId: "t2",
            level: "inspect",
            summary: "Second summary.",
            agentReview: { level: "inspect", reason: "Second reason." },
          },
        ],
        reasons: [CRIT, { row: "minimum", level: "approve" }],
      }),
      {},
      [
        ...START,
        done("t1", { gate: gateOf({ layers: judged("First verdict.") }) }),
        done("t2", { gate: gateOf({ layers: judged("Second verdict.") }) }),
      ],
    );
    const strips = Array.from(card().querySelectorAll(".fold.inline"));
    expect(strips).toHaveLength(2);
    const order = [
      exact(card(), COPY.V2),
      ...card().querySelectorAll(".review-reasons > li"),
      ...parts(),
      must(strips[0]),
      exact(card(), "First verdict."),
      exact(card(), "Fixed the login bug."),
      exact(card(), "Touches auth."),
      must(strips[1]),
      exact(card(), "Second verdict."),
      exact(card(), "Second summary."),
      exact(card(), "Second reason."),
      exact(card(), must(left())),
      button(card(), BRING),
      button(card(), KEEP),
      exact(card(), COPY.V11),
    ];
    expect(order).toHaveLength(18);
    for (const [i, el] of order.slice(1).entries()) {
      expect(before(must(order[i]), el), text(el)).toBe(true);
    }
  });
});

describe("V4: sections and diffs", () => {
  test("T-O9-111, 129 the sections in O6's order, folded, with their counts", async () => {
    await review(
      rcEv({
        level: "inspect",
        sections: [
          sec("criticalPaths", ["a.ts", "b.ts"], { flagged: true, omitted: 3 }),
          sec("weakenedTests", ["a.test.ts"], { flagged: true }),
          sec("testsAndCheckConfig", ["jest.config.js"], { omitted: 1 }),
          sec("riskyPaths", [".husky/pre-commit"]),
          sec("changedByChecks", ["snap.ts"]),
          sec("rest", ["c.ts", "d.ts", "e.ts"]),
        ],
      }),
    );
    const want = [
      `${CRITICAL} · ${COPY.V7("2")}`,
      `${WEAKENED} · ${COPY.V7one}`,
      `${TESTS} · ${COPY.V7one} · ${COPY.V7a("1")}`,
      `${RISKY} · ${COPY.V7one}`,
      `${CHANGED} · ${COPY.V7one}`,
      `${REST} · ${COPY.V7("3")}`,
    ];
    expect(heads()).toEqual(want);
    expect(parts().map((p) => isOpen(head(p)))).toEqual(want.map(() => false));
    expect(card().querySelectorAll(".review-section li")).toHaveLength(0);
    expect(parts().map((p) => text(p).includes(COPY.V6))).toEqual([
      true,
      true,
      false,
      false,
      false,
      false,
    ]);
    await openPart(CRITICAL);
    expect(heads()).toEqual(want);
    expect(files(CRITICAL).map((li) => lineOf(head(li)))).toEqual([
      "a.ts · changed",
      "b.ts · changed",
    ]);
  });

  test("T-O9-111, 124 a path shows escaped with its status, an unknown one as changed", async () => {
    const st = COPY.V16;
    await review(
      rcEv({
        sections: [
          sec("rest", [
            { path: "a.ts", status: "added" },
            { path: "b.ts", status: "modified" },
            { path: "c.ts", status: "deleted" },
            { path: "d.ts", status: "typeChanged" },
            { path: "e.ts", status: "zzz" } as unknown as GateChange,
            { path: `x\n${HS}`, status: "added" },
          ]),
        ],
      }),
    );
    await openPart(ONLY);
    expect(files(ONLY).map((li) => lineOf(head(li)))).toEqual([
      `a.ts · ${st.added}`,
      `b.ts · ${st.modified}`,
      `c.ts · ${st.deleted}`,
      `d.ts · ${st.typeChanged}`,
      `e.ts · ${st.modified}`,
      `x<U+000A>${HS_SHOWN} · ${st.added}`,
    ]);
    plainText(part(ONLY));
  });

  // The patch's shown lines, each with whether it is drawn as added or removed.
  function patch(row: Element): [string, string][] {
    const pre = must(row.querySelector("pre"));
    return Array.from(pre.children).map((l) => [
      l.textContent.replace(/\n$/, ""),
      l.classList.contains("add")
        ? "+"
        : l.classList.contains("del")
          ? "-"
          : "",
    ]);
  }

  test("T-O9-111 a click asks for the one diff, whose git header lines are hidden", async () => {
    const s = await review(RC_IN);
    await openPart(REST);
    expect(sent(s, "review.diff")).toEqual([]);
    const row = await openFile(REST, "src/b.ts");
    expect(sent(s, "review.diff")).toEqual([
      { chatId: "c3", cardId: "rv1", path: "src/b.ts" },
    ]);
    expect(patch(row)).toEqual([
      ["@@ -1,3 +1,3 @@", ""],
      [" same", ""],
      ["-old", "-"],
      ["+new", "+"],
    ]);
    expect(text(row)).not.toContain(CUT);
  });

  test("T-O9-111 a line like a header inside a hunk is a change; a second patch starts a header again; a mode change shows its mode lines", async () => {
    const two = [
      "diff --git a/l b/l",
      "deleted file mode 100644",
      "--- a/l",
      "+++ /dev/null",
      "@@ -1 +0,0 @@",
      "--- sql comment",
      "diff --git a/l b/l",
      "new file mode 120000",
      "--- /dev/null",
      "+++ b/l",
      "@@ -0,0 +1 @@",
      "+++ counter",
      "\\ No newline at end of file",
    ];
    const mode = [
      "diff --git a/run.sh b/run.sh",
      "old mode 100644",
      "new mode 100755",
    ];
    await review(rcEv({ sections: [sec("rest", ["l", "run.sh"])] }), {
      configure: diffs({
        l: () => diffOf({ text: two.join("\n") }),
        "run.sh": () => diffOf({ text: `${mode.join("\n")}\n` }),
      }),
    });
    expect(patch(await openFile(ONLY, "l"))).toEqual(
      two.flatMap((l, i) =>
        [0, 2, 3, 6, 8, 9].includes(i)
          ? []
          : [[l, i === 5 ? "-" : i === 11 ? "+" : ""]],
      ),
    );
    expect(patch(await openFile(ONLY, "run.sh"))).toEqual(
      mode.slice(1).map((l) => [l, ""]),
    );
  });

  test("T-O9-111, 124, 126 a hostile line shows escaped, only LF breaks it", async () => {
    await review(rcEv({ sections: [sec("rest", ["h.ts"])] }), {
      configure: diffs({
        "h.ts": () => diffOf({ text: `@@ -1 +1,4 @@\n+${HS}\n${HSL}\n` }),
      }),
    });
    const row = await openFile(ONLY, "h.ts");
    expect(must(row.querySelector("pre")).textContent).toBe(
      `@@ -1 +1,4 @@\n+${HS_SHOWN}\n${HSL_SHOWN}\n`,
    );
    plainText(row);
  });

  test("T-O9-111 a binary file, a cut one, and each error show their line", async () => {
    const fail = (e: Error) => () => {
      throw e;
    };
    const s = await review(
      rcEv({
        sections: [
          sec("rest", ["bin", "cut", "gone", "stale", "ro", "err", "odd"]),
        ],
      }),
      {
        configure: diffs({
          bin: () => diffOf({ binary: true, text: null }),
          cut: () => diffOf({ cut: true }),
          gone: fail(rpcError(-32602, "unknownPath")),
          stale: fail(rpcError(-32602, "unknownCard")),
          ro: fail(rpcError(-32602, "readOnly")),
          err: fail(new RelayFailure(-32603, "git said no")),
          odd: fail(rpcError(-32602, "zzz")),
        }),
      },
    );
    for (const [path, line] of [
      ["bin", BINARY],
      ["gone", NOT_IN],
      ["stale", COPY.V13[1]],
      ["ro", FAILED],
      ["err", FAILED],
      ["odd", FAILED],
    ] as const) {
      const row = await openFile(ONLY, path);
      expect(under(row), path).toBe(line);
      expect(row.querySelector("pre"), path).toBeNull();
    }
    const cut = await openFile(ONLY, "cut");
    expect(before(must(cut.querySelector("pre")), exact(cut, CUT))).toBe(true);
    expect(sent(s, "review.diff")).toHaveLength(7);
  });

  test("T-O9-111 a failed diff is asked for again only when the file is opened again", async () => {
    let ok = false;
    const s = await review(RC_AP, {
      configure: diffs({
        "src/a.ts": () => {
          if (!ok) {
            throw new RelayFailure(-32603, "x");
          }
          return diffOf();
        },
      }),
    });
    const row = await openFile(ONLY, "src/a.ts");
    expect(under(row)).toBe(FAILED);
    expect(row.querySelectorAll("button")).toHaveLength(2);
    ok = true;
    await push(s, [conn("reconnecting")]);
    await push(s, [UP, stateChangedR("c3", "idle", lastSeq(s))]);
    await click(head(part(ONLY)));
    await click(head(part(ONLY)));
    expect(sent(s, "review.diff")).toHaveLength(1);
    await click(head(must(files(ONLY)[0])));
    expect(sent(s, "review.diff")).toHaveLength(1);
    await click(head(must(files(ONLY)[0])));
    expect(sent(s, "review.diff")).toHaveLength(2);
    expect(patch(must(files(ONLY)[0]))).toHaveLength(4);
  });
});

describe("V4: what asks for a diff", () => {
  test("T-O9-111 at approve no section loads anything, a flagged one included; a click on a file loads that one", async () => {
    const s = await review(
      rcEv({
        sections: [
          sec("criticalPaths", ["a.ts", "b.ts"], { flagged: true }),
          sec("rest", ["c.ts"]),
        ],
      }),
    );
    await openPart(CRITICAL);
    await openPart(REST);
    await click(head(part(CRITICAL)));
    await click(head(part(CRITICAL)));
    expect(asked(s)).toEqual([]);
    expect(files(CRITICAL).map((li) => isOpen(head(li)))).toEqual([
      false,
      false,
    ]);
    expect(off(BRING)).toBe(false);
    await openFile(CRITICAL, "b.ts");
    expect(sent(s, "review.diff")).toEqual([
      { chatId: "c3", cardId: "rv1", path: "b.ts" },
    ]);
  });

  test("T-O9-111 at inspect an unflagged section loads nothing, and unfolding it again retries nothing", async () => {
    const s = await review(RC_IN, {
      configure: diffs({
        "src/b.ts": () => {
          throw new RelayFailure(-32603, "x");
        },
      }),
    });
    await openPart(REST);
    expect(asked(s)).toEqual([]);
    expect(under(await openFile(REST, "src/b.ts"))).toBe(FAILED);
    await click(head(part(REST)));
    await click(head(part(REST)));
    expect(asked(s)).toEqual(["src/b.ts"]);
  });
});

describe("V4: a secret-named file", () => {
  const ENV = ".env.local";
  const RC_ENV = rcEv({ sections: [sec("rest", [ENV, "src/a.ts"])] });
  const NOTHING: Diff = {
    path: ENV,
    status: "added",
    binary: false,
    secret: true,
    cut: false,
  };
  const shown: Diff = { ...NOTHING, text: `@@ -0,0 +1 @@\n${CANARY}${HS}\n` };
  const env = (revealed: () => unknown, plain: Diff = NOTHING) => ({
    configure: diffs({ [ENV]: (reveal) => (reveal ? revealed() : plain) }),
  });
  const reveals = (s: Setup9) =>
    sent(s, "review.diff").filter((p) => "reveal" in p);

  test("T-O9-112 hidden, it is its name, the hidden line and the button, whatever else the answer says", async () => {
    for (const plain of [
      NOTHING,
      { ...NOTHING, text: "" },
      { ...NOTHING, text: null },
      { ...NOTHING, binary: true, cut: true },
      shown,
    ] as Diff[]) {
      const s = await review(
        RC_ENV,
        env(() => shown, plain),
      );
      const row = await openFile(ONLY, ENV);
      expect(under(row)).toBe(`${HIDDEN} ${SHOW}`);
      expect(row.querySelector("pre")).toBeNull();
      expect(reveals(s)).toEqual([]);
      gone(s, CANARY);
      next();
    }
  });

  test("T-O9-112, 124 one click reveals it once, and nothing else ever does", async () => {
    const s = await review(
      RC_ENV,
      env(() => shown),
    );
    const row = await openFile(ONLY, ENV);
    await click(button(row, SHOW));
    expect(reveals(s)).toEqual([
      { chatId: "c3", cardId: "rv1", path: ENV, reveal: true },
    ]);
    expect(must(row.querySelector("pre")).textContent).toContain(
      `${CANARY}${HS_SHOWN}`,
    );
    plainText(row);
    expect(buttons(row, SHOW)).toEqual([]);
    expect(text(row)).not.toContain(HIDDEN);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    await click(head(row));
    await click(head(row));
    expect(reveals(s)).toHaveLength(1);
  });

  test("T-O9-112 a double click asks once; the button is off while disconnected", async () => {
    const d = new Deferred<unknown>();
    const s = await review(
      RC_ENV,
      env(() => d.promise),
    );
    const row = await openFile(ONLY, ENV);
    await push(s, [conn("reconnecting")]);
    expect(button(row, SHOW).disabled).toBe(true);
    await push(s, [UP]);
    const b = button(row, SHOW);
    await click(b);
    await click(b);
    expect(reveals(s)).toHaveLength(1);
    expect(row.querySelector("pre")).toBeNull();
    d.resolve(shown);
    await settle();
    expect(text(row)).toContain(CANARY);
  });

  test("T-O9-112 revealed, a binary one says so and one with no text is no empty diff", async () => {
    await review(
      RC_ENV,
      env(() => ({ ...NOTHING, binary: true })),
    );
    const row = await openFile(ONLY, ENV);
    await click(button(row, SHOW));
    expect(under(row)).toBe(BINARY);
    next();
    for (const answer of [NOTHING, { ...NOTHING, text: "" }]) {
      await review(
        RC_ENV,
        env(() => answer),
      );
      const odd = await openFile(ONLY, ENV);
      await click(button(odd, SHOW));
      expect(odd.querySelector("pre")).toBeNull();
      expect(text(odd)).toContain(FAILED);
      next();
    }
  });

  test("T-O9-112 a reveal that fails keeps it hidden, with the line and the button", async () => {
    let ok = false;
    const s = await review(
      RC_ENV,
      env(() => {
        if (!ok) {
          throw new RelayFailure(-32603, "x");
        }
        return shown;
      }),
    );
    const row = await openFile(ONLY, ENV);
    await click(button(row, SHOW));
    expect(under(row)).toBe(`${HIDDEN} ${SHOW}${FAILED}`);
    expect(reveals(s)).toHaveLength(1);
    ok = true;
    await click(button(row, SHOW));
    expect(text(row)).toContain(CANARY);
    expect(text(row)).not.toContain(FAILED);
  });

  test("T-O9-112 the text is gone once the card folds, whoever answered or replaced it", async () => {
    for (const end of [
      rcAnswered("bringBack"),
      rcAnswered("keep"),
      rcEv({ ...RC_ENV, cardId: "rv2" }),
    ]) {
      const s = await review(
        RC_ENV,
        env(() => shown),
      );
      await click(button(await openFile(ONLY, ENV), SHOW));
      expect(stateText(s)).toContain(CANARY);
      await tell(s, end);
      gone(s, CANARY);
      expect(reveals(s)).toHaveLength(1);
      next();
    }
  });

  test("T-O9-112 the text is gone once the chat is left, and the file is hidden again on return", async () => {
    const leave: ((s: Setup9) => Promise<unknown>)[] = [
      () => click(chatRow("c1")),
      () => openPage("alpha"),
    ];
    for (const away of leave) {
      const s = await review(
        RC_ENV,
        env(() => shown),
      );
      await click(button(await openFile(ONLY, ENV), SHOW));
      expect(stateText(s)).toContain(CANARY);
      await away(s);
      gone(s, CANARY);
      await click(chatRow("c3"));
      const row = await openFile(ONLY, ENV);
      expect(under(row)).toBe(`${HIDDEN} ${SHOW}`);
      gone(s, CANARY);
      expect(reveals(s)).toHaveLength(1);
      next();
    }
  });

  test("T-O9-112 an answer that arrives after the chat was left, or the card folded, is dropped", async () => {
    for (const away of [
      () => click(chatRow("c1")),
      (s: Setup9) => tell(s, rcAnswered("keep")),
    ]) {
      const d = new Deferred<unknown>();
      const s = await review(
        RC_ENV,
        env(() => d.promise),
      );
      await click(button(await openFile(ONLY, ENV), SHOW));
      await away(s);
      d.resolve(shown);
      await settle();
      gone(s, CANARY);
      next();
    }
  });
});

describe("V5: inspect", () => {
  test("T-O9-113 Bring back is off while a flagged section is still folded, and the line names it (N7)", async () => {
    const s = await review(RC_IN);
    expect(off(BRING)).toBe(true);
    expect(off(KEEP)).toBe(false);
    expect(left()).toContain(CRITICAL);
    expect(left()).toContain(WEAKENED);
    expect(left()).not.toContain(REST);
    await openFile(REST, "src/b.ts");
    expect(off(BRING)).toBe(true);
    for (const [name, path, folded] of [
      [CRITICAL, "src/auth/a.ts", WEAKENED],
      [WEAKENED, "tests/a.test.ts", CRITICAL],
    ] as const) {
      next();
      await review(RC_IN);
      await openFile(name, path);
      expect(off(BRING)).toBe(true);
      expect(left()).toContain(folded);
      expect(left()).not.toContain(name);
      expect(text(part(folded))).toContain(COPY.V6);
      expect(text(part(name))).not.toContain(COPY.V6);
      await click(button(card(), BRING));
    }
    expect(answers(s)).toEqual([]);
    nothingWritten(s);
  });

  test("T-O9-113 with every section and file read, Bring back sends exactly the flagged sections", async () => {
    const s = await review(RC_IN);
    await readAll();
    expect(off(BRING)).toBe(false);
    expect(left()).toBeNull();
    expect(text(card())).not.toContain(COPY.V6);
    await click(button(card(), BRING));
    expect(answers(s)).toHaveLength(1);
    const { opened, ...rest } = must(answers(s)[0]);
    expect(rest).toEqual({
      chatId: "c3",
      cardId: "rv1",
      answer: "bringBack",
    });
    expect((opened as string[]).slice().sort()).toEqual([
      "criticalPaths",
      "weakenedTests",
    ]);
  });

  test("T-O9-113 a loading or failed diff in a flagged section keeps Bring back off, folded again or not", async () => {
    const d = new Deferred<unknown>();
    await review(RC_IN, {
      configure: diffs({ "src/auth/a.ts": () => d.promise }),
    });
    await readAll();
    const waits = () => {
      expect(off(BRING)).toBe(true);
      expect(left()).toContain(CRITICAL);
      expect(text(part(CRITICAL))).toContain(COPY.V6);
      expect(part(CRITICAL).querySelector("pre")).toBeNull();
    };
    waits();
    await click(head(part(CRITICAL)));
    waits();
    await click(head(part(CRITICAL)));
    d.reject(new RelayFailure(-32603, "x"));
    await settle();
    expect(text(part(CRITICAL))).toContain(FAILED);
    waits();
    await click(head(must(files(CRITICAL)[0])));
    waits();
    await click(head(part(CRITICAL)));
    waits();
  });

  test("T-O9-113 a card that replaces a read one starts unread", async () => {
    const s = await review(RC_IN);
    await readAll();
    expect(off(BRING)).toBe(false);
    await tell(s, rcEv({ ...RC_IN, cardId: "rv2" }));
    expect(off(BRING)).toBe(true);
    expect(left()).toContain(CRITICAL);
    expect(left()).toContain(WEAKENED);
  });

  test("T-O9-113 Keep needs nothing opened and sends no sections", async () => {
    const s = await review(RC_IN);
    await click(button(card(), KEEP));
    expect(answers(s)).toEqual([
      { chatId: "c3", cardId: "rv1", answer: "keep" },
    ]);
  });

  test("T-O9-113 unfolding a flagged section shows and loads its files with no other click", async () => {
    const s = await review(RC_IN);
    expect(asked(s)).toEqual([]);
    await click(head(part(CRITICAL)));
    expect(sent(s, "review.diff")).toEqual([
      { chatId: "c3", cardId: "rv1", path: "src/auth/a.ts" },
    ]);
    expect(isOpen(head(must(files(CRITICAL)[0])))).toBe(true);
    expect(text(files(CRITICAL)[0] ?? null)).toContain("+new");
    expect(left()).toContain(WEAKENED);
    expect(left()).not.toContain(CRITICAL);
    expect(off(BRING)).toBe(true);
    await click(head(part(WEAKENED)));
    expect(left()).toBeNull();
    expect(off(BRING)).toBe(false);
    once(s, ["src/auth/a.ts", "tests/a.test.ts"]);
    await click(head(must(files(CRITICAL)[0])));
    await click(head(part(CRITICAL)));
    await click(head(part(WEAKENED)));
    expect(left()).toBeNull();
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-113 one failed diff among several holds the section, and only it is asked for again", async () => {
    const paths = ["a.ts", "bad.ts", "c.ts"];
    const rc = rcEv({
      level: "inspect",
      sections: [sec("criticalPaths", paths, { flagged: true })],
    });
    const again = [
      async () => {
        await click(head(part(CRITICAL)));
        await click(head(part(CRITICAL)));
      },
      async () => {
        const bad = () => head(must(files(CRITICAL)[1]));
        await click(bad());
        await click(bad());
      },
    ];
    for (const e of [
      rpcError(-32602, "readOnly"),
      rpcError(-32602, "unknownPath"),
      new RelayFailure(-32603, "git said no"),
    ]) {
      for (const retry of again) {
        let ok = false;
        const s = await review(rc, {
          configure: diffs({
            "bad.ts": () => {
              if (!ok) {
                throw e;
              }
              return diffOf();
            },
          }),
        });
        await openPart(CRITICAL);
        once(s, paths);
        expect(off(BRING)).toBe(true);
        expect(left()).toContain(CRITICAL);
        expect(text(part(CRITICAL))).toContain(COPY.V6);
        await retry();
        once(s, [...paths, "bad.ts"]);
        expect(off(BRING)).toBe(true);
        ok = true;
        await retry();
        once(s, [...paths, "bad.ts", "bad.ts"]);
        expect(left()).toBeNull();
        expect(off(BRING)).toBe(false);
        next();
      }
    }
  });

  test("T-O9-113 a binary file, a cut one and a hidden secret count as arrived, with no reveal", async () => {
    let revealed = 0;
    const s = await review(
      rcEv({
        level: "inspect",
        sections: [
          sec("criticalPaths", ["bin", "cut", ".env"], { flagged: true }),
        ],
      }),
      {
        configure: diffs({
          bin: () => diffOf({ binary: true, text: null }),
          cut: () => diffOf({ cut: true }),
          ".env": (reveal) => {
            if (reveal) {
              revealed += 1;
              throw new RelayFailure(-32603, "x");
            }
            return { path: ".env", status: "added", secret: true };
          },
        }),
      },
    );
    await openPart(CRITICAL);
    const [bin, cut, env] = files(CRITICAL).map((li) => under(li));
    expect(bin).toBe(BINARY);
    expect(cut).toContain(CUT);
    expect(env).toBe(`${HIDDEN} ${SHOW}`);
    expect(left()).toBeNull();
    expect(off(BRING)).toBe(false);
    expect(revealed).toBe(0);
    await click(button(card(), SHOW));
    expect(revealed).toBe(1);
    expect(text(card())).toContain(FAILED);
    expect(off(BRING)).toBe(false);
    await click(button(card(), BRING));
    expect(must(answers(s)[0]).opened).toEqual(["criticalPaths"]);
  });

  test("T-O9-114 with nothing flagged, the whole change is a last part listing every path once", async () => {
    const s = await review(
      rcEv({
        ...RC_IN0,
        sections: [
          ...RC_IN0.sections,
          sec("changedByChecks", [{ path: "src/c.ts", status: "modified" }]),
        ],
      }),
    );
    expect(heads()).toEqual([
      `${TESTS} · ${COPY.V7one}`,
      `${REST} · ${COPY.V7one}`,
      `${CHANGED} · ${COPY.V7one}`,
      `${WHOLE} · ${COPY.V7("2")}`,
    ]);
    expect(off(BRING)).toBe(true);
    expect(left()).toBe(COPY.V9a);
    expect(text(card())).not.toMatch(/flagged/i);
    await openFile(TESTS, "jest.config.js");
    await openFile(REST, "src/c.ts");
    await openPart(CHANGED);
    expect(off(BRING)).toBe(true);
    expect(left()).toBe(COPY.V9a);
    await openPart(WHOLE);
    expect(files(WHOLE).map((li) => lineOf(head(li)))).toEqual([
      "jest.config.js · changed",
      "src/c.ts · changed",
    ]);
    const row = await openFile(WHOLE, "src/c.ts");
    expect(patch9(row)).toContain("+new");
    await readAll();
    expect(off(BRING)).toBe(false);
    expect(left()).toBeNull();
    s.fr.on("review.answer", () => {
      throw rpcError(-32602, "sectionsNotOpened");
    });
    await click(button(card(), BRING));
    expect(answers(s)).toEqual([
      { chatId: "c3", cardId: "rv1", answer: "bringBack", opened: ["diff"] },
    ]);
    expect(error()).toBe(COPY.V13a);
    expect(text(card())).not.toMatch(/flagged/i);
  });

  function patch9(row: Element): string {
    return must(row.querySelector("pre")).textContent;
  }

  test("T-O9-114 the whole change stays unread while one of its diffs loads or failed", async () => {
    const d = new Deferred<unknown>();
    await review(RC_IN0, {
      configure: diffs({ "src/c.ts": () => d.promise }),
    });
    await readAll();
    expect(off(BRING)).toBe(true);
    expect(left()).toBe(COPY.V9a);
    d.reject(new RelayFailure(-32603, "x"));
    await settle();
    expect(off(BRING)).toBe(true);
    expect(left()).toBe(COPY.V9a);
  });

  test("T-O9-114 opening the whole change loads each file once, and again only the one that failed", async () => {
    let ok = false;
    const s = await review(RC_IN0, {
      configure: diffs({
        "src/c.ts": () => {
          if (!ok) {
            throw new RelayFailure(-32603, "x");
          }
          return diffOf();
        },
      }),
    });
    await openPart(TESTS);
    await openPart(REST);
    expect(asked(s)).toEqual([]);
    await openPart(WHOLE);
    once(s, ["jest.config.js", "src/c.ts"]);
    expect(files(WHOLE).map((li) => isOpen(head(li)))).toEqual([true, true]);
    expect(left()).toBe(COPY.V9a);
    ok = true;
    await click(head(part(WHOLE)));
    await click(head(part(WHOLE)));
    once(s, ["jest.config.js", "src/c.ts", "src/c.ts"]);
    expect(left()).toBeNull();
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-114 files read in the other sections don't count until the whole change is opened, and aren't loaded twice", async () => {
    const s = await review(RC_IN0);
    await openFile(TESTS, "jest.config.js");
    expect(asked(s)).toEqual(["jest.config.js"]);
    await openFile(REST, "src/c.ts");
    expect(off(BRING)).toBe(true);
    await openPart(WHOLE);
    once(s, ["jest.config.js", "src/c.ts"]);
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-114 a card with a flagged section, or at approve, has no whole-change part", async () => {
    await review(RC_IN);
    expect(heads().join()).not.toContain(WHOLE);
    next();
    await review();
    expect(heads().join()).not.toContain(WHOLE);
  });
});

describe("V5: how the flagged diffs load", () => {
  const AT_MOST = 10;
  const FIRST = names("one", 100);
  const SECOND = [...FIRST.slice(0, 10), ...names("two", 90)];
  const flagged = (first: string[], second: string[] = []) =>
    rcEv({
      level: "inspect",
      sections: [
        sec("criticalPaths", first, { flagged: true }),
        ...(second.length > 0
          ? [sec("weakenedTests", second, { flagged: true })]
          : []),
        sec("rest", ["src/b.ts"]),
      ],
    });
  const FEW = names("one", 12);

  test("T-O9-131 a few requests at a time over the whole card, each file once", async () => {
    const held = new HeldDiffs();
    const s = await review(flagged(FIRST, SECOND), {
      configure: held.configure,
    });
    await openPart(CRITICAL);
    await openPart(WEAKENED);
    const all = [...new Set([...FIRST, ...SECOND])];
    while (asked(s).length < all.length || held.inFlight.length > 0) {
      expect(held.inFlight.length).toBeGreaterThan(0);
      expect(held.inFlight.length).toBeLessThanOrEqual(AT_MOST);
      expect(off(BRING)).toBe(true);
      await held.arrive(held.paths()[0]);
    }
    expect(held.inFlight).toEqual([]);
    once(s, all);
    expect(left()).toBeNull();
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-131 a file two sections list is asked for once and counts in both", async () => {
    const rc = flagged(["both.ts"], ["both.ts"]);
    for (const early of [true, false]) {
      const held = new HeldDiffs();
      const s = await review(rc, { configure: held.configure });
      await openPart(CRITICAL);
      if (early) {
        await openPart(WEAKENED);
        expect(left()).toContain(CRITICAL);
        expect(left()).toContain(WEAKENED);
        const row = () => head(must(files(WEAKENED)[0]));
        await click(row());
        await click(row());
      }
      await held.arrive();
      await openPart(WEAKENED);
      for (const name of [CRITICAL, WEAKENED]) {
        expect(text(part(name))).toContain("+new");
        const row = () => head(must(files(name)[0]));
        await click(row());
        await click(row());
      }
      expect(asked(s)).toEqual(["both.ts"]);
      expect(left()).toBeNull();
      expect(off(BRING)).toBe(false);
      next();
    }
  });

  test("T-O9-131 failed files don't stop the rest", async () => {
    const held = new HeldDiffs();
    const s = await review(flagged(FEW), { configure: held.configure });
    await openPart(CRITICAL);
    await held.fail();
    await held.arriveAll();
    once(s, FEW);
    expect(off(BRING)).toBe(true);
    expect(left()).toContain(CRITICAL);
  });

  test("T-O9-132 a folded section asks for nothing more, and goes on once unfolded", async () => {
    const held = new HeldDiffs();
    const s = await review(flagged(FEW, ["two.ts"]), {
      configure: held.configure,
    });
    await openPart(CRITICAL);
    const first = asked(s);
    expect(first.length).toBeLessThan(FEW.length);
    await click(head(part(CRITICAL)));
    await held.arrive(first[0]);
    expect(asked(s)).toEqual(first);
    await openPart(WEAKENED);
    expect(asked(s)).toEqual([...first, "two.ts"]);
    await held.arriveAll();
    expect(asked(s)).toEqual([...first, "two.ts"]);
    expect(left()).toContain(CRITICAL);
    expect(left()).not.toContain(WEAKENED);
    await openPart(CRITICAL);
    await held.arriveAll();
    once(s, [...FEW, "two.ts"]);
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-132 a chat that was left asks for nothing more, and goes on by itself on return", async () => {
    for (const back of ["answered", "in flight"]) {
      const held = new HeldDiffs();
      const s = await review(flagged(FEW), { configure: held.configure });
      await openPart(CRITICAL);
      const first = asked(s);
      await click(chatRow("c1"));
      if (back === "answered") {
        await held.arrive();
        expect(shownText()).not.toContain("+new");
      }
      expect(asked(s)).toEqual(first);
      await click(chatRow("c3"));
      expect(isOpen(head(part(CRITICAL)))).toBe(true);
      expect(off(BRING)).toBe(true);
      await held.arriveAll();
      once(s, FEW);
      expect(left()).toBeNull();
      expect(off(BRING)).toBe(false);
      next();
    }
  });

  test("T-O9-132 a disconnect asks for nothing; the rest go on by themselves, a failed or cut-off one only by the user", async () => {
    for (const eventFirst of [true, false]) {
      const held = new HeldDiffs();
      const s = await review(flagged(FEW), { configure: held.configure });
      await openPart(CRITICAL);
      await held.fail(FEW[0]);
      const cut = held.paths();
      const before9 = asked(s);
      if (eventFirst) {
        await push(s, [conn("reconnecting")]);
        await held.fail(undefined, disconnected());
      } else {
        await held.fail(undefined, disconnected());
        await push(s, [conn("reconnecting")]);
      }
      expect(asked(s)).toEqual(before9);
      expect(off(BRING)).toBe(true);
      await push(s, [UP]);
      await held.arriveAll();
      once(s, FEW);
      expect(off(BRING)).toBe(true);
      expect(left()).toContain(CRITICAL);
      expect(
        files(CRITICAL)
          .filter((li) => under(li) === FAILED)
          .map((li) => lineOf(head(li)).split(" ")[0]),
      ).toEqual([FEW[0], ...cut]);
      await click(head(part(CRITICAL)));
      await click(head(part(CRITICAL)));
      await held.arriveAll();
      once(s, [...FEW, must(FEW[0]), ...cut]);
      expect(off(BRING)).toBe(false);
      next();
    }
  });

  test("T-O9-132 a section unfolded while disconnected loads once connected", async () => {
    const s = await review(flagged(FEW));
    await push(s, [conn("reconnecting")]);
    await openPart(CRITICAL);
    expect(asked(s)).toEqual([]);
    expect(off(BRING)).toBe(true);
    await push(s, [UP]);
    once(s, FEW);
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-132 a newer card takes nothing from the older one's answers", async () => {
    const held = new HeldDiffs();
    const s = await review(flagged(FEW), { configure: held.configure });
    await openPart(CRITICAL);
    const old = held.inFlight;
    held.inFlight = [];
    await tell(s, rcEv({ ...flagged(FEW), cardId: "rv2" }));
    expect(asked(s)).toHaveLength(old.length);
    expect(isOpen(head(part(CRITICAL)))).toBe(false);
    await openPart(CRITICAL);
    const now = sent(s, "review.diff").slice(old.length);
    expect(now.length).toBeGreaterThan(0);
    expect(now.map((p) => p.cardId)).toEqual(now.map(() => "rv2"));
    for (const a of old) {
      a.answer.resolve(diffOf({ text: CANARY }));
    }
    await settle();
    gone(s, CANARY);
    expect(asked(s)).toHaveLength(old.length + now.length);
    expect(off(BRING)).toBe(true);
    await held.arriveAll();
    const mine = sent(s, "review.diff").filter((p) => p.cardId === "rv2");
    expect(mine.map((p) => p.path).sort()).toEqual(FEW.slice().sort());
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-132 an answered card asks for nothing more", async () => {
    const held = new HeldDiffs();
    const s = await review(flagged(FEW), { configure: held.configure });
    await openPart(CRITICAL);
    const first = asked(s);
    await tell(s, rcAnswered("keep"));
    await held.arrive(undefined, { text: CANARY });
    expect(asked(s)).toEqual(first);
    gone(s, CANARY);
  });
});

describe("V4, V5: files left out of the list", () => {
  const card133 = (
    counts: [ReviewSectionKind, boolean, number][],
    level: "approve" | "inspect" = "inspect",
  ) =>
    rcEv({
      level,
      sections: counts.map(([kind, flagged, omitted], i) =>
        sec(kind, [`f${String(i)}.ts`], { flagged, omitted }),
      ),
    });

  test("T-O9-133, 129 a flagged section says so above its list and beside Bring back, folded or not, and it holds nothing", async () => {
    for (const [n, line] of [
      [1, COPY.V7b1],
      [2, COPY.V7b("2")],
      [3, COPY.V7b("3")],
    ] as const) {
      await review(card133([["criticalPaths", true, n]]));
      for (const open of [false, true]) {
        if (open) {
          await openPart(CRITICAL);
          const own = exact(part(CRITICAL), line);
          expect(before(own, must(files(CRITICAL)[0]))).toBe(true);
        }
        expect(heads()).toEqual([`${CRITICAL} · ${COPY.V7one}`]);
        expect(leftOut(part(CRITICAL))).toEqual([line]);
        expect(leftOut()).toEqual([line, line]);
        expect(off(BRING)).toBe(!open);
      }
      const beside = must(
        Array.from(card().querySelectorAll("*"))
          .filter((e) => e.children.length === 0 && text(e) === line)
          .at(-1),
      );
      expect(before(part(CRITICAL), beside)).toBe(true);
      expect(before(beside, button(card(), BRING))).toBe(true);
      next();
    }
    await review(card133([["criticalPaths", true, 0]]));
    expect(leftOut()).toEqual([]);
  });

  test("T-O9-133 beside Bring back the largest count of the flagged sections stands", async () => {
    await review(
      card133([
        ["criticalPaths", true, 2],
        ["weakenedTests", true, 7],
        ["rest", false, 20],
      ]),
    );
    expect(heads()).toEqual([
      `${CRITICAL} · ${COPY.V7one}`,
      `${WEAKENED} · ${COPY.V7one}`,
      `${REST} · ${COPY.V7one} · ${COPY.V7a("20")}`,
    ]);
    expect(leftOut()).toEqual([COPY.V7b("2"), COPY.V7b("7"), COPY.V7b("7")]);
    await openPart(CRITICAL);
    await openPart(WEAKENED);
    expect(leftOut()).toHaveLength(3);
    expect(off(BRING)).toBe(false);
  });

  test("T-O9-133 with nothing flagged, the whole change says how many it leaves out", async () => {
    await review(
      card133([
        ["testsAndCheckConfig", false, 4],
        ["rest", false, 6],
      ]),
    );
    expect(heads()).toEqual([
      `${TESTS} · ${COPY.V7one} · ${COPY.V7a("4")}`,
      `${REST} · ${COPY.V7one} · ${COPY.V7a("6")}`,
      `${WHOLE} · ${COPY.V7("2")}`,
    ]);
    expect(leftOut(part(WHOLE))).toEqual([COPY.V7b("5")]);
    expect(leftOut()).toEqual([COPY.V7b("5"), COPY.V7b("5")]);
    await openPart(WHOLE);
    expect(off(BRING)).toBe(false);
    expect(leftOut()).toHaveLength(2);
  });

  test("T-O9-133 at approve a flagged section keeps its count on its own line", async () => {
    await review(card133([["criticalPaths", true, 3]], "approve"));
    const want = [`${CRITICAL} · ${COPY.V7one} · ${COPY.V7a("3")}`];
    expect(heads()).toEqual(want);
    await openPart(CRITICAL);
    expect(heads()).toEqual(want);
    expect(leftOut()).toEqual([]);
  });
});

describe("V4, V5: a long diff on screen", () => {
  const COUNT = 5_000;
  const LINE_PX = 20;
  const PAGE = 15;
  const LONG = ["@@ -0,0 +1 @@"]
    .concat(Array.from({ length: COUNT - 1 }, (_, i) => `+n${String(i + 1)};`))
    .join("\n");
  const RC = rcEv({ level: "inspect", sections: [SEC_CRITICAL] });
  const long = {
    configure: diffs({ "src/auth/a.ts": () => diffOf({ text: LONG }) }),
  };
  const numbers = (pre: Element) =>
    Array.from(pre.textContent.matchAll(/n(\d+);/g)).map((m) => Number(m[1]));
  const box = () => must(part(CRITICAL).querySelector<HTMLElement>("pre"));

  // What stands in for a diff that isn't drawn: a box of empty lines, at most 30.
  const emptyLines = (): number => {
    expect(card().querySelector(".review-patch")).toBeNull();
    expect(box().children).toHaveLength(0);
    expect(box().textContent).toMatch(/^\n{0,30}$/);
    return box().textContent.length;
  };
  const tellAll = (near: boolean) => {
    act(() => {
      for (const tellNear of [...screen9.tell]) {
        tellNear(near);
      }
    });
  };
  const isDrawn = () => {
    expect(box().matches(".review-patch")).toBe(true);
    expect(numbers(box())[0]).toBe(1);
  };

  afterEach(() => {
    screen9.near = true;
  });

  test("T-O9-134 every line shows as it is scrolled to, the last one included", async () => {
    await review(RC, long);
    await openPart(CRITICAL);
    box().style.lineHeight = `${String(LINE_PX)}px`;
    for (let top = 0; top <= COUNT - PAGE; top += PAGE) {
      const at = Math.min(top, COUNT - PAGE);
      box().scrollTop = at * LINE_PX;
      fireEvent.scroll(box());
      const drawn = numbers(box());
      const from = must(drawn[0]);
      expect(drawn).toEqual(drawn.map((_, i) => from + i));
      expect(from).toBeLessThanOrEqual(Math.max(1, at));
      expect(drawn.at(-1)).toBeGreaterThanOrEqual(
        Math.min(COUNT - 1, at + PAGE - 1),
      );
    }
    box().scrollTop = (COUNT - PAGE) * LINE_PX;
    fireEvent.scroll(box());
    expect(numbers(box()).at(-1)).toBe(COUNT - 1);
  });

  test("T-O9-134 a diff off the screen counts, and is drawn once it comes near", async () => {
    screen9.near = false;
    await review(RC, long);
    await openPart(CRITICAL);
    emptyLines();
    expect(off(BRING)).toBe(false);
    tellAll(true);
    isDrawn();
    tellAll(false);
    emptyLines();
    tellAll(true);
    isDrawn();
  });

  const HEADER = PATCH.split("\n").slice(0, 4);
  const MODE = [...HEADER.slice(0, 1), "old mode 100644", "new mode 100755"];
  const added = (n: number) => Array.from({ length: n }, () => "+x");
  test.each([
    ["with git's header lines", [...HEADER, "@@ -1 +1 @@", ...added(5)], 6],
    ["with no hunk", MODE, 2],
    ["of 30 lines", [...HEADER, "@@ -1 +1 @@", ...added(29)], 30],
    ["of more", [...HEADER, "@@ -1 +1 @@", ...added(300)], 30],
  ])(
    "T-O9-135 the empty box of a diff %s has its lines, at most 30",
    async (_, lines, count) => {
      screen9.near = false;
      await review(RC, {
        configure: diffs({
          "src/auth/a.ts": () => diffOf({ text: `${lines.join("\n")}\n` }),
        }),
      });
      await openPart(CRITICAL);
      expect(emptyLines()).toBe(count);
      tellAll(true);
      expect(Math.min(box().children.length, 30)).toBe(count);
      tellAll(false);
      expect(emptyLines()).toBe(count);
    },
  );
});

describe("V6, V7: answers", () => {
  test("T-O9-115 at approve both buttons send their answer, once", async () => {
    for (const [name, answer] of [
      [BRING, "bringBack"],
      [KEEP, "keep"],
    ] as const) {
      const s = await review();
      const d = s.fr.hold("review.answer");
      expect([off(BRING), off(KEEP)]).toEqual([false, false]);
      expect(left()).toBeNull();
      await click(button(card(), name));
      expect([off(BRING), off(KEEP)]).toEqual([true, true]);
      await click(button(card(), KEEP));
      await click(button(card(), BRING));
      expect(answers(s)).toEqual([{ chatId: "c3", cardId: "rv1", answer }]);
      d.resolve({ taskIds: ["t1"], broughtBack: answer === "bringBack" });
      await settle();
      next();
    }
  });

  test("T-O9-115 only the event folds the card, live and replayed", async () => {
    for (const [answer, line] of [
      ["bringBack", COPY.V12[0]],
      ["keep", COPY.V12[1]],
    ] as const) {
      const s = await review(RC_AP, {
        configure: (fr) => {
          fr.on("review.answer", () => ({
            taskIds: ["t1"],
            broughtBack: true,
          }));
        },
      });
      await click(button(card(), answer === "keep" ? KEEP : BRING));
      expect(cards()).toHaveLength(1);
      expect(rowTexts()).not.toContain(line);
      await tell(s, rcAnswered(answer));
      expect(cards()).toEqual([]);
      expect(rowTexts()).toContain(line);
      next();
      await openC3([...DONE, RC_AP, rcAnswered(answer)]);
      expect(cards()).toEqual([]);
      expect(rowTexts()).toContain(line);
      next();
    }
  });

  test("T-O9-115 off while disconnected, and while the chat runs, with its line", async () => {
    const s = await review();
    const both = () => [off(BRING), off(KEEP)];
    await push(s, [conn("reconnecting")]);
    expect(both()).toEqual([true, true]);
    expect(text(card())).not.toContain(COPY.V15);
    await push(s, [UP]);
    expect(both()).toEqual([false, false]);
    await turns(s, "running");
    expect(both()).toEqual([true, true]);
    expect(reads(card(), COPY.V15)).toBe(true);
    await turns(s, "idle");
    expect(both()).toEqual([false, false]);
    expect(text(card())).not.toContain(COPY.V15);
    expect(answers(s)).toEqual([]);
  });

  test("T-O9-115 each refusal shows its line and leaves the card to answer", async () => {
    const lines: string[] = [];
    for (const reason of [
      "sectionsNotOpened",
      "unknownCard",
      "chatBusy",
      "shuttingDown",
    ]) {
      await review(RC_AP, {
        configure: (fr) => {
          fr.on("review.answer", () => {
            throw rpcError(-32602, reason);
          });
        },
      });
      await click(button(card(), BRING));
      lines.push(error());
      expect([off(BRING), off(KEEP)]).toEqual([false, false]);
      expect(before(button(card(), KEEP), exact(card(), error()))).toBe(true);
      next();
    }
    expect(lines.slice(0, 3)).toEqual(COPY.V13);
    expect(lines[3]).not.toBe("");
    expect(lines[3]).not.toMatch(/-326|shuttingDown/);
    expect(COPY.V13).not.toContain(lines[3]);
  });

  test("T-O9-116 it says how to ask for changes, under the buttons", async () => {
    await review();
    expect(before(button(card(), KEEP), exact(card(), COPY.V11))).toBe(true);
  });

  test("T-O9-41 it answers to its buttons only and carries no accent", async () => {
    const s = await review();
    for (const k of ["y", "a", "n", "t", "Enter"]) {
      await key(k, document.body);
    }
    nothingWritten(s);
    expect(card().closest("[data-ask-live]")).toBeNull();
    expect(card().querySelector("[data-ask-live]")).toBeNull();
  });
});

describe("V8: the divider", () => {
  const TWO = rcEv({
    taskIds: ["t1", "t2"],
    tasks: ["t1", "t2"].map((taskId) => ({ taskId, level: "approve" })),
  });
  const BROUGHT: ChatEvent = {
    type: "taskBroughtBack",
    taskIds: ["t1", "t2"],
    paths: ["src/a.ts"],
    branch: "dev",
  };
  const IN_FOLDER = `In ${FOLDER} as uncommitted changes on dev`;
  const HELD = `Couldn't bring this task's changes into ${FOLDER}`;
  const nows = (at: number) => buttons(divider(at), NOW);

  test("T-O9-117 a covered task points to the card; a kept one has its line and Bring back now", async () => {
    const s = await openC3([
      ...START,
      done("t1"),
      RC_AP,
      rcAnswered("keep"),
      done("t2"),
    ]);
    expect(reads(divider(0), COPY.V14[1])).toBe(true);
    expect(nows(0).map((b) => b.disabled)).toEqual([false]);
    expect(text(divider(0))).not.toContain(PLAIN_NOT);
    await tell(s, rcEv({ cardId: "rv2", taskIds: ["t2"] }));
    expect(reads(divider(0), COPY.V14[1])).toBe(true);
    expect(reads(divider(1), COPY.V14[0])).toBe(true);
    expect(nows(1)).toEqual([]);
    await tell(s, rcEv({ ...TWO, cardId: "rv3" }));
    for (const at of [0, 1]) {
      expect(reads(divider(at), COPY.V14[0])).toBe(true);
      expect(text(divider(at))).not.toContain(COPY.V14[1]);
      expect(nows(at)).toEqual([]);
    }
  });

  test("T-O9-117 the pending card's line wins over a held task's", async () => {
    await openC3([...DONE, held(["t1"]), RC_AP]);
    expect(reads(divider(), COPY.V14[0])).toBe(true);
    expect(text(divider())).not.toContain(HELD);
    expect(nows(0)).toEqual([]);
  });

  test("T-O9-117 between the answer and its outcome each task isn't brought back yet, in the window that answered", async () => {
    const s = await openC3([...START, done("t1"), done("t2"), TWO]);
    const d = s.fr.hold("review.answer");
    await click(button(card(), BRING));
    for (const at of [0, 1]) {
      expect(reads(divider(at), COPY.V14[0])).toBe(true);
    }
    await tell(s, rcAnswered("bringBack"));
    for (const at of [0, 1]) {
      expect(reads(divider(at), COPY.V14a)).toBe(true);
      expect(reads(divider(at), PLAIN_NOT)).toBe(false);
      expect(nows(at).map((b) => b.disabled)).toEqual([true]);
      await click(must(nows(at)[0]));
    }
    expect(sent(s, "task.bringBack")).toEqual([]);
    await tell(s, BROUGHT);
    for (const at of [0, 1]) {
      expect(reads(divider(at), IN_FOLDER)).toBe(true);
      expect(text(divider(at))).not.toContain(PLAIN_NOT);
      expect(nows(at)).toEqual([]);
    }
    d.resolve({ taskIds: ["t1", "t2"], broughtBack: true });
    await settle();
    expect(reads(divider(0), IN_FOLDER)).toBe(true);
  });

  test("T-O9-117 another window, or a replay, says the same with the button on", async () => {
    for (const live of [true, false]) {
      const story = [...START, done("t1"), done("t2"), TWO];
      const s = await openC3(
        live ? story : [...story, rcAnswered("bringBack")],
      );
      if (live) {
        await tell(s, rcAnswered("bringBack"));
      }
      for (const at of [0, 1]) {
        expect(reads(divider(at), COPY.V14a)).toBe(true);
        expect(reads(divider(at), PLAIN_NOT)).toBe(false);
        expect(nows(at).map((b) => b.disabled)).toEqual([false]);
      }
      nothingWritten(s);
      next();
    }
  });

  test("T-O9-117 a hold replaces the line, for a task held before too", async () => {
    for (const first of [[], [held(["t1"])]] as ChatEvent[][]) {
      const s = await openC3([...DONE, ...first, RC_AP]);
      await tell(s, rcAnswered("bringBack"));
      expect(reads(divider(), COPY.V14a)).toBe(true);
      expect(text(divider())).not.toContain(HELD);
      await tell(s, held(["t1"]));
      expect(text(divider())).toContain(HELD);
      expect(text(divider())).not.toContain(COPY.V14a);
      expect(nows(0).map((b) => b.disabled)).toEqual([false]);
      next();
    }
  });

  test("T-O9-117 an answer whose write fails leaves the line, the button and the error", async () => {
    const s = await review();
    const d = s.fr.hold("review.answer");
    await click(button(card(), BRING));
    await tell(s, rcAnswered("bringBack"));
    d.reject(new RelayFailure(-32603, "disk full"));
    await settle();
    expect(reads(divider(), COPY.V14a)).toBe(true);
    expect(nows(0).map((b) => b.disabled)).toEqual([false]);
    expect(rowTexts()).toContainEqual(
      expect.stringContaining(COPY.V12[0]) as string,
    );
    expect(error(document.body)).not.toBe("");
    expect(error(document.body)).not.toMatch(/-326|undefined|\[object/);
  });

  test("T-O9-117 a task no answer covers keeps P2.8's line, and a kept one its own", async () => {
    const abandoned = done("t1", { closedAs: "abandoned", by: "user" });
    const s = await openC3([...START, abandoned]);
    expect(reads(divider(), PLAIN_NOT)).toBe(true);
    await tell(s, RC_AP);
    expect(reads(divider(), COPY.V14[0])).toBe(true);
    await tell(s, rcAnswered("keep"));
    expect(reads(divider(), COPY.V14[1])).toBe(true);
    expect(text(divider())).not.toContain(PLAIN_NOT);
  });

  test("T-O9-117 Bring back now that needs a review scrolls to its card once it is drawn", async () => {
    const s = await openC3(
      [...DONE, RC_AP, rcAnswered("keep"), done("t2")],
      "idle",
      {
        configure: (fr) => {
          fr.on("task.bringBack", () => ({
            taskIds: ["t1"],
            broughtBack: false,
            reviewCardId: "rv3",
          }));
        },
      },
    );
    await settle();
    scrolls = [];
    await click(must(nows(0)[0]));
    expect(sent(s, "task.bringBack")).toEqual([{ chatId: "c3" }]);
    expect(scrolls).toEqual([]);
    await tell(s, rcEv({ cardId: "rv3" }));
    expect(cardTop()).toBeGreaterThan(0);
    expect(scrolls).toEqual([cardTop()]);
    await tell(s, done("t9"));
    expect(scrolls).toHaveLength(1);
  });

  test("T-O9-117 an answer that needs a new card scrolls to that one, not to the card it replaced", async () => {
    const s = await review();
    s.fr.on("review.answer", () => ({
      taskIds: ["t1"],
      broughtBack: false,
      reviewCardId: "rv2",
    }));
    scrolls = [];
    await click(button(card(), BRING));
    expect(scrolls).toEqual([]);
    await tell(s, rcEv({ cardId: "rv2" }));
    expect(cards()).toHaveLength(1);
    expect(rowTexts()).toContain(COPY.V12[2]);
    expect([off(BRING), off(KEEP)]).toEqual([false, false]);
    expect(scrolls).toEqual([cardTop()]);
  });
});

describe("V9, V10: waiting and the notification", () => {
  const WAITS: Partial<ChatInfo> = {
    pendingReviewId: "rv1",
    pendingReviewMode: "auto",
  };
  // An idle row that waits for nothing has none (UI-1 SB4).
  const pill = () => {
    const el = chatRow("c3").querySelector(".state");
    return el === null ? null : text(el);
  };
  const ctrlJ = () => press("j", { ctrlKey: true }, document.body);
  const openId = (s: Setup9) => s.store.getSnapshot().openChatId;
  const STORED = [...DONE, RC_AP];
  const N = STORED.length;

  // c1 open; c3 in the list with `info`.
  async function list(info: Partial<ChatInfo>, o: Opts = {}): Promise<Setup9> {
    return open9({
      chats: [o9Info("c1"), o9Info("c3", { lastSeq: N, ...info })],
      stored: { c3: STORED },
      ...o,
    });
  }

  function notified(s: Setup9): unknown[] {
    return s.fr.commands("notify_waiting").map((c) => c.params);
  }

  const answerFirst = (fr: FakeRelay) => {
    fr.on("chat.subscribe", (p) => ({ lastSeq: p.chatId === "c3" ? N : 0 }));
  };

  test("T-O9-118 a pending review shows the pill, and Ctrl+J opens the chat at its card", async () => {
    const s = await list(WAITS, { configure: answerFirst });
    expect(pill()).toBe(PILL);
    scrolls = [];
    await ctrlJ();
    expect(openId(s)).toBe("c3");
    expect(scrolls).toEqual([]);
    await push(
      s,
      STORED.map((e, i) => ev("c3", i + 1, e)),
    );
    expect(cards()).toHaveLength(1);
    expect(cardTop()).toBeGreaterThan(0);
    expect(scrolls).toEqual([cardTop()]);
    nothingWritten(s);
  });

  test("T-O9-118 the same when the chat's events arrive before the subscribe answer (P1.6 S5)", async () => {
    const s = await list(WAITS);
    const d = s.fr.hold("chat.subscribe");
    scrolls = [];
    await ctrlJ();
    await push(
      s,
      STORED.map((e, i) => ev("c3", i + 1, e)),
    );
    expect(cards()).toEqual([]);
    expect(scrolls).toEqual([]);
    d.resolve({ lastSeq: N });
    await settle();
    expect(cards()).toHaveLength(1);
    expect(scrolls).toEqual([cardTop()]);
  });

  test("T-O9-118 not while the chat runs; idle and stopped count", async () => {
    const s = await list({});
    expect(pill()).not.toBe(PILL);
    let seq = N;
    const at = async (state: ChatState, o: Partial<ChatInfo> = WAITS) => {
      seq += 1;
      await push(s, [stateChangedR("c3", state, seq, o)]);
    };
    await at("running");
    expect(pill()).not.toBe(PILL);
    await ctrlJ();
    expect(openId(s)).toBe("c1");
    for (const state of ["stopped", "idle"] as ChatState[]) {
      await at("running");
      await at(state);
      expect(pill(), state).toBe(PILL);
      await ctrlJ();
      expect(openId(s), state).toBe("c3");
      await click(chatRow("c1"));
    }
    await at("idle", {});
    expect(pill()).not.toBe(PILL);
    await ctrlJ();
    expect(openId(s)).toBe("c1");
  });

  test("T-O9-118 a newer state change wins over an older list", async () => {
    const s = await list({});
    const d = s.fr.hold("chat.list");
    await push(s, [
      stateChangedR("c9", "idle", 1),
      stateChangedR("c3", "idle", N + 5, WAITS),
    ]);
    d.resolve({
      chats: [
        o9Info("c1"),
        o9Info("c3", { lastSeq: N }),
        { ...o9Info("c2"), chatId: "c9" },
      ],
      autoAvailability: "on",
    });
    await settle();
    expect(pill()).toBe(PILL);
  });

  test("T-O9-119 a live Auto review asks for one notification", async () => {
    const s = await list({});
    const item = stateChangedR("c3", "idle", N + 1, WAITS);
    await push(s, [item]);
    expect(notified(s)).toEqual([{ pendingAskId: "rv1" }]);
    await push(s, [item, stateChangedR("c3", "idle", N + 2, WAITS)]);
    expect(notified(s)).toHaveLength(1);
    await push(s, [
      stateChangedR("c3", "idle", N + 3, { ...WAITS, pendingReviewId: "rv2" }),
    ]);
    expect(notified(s)).toEqual([
      { pendingAskId: "rv1" },
      { pendingAskId: "rv2" },
    ]);
  });

  test("T-O9-119 none for another mode, an id known at connect, or a replayed card", async () => {
    const ask = await list({});
    await push(ask, [
      stateChangedR("c3", "idle", N + 1, {
        ...WAITS,
        pendingReviewMode: "ask",
      }),
      stateChangedR("c3", "idle", N + 2, {
        pendingReviewId: "rv5",
        pendingReviewMode: "acceptEdits",
      }),
      stateChangedR("c3", "idle", N + 3, { pendingReviewId: "rv6" }),
    ]);
    expect(notified(ask)).toEqual([]);
    next();
    const known = await list(WAITS);
    await push(known, [stateChangedR("c3", "idle", N + 1, WAITS)]);
    await click(chatRow("c3"));
    expect(cards()).toHaveLength(1);
    expect(notified(known)).toEqual([]);
  });

  test("T-O9-119 none for a change applied before the list's answer, then or later", async () => {
    const s = await list({});
    const d = s.fr.hold("chat.list");
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    await push(s, [stateChangedR("c3", "idle", N + 1, WAITS)]);
    d.resolve({
      chats: [o9Info("c1"), o9Info("c3", { lastSeq: N })],
      autoAvailability: "on",
    });
    await settle();
    await push(s, [stateChangedR("c3", "idle", N + 2, WAITS)]);
    expect(notified(s)).toEqual([]);
  });

  test("T-O9-119 a click opens the chat at the card once it is drawn; a gone review opens nothing", async () => {
    const s = await list(WAITS, { stored: { c3: DONE } });
    scrolls = [];
    await push(s, [{ kind: "waitingClicked", pendingAskId: "rv1" }]);
    expect(openId(s)).toBe("c3");
    expect(cards()).toEqual([]);
    expect(scrolls).toEqual([]);
    await tell(s, RC_AP);
    expect(scrolls).toEqual([cardTop()]);
    await push(s, [stateChangedR("c3", "idle", N + 9)]);
    await click(chatRow("c1"));
    await push(s, [{ kind: "waitingClicked", pendingAskId: "rv1" }]);
    expect(openId(s)).toBe("c1");
  });
});

describe("Hygiene and copy", () => {
  test("T-O9-03 a pending card with diffs open keeps nothing outside memory, and adds no timer and no poll", async () => {
    vi.useFakeTimers();
    await openC3(DONE);
    const idle = await appTimerCount();
    const kept = [localStorage.length, sessionStorage.length];
    next();
    const s = await review(RC_IN);
    await readAll();
    expect(await appTimerCount()).toBe(idle);
    const asked = sent(s, "review.diff").length;
    expect(asked).toBe(3);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10 * 60_000);
    });
    expect(sent(s, "review.diff")).toHaveLength(asked);
    expect([localStorage.length, sessionStorage.length]).toEqual(kept);
    next();
    await review(RC_IN);
    expect(parts().map((p) => isOpen(head(p)))).toEqual([false, false, false]);
    expect(off(BRING)).toBe(true);
  });

  test("T-O9-04 a reconnect sends no answer and no reveal, and another window's answer folds the card", async () => {
    const s = await review(RC_IN);
    await readAll();
    s.fr.calls.length = 0;
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(cards()).toHaveLength(1);
    for (const c of s.fr.calls.filter((x) => x.method !== undefined)) {
      expect([
        "chat.list",
        "chat.subscribe",
        "memory.chatNotices",
        "projectConfig.get",
        "provider.hasKey",
        "review.diff",
        "toolServers.list",
      ]).toContain(c.method);
      expect(c.params).not.toHaveProperty("reveal");
    }
    await tell(s, rcAnswered("keep"));
    expect(cards()).toEqual([]);
    expect(rowTexts()).toContain(COPY.V12[1]);
    nothingWritten(s);
  });

  test("T-O9-124 [P] 500 random summaries show exactly as the escaper writes them", async () => {
    const all = randomStrings(500);
    await review(
      rcEv({
        reasons: [],
        tasks: all.map((summary, i) => ({
          taskId: `x${String(i)}`,
          level: "approve",
          summary,
        })),
      }),
    );
    const shown = Array.from(card().querySelectorAll(".review-task")).map(
      (t) => t.textContent,
    );
    expect(shown).toEqual(
      all.map((s, i) => `Task ${String(i + 1)} of 500${COPY.V4}${esc(s)}`),
    );
    for (const mark of card().querySelectorAll(
      ".review-task .gate-reasons *",
    )) {
      expect(mark.textContent).toMatch(/^<U\+[0-9A-F]{4,6}>$/);
    }
  });

  test("T-O9-127 a card with everything open shows no raw name", async () => {
    const s = await review(
      rcEv({
        ...RC_IN,
        reasons: [
          CRIT,
          { row: "judge", detail: "disputed", level: "approve" },
          { row: "minimum", detail: "inspect", level: "inspect" },
        ],
      }),
      {},
      [
        ...START,
        done("t1", {
          gate: gateOf({
            layers: [
              LT_P,
              LJ("disputed", { result: "notDone", reasons: "No." }),
            ],
          }),
        }),
      ],
    );
    await readAll();
    await click(must(card().querySelector(".fold.inline")));
    const raw =
      /zq-model|rv1|\bmodified\b|\binspect\b|\bapprove\b|disputed|minimum\b|reviewCard|keep\b/;
    expect(shownText()).not.toMatch(raw);
    await tell(s, rcAnswered("bringBack"));
    expect(shownText()).not.toMatch(raw);
  });
});
