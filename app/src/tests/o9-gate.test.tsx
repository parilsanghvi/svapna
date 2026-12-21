// @vitest-environment jsdom
// O9c PR1: the gate in the chat (o9-app-tests.md T-O9-94 to 96, 98 to 107, and its rows of 03, 04, 41, 124, 126, 127 and 129).
import { act } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatState } from "../generated/ChatState";
import type { CompletionVerdict } from "../generated/CompletionVerdict";
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import type { GateCause } from "../generated/GateCause";
import type { GateCheck } from "../generated/GateCheck";
import type { GateLayer } from "../generated/GateLayer";
import type { TaskGate } from "../generated/TaskGate";
import type { TaskUsage } from "../generated/TaskUsage";
import { USG, askedA, before, must } from "./a4-fixtures";
import {
  HELLO,
  RelayFailure,
  appTimerCount,
  conn,
  ev,
  openFolds,
  push,
  rowTexts,
  rpcError,
  settle,
  shownText,
  stateChanged,
} from "./harness";
import {
  COPY,
  HS,
  HSL,
  HSL_SHOWN,
  HS_SHOWN,
  type Opts,
  type Setup9,
  button,
  chatPane,
  click,
  composerBox,
  key,
  next,
  nothingWritten,
  o9Info,
  open9,
  plainText,
  sent,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

const UP = conn("connected", { daemon: HELLO, notice: null });
const [TRY_AGAIN, MARK_ANYWAY, KEEP] = COPY.G4;
const MARK_DONE = "Mark done";
const ACTIONS = [MARK_DONE, "Close task", "Discard"];
const PLAIN = "Working… · Esc to stop";
const G9 = COPY.G9;

const ASKED: ChatEvent = {
  type: "userMessage",
  messageId: "u1",
  spans: [{ text: "fix it", origin: "typed" }],
};
const WAITING: ChatEvent = {
  type: "taskState",
  taskId: "t1",
  state: "waiting",
};
const START: ChatEvent[] = [
  ASKED,
  { type: "taskState", taskId: "t1", state: "running" },
];

function gStarted(run = 1, taskId = "t1"): ChatEvent {
  return { type: "gateStarted", taskId, run, callId: "f1" };
}

function gProgress(
  layer: string,
  name?: string,
  index?: number,
  count?: number,
  run = 1,
): ChatEvent {
  return {
    type: "gateProgress",
    taskId: "t1",
    run,
    layer,
    name,
    index,
    count,
  } as ChatEvent;
}

function gFinished(run = 1): ChatEvent {
  return {
    type: "gateFinished",
    taskId: "t1",
    run,
    result: "passed",
    layers: [],
  };
}

function gCard(
  o: Partial<Extract<ChatEvent, { type: "gateCard" }>> = {},
): ChatEvent {
  return {
    type: "gateCard",
    taskId: "t1",
    cardId: "k1",
    failedRuns: 2,
    allowance: 2,
    ...o,
  };
}

function gAnswered(answer: GateCardAnswer): ChatEvent {
  return { type: "gateCardAnswered", cardId: "k1", answer };
}

function checked(name: string, o: Partial<GateCheck> = {}): GateCheck {
  return { name, result: "passed", durationMs: 1200, ...o };
}

const LT_P: GateLayer = {
  layer: "tests",
  state: "passed",
  checks: [checked("unit"), checked("e2e", { durationMs: 65_000 })],
};
const LC_F: GateLayer = {
  layer: "constraints",
  state: "failed",
  checks: [
    checked("types", { result: "failed", exitCode: 2, durationMs: 3000 }),
  ],
};

function LJ(
  state: GateLayer["state"],
  verdict?: Partial<CompletionVerdict>,
): GateLayer {
  return {
    layer: "completion",
    state,
    checks: [],
    ...(verdict === undefined
      ? {}
      : { verdict: { result: "done", model: "zq-model", ...verdict } }),
  };
}

function gateOf(o: Partial<TaskGate> = {}): TaskGate {
  return {
    runs: 3,
    failedRuns: 0,
    last: "passed",
    layers: [LT_P],
    changedByChecks: [],
    surface: null,
    ...o,
  };
}

const G_MIX = gateOf({
  failedRuns: 2,
  last: "failed",
  layers: [LT_P, LC_F],
  changedByChecks: [{ path: "src/snap.ts", status: "modified" }],
});

function finishedG(
  o: Partial<Extract<ChatEvent, { type: "taskFinished" }>> = {},
): ChatEvent {
  return {
    type: "taskFinished",
    taskId: "t1",
    by: "agent",
    closedAs: "done",
    filesChanged: 2,
    checks: "ran",
    flags: [],
    ...o,
  };
}

function finishTask(display: string, summary = "Fixed."): ChatEvent[] {
  return [
    {
      type: "toolCall",
      messageId: "m1",
      partIndex: 0,
      callId: "f1",
      name: "finish_task",
      args: { summary },
    },
    {
      type: "toolResult",
      callId: "f1",
      name: "finish_task",
      outcome: "error",
      display,
    },
  ];
}

// c3 (Ask, project beta) with `events` stored, opened and replayed.
async function gate(
  events: ChatEvent[],
  state: ChatState = "idle",
  o: Opts = {},
): Promise<Setup9> {
  return open9({
    chats: [
      o9Info("c1"),
      o9Info("c3", { state, openTask: true, lastSeq: events.length }),
    ],
    stored: { c3: events },
    open: "c3",
    ...o,
  });
}

function lastSeq(s: Setup9): number {
  return must(s.store.getSnapshot().views.c3).lastSeq;
}

async function then(s: Setup9, ...events: ChatEvent[]): Promise<void> {
  const from = lastSeq(s) + 1;
  await push(
    s,
    events.map((e, i) => ev("c3", from + i, e)),
  );
}

async function turns(s: Setup9, state: ChatState): Promise<void> {
  await push(s, [stateChanged("c3", state, lastSeq(s))]);
}

function working(): string {
  return text(document.querySelector(".row.working"));
}

function actions(): string[] {
  return Array.from(
    document.querySelectorAll(".task-actions > .actions button"),
  ).map((b) => text(b));
}

function cards(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(".row.gate-card"));
}

