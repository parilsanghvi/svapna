// @vitest-environment jsdom
/// <reference types="vite/client" />
// Tool folds and the closing message (tool-fold-tests.md T-TF-01 to 34 and 37 to 42, [CM] on the display-row builder and [C] against FR) and the handoff note in the window (task-boundary-context-tests.md T-CB-24).
import { act, cleanup, fireEvent } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { TaskClosedAs } from "../generated/TaskClosedAs";
import type { TaskClosedBy } from "../generated/TaskClosedBy";
import type { ToolResultOutcome } from "../generated/ToolResultOutcome";
import { type Row, applyEvent, emptyView } from "../model/chat";
import {
  type DisplayRow,
  closingText,
  displayRows,
  toolGroupLine,
} from "../model/fold";
import CALC7_TEXT from "./fixtures/calc7.jsonl?raw";
import {
  type Setup,
  chatInfo,
  ev,
  foldLines,
  faceOf,
  mockLayout,
  openChat,
  openFolds,
  push,
  raEvents,
  rowTexts,
  rpcError,
  settle,
  setup,
  shownText,
  useComponentEnv,
} from "./harness";

useComponentEnv();

type Args = Record<string, string | number | boolean | null>;

function user(text = "go"): ChatEvent {
  return {
    type: "userMessage",
    messageId: `u-${text}`,
    spans: [{ text, origin: "typed" }],
  };
}

function running(taskId = "t1"): ChatEvent {
  return { type: "taskState", taskId, state: "running" };
}

function tc(callId: string, name: string, args: Args = {}): ChatEvent {
  return {
    type: "toolCall",
    messageId: "m1",
    partIndex: 0,
    callId,
    name,
    args,
  };
}

function tr(
  callId: string,
  name: string,
  outcome: ToolResultOutcome = "ok",
  display = `${name} ${callId}`,
): ChatEvent {
  return { type: "toolResult", callId, name, outcome, display };
}

// One call and its result.
function call(
  callId: string,
  name: string,
  args: Args = {},
  outcome: ToolResultOutcome = "ok",
): ChatEvent[] {
  return [tc(callId, name, args), tr(callId, name, outcome)];
}

function txt(text: string): ChatEvent {
  return { type: "textDelta", messageId: `m-${text}`, partIndex: 0, text };
}

function asked(
  askId: string,
  callId: string,
  alwaysAllow: string | null = "npm test",
): ChatEvent {
  return {
    type: "permissionAsked",
    askId,
    callId,
    tool: "run_shell",
    summary: "npm test",
    reasons: ["defaultAsk"],
    alwaysAllow,
    offers:
      alwaysAllow === null
        ? ["allowOnce", "deny"]
        : ["allowOnce", "alwaysAllow", "deny"],
  };
}

function answered(
  askId: string,
  answer: PermissionAnswer,
  ruleId?: string,
): ChatEvent {
  return ruleId === undefined
    ? { type: "permissionAnswered", askId, answer }
    : { type: "permissionAnswered", askId, answer, ruleId };
}

function cancelled(askId: string): ChatEvent {
  return { type: "permissionCancelled", askId };
}

function undone(askId: string, ruleId: string): ChatEvent {
  return { type: "permissionRuleUndone", askId, ruleId };
}

function initOffer(askId: string, callId: string): ChatEvent {
  return { type: "initGitOffered", askId, callId, folder: "C:\\work\\plain" };
}

function finished(
  by: TaskClosedBy,
  closedAs: TaskClosedAs = "done",
  taskId = "t1",
): ChatEvent {
  return {
    type: "taskFinished",
    taskId,
    by,
    closedAs,
    filesChanged: 1,
    checks: "noneRan",
    flags: [],
  };
}

function stop(): ChatEvent[] {
  return [
    { type: "error", kind: "userStopped", message: "You stopped this answer." },
    {
      type: "taskState",
      taskId: "t1",
      state: "stopped",
      reason: "userStopped",
    },
  ];
}

function note(kind: string | null, text: string): ChatEvent {
  return kind === null
    ? { type: "harnessNote", taskId: "t1", text }
    : ({ type: "harnessNote", taskId: "t1", kind, text } as ChatEvent);
}

// MODELROWS for these events.
function rowsOf(events: ChatEvent[]): Row[] {
  let v = emptyView("c1");
  events.forEach((e, i) => {
    v = applyEvent(v, i + 1, e, 0);
  });
  return v.rows;
}

function shape(list: DisplayRow[]): string[] {
  return list.map((d) => {
    switch (d.kind) {
      case "toolGroup":
        return `${d.open ? "OPEN" : "FOLD"} ${d.group.line}`;
      case "closing":
        return `closing ${d.text}`;
      case "helped":
        return "helped";
      case "ways":
        return `ways ${d.ways.actions.join(" ")}`;
      case "row": {
        const r = d.row;
        const name =
          r.kind === "tool"
            ? `tool ${r.callId}`
            : r.kind === "ask"
              ? `ask ${r.askId}`
              : r.kind;
        return d.inGroup ? `  ${name}` : name;
      }
    }
  });
}

// DROWS with every fold closed.
function closed(events: ChatEvent[], isRunning = false): string[] {
  return shape(displayRows(rowsOf(events), isRunning, {}));
}

// DROWS with every fold open.
function opened(events: ChatEvent[], isRunning = false): string[] {
  return shape(openedRows(rowsOf(events), isRunning));
}

function openedRows(rows: Row[], isRunning: boolean): DisplayRow[] {
  const open: Record<string, true> = {};
  for (const d of displayRows(rows, isRunning, {})) {
    if (d.kind === "toolGroup") {
      open[d.group.id] = true;
    }
  }
  return displayRows(rows, isRunning, open);
}

function line(events: ChatEvent[]): string {
  return toolGroupLine(rowsOf(events));
}

const SHELL: Args = { command: "npm test", description: "runs the tests" };

// The card slice's PA: c1 `list` ok, c2 `run_shell` waiting on a1.
function pa(alwaysAllow: string | null = "npm test"): ChatEvent[] {
  return [
    user("run the tests"),
    running(),
    tc("c1", "list"),
    tc("c2", "run_shell", SHELL),
    tr("c1", "list", "ok", "list . (3 entries)"),
    asked("a1", "c2", alwaysAllow),
  ];
}

// The card slice's IO: c2 `edit_file` waiting on the init offer a1.
function io(): ChatEvent[] {
  return [
    user("edit it"),
    running(),
    tc("c1", "list"),
    tc("c2", "edit_file", { path: "a.txt", oldString: "a", newString: "b" }),
    tr("c1", "list", "ok", "list . (3 entries)"),
    initOffer("a1", "c2"),
  ];
}

// T-TF-01's chat.
function tf01(): ChatEvent[] {
  return [
    user(),
    running(),
    tc("c1", "list"),
    tc("c2", "write_file", { path: "a.txt", content: "x" }),
    tc("c3", "run_shell", SHELL),
    tr("c1", "list"),
    asked("a1", "c2", null),
    answered("a1", "allowOnce"),
    tr("c2", "write_file"),
    asked("a2", "c3"),
    answered("a2", "deny"),
    tr("c3", "run_shell", "error"),
    { type: "messageStarted", messageId: "m2", role: "model" },
    tc("c4", "read_file", { path: "a.txt" }),
    tr("c4", "read_file"),
    { type: "messageEnded", messageId: "m2", finishReason: "STOP" },
    { type: "taskState", taskId: "t1", state: "waiting" },
  ];
}

const ONE_EACH: [string, string, Args][] = [
  ["r", "read_file", { path: "a" }],
  ["l", "list", { path: "b" }],
  ["s", "search", { query: "q" }],
  ["w", "write_file", { path: "c", content: "x" }],
  ["e", "edit_file", { path: "d", oldString: "o", newString: "n" }],
  ["x", "run_shell", SHELL],
  ["m", "mystery_tool", {}],
];

function calls(list: [string, string, Args][]): ChatEvent[] {
  return list.flatMap(([id, name, args]) => call(id, name, args));
}

