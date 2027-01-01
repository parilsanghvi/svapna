// @vitest-environment jsdom
// UI-1 RV1 to RV6 and CO4 on the review card, the dividers and the three diffs (ui1-app-fixes-tests.md U1-15, U1-16, U1-18 to U1-23); what the classes look like is checked in scripts/tests/ui-shots.mjs.
import { fireEvent } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { CompletionVerdict } from "../generated/CompletionVerdict";
import type { GateCheck } from "../generated/GateCheck";
import type { GateLayer } from "../generated/GateLayer";
import type { ReviewCardTask } from "../generated/ReviewCardTask";
import type { ScriptView } from "../generated/ScriptView";
import type { TaskGate } from "../generated/TaskGate";
import {
  SC_PIN,
  card as askCard,
  askedA,
  before,
  callOf,
  must,
  paHead,
} from "./a4-fixtures";
import {
  COPY,
  HS,
  HS_SHOWN,
  LC_F,
  LJ,
  LT_P,
  START,
  type Setup9,
  checked,
  click,
  finishedG,
  gateOf,
  next,
  openC3,
  plainText,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";
import { faceOf } from "./harness";

vi.hoisted(() => {
  class Near {
    constructor(private readonly done: (e: object[]) => void) {}
    observe(el: Element) {
      this.done([
        {
          isIntersecting: true,
          boundingClientRect: el.getBoundingClientRect(),
        },
      ]);
    }
    disconnect() {
      return undefined;
    }
  }
  Object.defineProperty(window, "IntersectionObserver", { value: Near });
});

useO9Env(["notify_waiting"]);

type Rv = Extract<ChatEvent, { type: "reviewCard" }>;
type Finished = Partial<Extract<ChatEvent, { type: "taskFinished" }>>;
type Tone = "muted" | "danger" | "strong";

const TONES: Record<string, Tone> = {
  passed: "muted",
  failed: "danger",
  open: "strong",
};
const TICK = "[check]";
const CLOSED = "[chevron-right]";
const OPENED = "[chevron-down]";
const JUDGE = COPY.G10[1];
const AGENT = COPY.V4;

function reviewCard(o: Partial<Rv> = {}): Rv {
  return {
    type: "reviewCard",
    cardId: "rv1",
    taskIds: ["t1"],
    headCommit: "c".repeat(40),
    mode: "auto",
    level: "approve",
    reasons: [],
    tasks: [{ taskId: "t1", level: "approve", summary: "Fixed it." }],
    sections: [],
    ...o,
  };
}

const ANSWERED = (answer: "bringBack" | "keep"): ChatEvent => ({
  type: "reviewCardAnswered",
  cardId: "rv1",
  answer,
});
const BROUGHT: ChatEvent = {
  type: "taskBroughtBack",
  taskIds: ["t1"],
  paths: ["src/a.ts"],
};
const HELD = (reason: "changedSince" | "applyFailed"): ChatEvent => ({
  type: "taskBringBackHeld",
  taskIds: ["t1"],
  reason,
  paths: ["src/a.ts"],
});

function finished(gate: Partial<TaskGate> | null, o: Finished = {}): ChatEvent {
  return finishedG({
    commit: "abcdef1234567",
    ...(gate === null
      ? { checks: "noneRan" as const }
      : { gate: gateOf(gate) }),
    ...o,
  });
}

function divider(): HTMLElement {
  return must(document.querySelector<HTMLElement>(".task-divider"));
}

function title(): string {
  return faceOf(must(divider().querySelector(".task-title")));
}

function reviewed(): HTMLElement {
  return must(document.querySelector<HTMLElement>(".review-card"));
}

// Each result under `root`, in order, with how it is drawn.
function results(root: Element): [string, Tone | undefined][] {
  return Array.from(root.querySelectorAll(".result")).map((r) => [
    text(r),
    TONES[Array.from(r.classList).find((c) => c !== "result") ?? ""],
  ]);
}

function failing(o: Partial<GateCheck>): GateLayer {
  return {
    layer: "tests",
    state: "failed",
    checks: [checked("unit"), checked("e2e", o)],
  };
}

function odd(o: object): GateLayer {
  return { ...LT_P, ...o };
}

const NOT_RUN = (layer: "tests" | "constraints"): GateLayer => ({
  layer,
  state: "notRun",
  reason: "denied",
  checks: [],
});
const G9 = COPY.G9;
const NOT_PASSED: [string, GateLayer, string, Tone][] = [
  [
    "tests failed by exit code",
    failing({ result: "failed", exitCode: 2 }),
    G9.testsFailed("e2e"),
    "danger",
  ],
  [
    "tests timed out",
    failing({ result: "timedOut" }),
    G9.testsFailed("e2e"),
    "danger",
  ],
  [
    "tests couldn't start",
    failing({ result: "couldNotStart" }),
    G9.testsFailed("e2e"),
    "danger",
  ],
  ["constraints failed", LC_F, G9.constraintsFailed("types"), "danger"],
  ["not done", LJ("failed", { result: "notDone" }), G9.notDone, "danger"],
  [
    "still not done",
    LJ("disputed", { result: "notDone" }),
    G9.stillNotDone,
    "danger",
  ],
  ["tests declined", NOT_RUN("tests"), G9.testsNotRun, "strong"],
  [
    "constraints declined",
    NOT_RUN("constraints"),
    G9.constraintsNotRun,
    "strong",
  ],
  ["not sure", LJ("passed", { result: "unsure" }), G9.notSure, "strong"],
  [
    "couldn't run",
    LJ("couldNotRun", { result: "couldNotRun" }),
    G9.couldNotRun,
    "strong",
  ],
  ["stopped", LJ("stopped"), G9.stopped, "strong"],
  ["unknown layer", odd({ layer: "zzz" }), COPY.G9b, "strong"],
  ["unknown state", odd({ state: "zzz" }), COPY.G9b, "strong"],
  [
    "unknown verdict",
    LJ("passed", { result: "zzz" as unknown as CompletionVerdict["result"] }),
    COPY.G9b,
    "strong",
  ],
];

describe("U1-16 strip results (RV1)", () => {
  test("passed and done are muted", async () => {
    await openC3([
      ...START,
      finished({
        layers: [
          LT_P,
          { ...LC_F, state: "passed", checks: [checked("types")] },
          LJ("passed", { result: "done" }),
        ],
      }),
    ]);
    expect(results(divider())).toEqual([
      [G9.testsPassed, "muted"],
      [G9.constraintsPassed, "muted"],
      [G9.done, "muted"],
    ]);
  });

  test.each(NOT_PASSED)("%s", async (_, layer, words, tone) => {
    await openC3([...START, finished({ layers: [layer] })]);
    expect(results(divider())).toEqual([[words, tone]]);
  });

  test("no checks ran and after 2 failed runs aren't results", async () => {
    await openC3([...START, finished(null)]);
    expect(text(divider())).toContain("No checks ran");
    expect(results(divider())).toEqual([]);
    next();
    await openC3([...START, finished({ failedRuns: 2 })]);
    expect(text(divider().querySelector(".fold.inline"))).toContain(
      G9.after("2"),
    );
    expect(results(divider())).toEqual([[G9.testsPassed, "muted"]]);
  });

  test("the opened list draws each check by its own result", async () => {
    await openC3([
      ...START,
      finished({
        layers: [
          {
            layer: "tests",
            state: "failed",
            checks: [
              checked("a"),
              checked("b", { result: "failed", exitCode: 2 }),
              checked("c", { result: "timedOut" }),
              checked("d", { result: "couldNotStart" }),
              checked("e", { result: "stopped" }),
              checked("f", {
                result: "zzz" as unknown as GateCheck["result"],
              }),
            ],
          },
        ],
      }),
    ]);
    await click(must(divider().querySelector(".fold.inline")));
    expect(results(must(divider().querySelector(".gate-detail")))).toEqual([
      ["a · passed · 1 s", "muted"],
      ["b · failed (exit code 2) · 1 s", "danger"],
      ["c · timed out · 1 s", "danger"],
      ["d · couldn't start · 1 s", "danger"],
      ["e · stopped · 1 s", "strong"],
      [`f · ${COPY.G9b} · 1 s`, "strong"],
    ]);
  });
});

const H4 = ["diff --git a/x b/x", "index 1..2 100644", "--- a/x", "+++ b/x"];

type Line = [string, "" | "+" | "-"];

function drawn(pre: Element): Line[] {
  return Array.from(pre.children).map((l) => [
    l.textContent.replace(/\n$/, ""),
    l.classList.contains("add") ? "+" : l.classList.contains("del") ? "-" : "",
  ]);
}

// The review card's one file, opened, with `lines` as its diff.
async function reviewDiff(lines: string[]): Promise<Line[]> {
  await openC3(
    [
      ...START,
      finished({}),
      reviewCard({
        sections: [
          {
            id: "rest",
            kind: "rest",
            flagged: false,
            paths: [{ path: "x", status: "modified" }],
            omitted: 0,
          },
        ],
      }),
    ],
    "idle",
    {
      configure: (fr) => {
        fr.on("review.diff", () => ({
          path: "x",
          status: "modified",
          text: `${lines.join("\n")}\n`,
          binary: false,
          secret: false,
          cut: false,
        }));
      },
    },
  );
  const closed = () =>
    reviewed().querySelector('.review-section button[aria-expanded="false"]');
  for (let at = closed(); at !== null; at = closed()) {
    await click(at);
  }
  return drawn(must(reviewed().querySelector("pre.review-patch")));
}

describe("U1-18 git's header lines (RV2, N2)", () => {
  const plain = (...lines: string[]): Line[] => lines.map((l) => [l, ""]);
  const HUNK: Line[] = [
    ["@@ -1,2 +1,2 @@", ""],
    [" a", ""],
    ["-b", "-"],
    ["+c", "+"],
  ];
  const hunk = HUNK.map(([l]) => l);
  const Y = H4.map((l) => l.replace(/\bx\b/g, "y"));
  test.each<[string, string[], Line[]]>([
    ["a normal edit", [...H4, ...hunk], HUNK],
    [
      "a new file with one line",
      [
        "diff --git a/x b/x",
        "new file mode 100644",
        "index 0..2",
        "--- /dev/null",
        "+++ b/x",
        "@@ -0,0 +1 @@",
        "+one",
      ],
      [...plain("new file mode 100644", "@@ -0,0 +1 @@"), ["+one", "+"]],
    ],
    [
      "an empty new file",
      ["diff --git a/x b/x", "new file mode 100644", "index 0..0"],
      plain("new file mode 100644"),
    ],
    [
      "mode only",
      ["diff --git a/x b/x", "old mode 100644", "new mode 100755"],
      plain("old mode 100644", "new mode 100755"),
    ],
    [
      "rename only",
      [
        "diff --git a/a b/b",
        "similarity index 100%",
        "rename from a",
        "rename to b",
      ],
      plain("similarity index 100%", "rename from a", "rename to b"),
    ],
    [
      "lines like headers inside a hunk",
      [...H4, "@@ -1,3 +1,3 @@", "--- x", "+++ y", " diff --git z", " index 1"],
      [
        ["@@ -1,3 +1,3 @@", ""],
        ["--- x", "-"],
        ["+++ y", "+"],
        [" diff --git z", ""],
        [" index 1", ""],
      ],
    ],
    [
      "two files with hunks",
      [...H4, ...hunk, ...Y, ...hunk],
      [...HUNK, ...HUNK],
    ],
    [
      "a second file with only hidden kinds",
      [...H4, ...hunk, "diff --git a/y b/y", "index 1..2"],
      [...HUNK, ...plain("diff --git a/y b/y", "index 1..2")],
    ],
    ["no diff --git line", ["--- a/x", "+++ b/x", ...hunk], HUNK],
    ["only the four", H4, plain(...H4)],
  ])("%s", async (_, lines, shown) => {
    expect(await reviewDiff(lines)).toEqual(shown);
  });
});

const LOOKALIKES = ["--- a/x", "+++ b/x", "index 1", "diff --git a b"];

async function askEdit(old: string[], now: string[]): Promise<Line[]> {
  await openC3(
    [
      ...paHead(
        callOf("k2", "edit_file", {
          path: "a.txt",
          oldString: old.join("\n"),
          newString: now.join("\n"),
        }),
      ),
      askedA({ tool: "edit_file", summary: "C:\\a.txt" }),
    ],
    "running",
    {},
    { pendingAsk: true },
  );
  return drawn(must(askCard()?.querySelector(".ask-diff")));
}

async function askScript(
  diff: NonNullable<ScriptView["diff"]>,
): Promise<Line[]> {
  await openC3(
    [...paHead(), askedA({ scripts: [{ ...SC_PIN, diff }] })],
    "running",
    {},
    { pendingAsk: true },
  );
  return drawn(must(askCard()?.querySelector(".ask-script-text")));
}

describe("U1-19 nothing else hides lines (RV2, N2)", () => {
  test("an edit's ask card shows lines that look like headers", async () => {
    expect(await askEdit(LOOKALIKES, LOOKALIKES)).toEqual([
      ...LOOKALIKES.map((l) => [`- ${l}`, "-"]),
      ...LOOKALIKES.map((l) => [`+ ${l}`, "+"]),
    ]);
  });

  test("so does a script's diff", async () => {
    const shown = await askScript([
      ...LOOKALIKES.map((l) => ({ op: "del" as const, text: l })),
      ...LOOKALIKES.map((l) => ({ op: "add" as const, text: l })),
      ...LOOKALIKES.map((l) => ({ op: "same" as const, text: l })),
    ]);
    expect(shown).toEqual([
      ...LOOKALIKES.map((l) => [`- ${l}`, "-"]),
      ...LOOKALIKES.map((l) => [`+ ${l}`, "+"]),
      ...LOOKALIKES.map((l) => [l, ""]),
    ]);
  });

  test("300 lines of a hunk are all there, the last ones once scrolled to (O9 V5)", async () => {
    const lines = Array.from({ length: 300 }, (_, i) => `+line ${String(i)}`);
    await reviewDiff([...H4, "@@ -0,0 +1,300 @@", ...lines]);
    const pre = must(reviewed().querySelector<HTMLElement>("pre.review-patch"));
    const seen = new Set(drawn(pre).map(([l]) => l));
    pre.style.lineHeight = "10px";
    pre.scrollTop = 2900;
    fireEvent.scroll(pre);
    drawn(pre).forEach(([l]) => seen.add(l));
    expect(lines.filter((l) => !seen.has(l))).toEqual([]);
  });
});

describe("U1-15 added and removed lines keep their signs (CO4)", () => {
  test("in the review's diff, an edit's card and a script's diff", async () => {
    expect(
      await reviewDiff([...H4, "@@ -1,2 +1,2 @@", " s", "-o", "+n"]),
    ).toEqual([
      ["@@ -1,2 +1,2 @@", ""],
      [" s", ""],
      ["-o", "-"],
      ["+n", "+"],
    ]);
    next();
    expect(await askEdit(["o"], ["n"])).toEqual([
      ["- o", "-"],
      ["+ n", "+"],
    ]);
    next();
    const script = await askScript([
      { op: "same", text: "s" },
      { op: "del", text: "o" },
      { op: "add", text: "n" },
    ]);
    expect(script.map(([l, sign]) => [l.trim().slice(0, 1), sign])).toEqual([
      ["s", ""],
      ["-", "-"],
      ["+", "+"],
    ]);
  });
});

describe("U1-20 the tick (RV3)", () => {
  const passed = finished({});
  test("kept by the user: a tick", async () => {
    await openC3([...START, passed, reviewCard(), ANSWERED("keep")]);
    expect(title()).toBe(`${TICK} Task finished`);
  });

  test.each<[string, string, ChatEvent[]]>([
    ["brought back", "Finished · 2 files changed in beta", [passed, BROUGHT]],
    [
      "no changes, no checks",
      "Finished",
      [finished(null, { filesChanged: 0, commit: null })],
    ],
    [
      "marked done by the user and brought back",
      "Marked done · 2 files changed in beta",
      [finished({}, { by: "user" }), BROUGHT],
    ],
    [
      "passed after 2 failed runs, brought back",
      "Finished · 2 files changed in beta",
      [finished({ failedRuns: 2 }), BROUGHT],
    ],
  ])(
    "%s: one folded line with no tick (P2.6 T1a)",
    async (_, words, events) => {
      await openC3([...START, ...events]);
      expect(title()).toBe(`${CLOSED} ${words}`);
      expect(faceOf(divider())).toBe(`${CLOSED} ${words}`);
    },
  );

  test.each<[string, string, ChatEvent[]]>([
    [
      "abandoned with changes",
      "Closed, edits kept in the private copy",
      [finished(null, { by: "user", closedAs: "abandoned" })],
    ],
    [
      "abandoned without changes",
      "Closed as abandoned",
      [
        finished(null, {
          by: "user",
          closedAs: "abandoned",
          filesChanged: 0,
          commit: null,
        }),
      ],
    ],
    [
      "abandoned, then brought back by hand",
      "Closed as abandoned",
      [finished(null, { by: "user", closedAs: "abandoned" }), BROUGHT],
    ],
    ["covered by a waiting review", "Task finished", [passed, reviewCard()]],
    [
      "answered Bring back, no outcome yet",
      "Task finished",
      [passed, reviewCard(), ANSWERED("bringBack")],
    ],
    ["held", "Task finished", [passed, HELD("changedSince")]],
    ["a failed Bring back", "Task finished", [passed, HELD("applyFailed")]],
    ["changes with no word yet on where they are", "Task finished", [passed]],
  ])("%s: none", async (_, words, events) => {
    await openC3([...START, ...events]);
    expect(title()).toBe(words);
    expect(faceOf(divider())).not.toContain(TICK);
  });

  test.each(NOT_PASSED)(
    "brought back, but the strip says %s: none",
    async (_, layer) => {
      await openC3([...START, finished({ layers: [LT_P, layer] }), BROUGHT]);
      expect(title()).toBe("Task finished");
      expect(faceOf(divider())).not.toContain(TICK);
    },
  );

  test("a discarded task's line has none", async () => {
    await openC3([
      ...START,
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 2, flags: [] },
    ]);
    expect(faceOf(divider())).not.toContain(TICK);
  });
});