function card(): HTMLElement {
  return must(cards()[0]);
}

function divider(): HTMLElement {
  return must(document.querySelector<HTMLElement>(".task-divider"));
}

function strip(): HTMLButtonElement {
  return must(
    divider().querySelector<HTMLButtonElement>(
      ".task-meta button[aria-expanded]",
    ),
  );
}

function stripText(): string {
  return text(strip()).replace(/^[▸▾]\s*/u, "");
}

async function expanded(): Promise<HTMLElement> {
  expect(strip().getAttribute("aria-expanded")).toBe("false");
  await click(strip());
  expect(strip().getAttribute("aria-expanded")).toBe("true");
  return must(divider().querySelector<HTMLElement>(".gate-detail"));
}

function checkRows(detail: HTMLElement): string[] {
  return Array.from(must(detail.querySelector("ul")).children).map((li) =>
    text(li),
  );
}

// The innermost element whose text is exactly `s`.
function exact(root: Element, s: string): Element {
  const all = Array.from(root.querySelectorAll("*")).filter(
    (e) => e.textContent === s,
  );
  return must(all[all.length - 1]);
}

// Opens a tool's row by its line; returns the row.
async function openTool(line: string): Promise<Element> {
  await openFolds();
  const b = must(
    Array.from(
      document.querySelectorAll<HTMLButtonElement>(".row.tool button"),
    ).find((x) => text(x).endsWith(line)),
  );
  await click(b);
  return must(b.closest(".row"));
}

function result(row: Element): string {
  const pres = row.querySelectorAll("pre");
  return must(pres[pres.length - 1]).textContent;
}