describe("TF1: what folds [CM]", () => {
  test("T-TF-01 consecutive tool rows and the ask rows between them form one fold, across model messages", () => {
    const events = tf01();
    expect(closed(events)).toEqual([
      "user",
      "FOLD Read 1 file, Listed 1 folder, Wrote 1 file, Ran 1 command · 1 failed",
    ]);
    const inside = opened(events).slice(2);
    const model = rowsOf(events)
      .slice(1)
      .map((r) =>
        r.kind === "tool"
          ? `  tool ${r.callId}`
          : `  ${r.kind} ${r.kind === "ask" ? r.askId : ""}`,
      );
    expect(inside).toEqual(model);
    expect(inside).toEqual([
      "  tool c1",
      "  tool c2",
      "  tool c3",
      "  ask a1",
      "  ask a2",
      "  tool c4",
    ]);
  });

  test("T-TF-02 every other row kind ends the run; taskState never splits", () => {
    const splitters: [string, ChatEvent[]][] = [
      ["user", [user("more")]],
      ["text", [txt("between")]],
      [
        "note",
        [note("reminder", "[svapna harness note, not from the user] r")],
      ],
      ["note", [note("closed", "[svapna harness note, not from the user] c")]],
      [
        "note",
        [note(null, "[svapna harness note, not from the user] cut off")],
      ],
      ["note", [{ type: "layer1Reask", attempt: 1, error: "bad call" }]],
      ["note", [{ type: "resumed", taskId: "t1", cause: "restart" }]],
      ["stop", stop()],
      [
        "retry",
        [{ type: "retrying", attempt: 1, waitSeconds: 5, reason: "transient" }],
      ],
      ["taskEnd", [finished("agent")]],
      [
        "taskDiscarded",
        [
          {
            type: "taskDiscarded",
            taskId: "t1",
            filesDiscarded: 1,
            flags: [],
          },
        ],
      ],
      [
        "proposal",
        [
          {
            type: "onboardingProposal",
            taskId: "t1",
            callId: "k1",
            proposal: {
              test: [],
              constraint: [],
              testFiles: [],
              checkConfig: [],
              criticalPaths: [],
              install: null,
              copyIgnored: [],
            },
          },
        ],
      ],
      [
        "gateCard",
        [
          {
            type: "gateCard",
            taskId: "t1",
            cardId: "k1",
            failedRuns: 2,
            allowance: 2,
          },
        ],
      ],
      [
        "reviewCard",
        [
          {
            type: "reviewCard",
            cardId: "rv1",
            taskIds: ["t1"],
            headCommit: "c".repeat(40),
            mode: "ask",
            level: "approve",
            reasons: [],
            tasks: [],
            sections: [],
          },
        ],
      ],
      [
        "pickedUp",
        [
          {
            type: "caughtUp",
            branch: "main",
            headCommit: "c".repeat(40),
            at: "2026-12-25T10:42:00Z",
            added: [],
            changed: ["a"],
            deleted: [],
            totals: { added: 0, changed: 1, deleted: 0, leftOut: 0 },
            leftOut: [],
          },
        ],
      ],
      [
        "notPickedUp",
        [
          {
            type: "catchUpSkipped",
            reason: "failed",
            since: "2026-12-25T10:42:00Z",
            at: "2026-12-25T11:42:00Z",
          },
        ],
      ],
      [
        "otherBranch",
        [
          {
            type: "folderBranch",
            branch: "feature-x",
            headCommit: "d".repeat(40),
            at: "2026-12-25T10:42:00Z",
            chatBranch: { branch: "main", headCommit: "c".repeat(40) },
            chatBranchGone: false,
          },
        ],
      ],
      [
        "chatMoved",
        [
          {
            type: "chatMoved",
            branch: "feature-x",
            headCommit: "d".repeat(40),
            at: "2026-12-25T10:42:00Z",
          },
        ],
      ],
      [
        "noted",
        [
          {
            type: "remembered",
            itemId: "w0000001",
            spans: [{ text: "/remember a", origin: "typed" }],
          },
        ],
      ],
      [
        "model",
        [
          {
            type: "modelChanged",
            model: "claude-opus-5-6",
            before: "gemini-helium",
          },
        ],
      ],
      [
        "planCard",
        [{ type: "planProposed", taskId: "t1", planId: "p1", text: "a" }],
      ],
      [
        "summary",
        [
          {
            type: "historySummarised",
            taskId: "t1",
            upToSeq: 1,
            text: "a",
            model: "gemini-helium",
          },
        ],
      ],
    ];
    const kinds = new Set<string>();
    for (const [kind, x] of splitters) {
      kinds.add(kind);
      const events = [
        ...call("t1", "read_file", { path: "a" }),
        ...x,
        ...call("t2", "read_file", { path: "b" }),
      ];
      expect(closed(events), kind).toEqual([
        "FOLD Read 1 file",
        kind,
        "FOLD Read 1 file",
      ]);
      expect(opened(events).filter((r) => r === kind)).toEqual([kind]);
    }
    const every: Record<Row["kind"], true> = {
      user: true,
      text: true,
      tool: true,
      retry: true,
      note: true,
      stop: true,
      taskEnd: true,
      taskDiscarded: true,
      proposal: true,
      gateCard: true,
      planCard: true,
      reviewCard: true,
      ask: true,
      pickedUp: true,
      notPickedUp: true,
      otherBranch: true,
      chatMoved: true,
      noted: true,
      model: true,
      agentNote: true,
      summary: true,
    };
    const rowKinds = Object.keys(every);
    // Claude C5 C2: Claude's notes join the tool lines (claude5-notes.test.tsx).
    const joins = ["tool", "ask", "agentNote"];
    expect(rowKinds.filter((k) => !joins.includes(k))).toEqual(
      [...kinds].sort((a, b) => rowKinds.indexOf(a) - rowKinds.indexOf(b)),
    );
    for (const x of [
      [{ type: "taskState", taskId: "t1", state: "waiting" } as ChatEvent],
      [{ type: "messageStarted", messageId: "m9", role: "model" } as ChatEvent],
      [note("handoff", "[svapna harness note, not from the user] h")],
    ]) {
      expect(
        closed([
          ...call("t1", "read_file", { path: "a" }),
          ...x,
          ...call("t2", "read_file", { path: "b" }),
        ]),
      ).toEqual(["FOLD Read 2 files"]);
    }
  });

  test("T-TF-03 a run of one tool row is a fold", () => {
    expect(
      closed([user(), ...call("c1", "read_file", { path: "a" }), txt("done")]),
    ).toEqual(["user", "FOLD Read 1 file", "text"]);
    const b = [
      user(),
      tc("c1", "read_file", { path: "a" }),
      asked("a1", "c1"),
      answered("a1", "allowOnce"),
      tr("c1", "read_file"),
      txt("done"),
    ];
    expect(opened(b)).toEqual([
      "user",
      "OPEN Read 1 file",
      "  tool c1",
      "  ask a1",
      "text",
    ]);
  });

  test("T-TF-04 an answered ask after the last tool row of a run is in its fold", () => {
    const events = [
      user(),
      ...call("c1", "read_file", { path: "a" }),
      tc("c2", "run_shell", SHELL),
      asked("a1", "c2"),
      answered("a1", "deny"),
      tr("c2", "run_shell", "error"),
      txt("after"),
    ];
    expect(closed(events)).toEqual([
      "user",
      "FOLD Read 1 file, Ran 1 command · 1 failed",
      "text",
    ]);
    expect(opened(events)).toEqual([
      "user",
      "OPEN Read 1 file, Ran 1 command · 1 failed",
      "  tool c1",
      "  tool c2",
      "  ask a1",
      "text",
    ]);
  });
});