describe("U1-21 the tick follows the live state (RV3)", () => {
  const PLAIN = "Task finished";
  const steps: [ChatEvent, string][] = [
    [finished({}), PLAIN],
    [reviewCard(), PLAIN],
    [ANSWERED("bringBack"), PLAIN],
    [HELD("changedSince"), PLAIN],
    [BROUGHT, `${OPENED} Finished · 2 files changed in beta`],
  ];

  async function follow(s: Setup9, list: [ChatEvent, string][]) {
    for (const [event, words] of list) {
      await tell(s, event);
      expect(title(), event.type).toBe(words);
    }
  }

  test("card, answer, held, brought back", async () => {
    await follow(await openC3(START), steps);
    next();
    await openC3([...START, ...steps.map(([e]) => e)]);
    expect(title()).toBe(`${CLOSED} Finished · 2 files changed in beta`);
  });

  test("kept, then a Bring back that is held, then brought back", async () => {
    await follow(await openC3(START), [
      [finished({}), PLAIN],
      [reviewCard(), PLAIN],
      [ANSWERED("keep"), `${TICK} ${PLAIN}`],
      [HELD("changedSince"), PLAIN],
      [BROUGHT, `${OPENED} Finished · 2 files changed in beta`],
    ]);
  });
});

const T2: ReviewCardTask = { taskId: "t2", level: "approve", summary: "Two." };