describe("G1: the working line", () => {
  test("T-O9-94, 124 it names the check, escaped", async () => {
    const s = await gate([...START, gStarted()], "running");
    const reads = (line: string) => {
      expect(working()).toBe(`${line} · Esc to stop`);
    };
    reads(COPY.G1.running);
    await then(s, gProgress("tests", "unit", 2, 3));
    reads(COPY.G1.tests("unit", "2", "3"));
    await then(s, gProgress("constraints", "types", 1, 1));
    reads(COPY.G1.constraints("types", "1", "1"));
    await then(s, gProgress("completion"));
    reads(COPY.G1.judge);
    await then(s, gProgress("tests", HS, 1, 3));
    reads(COPY.G1.tests(HS_SHOWN, "1", "3"));
    plainText(must(document.querySelector(".row.working")));
    nothingWritten(s);
  });

  test("T-O9-94, 03 the seconds go on counting on the line's own timer", async () => {
    vi.useFakeTimers();
    const s = await gate(START);
    await turns(s, "running");
    const plain = await appTimerCount();
    await then(s, gStarted(), gProgress("tests", "unit", 1, 2));
    expect(await appTimerCount()).toBe(plain);
    const seconds = () =>
      Number(/ (\d+) s · Esc to stop$/.exec(working())?.[1]);
    const from = seconds();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });
    expect(seconds()).toBe(from + 3);
    expect(working()).toContain(COPY.G1.tests("unit", "1", "2"));
  });

  test("T-O9-94 Esc and Stop each cancel", async () => {
    const s = await gate([...START, gStarted()], "running");
    await key("Escape", document.body);
    await click(button(chatPane(), "Stop"));
    expect(sent(s, "chat.cancel")).toEqual([
      { chatId: "c3" },
      { chatId: "c3" },
    ]);
  });

  const ENDS: [string, ChatEvent][] = [
    ["finished", gFinished()],
    ["stopped", { type: "taskState", taskId: "t1", state: "stopped" }],
    [
      "error",
      { type: "error", kind: "interruptedByRestart", message: "Cut off." },
    ],
    ["task end", finishedG({ gate: gateOf() })],
    ["user message", ASKED],
  ];

  test("T-O9-95 each end of the run clears it, live and replayed", async () => {
    for (const [name, end] of ENDS) {
      const run = [...START, gStarted(), gProgress("tests", "unit", 1, 2)];
      const s = await gate(run, "running");
      expect(working(), name).toContain("unit");
      await then(s, end);
      expect(working(), name).toBe(PLAIN);
      next();
      await gate([...run, end], "running");
      expect(working(), name).toBe(PLAIN);
      next();
    }
  });

  test("T-O9-95 a cut-off gate never shows in a later coding run, whose wait has all three actions", async () => {
    const s = await gate(
      [
        ...START,
        gStarted(),
        gProgress("tests", "unit", 1, 2),
        ...START,
        { type: "messageStarted", messageId: "m9", role: "model" },
      ],
      "running",
    );
    expect(working()).toBe(PLAIN);
    expect(actions()).toEqual([]);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(working()).toBe(PLAIN);
    await then(s, WAITING);
    await turns(s, "idle");
    expect(actions()).toEqual(ACTIONS);
  });

  test("T-O9-95 a progress of an earlier run doesn't rename the line", async () => {
    const s = await gate([...START, gStarted(2)], "running");
    await then(s, gProgress("tests", "old", 1, 1, 1));
    expect(working()).toBe(`${COPY.G1.running} · Esc to stop`);
  });
});

describe("G2: Mark done during a gate", () => {
  test("T-O9-96 it stands alone while the checks run or one waits for an answer", async () => {
    const s = await gate(START, "running");
    expect(actions()).toEqual([]);
    await then(s, gStarted());
    expect(actions()).toEqual([MARK_DONE]);
    await then(s, askedA({ askId: "a1", callId: "f1" }));
    expect(actions()).toEqual([MARK_DONE]);
    await click(button(chatPane(), MARK_DONE));
    expect(sent(s, "task.markDone")).toEqual([{ chatId: "c3" }]);
    await then(s, gFinished());
    expect(actions()).toEqual([]);
    await then(s, WAITING);
    await turns(s, "idle");
    expect(actions()).toEqual(ACTIONS);
  });
});