describe("TF3: the fold line [CM]", () => {
  test("T-TF-09 copy, order and joins", () => {
    expect(line(calls(ONE_EACH))).toBe(
      "Read 1 file, Listed 1 folder, Searched once, Wrote 1 file, Edited 1 file, Ran 1 command, 1 other",
    );
    expect(line(calls([...ONE_EACH].reverse()))).toBe(line(calls(ONE_EACH)));
    const twice = ONE_EACH.flatMap(
      ([id, name, args]): [string, string, Args][] => [
        [`${id}1`, name, { ...args, path: `${id}-1` }],
        [`${id}2`, name, { ...args, path: `${id}-2` }],
      ],
    );
    expect(line(calls(twice))).toBe(
      "Read 2 files, Listed 2 folders, Searched 2 times, Wrote 2 files, Edited 2 files, Ran 2 commands, 2 other",
    );
    expect(
      line(
        calls([
          ["x1", "run_shell", SHELL],
          ["x2", "run_shell", SHELL],
          ["x3", "run_shell", SHELL],
        ]),
      ),
    ).toBe("Ran 3 commands");
    const e = [
      ...call("w", "write_file", { path: "a" }),
      ...call("x", "run_shell", SHELL, "error"),
    ];
    expect(line(e)).toBe("Wrote 1 file, Ran 1 command · 1 failed");
    expect(
      line([...e, asked("a1", "x"), answered("a1", "alwaysAllow", "r1")]),
    ).toBe("Wrote 1 file, Ran 1 command · 1 failed · 1 rule added");
    expect(
      line([
        ...call("w", "write_file", { path: "a" }),
        asked("a1", "w"),
        answered("a1", "alwaysAllow", "r1"),
        asked("a2", "w"),
        answered("a2", "alwaysAllow", "r2"),
      ]),
    ).toBe("Wrote 1 file · 2 rules added");
    expect(
      line([
        ...call("x1", "run_shell", SHELL, "error"),
        ...call("x2", "run_shell", SHELL, "error"),
      ]),
    ).toBe("Ran 2 commands · 2 failed");
  });

  test("T-TF-10 exact names map to kinds; finish_task is never counted", () => {
    expect(
      line([
        ...call("f", "finish_task", { summary: "done" }),
        ...call("r", "read_file", { path: "a" }),
      ]),
    ).toBe("Read 1 file");
    expect(closed(call("f", "finish_task", { summary: "done" }))).toEqual([
      "tool f",
    ]);
    for (const name of [
      "Read_File",
      "read-file",
      "shell",
      "bash",
      "glob",
      "",
    ]) {
      expect(line(call("c", name, { path: "a" })), name).toBe("1 other");
    }
  });

  test("T-TF-11 what counts", () => {
    const read = (
      id: string,
      path: string,
      outcome: ToolResultOutcome = "ok",
    ) => call(id, "read_file", { path }, outcome);
    expect(
      line([...read("a", "a"), ...read("b", "a"), ...read("c", "a")]),
    ).toBe("Read 1 file");
    expect(
      line([...read("a", "a"), ...read("b", "a", "error"), ...read("c", "b")]),
    ).toBe("Read 2 files · 1 failed");
    expect(
      line([
        ...call("l1", "list"),
        ...call("l2", "list", { path: "." }),
        ...call("l3", "list", { includeIgnored: true }),
      ]),
    ).toBe("Listed 1 folder");
    expect(
      line([
        ...call("l1", "list", { path: "src" }),
        ...call("l2", "list", { path: "src/" }),
        ...call("l3", "list", { path: "./src" }),
      ]),
    ).toBe("Listed 3 folders");
    expect(
      line(
        ["1", "2", "3", "4"].flatMap((i) =>
          call(`e${i}`, "edit_file", { path: "a" }),
        ),
      ),
    ).toBe("Edited 1 file");
    expect(
      line([
        ...call("w", "write_file", { path: "a" }),
        ...call("e", "edit_file", { path: "a" }),
      ]),
    ).toBe("Wrote 1 file, Edited 1 file");
    expect(
      line(
        ["1", "2", "3"].flatMap((i) => call(`s${i}`, "search", { query: "q" })),
      ),
    ).toBe("Searched 3 times");
    expect(
      line(["1", "2"].flatMap((i) => call(`x${i}`, "run_shell", SHELL))),
    ).toBe("Ran 2 commands");
    expect(line(["1", "2"].flatMap((i) => call(`m${i}`, "mystery_tool")))).toBe(
      "2 other",
    );
    expect(
      line([
        ...call("w1", "write_file", { path: "a" }),
        ...call("w2", "write_file", { path: "b" }, "notRun"),
      ]),
    ).toBe("Wrote 1 file");
    const h = [
      tc("w1", "write_file", { path: "a" }),
      tc("w2", "write_file", { path: "b" }),
      tr("w1", "write_file"),
    ];
    expect(line(h)).toBe("Wrote 1 file");
    expect(line([...h, tr("w2", "write_file")])).toBe("Wrote 2 files");
    expect(line(call("w", "write_file"))).toBe("Wrote 1 file");
  });

  test("T-TF-12 failed counts every error, finish_task included", () => {
    expect(
      line([...pa(), answered("a1", "deny"), tr("c2", "run_shell", "error")]),
    ).toBe("Listed 1 folder, Ran 1 command · 1 failed");
    expect(
      closed([
        user(),
        ...call("c1", "list"),
        tc("c2", "run_shell", SHELL),
        tc("c3", "write_file", { path: "a" }),
        tr("c2", "run_shell", "error", "interrupted by the user"),
        tr("c3", "write_file", "notRun"),
        ...stop(),
      ]),
    ).toEqual([
      "user",
      "FOLD Listed 1 folder, Ran 1 command · 1 failed",
      "stop",
    ]);
    expect(
      line([
        ...call("r", "read_file", { path: "a" }),
        ...call("f", "finish_task", { summary: "s" }, "error"),
      ]),
    ).toBe("Read 1 file · 1 failed");
    expect(
      line([
        ...call("e", "edit_file", { path: "src/a.txt" }, "error"),
        ...call("f", "finish_task", { summary: "s" }, "notRun"),
      ]),
    ).toBe("Edited 1 file · 1 failed");
  });

  test("T-TF-13 a to d [pending Paril] the rules segment counts live rules only", () => {
    const three = [
      ...call("c", "run_shell", SHELL),
      asked("a1", "c"),
      answered("a1", "alwaysAllow", "r1"),
      asked("a2", "c"),
      answered("a2", "alwaysAllow", "r2"),
      asked("a3", "c"),
      answered("a3", "alwaysAllow", "r3"),
    ];
    expect(line(three)).toBe("Ran 1 command · 3 rules added");
    expect(
      line([
        ...call("c", "run_shell", SHELL),
        asked("a1", "c"),
        answered("a1", "alwaysAllow"),
      ]),
    ).toBe("Ran 1 command");
    expect(
      line([
        ...call("c", "run_shell", SHELL),
        asked("a1", "c"),
        answered("a1", "allowOnce"),
        asked("a2", "c"),
        answered("a2", "deny"),
        asked("a3", "c"),
        cancelled("a3"),
        initOffer("a4", "c"),
        answered("a4", "allowOnce"),
      ]),
    ).toBe("Ran 1 command");
    expect(line([...three, undone("a2", "r2")])).toBe(
      "Ran 1 command · 2 rules added",
    );
    expect(
      line([
        ...three,
        undone("a2", "r2"),
        undone("a1", "r1"),
        undone("a3", "r3"),
      ]),
    ).toBe("Ran 1 command");
  });
});