describe("U1-22 the card's parts (RV4, RV6)", () => {
  const many = Array.from({ length: 100 }, (_, i) => `src/f${String(i)}.ts`);
  const parts = (tasks: ReviewCardTask[]) =>
    reviewCard({
      level: "inspect",
      taskIds: tasks.map((t) => t.taskId),
      tasks,
      reasons: [
        { row: "criticalPath", level: "inspect", paths: many, omitted: 0 },
      ],
      sections: [
        {
          id: "criticalPaths",
          kind: "criticalPaths",
          flagged: true,
          paths: [{ path: "src/f0.ts", status: "modified" }],
          omitted: 0,
        },
      ],
    });
  const T1: ReviewCardTask = {
    taskId: "t1",
    level: "approve",
    summary: "One.",
  };

  test.each([
    ["one task", [T1]],
    ["two tasks", [T1, T2]],
  ])("%s: header, reasons, sections, tasks, buttons", async (_, tasks) => {
    await openC3([
      ...START,
      finished({}),
      ...(tasks.length > 1 ? [finished({}, { taskId: "t2" })] : []),
      parts(tasks),
    ]);
    const c = reviewed();
    const own = Array.from(c.querySelectorAll(".review-task"));
    expect(own).toHaveLength(tasks.length);
    const order = [
      must(c.querySelector("h2")),
      must(c.querySelector(".review-reasons")),
      must(c.querySelector(".review-section")),
      ...own,
      must(c.querySelector(".actions")),
    ];
    order.slice(1).forEach((el, i) => {
      expect(before(must(order[i]), el), String(i)).toBe(true);
    });
    if (tasks.length > 1) {
      expect(own.map((t) => text(t).slice(0, 11))).toEqual([
        "Task 1 of 2",
        "Task 2 of 2",
      ]);
    } else {
      expect(text(c)).not.toMatch(/Task \d+ of/);
    }
    const reasons = text(c.querySelector(".review-reasons"));
    expect(reasons).toContain(COPY.V3.criticalPath);
    for (const path of many) {
      expect(reasons).toContain(path);
    }
  });
});