describe("G4: finish_task's line", () => {
  test("T-O9-98, 124, 126 its line, its arguments and its result show escaped, line breaks kept", async () => {
    const s = await gate([...START, ...finishTask(HS, HS)], "idle", {
      configure: (fr) => {
        fr.on("chat.toolResult", () => ({
          modelCopy: { message: `${HSL}\n${HS}` },
        }));
      },
    });
    const row = await openTool(HS_SHOWN);
    expect(sent(s, "chat.toolResult")).toEqual([{ chatId: "c3", seq: 4 }]);
    expect(result(row)).toBe(`${HSL_SHOWN}\n${HS_SHOWN}`);
    expect(text(row.querySelector("pre"))).toBe(`{ "summary": "${HS_SHOWN}" }`);
    plainText(row);
    expect(s.fr.commands("open_url")).toEqual([]);
  });

  test("T-O9-98, 124 every other tool row's arguments show escaped", async () => {
    await gate([
      ...START,
      {
        type: "toolCall",
        messageId: "m1",
        partIndex: 0,
        callId: "r1",
        name: "read_file",
        args: { path: HS },
      },
      {
        type: "toolResult",
        callId: "r1",
        name: "read_file",
        outcome: "ok",
        display: "read a file",
      },
    ]);
    const row = await openTool("read a file");
    const args = must(row.querySelector("pre"));
    expect(text(args)).toBe(`{ "path": "${HS_SHOWN}" }`);
    plainText(args);
  });

  test("T-O9-98 a run the judge failed: its reasons show escaped in the result, and never on the gate card", async () => {
    const said = (words: string) =>
      `--- start of reasons ---\n${words}\n--- end of reasons ---`;
    await gate(
      [
        ...START,
        ...finishTask(COPY.G13),
        {
          type: "gateFinished",
          taskId: "t1",
          run: 2,
          result: "failed",
          layers: [LJ("failed", { result: "notDone", reasons: HS })],
          failed: { layer: "completion" },
        },
        gCard(),
      ],
      "idle",
      {
        configure: (fr) => {
          fr.on("chat.toolResult", () => ({
            modelCopy: { message: said(HS) },
          }));
        },
      },
    );
    expect(text(card())).toBe(COPY.G3("2") + COPY.G4.join(""));
    expect(shownText()).not.toContain("http://x");
    const row = await openTool(COPY.G13);
    expect(result(row)).toBe(said(HS_SHOWN));
    plainText(row);
    expect(text(card())).toBe(COPY.G3("2") + COPY.G4.join(""));
  });
});