describe("TF4 to TF6: no counts, running, waiting [CM]", () => {
  test("T-TF-14 an all-zero run shows its tool lines unfolded; a first counted result folds it, keyed by its first row", () => {
    expect(
      closed([
        user(),
        txt("The answer is 4."),
        ...call("f", "finish_task", { summary: "4" }),
        finished("agent"),
      ]),
    ).toEqual(["user", "text", "tool f", "taskEnd"]);
    expect(
      closed([
        user(),
        ...call("e", "edit_file", { path: "a" }, "error"),
        ...call("f1", "finish_task", { summary: "s" }, "notRun"),
        txt("fixing"),
        ...call("w", "write_file", { path: "b" }, "notRun"),
      ]),
    ).toEqual(["user", "FOLD Edited 1 file · 1 failed", "text", "tool w"]);
    const c = [user(), running(), tc("c1", "read_file", { path: "a" })];
    expect(closed(c, true)).toEqual(["user", "tool c1"]);
    expect(closed(call("f", "finish_task", { summary: "s" }, "error"))).toEqual(
      ["FOLD 1 failed"],
    );
    const e = [...c, tr("c1", "read_file")];
    expect(closed(e, true)).toEqual(["user", "FOLD Read 1 file"]);
    const rows = rowsOf(e);
    const fold = displayRows(rows, true, {}).find(
      (d) => d.kind === "toolGroup",
    );
    expect(fold?.kind === "toolGroup" ? fold.group.id : null).toBe(
      rows.find((r) => r.kind === "tool")?.id,
    );
  });

  test("T-TF-15 counts grow live; the first pending call shows once, outside the fold", () => {
    const head = [
      user(),
      running(),
      tc("c1", "read_file", { path: "a" }),
      tc("c2", "write_file", { path: "b" }),
      tc("c3", "run_shell", SHELL),
    ];
    expect(closed(head, true)).toEqual([
      "user",
      "tool c1",
      "tool c2",
      "tool c3",
    ]);
    const one = [...head, tr("c1", "read_file")];
    expect(closed(one, true)).toEqual(["user", "FOLD Read 1 file", "tool c2"]);
    const two = [...one, tr("c2", "write_file")];
    expect(closed(two, true)).toEqual([
      "user",
      "FOLD Read 1 file, Wrote 1 file",
      "tool c3",
    ]);
    const three = [...two, tr("c3", "run_shell")];
    expect(closed(three, true)).toEqual([
      "user",
      "FOLD Read 1 file, Wrote 1 file, Ran 1 command",
    ]);
    const open = opened(one, true);
    expect(open.filter((r) => r.endsWith("tool c2"))).toEqual(["tool c2"]);
    expect(open.indexOf("tool c2")).toBeGreaterThan(
      open.indexOf("OPEN Read 1 file"),
    );
    expect(open.filter((r) => r.startsWith("  "))).toEqual([
      "  tool c1",
      "  tool c3",
    ]);
  });

  test("T-TF-16 no pending line when the chat is not running", () => {
    const events = [
      user(),
      tc("c1", "read_file", { path: "a" }),
      tc("c2", "read_file", { path: "b" }),
      tr("c1", "read_file"),
    ];
    expect(closed(events, false)).toEqual(["user", "FOLD Read 1 file"]);
    expect(opened(events, false)).toEqual([
      "user",
      "OPEN Read 1 file",
      "  tool c1",
      "  tool c2",
    ]);
    expect(closed(events, true)).toEqual([
      "user",
      "FOLD Read 1 file",
      "tool c2",
    ]);
  });

  test("T-TF-17 a waiting card is never inside a fold, closed, open or long", () => {
    expect(closed(pa(), true)).toEqual([
      "user",
      "FOLD Listed 1 folder",
      "tool c2",
      "ask a1",
    ]);
    expect(opened(pa(), true)).toEqual([
      "user",
      "OPEN Listed 1 folder",
      "  tool c1",
      "tool c2",
      "ask a1",
    ]);
    const long = [
      user(),
      running(),
      ...Array.from({ length: 40 }, (_, i) =>
        call(`h${String(i)}`, "read_file", { path: `f${String(i)}` }),
      ).flat(),
      tc("c2", "run_shell", SHELL),
      asked("a1", "c2"),
    ];
    expect(closed(long, true)).toEqual([
      "user",
      "FOLD Read 40 files",
      "tool c2",
      "ask a1",
    ]);
    expect(opened(long, true).slice(-2)).toEqual(["tool c2", "ask a1"]);
  });

  test("T-TF-19 once answered, the card's line joins the fold after c2's place in MODELROWS", () => {
    const allow = [...pa(), answered("a1", "allowOnce")];
    expect(closed(allow, true)).toEqual([
      "user",
      "FOLD Listed 1 folder",
      "tool c2",
    ]);
    expect(opened(allow, true)).toEqual([
      "user",
      "OPEN Listed 1 folder",
      "  tool c1",
      "  ask a1",
      "tool c2",
    ]);
    expect(line([...allow, tr("c2", "run_shell")])).toBe(
      "Listed 1 folder, Ran 1 command",
    );
    const rule = [
      ...pa(),
      answered("a1", "alwaysAllow", "r1"),
      tr("c2", "run_shell"),
    ];
    expect(line(rule)).toBe("Listed 1 folder, Ran 1 command · 1 rule added");
    expect(line([...rule, undone("a1", "r1")])).toBe(
      "Listed 1 folder, Ran 1 command",
    );
    expect(
      line([...pa(), answered("a1", "deny"), tr("c2", "run_shell", "error")]),
    ).toBe("Listed 1 folder, Ran 1 command · 1 failed");
    expect(
      closed(
        [...pa(), cancelled("a1"), tr("c2", "run_shell", "notRun"), ...stop()],
        true,
      ),
    ).toEqual(["user", "FOLD Listed 1 folder", "stop"]);
  });

  test("T-TF-20 a waiting init offer is outside the fold; answered, it joins and adds no rule", () => {
    expect(closed(io(), true)).toEqual([
      "user",
      "FOLD Listed 1 folder",
      "tool c2",
      "ask a1",
    ]);
    const yes = [...io(), answered("a1", "allowOnce"), tr("c2", "edit_file")];
    expect(opened(yes, true)).toEqual([
      "user",
      "OPEN Listed 1 folder, Edited 1 file",
      "  tool c1",
      "  tool c2",
      "  ask a1",
    ]);
  });

  test("T-TF-33 a waiting card or init offer is never hidden, at every seq", () => {
    const fixtures = [
      pa(),
      pa(null),
      io(),
      tf01(),
      [
        ...pa(),
        answered("a1", "alwaysAllow", "r1"),
        tc("c3", "run_shell", SHELL),
        asked("a2", "c3"),
        cancelled("a2"),
        tr("c2", "run_shell"),
        tr("c3", "run_shell", "notRun"),
      ],
    ];
    for (const events of fixtures) {
      for (let n = 1; n <= events.length; n += 1) {
        const rows = rowsOf(events.slice(0, n));
        for (const isRunning of [true, false]) {
          for (const shown of [
            displayRows(rows, isRunning, {}),
            openedRows(rows, isRunning),
          ]) {
            for (const r of rows) {
              if (r.kind !== "ask" || r.status.state !== "waiting") {
                continue;
              }
              const at = shown.findIndex(
                (d) => d.kind === "row" && d.row === r,
              );
              expect(at, `${String(n)} ${r.askId}`).toBeGreaterThanOrEqual(0);
              const d = shown[at];
              expect(d?.kind === "row" && d.inGroup).toBe(false);
              expect(
                shown.slice(at + 1).some((x) => x.kind === "row" && x.inGroup),
              ).toBe(false);
            }
          }
        }
      }
    }
  });
});