describe("U1-23 whose words (RV5, N3)", () => {
  // Each label under `root` with the quoted blocks that follow it.
  function quotes(root: Element): [string, string[]][] {
    return Array.from(root.querySelectorAll(".says-label")).map((label) => [
      text(label),
      Array.from(
        must(label.parentElement).querySelectorAll(".gate-reasons"),
      ).map((q) => q.textContent),
    ]);
  }

  const JUDGED = finished({
    layers: [LT_P, LJ("passed", { result: "done", reasons: HS })],
  });
  const SAID: ReviewCardTask = {
    taskId: "t1",
    level: "approve",
    summary: HS,
    agentReview: { level: "approve", reason: HS },
  };

  test("on the card: the strip, the judge's words, then the agent's, each under its label and escaped", async () => {
    await openC3([...START, JUDGED, reviewCard({ tasks: [SAID] })]);
    const task = must(reviewed().querySelector(".review-task"));
    expect(quotes(task)).toEqual([
      [JUDGE, [HS_SHOWN]],
      [AGENT, [HS_SHOWN, HS_SHOWN]],
    ]);
    expect(
      before(
        must(task.querySelector(".fold.inline")),
        must(task.querySelector(".says-label")),
      ),
    ).toBe(true);
    for (const q of task.querySelectorAll(".gate-reasons")) {
      plainText(q);
    }
  });

  test("on an opened divider the judge's words come last", async () => {
    await openC3([...START, JUDGED]);
    expect(quotes(divider())).toEqual([]);
    await click(must(divider().querySelector(".fold.inline")));
    expect(quotes(divider())).toEqual([[JUDGE, [HS_SHOWN]]]);
    expect(text(divider()).endsWith(`${JUDGE}${HS_SHOWN}`)).toBe(true);
    plainText(must(divider().querySelector(".gate-reasons")));
  });

  test("no label without text", async () => {
    await openC3([
      ...START,
      finished({ layers: [LT_P, LJ("passed", { result: "done" })] }),
      reviewCard({ tasks: [{ taskId: "t1", level: "approve" }] }),
    ]);
    expect(quotes(reviewed())).toEqual([]);
    expect(text(reviewed())).not.toContain(AGENT);
    await click(must(divider().querySelector(".fold.inline")));
    expect(quotes(divider())).toEqual([]);
  });
});