describe("G5 to G8: the gate card", () => {
  test("T-O9-99, 129 its text and its three buttons", async () => {
    const s = await gate([...START, gCard()]);
    expect(text(card())).toBe(COPY.G3("2") + COPY.G4.join(""));
    expect(card().querySelectorAll("a, input, [tabindex]")).toHaveLength(0);
    nothingWritten(s);
    next();
    await gate([...START, gCard({ failedRuns: 1, allowance: 1 })]);
    expect(text(card())).toBe(COPY.G3one + COPY.G4.join(""));
  });

  test("T-O9-41 it answers to its buttons only and carries no accent", async () => {
    const s = await gate([...START, gCard()]);
    for (const k of ["y", "a", "n", "t", "Enter"]) {
      await key(k, document.body);
    }
    nothingWritten(s);
    expect(card().closest("[data-ask-live]")).toBeNull();
    expect(card().querySelector(".primary, [data-ask-live]")).toBeNull();
  });

  test("T-O9-99, 100 each button sends its answer, and the answer folds the card", async () => {
    for (const [name, answer, folded] of [
      [TRY_AGAIN, "tryAgain", COPY.G6[0]],
      [MARK_ANYWAY, "markDone", COPY.G6[1]],
      [KEEP, "keepWorking", COPY.G6[2]],
    ] as const) {
      const s = await gate([...START, gCard()]);
      const d = s.fr.hold("gate.answer");
      await click(button(card(), name));
      expect(sent(s, "gate.answer")).toEqual([
        { chatId: "c3", cardId: "k1", answer },
      ]);
      for (const b of COPY.G4) {
        expect(button(card(), b).disabled).toBe(true);
      }
      await click(button(card(), KEEP));
      expect(sent(s, "gate.answer")).toHaveLength(1);
      d.resolve({});
      await settle();
      await then(s, gAnswered(answer));
      expect(cards()).toEqual([]);
      expect(rowTexts()).toContain(folded);
      expect(document.activeElement === composerBox()).toBe(name === KEEP);
      next();
      await gate([...START, gCard(), gAnswered(answer)]);
      expect(cards()).toEqual([]);
      expect(rowTexts()).toContain(folded);
      next();
    }
  });

  test("T-O9-99 its buttons are off while disconnected", async () => {
    const s = await gate([...START, gCard()]);
    const off = () => COPY.G4.map((b) => button(card(), b).disabled);
    expect(off()).toEqual([false, false, false]);
    await push(s, [conn("reconnecting")]);
    expect(off()).toEqual([true, true, true]);
    await push(s, [UP]);
    expect(off()).toEqual([false, false, false]);
  });

  test("T-O9-100 its task's end, its next gate run or a user message folds it, live and replayed", async () => {
    const folds: ChatEvent[] = [
      finishedG({ by: "user", gate: G_MIX }),
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] },
      gStarted(3),
      ASKED,
    ];
    for (const e of folds) {
      const s = await gate([...START, gCard()]);
      expect(cards()).toHaveLength(1);
      await then(s, e);
      expect(cards()).toEqual([]);
      expect(rowTexts()).toContain(COPY.G6[3]);
      next();
      await gate([...START, gCard(), e]);
      expect(cards()).toEqual([]);
      expect(rowTexts()).toContain(COPY.G6[3]);
      next();
    }
  });

  test("T-O9-100 nothing else folds it, and an answered card keeps its answer", async () => {
    const s = await gate([...START, gCard()]);
    await then(
      s,
      WAITING,
      gStarted(1, "t9"),
      finishedG({ taskId: "t9", gate: gateOf() }),
    );
    expect(cards()).toHaveLength(1);
    await then(s, gAnswered("tryAgain"), gStarted(3), gCard({ cardId: "k2" }));
    expect(cards()).toHaveLength(1);
    expect(rowTexts()).toContain(COPY.G6[0]);
    expect(rowTexts()).not.toContain(COPY.G6[3]);
  });

  test("T-O9-04 a reconnect sends no answer, and another window's answer folds the card", async () => {
    const s = await gate([...START, gCard()]);
    s.fr.calls.length = 0;
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(cards()).toHaveLength(1);
    for (const m of s.fr.calls.flatMap((c) => c.method ?? [])) {
      expect([
        "chat.list",
        "chat.subscribe",
        "projectConfig.get",
        "provider.hasKey",
      ]).toContain(m);
    }
    await then(s, gAnswered("markDone"));
    expect(cards()).toEqual([]);
    expect(rowTexts()).toContain(COPY.G6[1]);
    nothingWritten(s);
  });

  test("T-O9-03 a pending card adds no timer", async () => {
    vi.useFakeTimers();
    await gate(START);
    const idle = await appTimerCount();
    next();
    await gate([...START, gCard()]);
    expect(cards()).toHaveLength(1);
    expect(await appTimerCount()).toBe(idle);
  });

  test("T-O9-101 a plan is the model message above the card; without one the card says so", async () => {
    await gate([
      ...START,
      { type: "messageStarted", messageId: "m2", role: "model" },
      {
        type: "textDelta",
        messageId: "m2",
        partIndex: 0,
        text: "Plan: **fix** the import.",
      },
      { type: "messageEnded", messageId: "m2", finishReason: "STOP" },
      gCard({ plan: "shown" }),
    ]);
    const plan = must(document.querySelector(".row.model"));
    expect(text(plan)).toBe("Plan: fix the import.");
    expect(before(plan, card())).toBe(true);
    expect(text(card())).not.toContain(COPY.G5);
    next();
    await gate([...START, gCard({ plan: "unavailable" })]);
    expect(text(card())).toContain(COPY.G5);
  });

  test("T-O9-102 unknownCard and chatBusy show their lines; the other three show task.markDone's", async () => {
    const s = await gate([...START, gCard()]);
    const refusal = (reason: string) =>
      reason === "commitFailed"
        ? new RelayFailure(-32603, "git said no", { reason })
        : rpcError(-32602, reason);
    const refuse = async (reason: string): Promise<string> => {
      s.fr.on("gate.answer", () => {
        throw refusal(reason);
      });
      await click(button(card(), MARK_ANYWAY));
      expect(button(card(), MARK_ANYWAY).disabled).toBe(false);
      return text(card().querySelector(".ask-error"));
    };
    expect(await refuse("unknownCard")).toBe(COPY.G7[0]);
    expect(await refuse("chatBusy")).toBe(COPY.G7[1]);
    for (const reason of ["workspaceBusy", "commitFailed", "shuttingDown"]) {
      const line = await refuse(reason);
      expect(line).toMatch(/\w{3}/);
      s.fr.on("task.markDone", () => {
        throw refusal(reason);
      });
      await click(button(chatPane(), MARK_DONE));
      expect(text(document.querySelector(".task-actions .task-error"))).toBe(
        line,
      );
      expect(shownText()).not.toContain(reason);
    }
  });
});