describe("TC: the closing message [CM]", () => {
  const SUMMARY = "Fixed **a**.\n\n- one\n- two";

  function closedTask(summary: unknown = SUMMARY): ChatEvent[] {
    return [
      user(),
      running(),
      ...call("c1", "edit_file", { path: "a" }),
      tc("c2", "finish_task", { summary } as Args),
      finished("agent"),
      tr("c2", "finish_task", "ok", "finished the task (1 file)"),
      { type: "taskState", taskId: "t1", state: "finished" },
    ];
  }

  test("T-TF-21 a finish_task close shows its summary above the divider; finish_task stays in the fold", () => {
    expect(closed(closedTask())).toEqual([
      "user",
      "FOLD Edited 1 file",
      `closing ${SUMMARY}`,
      "taskEnd",
    ]);
    expect(opened(closedTask())).toEqual([
      "user",
      "OPEN Edited 1 file",
      "  tool c1",
      "  tool c2",
      `closing ${SUMMARY}`,
      "taskEnd",
    ]);
  });

  test("T-TF-22 a: no closing message until finish_task's result is ok", () => {
    const events = closedTask();
    expect(closed(events.slice(0, 6))).toEqual([
      "user",
      "FOLD Edited 1 file",
      "taskEnd",
    ]);
    expect(closed(events.slice(0, 7))).toEqual(closed(events));
  });

  test("T-TF-23 which finish_task's summary", () => {
    const a = [
      user(),
      running(),
      ...call("e1", "edit_file", { path: "a" }, "error"),
      ...call("f1", "finish_task", { summary: "first" }, "notRun"),
      ...call("e2", "edit_file", { path: "a" }),
      tc("f2", "finish_task", { summary: "second" }),
      finished("agent"),
      tr("f2", "finish_task"),
    ];
    expect(closed(a).filter((r) => r.startsWith("closing"))).toEqual([
      "closing second",
    ]);
    const b = [
      user(),
      running(),
      ...call("e1", "edit_file", { path: "a" }),
      tc("f1", "finish_task", { summary: "x" }),
      tc("f2", "finish_task", { summary: "y" }),
      finished("agent"),
      tr("f1", "finish_task"),
      tr("f2", "finish_task", "notRun"),
    ];
    expect(closed(b).filter((r) => r.startsWith("closing"))).toEqual([
      "closing x",
    ]);
    const task = (n: string): ChatEvent[] => [
      user(`go ${n}`),
      running(`t${n}`),
      ...call(`e${n}`, "edit_file", { path: n }),
      tc(`f${n}`, "finish_task", { summary: `summary ${n}` }),
      finished("agent", "done", `t${n}`),
      tr(`f${n}`, "finish_task"),
    ];
    expect(closed([...task("1"), ...task("2")])).toEqual([
      "user",
      "FOLD Edited 1 file",
      "closing summary 1",
      "taskEnd",
      "user",
      "FOLD Edited 1 file",
      "closing summary 2",
      "taskEnd",
    ]);
  });

  test("T-TF-24 no closing message", () => {
    const body = [user(), running(), ...call("e", "edit_file", { path: "a" })];
    const rows: ChatEvent[][] = [
      [
        ...body,
        ...call("f", "finish_task", { summary: "s" }, "notRun"),
        finished("user"),
      ],
      [...body, finished("user", "abandoned")],
      [
        ...body,
        { type: "taskDiscarded", taskId: "t1", filesDiscarded: 2, flags: [] },
      ],
      closedTask(4),
      closedTask(null),
      [
        ...body,
        tc("f", "finish_task"),
        finished("agent"),
        tr("f", "finish_task"),
      ],
      [
        ...body,
        txt("Here is what I found…"),
        tc("f", "finish_task", { summary: "s" }),
        finished("agent"),
        tr("f", "finish_task"),
      ],
      [
        ...body,
        ...call("f", "finish_task", { summary: "s" }, "error"),
        ...stop(),
      ],
    ];
    for (const events of rows) {
      expect(closed(events).filter((r) => r.startsWith("closing"))).toEqual([]);
    }
  });

  test("T-TF-25 an opening line does not cancel the closing message; text with finish_task alone does", () => {
    const close = (events: ChatEvent[]) => [
      ...events,
      tc("f", "finish_task", { summary: "done" }),
      finished("agent"),
      tr("f", "finish_task"),
    ];
    expect(
      closed(
        close([
          user(),
          running(),
          txt("I'll start by reading the files."),
          ...call("r", "read_file", { path: "a" }),
        ]),
      ),
    ).toContain("closing done");
    expect(
      closed(
        close([
          user(),
          running(),
          txt("Checking."),
          ...call("x", "run_shell", SHELL),
        ]),
      ),
    ).toContain("closing done");
    expect(
      closed(close([user(), running(), txt("The answer is 4.")])),
    ).not.toContain("closing done");
    const rows = rowsOf(close([user(), running(), txt("only text")]));
    expect(closingText(rows, rows.length - 1)).toBeNull();
  });
});

type StopKind = Extract<ChatEvent, { type: "error" }>["kind"];

function cut(kind: StopKind, taskId = "t1"): ChatEvent[] {
  return [
    { type: "error", kind, message: `stopped: ${kind}` },
    { type: "taskState", taskId, state: "stopped", reason: kind },
  ];
}

const RESTART: ChatEvent[] = [
  ...cut("interruptedByRestart"),
  { type: "resumed", taskId: "t1" },
  running(),
  note(null, "[svapna harness note, not from the user] cut off"),
];
const PROVIDER: ChatEvent[] = [
  ...cut("transient"),
  { type: "resumed", taskId: "t1", cause: "providerError" },
  running(),
  note(null, "[svapna harness note, not from the user] provider"),
];
const USERSTOP = cut("userStopped");
const EDIT = call("e", "edit_file", { path: "a" });

function alone(files = 1, taskId = "t1", summary = "SUM"): ChatEvent[] {
  return [
    tc(`f-${taskId}`, "finish_task", { summary }),
    { ...finished("agent", "done", taskId), filesChanged: files } as ChatEvent,
    tr(`f-${taskId}`, "finish_task"),
    { type: "taskState", taskId, state: "finished" },
  ];
}

const byHarness = (): ChatEvent[] => [
  { ...finished("harness"), filesChanged: 0 } as ChatEvent,
  { type: "taskState", taskId: "t1", state: "finished" },
];

// The words of the chat in order; a stop, a note or a fold by its kind.
function told(events: ChatEvent[]): string[] {
  return displayRows(rowsOf(events), false, {}).map((d) => {
    if (d.kind === "closing") {
      return `closing ${d.text}`;
    }
    if (d.kind !== "row") {
      return d.kind;
    }
    const r = d.row;
    return r.kind === "text"
      ? `text ${r.text}`
      : r.kind === "user"
        ? `user ${r.spans.map((x) => x.text).join("")}`
        : r.kind;
  });
}

const START: ChatEvent[] = [user(), running()];