describe("G9: notes", () => {
  test("T-O9-103 a retry and a plan request are quiet lines without their model text", async () => {
    await gate([
      ...START,
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "gateRetry",
        text: "ZqRetry-9e",
      },
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "planRequest",
        text: "ZqPlan-9e",
      },
    ]);
    const quiet = Array.from(document.querySelectorAll(".row.quiet"));
    expect(quiet.map((r) => text(r))).toEqual([...COPY.G8]);
    expect(shownText()).not.toMatch(/Zq(Retry|Plan)/);
  });
});

describe("G10: the strip", () => {
  const declined = { state: "notRun", reason: "denied" } as const;
  const odd = (o: object) => ({ ...LT_P, ...o });
  const rows: [string, Partial<TaskGate>, string[]][] = [
    [
      "a failed constraint",
      { layers: [LT_P, LC_F], failedRuns: 2 },
      [G9.testsPassed, G9.constraintsFailed("types"), G9.after("2")],
    ],
    [
      "tests declined",
      { layers: [{ ...LT_P, ...declined, checks: [] }] },
      [G9.testsNotRun],
    ],
    [
      "a test timed out",
      {
        layers: [
          {
            ...LT_P,
            state: "failed",
            checks: [checked("unit"), checked("e2e", { result: "timedOut" })],
          },
        ],
        failedRuns: 1,
      },
      [G9.testsFailed("e2e"), G9.afterOne],
    ],
    [
      "constraints passed",
      { layers: [LT_P, { ...LC_F, state: "passed", checks: [] }] },
      [G9.testsPassed, G9.constraintsPassed],
    ],
    [
      "constraints declined",
      { layers: [LT_P, { ...LC_F, ...declined, checks: [] }] },
      [G9.testsPassed, G9.constraintsNotRun],
    ],
    [
      "judge done",
      { layers: [LT_P, LJ("passed", { result: "done" })] },
      [G9.testsPassed, G9.done],
    ],
    [
      "judge not done",
      { layers: [LJ("failed", { result: "notDone", reasons: "r" })] },
      [G9.notDone],
    ],
    [
      "judge still not done",
      { layers: [LJ("disputed", { result: "notDone", reasons: "r" })] },
      [G9.stillNotDone],
    ],
    [
      "judge unsure",
      { layers: [LJ("disputed", { result: "unsure" })] },
      [G9.notSure],
    ],
    [
      "judge couldn't run",
      {
        layers: [
          LJ("couldNotRun", { result: "couldNotRun", cause: "rateLimited" }),
        ],
      },
      [G9.couldNotRun],
    ],
    ["judge stopped", { layers: [LJ("stopped")] }, [G9.stopped]],
    [
      "an unknown layer",
      { layers: [LT_P, odd({ layer: "lint" })] },
      [G9.testsPassed, COPY.G9b],
    ],
    ["an unknown state", { layers: [odd({ state: "weird" })] }, [COPY.G9b]],
    [
      "an unknown verdict",
      { layers: [LJ("passed", { result: "maybe" as "done" })] },
      [COPY.G9b],
    ],
    [
      "a hostile name",
      { layers: [{ ...LC_F, checks: [checked(HS, { result: "failed" })] }] },
      [G9.constraintsFailed(HS_SHOWN)],
    ],
  ];

  test("T-O9-104, 124, 129 one item per layer, in order, in place of No checks ran", async () => {
    for (const [name, o, items] of rows) {
      await gate([...START, finishedG({ gate: gateOf(o) })]);
      expect(stripText(), name).toBe(items.join(" · "));
      expect(text(divider()), name).not.toContain("No checks ran");
      expect(shownText(), name).not.toMatch(/lint|weird|maybe|rateLimited/);
      plainText(strip());
      next();
    }
  });

  test("T-O9-104 a task whose checks didn't run, or an old record, keeps No checks ran", async () => {
    const old = { ...finishedG(), checks: undefined } as unknown as ChatEvent;
    for (const e of [finishedG({ checks: "noneRan" }), old]) {
      await gate([...START, e]);
      const meta = must(divider().querySelector(".task-meta"));
      expect(text(meta)).toContain("No checks ran");
      expect(meta.querySelectorAll("button")).toHaveLength(0);
      next();
    }
  });
});