describe("TC2, AO4: only text after the last stop and the user's last message is the answer [CM]", () => {
  test.each<[string, ChatEvent[], string[]]>([
    [
      "a restart",
      [txt("half"), ...RESTART],
      ["text half", "stop", "note", "note", "toolGroup"],
    ],
    [
      "a provider error",
      [txt("half"), ...PROVIDER],
      ["text half", "stop", "note", "note", "toolGroup"],
    ],
    [
      "the user's Stop, then a message",
      [txt("half"), ...USERSTOP, user("go on"), running()],
      ["text half", "stop", "user go on", "toolGroup"],
    ],
    [
      "a tool, then a restart",
      [...EDIT, txt("half"), ...RESTART],
      ["toolGroup", "text half", "stop", "note", "note", "toolGroup"],
    ],
    [
      "two restarts",
      [txt("half"), ...RESTART, txt("again"), ...RESTART],
      [
        "text half",
        "stop",
        "note",
        "note",
        "text again",
        "stop",
        "note",
        "note",
        "toolGroup",
      ],
    ],
    [
      "a whole answer, then a provider error",
      [
        txt("whole"),
        { type: "messageEnded", messageId: "m-whole", finishReason: "STOP" },
        ...PROVIDER,
      ],
      ["text whole", "stop", "note", "note", "toolGroup"],
    ],
  ])("T-TF-37 text before %s: the summary shows", (_, events, rows) => {
    const all = told([...START, ...events, ...alone()]);
    const shown = all.map((r) => (r === "tool" ? "toolGroup" : r));
    expect(shown).toEqual(["user go", ...rows, "closing SUM", "taskEnd"]);
  });

  test("T-TF-37 g blank text after a restart is no answer", () => {
    const all = told([
      ...START,
      txt("half"),
      ...RESTART,
      txt(" \n "),
      ...alone(),
    ]);
    expect(all.slice(-2)).toEqual(["closing SUM", "taskEnd"]);
  });

  test.each<[string, ChatEvent[], string[]]>([
    [
      "a question and its reply",
      [txt("Blue?"), user("yes"), running()],
      ["text Blue?", "user yes"],
    ],
    [
      "a tool, a question and its reply",
      [...EDIT, txt("Blue?"), user("yes"), running()],
      ["text Blue?", "user yes"],
    ],
    [
      "two questions and replies",
      [
        txt("Blue?"),
        user("yes"),
        running(),
        txt("Dark?"),
        user("no"),
        running(),
      ],
      ["text Blue?", "user yes", "text Dark?", "user no"],
    ],
  ])("T-TF-38 %s: the summary shows", (_, events, words) => {
    const all = told([...START, ...events, ...alone()]);
    expect(all.slice(-2)).toEqual(["closing SUM", "taskEnd"]);
    expect(all.filter((r) => /^(text|user) /.test(r))).toEqual([
      "user go",
      ...words,
    ]);
    expect(all.filter((r) => r.startsWith("closing"))).toHaveLength(1);
  });

  test.each<[string, ChatEvent[]]>([
    ["a restart", [txt("half"), ...RESTART, txt("NEW")]],
    [
      "the user's Stop and a message",
      [txt("half"), ...USERSTOP, user("go on"), running(), txt("NEW")],
    ],
    ["a message", [txt("Blue?"), user("yes"), running(), txt("NEW")]],
    [
      "a provider error and a tool",
      [txt("half"), ...PROVIDER, ...EDIT, txt("NEW")],
    ],
    [
      "a restart, in finish_task's own message",
      [
        txt("half"),
        ...RESTART,
        { type: "textDelta", messageId: "m1", partIndex: 0, text: "NEW" },
      ],
    ],
  ])("T-TF-39 new text after %s: the summary stays hidden", (_, events) => {
    const all = told([...START, ...events, ...alone()]);
    expect(all.filter((r) => r === "text NEW")).toHaveLength(1);
    expect(all.join("|")).not.toContain("SUM");
    expect(all.at(-1)).toBe("taskEnd");
  });

  test("T-TF-39 f a tool after the new text: the summary shows", () => {
    const all = told([
      ...START,
      txt("half"),
      ...RESTART,
      txt("NEW"),
      ...EDIT,
      ...alone(),
    ]);
    expect(all.slice(-2)).toEqual(["closing SUM", "taskEnd"]);
  });

  test.each<[string, ChatEvent[]]>([
    ["a reminder", [note("reminder", "still open")]],
    ["a note with no kind", [note(null, "a note")]],
    [
      "a finish_task that failed",
      call("f0", "finish_task", { summary: "early" }, "error"),
    ],
    [
      "a retry",
      [{ type: "retrying", attempt: 1, waitSeconds: 5, reason: "transient" }],
    ],
  ])("T-TF-40 %s after the answer changes nothing", (_, between) => {
    const all = told([...START, txt("whole"), ...between, ...alone()]);
    expect(all.filter((r) => r.startsWith("closing"))).toEqual([]);
    expect(all).toContain("text whole");
    expect(all.at(-1)).toBe("taskEnd");
  });

  test.each<[string, ChatEvent[], string[]]>([
    [
      "cut off, then finish_task alone",
      [txt("half"), ...RESTART, ...alone(0)],
      ["closing SUM", "taskEnd"],
    ],
    [
      "a question, a reply, then finish_task alone",
      [txt("Blue?"), user("yes"), running(), ...alone(0)],
      ["closing SUM", "taskEnd"],
    ],
    [
      "cut off, a message, closed by svapna",
      [txt("half"), ...USERSTOP, user("go on"), running(), ...byHarness()],
      ["taskEnd"],
    ],
    [
      "cut off, then an answer, closed by svapna",
      [txt("half"), ...RESTART, txt("NEW"), ...byHarness()],
      [],
    ],
    [
      "cut off, then an answer, then finish_task",
      [txt("half"), ...RESTART, txt("NEW"), ...alone(0)],
      [],
    ],
    [
      "a reply, then an answer, closed by svapna",
      [txt("Blue?"), user("yes"), running(), txt("NEW"), ...byHarness()],
      [],
    ],
    [
      "an answer, a reminder, then finish_task",
      [txt("whole"), note("reminder", "still open"), ...alone(0)],
      [],
    ],
  ])("T-TF-41 nothing changed: %s", (_, events, end) => {
    const all = told([...START, ...events]);
    expect(all.filter((r) => /^(closing |taskEnd)/.test(r))).toEqual(end);
  });

  test("T-TF-42 a, b another task's stop and answer don't count", () => {
    const second: ChatEvent[] = [
      user("next"),
      running("t2"),
      txt("whole"),
      ...alone(1, "t2", "SUM 2"),
    ];
    const a = told([...START, txt("half"), ...RESTART, ...alone(), ...second]);
    expect(a.filter((r) => /^(closing |taskEnd|user )/.test(r))).toEqual([
      "user go",
      "closing SUM",
      "taskEnd",
      "user next",
      "taskEnd",
    ]);
    const first = [...START, txt("whole"), ...alone()];
    const before = told(first);
    const later = told([
      ...first,
      user("next"),
      running("t2"),
      txt("half"),
      ...cut("userStopped", "t2"),
    ]);
    expect(before.join("|")).not.toContain("SUM");
    expect(later.slice(0, before.length)).toEqual(before);
    expect(later.join("|")).not.toContain("SUM");
  });
});

describe("T-CB-24: the handoff note [CM]", () => {
  test("a handoff note adds no row; a kind the app doesn't know still shows", () => {
    const ra = raEvents("c1")
      .map((b) =>
        b.kind === "notification"
          ? (b.params as { event: ChatEvent }).event
          : null,
      )
      .filter((e): e is ChatEvent => e !== null);
    const handoff = note(
      "handoff",
      "[svapna harness note, not from the user] The previous task is finished. File contents and long results from earlier tasks are shortened.",
    );
    expect(rowsOf([...ra, finished("agent"), handoff])).toEqual(
      rowsOf([...ra, finished("agent")]),
    );
    const later = rowsOf([...ra, note("laterKind", "a later note")]);
    expect(later.at(-1)).toEqual({
      kind: "note",
      id: `s${String(ra.length + 1)}`,
      text: "a later note",
    });
  });
});

describe("T-D9-45: a /remember [CM]", () => {
  test("it is one row of its own in the chat", () => {
    const said = {
      type: "remembered",
      itemId: "w0000001",
      spans: [{ text: "/remember Use pnpm, not npm.", origin: "typed" }],
    } as ChatEvent;
    expect(rowsOf([said])).toEqual([
      {
        kind: "noted",
        id: "s1",
        itemId: "w0000001",
        text: "Use pnpm, not npm.",
      },
    ]);
  });
});

// [C] against FR.

async function chatWith(
  events: ChatEvent[],
  state: "idle" | "running" | "stopped" = "idle",
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [chatInfo("c1", state, 0)];
    fr.on("chat.toolResult", (p) => ({
      modelCopy: { output: `OUT-${String(p.seq)}` },
    }));
  });
  await openChat(s, "c1");
  await push(
    s,
    events.map((e, i) => ev("c1", i + 1, e)),
  );
  return s;
}

function foldButtons(): HTMLButtonElement[] {
  return Array.from(
    document.querySelectorAll<HTMLButtonElement>(".tool-group .fold"),
  );
}

function expanded(): (string | null)[] {
  return foldButtons().map((b) => b.getAttribute("aria-expanded"));
}

async function click(el: Element | null | undefined): Promise<void> {
  if (!(el instanceof HTMLElement)) {
    throw new Error("nothing to click");
  }
  act(() => {
    el.click();
  });
  await settle();
}

function toolButton(name: RegExp): HTMLButtonElement | undefined {
  return Array.from(
    document.querySelectorAll<HTMLButtonElement>(".row.tool .fold"),
  ).find((b) => name.test(faceOf(b)));
}