describe("G11, G12: the strip expanded", () => {
  test("T-O9-105, 124 each check's name, result and duration, and what the checks changed", async () => {
    const s = await gate([
      ...START,
      finishedG({
        gate: {
          ...G_MIX,
          changedByChecks: [
            ...G_MIX.changedByChecks,
            { path: HS, status: "added" },
          ],
        },
      }),
    ]);
    const calls = s.fr.calls.length;
    const detail = await expanded();
    expect(checkRows(detail)).toEqual([
      `unit · ${COPY.G9a.passed} · 1 s`,
      `e2e · ${COPY.G9a.passed} · 1 min 5 s`,
      `types · ${COPY.G9a.failed("2")} · 3 s`,
    ]);
    const changed = must(exact(detail, COPY.G10[0]).nextElementSibling);
    expect(Array.from(changed.children).map((li) => li.textContent)).toEqual([
      "src/snap.ts",
      HS_SHOWN,
    ]);
    expect(text(detail)).not.toContain(COPY.G10[1]);
    plainText(detail);
    expect(s.fr.calls).toHaveLength(calls);
    await click(strip());
    expect(divider().querySelector(".gate-detail")).toBeNull();
  });

  test("T-O9-105, 124 the other results, and a hostile name", async () => {
    const checks = [
      checked("a", { result: "timedOut", durationMs: 600_000 }),
      checked("b", { result: "couldNotStart", durationMs: 0 }),
      checked("c", { result: "stopped", durationMs: 59_000 }),
      checked(HS),
      checked("d", { result: "weird" as "passed" }),
    ];
    await gate([
      ...START,
      finishedG({ gate: gateOf({ layers: [{ ...LT_P, checks }] }) }),
    ]);
    const detail = await expanded();
    const shown = checkRows(detail);
    expect(shown.slice(0, 4)).toEqual([
      `a · ${COPY.G9a.timedOut} · 10 min 0 s`,
      `b · ${COPY.G9a.couldNotStart} · 0 s`,
      `c · ${COPY.G9a.stopped} · 59 s`,
      `${HS_SHOWN} · ${COPY.G9a.passed} · 1 s`,
    ]);
    expect(shown[4]).toContain(COPY.G9b);
    expect(shown[4]).not.toContain("weird");
    plainText(detail);
  });

  test("T-O9-105 a declined check has no row: the layer's item says it, over the checks that ran before", async () => {
    const layer: GateLayer = {
      ...LT_P,
      state: "notRun",
      reason: "denied",
      checks: [checked("unit")],
    };
    await gate([
      ...START,
      finishedG({ by: "user", gate: gateOf({ layers: [layer] }) }),
    ]);
    expect(stripText()).toBe(G9.testsNotRun);
    const detail = await expanded();
    expect(text(detail)).toBe(`unit · ${COPY.G9a.passed} · 1 s`);
  });

  test("T-O9-105, 124, 126 the judge's reasons show under its label, escaped, line breaks kept", async () => {
    const reasons = `${HSL}\n${HS}`;
    const s = await gate([
      ...START,
      finishedG({
        gate: gateOf({
          layers: [LT_P, LJ("disputed", { result: "notDone", reasons })],
        }),
      }),
    ]);
    expect(text(divider())).not.toContain("line1");
    await expanded();
    const label = exact(divider(), COPY.G10[1]);
    const words = exact(divider(), `${HSL_SHOWN}\n${HS_SHOWN}`);
    expect(before(strip(), label)).toBe(true);
    expect(before(label, words)).toBe(true);
    for (const mark of words.querySelectorAll("*")) {
      expect(mark.textContent).toMatch(/^<U\+[0-9A-F]{4,6}>$/);
    }
    plainText(divider());
    await click(words);
    expect(s.fr.commands("open_url")).toEqual([]);
  });

  test("T-O9-105 with the strip open the judge's reasons are the divider's last lines, below every line of svapna's (E2, N8)", async () => {
    const posing = "Brought back to your folder";
    await gate([
      ...START,
      finishedG({
        flags: ["branchSwitched"],
        usage: USG,
        gate: gateOf({
          layers: [
            LT_P,
            LJ("disputed", { result: "notDone", reasons: posing }),
          ],
          changedByChecks: G_MIX.changedByChecks,
          surface: { flag: "weakening", causes: [{ edit: "inApp" }] },
        }),
      }),
      { type: "taskBroughtBack", taskIds: ["t1"], paths: ["src/snap.ts"] },
    ]);
    expect(text(divider())).not.toContain(posing);
    const detail = await expanded();
    const usage = must(divider().querySelector(".task-usage"));
    await click(button(usage, "Usage"));
    const label = exact(divider(), COPY.G10[1]);
    for (const own of [
      must(detail.querySelector("li")),
      exact(detail, COPY.G10[0]),
      exact(detail, "src/snap.ts"),
      exact(divider(), COPY.G11),
      must(divider().querySelectorAll(".task-flags")[1]),
      must(divider().querySelector(".task-bring-back")),
      must(usage.lastElementChild),
    ]) {
      expect(before(own, label), text(own)).toBe(true);
    }
    expect(text(divider().lastElementChild)).toBe(COPY.G10[1] + posing);
    await click(strip());
    expect(text(divider())).not.toContain(posing);
    expect(text(divider())).not.toContain(COPY.G10[1]);
  });

  test("T-O9-105 a verdict without reasons shows no label", async () => {
    await gate([
      ...START,
      finishedG({
        gate: gateOf({ layers: [LT_P, LJ("passed", { result: "done" })] }),
      }),
    ]);
    await expanded();
    expect(text(divider())).not.toContain(COPY.G10[1]);
  });

  test("T-O9-106 only the user's own edit in the app shows a line", async () => {
    const path: GateCause = {
      path: "tests/a.test.ts",
      status: "modified",
      class: "testFile",
    };
    const rows: [GateCause[], boolean][] = [
      [[path, { edit: "inApp" }], true],
      [[{ edit: "agentWrite" }], false],
      [[{ edit: "outside" }], false],
      [[path], false],
      [[], false],
    ];
    for (const [causes, shows] of rows) {
      await gate([
        ...START,
        finishedG({
          gate: gateOf({ surface: { flag: "weakening", causes } }),
        }),
      ]);
      expect(text(divider()).includes(COPY.G11)).toBe(shows);
      expect(text(divider())).not.toMatch(/agentWrite|outside|a\.test\.ts/);
      next();
    }
  });
});

describe("G13: the usage line's third bucket", () => {
  const completionJudge = {
    calls: 2,
    inputTokens: 9000,
    cachedInputTokens: null,
    outputTokens: 40,
  };

  async function usageLines(usage: TaskUsage): Promise<string[]> {
    await gate([...START, finishedG({ gate: gateOf(), usage })]);
    const all = must(divider().querySelector(".task-usage"));
    await click(button(all, "Usage"));
    return Array.from(all.querySelectorAll("div")).map((d) => text(d));
  }

  test("T-O9-107, 129 it follows the Judge line, or the Agent line when Auto's judge made no call", async () => {
    const auto = await usageLines({ ...USG, completionJudge });
    expect(auto).toHaveLength(3);
    expect(auto[0]).toMatch(/^Agent: 7 calls/);
    expect(auto[1]).toMatch(/^Judge: 5 calls/);
    expect(auto[2]).toBe(COPY.G12("2", "9k", "?", "40"));
    const outside = () => [
      text(divider().querySelector(".task-meta")),
      text(document.querySelector("footer.statusbar")),
    ];
    const shown = outside();
    next();
    const ask = await usageLines({
      ...USG,
      judge: { ...USG.judge, calls: 0, escalations: 0 },
      completionJudge,
    });
    expect(ask).toHaveLength(2);
    expect(ask[1]).toBe(COPY.G12("2", "9k", "?", "40"));
    next();
    const one = await usageLines({
      ...USG,
      completionJudge: { ...completionJudge, calls: 1 },
    });
    expect(one[2]).toBe(COPY.G12one("9k", "?", "40"));
    next();
    expect(await usageLines(USG)).toHaveLength(2);
    expect(outside()).toEqual(shown);
  });
});

describe("E5: copy", () => {
  test("T-O9-127 a gate's whole story with everything open shows no raw name", async () => {
    await gate([
      ...START,
      ...finishTask("checks failed: unit"),
      gCard({ plan: "unavailable" }),
      gAnswered("tryAgain"),
      gStarted(3),
      finishedG({
        gate: gateOf({
          failedRuns: 3,
          layers: [LT_P, LC_F, LJ("couldNotRun", { result: "couldNotRun" })],
          surface: { flag: "weakening", causes: [{ edit: "inApp" }] },
          changedByChecks: G_MIX.changedByChecks,
        }),
      }),
    ]);
    await openFolds();
    await expanded();
    expect(shownText()).not.toMatch(
      /inApp|weakening|zq-model|modified|completionJudge|gateStarted/,
    );
  });
});