describe("TF2, TR3: the fold in the window [C]", () => {
  test("T-TF-05 a fold is closed by default and opens to today's lines", async () => {
    const events = tf01();
    const s = await chatWith(events);
    expect(foldLines()).toEqual([
      "Read 1 file, Listed 1 folder, Wrote 1 file, Ran 1 command · 1 failed",
    ]);
    expect(expanded()).toEqual(["false"]);
    expect(document.querySelectorAll(".row.tool, .ask-folded")).toHaveLength(0);
    expect(document.querySelectorAll(".row-slot")).toHaveLength(2);
    await openFolds();
    expect(s.fr.requests("chat.toolResult")).toEqual([]);
    expect(document.querySelectorAll(".row.tool")).toHaveLength(4);
    expect(
      Array.from(document.querySelectorAll(".ask-folded")).map((e) =>
        e.textContent.trim(),
      ),
    ).toEqual(["Allowed once", "Denied"]);
    await click(toolButton(/^\[chevron-right\] list c1$/));
    const c1Result =
      events.findIndex((e) => e.type === "toolResult" && e.callId === "c1") + 1;
    expect(s.fr.requests("chat.toolResult")).toEqual([
      { chatId: "c1", seq: c1Result },
    ]);
    expect(document.querySelector(".tool-detail")?.textContent).toContain(
      `OUT-${String(c1Result)}`,
    );
    await click(toolButton(/list c1/));
    await click(toolButton(/list c1/));
    expect(s.fr.requests("chat.toolResult")).toHaveLength(1);
    await click(foldButtons()[0]);
    expect(document.querySelectorAll(".row.tool")).toHaveLength(0);
    await click(foldButtons()[0]);
    expect(document.querySelectorAll(".row.tool")).toHaveLength(4);
    expect(s.fr.requests("chat.toolResult")).toHaveLength(1);
  });

  test("T-TF-06 [pending Paril] Undo inside an open fold; the rules segment goes once the line reads Rule removed", async () => {
    const events = [
      ...pa(),
      answered("a1", "alwaysAllow", "r1"),
      tr("c2", "run_shell"),
    ];
    const s = await chatWith(events, "running");
    expect(foldLines()).toEqual([
      "Listed 1 folder, Ran 1 command · 1 rule added",
    ]);
    await openFolds();
    const d = s.fr.hold("rules.remove");
    await click(document.querySelector(".ask-undo"));
    expect(s.fr.requests("rules.remove")).toEqual([
      { projectId: "p-c1", ruleId: "r1", chatId: "c1", askId: "a1" },
    ]);
    d.resolve({});
    await settle();
    expect(document.querySelector(".ask-folded")?.textContent).toContain(
      "Rule removed",
    );
    expect(expanded()).toEqual(["true"]);
    expect(foldLines()).toEqual(["Listed 1 folder, Ran 1 command"]);
    await push(s, [ev("c1", events.length + 1, undone("a1", "r1"))]);
    expect(foldLines()).toEqual(["Listed 1 folder, Ran 1 command"]);
  });

  test("T-TF-13 e, f [pending Paril] Undo's result or unknownRule drops a rule from the segment before any event", async () => {
    const events = [
      ...pa(),
      answered("a1", "alwaysAllow", "r1"),
      tr("c2", "run_shell"),
      tc("c3", "run_shell", SHELL),
      asked("a2", "c3"),
      answered("a2", "alwaysAllow", "r2"),
      tr("c3", "run_shell"),
    ];
    for (const unknown of [false, true]) {
      const s = await chatWith(events, "running");
      if (unknown) {
        s.fr.on("rules.remove", () => {
          throw rpcError(-32602, "unknownRule");
        });
      }
      expect(foldLines()).toEqual([
        "Listed 1 folder, Ran 2 commands · 2 rules added",
      ]);
      await openFolds();
      await click(document.querySelector(".ask-undo"));
      expect(foldLines()).toEqual([
        "Listed 1 folder, Ran 2 commands · 1 rule added",
      ]);
      document.body.innerHTML = "";
    }
  });

  test("T-TF-07 open or closed is kept per chat by first row id, and resets at app start", async () => {
    const twoFolds = [
      user(),
      ...call("c1", "read_file", { path: "a" }),
      txt("between"),
      ...call("c2", "read_file", { path: "b" }),
    ];
    const writes = vi.spyOn(Storage.prototype, "setItem");
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle", 0), chatInfo("x2", "idle", 0)];
    });
    await openChat(s, "c1");
    await push(
      s,
      twoFolds.map((e, i) => ev("c1", i + 1, e)),
    );
    await click(foldButtons()[1]);
    expect(expanded()).toEqual(["false", "true"]);
    await openChat(s, "x2");
    await push(
      s,
      twoFolds.map((e, i) => ev("x2", i + 1, e)),
    );
    expect(expanded()).toEqual(["false", "false"]);
    await click(foldButtons()[0]);
    await openChat(s, "c1");
    expect(expanded()).toEqual(["false", "true"]);
    await push(s, [
      ev("c1", twoFolds.length + 1, tc("c3", "read_file", { path: "c" })),
      ev("c1", twoFolds.length + 2, tr("c3", "read_file")),
    ]);
    expect(foldLines()).toEqual(["Read 1 file", "Read 2 files"]);
    expect(expanded()).toEqual(["false", "true"]);
    await openChat(s, "x2");
    expect(expanded()).toEqual(["true", "false"]);
    const methods = new Set(s.fr.calls.map((c) => c.method ?? c.cmd));
    expect([...methods].filter((m) => /group|fold/i.test(m))).toEqual([]);
    document.body.innerHTML = "";
    const t = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle", 0)];
    });
    await openChat(t, "c1");
    await push(
      t,
      twoFolds.map((e, i) => ev("c1", i + 1, e)),
    );
    expect(expanded()).toEqual(["false", "false"]);
    expect(
      writes.mock.calls.map((c) => c[0]).filter((k) => /group|fold/i.test(k)),
    ).toEqual([]);
  });

  test("T-TF-30 the fold line is a button with aria-expanded; Y, A, N on it do nothing", async () => {
    const s = await chatWith(tf01());
    const b = foldButtons()[0];
    expect(b?.tagName).toBe("BUTTON");
    expect(b?.getAttribute("type")).toBe("button");
    expect(b?.tabIndex).toBe(0);
    act(() => {
      b?.focus();
    });
    for (const k of ["y", "a", "n"]) {
      fireEvent.keyDown(document.activeElement ?? document.body, { key: k });
      fireEvent.keyUp(document.activeElement ?? document.body, { key: k });
      await settle();
    }
    expect(expanded()).toEqual(["false"]);
    expect(s.fr.requests("permission.answer")).toEqual([]);
    const polite = document.querySelector('[aria-live="polite"]')?.textContent;
    await click(b);
    expect(expanded()).toEqual(["true"]);
    await click(foldButtons()[0]);
    expect(expanded()).toEqual(["false"]);
    expect(document.querySelector('[aria-live="polite"]')?.textContent).toBe(
      polite,
    );
  });

  test("T-TF-32 no auto-open on an error, a notRun or a stop", async () => {
    const events = [
      user(),
      running(),
      ...call("c1", "read_file", { path: "a" }),
      tc("c2", "edit_file", { path: "a" }),
      tc("f", "finish_task", { summary: "s" }),
    ];
    const s = await chatWith(events, "running");
    expect(expanded()).toEqual(["false"]);
    const active = document.activeElement;
    let seq = events.length;
    const next = (e: ChatEvent) => {
      seq += 1;
      return ev("c1", seq, e);
    };
    await push(s, [next(tr("c2", "edit_file", "error"))]);
    expect(foldLines()).toEqual(["Read 1 file, Edited 1 file · 1 failed"]);
    await push(s, [next(tr("f", "finish_task", "notRun"))]);
    await push(s, stop().map(next));
    expect(expanded()).toEqual(["false"]);
    expect(foldLines()).toEqual(["Read 1 file, Edited 1 file · 1 failed"]);
    expect(document.activeElement).toBe(active);
  });

  test("T-TF-21 the closing message renders as model Markdown, once, above the divider", async () => {
    const summary =
      "Fixed **a**.\n\n- one\n- two\n\n<img src=x onerror=alert(1)>";
    await chatWith([
      user(),
      running(),
      ...call("c1", "edit_file", { path: "a" }),
      tc("c2", "finish_task", { summary }),
      finished("agent"),
      tr("c2", "finish_task", "ok", "finished the task (1 file)"),
      { type: "taskState", taskId: "t1", state: "finished" },
    ]);
    const slots = Array.from(document.querySelectorAll(".row-slot"));
    expect(slots).toHaveLength(4);
    const closing = slots[2];
    expect(closing?.querySelector(".row.model strong")?.textContent).toBe("a");
    expect(closing?.querySelectorAll("li")).toHaveLength(2);
    expect(document.querySelector(".rows img")).toBeNull();
    expect(shownText().split("Fixed").length - 1).toBe(1);
    expect(slots[3]?.querySelector(".row.model")).toBeNull();
  });

  test.each<[string, ChatEvent[], number]>([
    ["cut off, then finish_task alone", [], 1],
    ["cut off, then a new answer", [txt("NEW")], 0],
  ])("T-TF-42 c live is replay: %s", async (_, more, shown) => {
    const events = [...START, txt("half"), ...RESTART, ...more, ...alone()];
    await chatWith(events);
    const replayed = rowTexts();
    expect(replayed.filter((r) => r === "SUM")).toHaveLength(shown);
    cleanup();
    const s = await chatWith([]);
    for (const [i, e] of events.entries()) {
      await push(s, [ev("c1", i + 1, e)]);
    }
    expect(rowTexts()).toEqual(replayed);
  });

  test("T-CB-24 a handoff note shows nothing; a later kind still shows and later events apply", async () => {
    const ra = raEvents("c1");
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle", 0)];
    });
    await openChat(s, "c1");
    await push(s, ra);
    await push(s, [ev("c1", ra.length + 1, finished("agent"))]);
    const before = rowTexts();
    await push(s, [
      ev(
        "c1",
        ra.length + 2,
        note(
          "handoff",
          "[svapna harness note, not from the user] The previous task is finished. File contents and long results from earlier tasks are shortened.",
        ),
      ),
    ]);
    expect(rowTexts()).toEqual(before);
    expect(document.body.textContent).not.toMatch(
      /not from the user|File contents and long results/,
    );
    await push(s, [
      ev("c1", ra.length + 3, note("laterKind", "a later note")),
      ev("c1", ra.length + 4, user("next")),
    ]);
    expect(rowTexts().slice(-2)).toEqual(["a later note", "next"]);
  });
});

interface Calc7Event {
  seq: number;
  event: ChatEvent;
}

function calc7(): Calc7Event[] {
  return CALC7_TEXT.trim()
    .split("\n")
    .map((l) => {
      const { seq, ...rest } = JSON.parse(l) as { seq: number } & Record<
        string,
        unknown
      >;
      return { seq, event: rest as unknown as ChatEvent };
    });
}

describe("T-TF-34 Paril's 7 Dec chat (CALC7)", () => {
  const TASK1 =
    "Read 1 file, Listed 1 folder, Wrote 13 files, Edited 1 file, Ran 4 commands · 1 failed · 15 rules added";
  const TASK2 =
    "Read 2 files, Wrote 1 file, Edited 5 files, Ran 1 command · 1 rule added";

  async function replay(oneByOne: boolean): Promise<Setup> {
    mockLayout(40, 4000);
    const all = calc7();
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "stopped", 171)];
      fr.on("chat.subscribe", (p) => ({
        lastSeq: p.afterSeq === 0 ? 171 : (p.afterSeq as number),
      }));
      fr.on("chat.toolResult", (p) => ({
        modelCopy: { output: `OUT-${String(p.seq)}` },
      }));
    });
    await openChat(s, "c1");
    const items = all.map((x) => ev("c1", x.seq, x.event));
    if (oneByOne) {
      for (const item of items) {
        await push(s, [item]);
      }
    } else {
      await push(s, items);
    }
    return s;
  }

  test("[S] guard: CALC7 holds only placeholders for text, commands and contents", () => {
    const all = calc7();
    expect(all).toHaveLength(171);
    expect(all.map((x) => x.seq)).toEqual(
      Array.from({ length: 171 }, (_, i) => i + 1),
    );
    const strings: [string, string][] = [];
    const walk = (v: unknown, k: string): void => {
      if (typeof v === "string") {
        strings.push([k, v]);
      } else if (Array.isArray(v)) {
        v.forEach((x) => {
          walk(x, k);
        });
      } else if (typeof v === "object" && v !== null) {
        Object.entries(v).forEach(([kk, x]) => {
          walk(x, kk);
        });
      }
    };
    walk(all, "");
    const want: Record<string, RegExp> = {
      content: /^CONTENT-\d+$/,
      oldString: /^OLD-\d+$/,
      newString: /^NEW-\d+$/,
      command: /^CMD-\d+$/,
      description: /^DESC-\d+$/,
      text: /^USER-[12]$/,
      alwaysAllow: /^(allow shell CMD-\d+|write [\w./-]+)$/,
      summary:
        /^(CMD-\d+|C:\\svwt\\c1\\[\w.\\-]+|Task 1 summary placeholder with \*\*bold\*\*\.)$/,
      message: /^ERROR-\d+$/,
    };
    for (const [k, v] of strings) {
      expect(v.length, k).toBeLessThanOrEqual(200);
      const re = want[k];
      if (re !== undefined) {
        expect(v, k).toMatch(re);
      }
    }
    for (const x of all) {
      const e = x.event;
      if (e.type === "toolResult" && e.name === "run_shell") {
        expect(e.display).toMatch(/^ran CMD-\d+ \(exit \d+, [\d.]+ s\)$/);
      }
      expect(Object.keys(e)).not.toContain("modelCopy");
      expect(Object.keys(e)).not.toContain("provider");
      expect(Object.keys(e)).not.toContain("author");
    }
  });

  test("folds closed: two folds, the closing message, the divider, the stop", async () => {
    await replay(false);
    const slots = Array.from(document.querySelectorAll(".row-slot"));
    const texts = rowTexts();
    expect(texts).toHaveLength(7);
    expect(texts[0]).toBe("USER-1");
    expect(foldLines()).toEqual([TASK1, TASK2]);
    expect(expanded()).toEqual(["false", "false"]);
    expect(slots[1]?.querySelector(".tool-group .fold")).not.toBeNull();
    expect(texts[2]).toBe("Task 1 summary placeholder with bold.");
    expect(slots[2]?.querySelector("strong")?.textContent).toBe("bold");
    expect(texts[3]).toBe(
      "[chevron-right] Finished · 14 files changed in c1-folder · No checks ran",
    );
    expect(texts[4]).toBe("USER-2");
    expect(slots[5]?.querySelector(".tool-group .fold")).not.toBeNull();
    expect(slots[6]?.querySelector(".row.stop")).not.toBeNull();
    expect(texts.filter((t) => t.includes("summary placeholder"))).toHaveLength(
      1,
    );
    act(() => {
      slots[3]?.querySelector<HTMLButtonElement>("h2 button")?.click();
    });
    await settle();
    expect(rowTexts()[3]).toContain("9d87e7a");
    expect(rowTexts()[3]).toContain("as uncommitted changes");
  });

  test("folds open: 43 and 14 rows in MODELROWS order, the same in both replay modes", async () => {
    const seen: string[][] = [];
    for (const oneByOne of [false, true]) {
      await replay(oneByOne);
      await openFolds();
      expect(expanded()).toEqual(["true", "true"]);
      const slots = Array.from(document.querySelectorAll(".row-slot"));
      const inGroup = (from: number) => {
        const out: Element[] = [];
        for (let i = from; i < slots.length; i += 1) {
          const slot = slots[i];
          if (slot?.classList.contains("in-group") !== true) {
            break;
          }
          out.push(slot);
        }
        return out;
      };
      const first = inGroup(2);
      expect(first).toHaveLength(43);
      const tools = first.filter((x) => x.querySelector(".row.tool"));
      expect(tools).toHaveLength(26);
      expect(tools.map(faceOf)[0]).toBe("[chevron-right] list . (0 entries)");
      expect(tools.map(faceOf).at(-1)).toBe(
        "[chevron-right] finished the task (14 files)",
      );
      expect(
        tools.filter((x) =>
          x.textContent.includes("ran CMD-88 (exit 1, 3.8 s)"),
        ),
      ).toHaveLength(1);
      const asks = first
        .map((x) => x.querySelector(".ask-folded")?.textContent.trim() ?? null)
        .filter((t): t is string => t !== null);
      expect(asks).toHaveLength(17);
      expect(
        asks.filter((t) => t === "You chose to initialise git"),
      ).toHaveLength(1);
      expect(asks.filter((t) => t === "Allowed once")).toHaveLength(1);
      expect(
        asks.filter((t) => t.startsWith("Allowed and remembered:")),
      ).toHaveLength(15);
      const model = rowsOf(calc7().map((x) => x.event)).filter(
        (r, i, rows) =>
          (r.kind === "tool" || r.kind === "ask") &&
          rows.findIndex((y) => y.kind === "user" && y !== rows[0]) > i,
      );
      expect(
        first.map((x) =>
          x.querySelector(".row.tool") === null ? "ask" : "tool",
        ),
      ).toEqual(model.map((r) => r.kind));
      const second = inGroup(first.length + 2 + 4);
      expect(second).toHaveLength(14);
      seen.push(slots.map((x) => x.textContent.trim()));
      document.body.innerHTML = "";
    }
    expect(seen[1]).toEqual(seen[0]);
  });
});
