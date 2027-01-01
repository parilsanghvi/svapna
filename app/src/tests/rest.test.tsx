// @vitest-environment jsdom
/// <reference types="vite/client" />
// P2.6 rest: modes, task dividers and actions, workspace header, Delete chat, rules lines, the caller-refused card, L4 and the copy rules (p2.6-rest-tests.md T-P2.6-64, 66 to 69, 71 to 76, 78 to 81, 83 to 85, 87 to 90, 92, 94 to 96); tool folds and the handoff note as tool-fold-tests.md and task-boundary-context-tests.md "Tests to update".
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { TaskFlag } from "../generated/TaskFlag";
import { ALLOWED_METHODS } from "../relay/types";
import { closeMenu, modeItems, pickMode } from "./a4-fixtures";
import {
  HELLO,
  type Setup,
  appTimerCount,
  chatInfo,
  composer,
  conn,
  ev,
  foldLines,
  note,
  openChat,
  openFolds,
  push,
  rpcError,
  settle,
  setup,
  shownText,
  stateChanged,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const CONNECTED = conn("connected", { daemon: HELLO, notice: null });

function info(chatId: string, patch: Partial<ChatInfo> = {}): ChatInfo {
  return { ...chatInfo(chatId, "idle", 0), ...patch };
}

const TASK: ChatEvent[] = [
  {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "fix it", origin: "typed" }],
  },
  { type: "taskState", taskId: "t1", state: "running" },
  { type: "messageStarted", messageId: "m1", role: "model" },
  {
    type: "toolCall",
    messageId: "m1",
    partIndex: 0,
    callId: "c1",
    name: "edit_file",
    args: { path: "a.txt", oldString: "a", newString: "b" },
  },
  { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
  {
    type: "toolResult",
    callId: "c1",
    name: "edit_file",
    outcome: "ok",
    display: "edited a.txt (+1 −1 lines)",
  },
  { type: "taskState", taskId: "t1", state: "waiting" },
];

function finished(
  by: "agent" | "user",
  closedAs: "done" | "abandoned",
  o: {
    commit?: string | undefined;
    files?: number;
    flags?: TaskFlag[];
  } = {},
): ChatEvent {
  const e: ChatEvent = {
    type: "taskFinished",
    taskId: "t1",
    by,
    closedAs,
    filesChanged: o.files ?? 3,
    checks: "noneRan",
    flags: o.flags ?? [],
  };
  if (o.commit !== undefined) {
    e.commit = o.commit;
  }
  return e;
}

const COMMIT = `9f8e7d6c${"0".repeat(32)}`;
const BASE = `a1b2c3d4e5f6${"1".repeat(28)}`;

function workspace(chatId: string, patch: Record<string, unknown> = {}) {
  return note("chat.workspace", {
    chatId,
    state: "ready",
    kind: "clone",
    path: "C:\\u\\svwt\\c1",
    branch: "svapna/c1ab",
    sourceBranch: "main",
    baseCommit: BASE,
    startFolder: "",
    report: { copied: 3, deleted: 0, bytes: 1200000, skipped: [] },
    ...patch,
  });
}

function rulesStatus(
  projectId: string,
  state: "ok" | "changedOutside" | "unreadable",
  patch: Record<string, unknown> = {},
) {
  return note("rules.status", {
    projectId,
    state,
    hash: "h1",
    file: `C:\\h\\rules\\${projectId}.toml`,
    changes: [],
    ignoredRuleIds: [],
    ...patch,
  });
}

interface ChatOpts {
  info?: Partial<ChatInfo>;
  others?: ChatInfo[];
  configure?: Parameters<typeof setup>[0];
}

async function chat(events: ChatEvent[], o: ChatOpts = {}): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [
      info("c1", { lastSeq: events.length, openTask: true, ...o.info }),
      ...(o.others ?? []),
    ];
    o.configure?.(fr);
  });
  await openChat(s, "c1");
  if (events.length > 0) {
    await push(
      s,
      events.map((e, i) => ev("c1", i + 1, e)),
    );
  }
  return s;
}

function must<T>(v: T | null | undefined): T {
  if (v === null || v === undefined) {
    throw new Error("missing");
  }
  return v;
}

function buttonNamed(
  text: string,
  root: ParentNode = document,
): HTMLButtonElement {
  return must(
    Array.from(root.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => b.textContent.trim() === text,
    ),
  );
}

function taskTitle(): string {
  const el = document.querySelector(".task-divider .task-title");
  return (el?.textContent ?? "").replace(/\s+/g, " ").trim();
}

function hasButton(text: string): boolean {
  return Array.from(document.querySelectorAll("button")).some(
    (b) => b.textContent.trim() === text,
  );
}

async function click(b: HTMLElement): Promise<void> {
  act(() => {
    b.click();
  });
  await settle();
}

async function key(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<void> {
  fireEvent.keyDown(target, { key: k, ...init });
  fireEvent.keyUp(target, { key: k, ...init });
  await settle();
}

function modeText(): string {
  return document.querySelector("button.mode")?.textContent ?? "";
}

function actionsSent(s: Setup): unknown[] {
  return [
    ...s.fr.requests("chat.setMode"),
    ...s.fr.requests("task.markDone"),
    ...s.fr.requests("task.close"),
    ...s.fr.requests("task.discard"),
    ...s.fr.requests("chat.delete"),
    ...s.fr.requests("rules.acknowledge"),
  ];
}

function text(sel: string): string {
  return (document.querySelector(sel)?.textContent ?? "")
    .replace(/\s+/g, " ")
    .trim();
}

describe("L3, L4", () => {
  test("T-P2.6-64 a caller-refused connection shows one blocking card with Try again", async () => {
    const s = await setup((fr) => {
      fr.chats = [info("c1")];
    });
    await push(s, [
      conn("error", {
        error: "callerRefused",
        message: "caller refused",
        daemon: null,
      }),
    ]);
    const card = must(document.querySelector('[role="dialog"]'));
    expect(card.textContent).toContain(
      "svapna can't connect from here. It doesn't accept connections from its own agent commands, and this window was started by one, or from a process svapna couldn't check. Open svapna from the Start menu or a normal terminal.",
    );
    expect(hasButton("Quit old daemon")).toBe(false);
    await click(buttonNamed("Try again", card));
    expect(s.fr.commands("daemon_restart")).toHaveLength(1);
  });

  test("T-P2.6-66 disconnected: modes, task actions, confirmations and Acknowledge send nothing, then or after reconnect", async () => {
    const s = await chat(TASK, { info: { state: "stopped" } });
    await push(s, [rulesStatus("p-c1", "changedOutside")]);
    await click(buttonNamed("Discard"));
    expect(document.querySelector('[role="alertdialog"]')).not.toBeNull();
    await push(s, [conn("reconnecting")]);
    const c = composer();
    act(() => {
      c.focus();
    });
    await key("Tab", { shiftKey: true }, c);
    const all = Array.from(
      document.querySelectorAll<HTMLButtonElement>("button"),
    );
    for (const b of all.filter((x) =>
      ["Mark done", "Close task", "Acknowledge"].includes(x.textContent.trim()),
    )) {
      expect(b.disabled, b.textContent).toBe(true);
      await click(b);
    }
    await pickMode("Accept edits");
    expect(modeItems().map((b) => b.disabled)).toEqual(
      modeItems().map(() => true),
    );
    await closeMenu();
    const confirm = buttonNamed(
      "Discard",
      must(document.querySelector('[role="alertdialog"]')),
    );
    expect(confirm.disabled).toBe(true);
    await click(confirm);
    expect(actionsSent(s)).toEqual([]);
    await push(s, [CONNECTED]);
    expect(actionsSent(s)).toEqual([]);
    await click(
      buttonNamed(
        "Discard",
        must(document.querySelector('[role="alertdialog"]')),
      ),
    );
    expect(s.fr.requests("task.discard")).toEqual([{ chatId: "c1" }]);
  });

  test("T-P2.6-66 a Delete confirmation open across a disconnect sends nothing (Q22)", async () => {
    const s = await chat([], { others: [info("c2")] });
    const row = must(document.querySelectorAll(".chat-row")[0]);
    fireEvent.contextMenu(row);
    await settle();
    await click(buttonNamed("Delete chat"));
    await push(s, [conn("reconnecting")]);
    const del = buttonNamed(
      "Delete",
      must(document.querySelector('[role="dialog"]')),
    );
    expect(del.disabled).toBe(true);
    await click(del);
    await push(s, [CONNECTED]);
    expect(s.fr.requests("chat.delete")).toEqual([]);
    expect(document.querySelector('[role="dialog"]')).not.toBeNull();
  });
});

describe("M: modes", () => {
  test("T-P2.6-67 the indicator follows records with the highest-seq rule; modeChanged adds no row", async () => {
    const s = await setup((fr) => {
      fr.chats = [info("c1", { lastSeq: 10, mode: "ask" }), info("c2")];
      fr.on("chat.subscribe", (p) => ({
        lastSeq: p.afterSeq === 0 ? 10 : (p.afterSeq as number),
      }));
    });
    await openChat(s, "c1");
    const hist: ChatEvent[] = [...TASK.slice(0, 2)];
    while (hist.length < 4) {
      hist.push({ type: "harnessNote", taskId: "t1", text: "x" });
    }
    hist.push({ type: "modeChanged", mode: "acceptEdits" });
    await push(
      s,
      hist.map((e, i) => ev("c1", i + 1, e)),
    );
    expect(modeText()).toBe("Ask");
    const rowsBefore = document.querySelectorAll(".row-slot").length;
    await push(s, [
      ev("c1", 6, { type: "harnessNote", taskId: "t1", text: "y" }),
    ]);
    await push(s, [
      ev("c1", 7, { type: "harnessNote", taskId: "t1", text: "z" }),
      ev("c1", 8, { type: "harnessNote", taskId: "t1", text: "z" }),
      ev("c1", 9, { type: "harnessNote", taskId: "t1", text: "z" }),
      ev("c1", 10, { type: "harnessNote", taskId: "t1", text: "z" }),
      ev("c1", 11, { type: "modeChanged", mode: "acceptEdits" }),
    ]);
    expect(modeText()).toBe("Accept edits");
    expect(document.querySelectorAll(".row-slot").length).toBe(rowsBefore + 5);
    s.fr.chats = [
      info("c1", { lastSeq: 9, mode: "ask" }),
      info("c2"),
      info("c3"),
    ];
    await push(s, [stateChanged("c3", "idle", 1)]);
    expect(modeText()).toBe("Accept edits");
    await openChat(s, "c2");
    expect(modeText()).toBe("Ask");
    expect(document.body.textContent).not.toMatch(/\bPlan\b|\bAuto\b/);
  });

  test("T-P2.6-68 Shift+Tab and the menu send the other mode once; the indicator waits for modeChanged (Q1)", async () => {
    const s = await chat(TASK);
    const d = s.fr.hold("chat.setMode");
    const c = composer();
    act(() => {
      c.focus();
    });
    await key("Tab", { shiftKey: true }, c);
    expect(s.fr.requests("chat.setMode")).toEqual([
      { chatId: "c1", mode: "acceptEdits" },
    ]);
    expect(document.activeElement).toBe(c);
    expect(modeText()).toContain("Ask");
    await key("Tab", { shiftKey: true }, c);
    await key("Tab", { shiftKey: true, repeat: true }, c);
    await pickMode("Accept edits");
    expect(s.fr.requests("chat.setMode")).toHaveLength(1);
    d.resolve({});
    await settle();
    expect(modeText()).toContain("Ask");
    await push(s, [ev("c1", 8, { type: "modeChanged", mode: "acceptEdits" })]);
    expect(modeText()).toBe("Accept edits");
    await pickMode("Ask");
    expect(s.fr.requests("chat.setMode")[1]).toEqual({
      chatId: "c1",
      mode: "ask",
    });
  });

  test("T-P2.6-68 IME, focus outside the composer and an error never change the mode", async () => {
    const s = await chat(TASK, { others: [info("c2")] });
    const c = composer();
    act(() => {
      c.focus();
    });
    fireEvent.keyDown(c, { key: "Tab", shiftKey: true, isComposing: true });
    await settle();
    act(() => {
      c.blur();
    });
    await key("Tab", { shiftKey: true });
    expect(s.fr.requests("chat.setMode")).toEqual([]);
    s.fr.on("chat.setMode", () => {
      throw rpcError(-32602, "unknownChat");
    });
    await pickMode("Accept edits");
    expect(s.fr.requests("chat.setMode")).toHaveLength(1);
    expect(modeText()).toBe("Ask");
    await click(must(document.querySelector<HTMLButtonElement>("button.mode")));
    expect(modeItems().map((b) => b.disabled)).toEqual(
      modeItems().map(() => false),
    );
    const line = () => document.querySelector(".composer-error");
    expect(must(line()).textContent).toBe("That chat no longer exists.");
    await openChat(s, "c2");
    expect(line()).toBeNull();
    await openChat(s, "c1");
    expect(must(line()).textContent).toBe("That chat no longer exists.");
  });

  test("T-P2.6-69 switching the mode leaves a waiting card alone", async () => {
    const s = await chat(
      [
        ...TASK.slice(0, 5),
        {
          type: "permissionAsked",
          askId: "a1",
          callId: "c1",
          tool: "edit_file",
          summary: "C:\\u\\svwt\\c1\\a.txt",
          reasons: ["defaultAsk"],
          alwaysAllow: null,
          offers: ["allowOnce", "deny"],
        },
      ],
      { info: { state: "running", pendingAsk: true } },
    );
    const before = document.querySelector("[data-ask-live]")?.textContent;
    const c = composer();
    act(() => {
      c.focus();
    });
    await key("Tab", { shiftKey: true }, c);
    await push(s, [ev("c1", 7, { type: "modeChanged", mode: "acceptEdits" })]);
    expect(document.querySelector("[data-ask-live]")?.textContent).toBe(before);
    expect(s.fr.requests("permission.answer")).toEqual([]);
    expect(modeText()).toBe("Accept edits");
  });
});

describe("T: tasks", () => {
  test("T-P2.6-71 dividers and the finished and discarded cards", async () => {
    const rows: [ChatEvent, string, string | null, string | null][] = [
      [
        finished("agent", "done", { commit: COMMIT }),
        "Task finished",
        "3 files changed · 9f8e7d6 · No checks ran",
        null,
      ],
      [
        finished("user", "done", { commit: COMMIT }),
        "Marked done",
        "3 files changed · 9f8e7d6 · No checks ran",
        null,
      ],
      [
        finished("user", "abandoned", { commit: COMMIT, files: 1 }),
        "Closed, edits kept in the private copy",
        "1 file changed · 9f8e7d6 · No checks ran",
        null,
      ],
      [
        finished("agent", "done", {
          commit: COMMIT,
          flags: ["agentCommitsFolded", "configRestored"],
        }),
        "Task finished",
        "3 files changed · 9f8e7d6 · No checks ran",
        "svapna folded commits the agent made into this one; svapna put back git settings the agent changed",
      ],
      [
        {
          type: "taskDiscarded",
          taskId: "t1",
          filesDiscarded: 4,
          flags: ["linkSkipped"],
        },
        "Changes discarded (4 files)",
        null,
        "svapna left out a link",
      ],
    ];
    for (const [e, title, meta, flags] of rows) {
      const term = e.type === "taskDiscarded" ? "discarded" : "finished";
      await chat([
        ...TASK,
        e,
        { type: "taskState", taskId: "t1", state: term },
      ]);
      expect(taskTitle()).toBe(title);
      if (meta !== null) {
        expect(text(".task-divider .task-meta")).toBe(meta);
      }
      expect(
        document.querySelector(".task-divider .task-flags")?.textContent ??
          null,
      ).toBe(flags);
      expect(document.querySelectorAll(".task-divider")).toHaveLength(1);
      expect(document.querySelectorAll("hr.task-start")).toHaveLength(1);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-71 d no changes: one folded line, which opens on the count and no commit (T1a)", async () => {
    await chat([
      ...TASK,
      finished("user", "done", { files: 0 }),
      { type: "taskState", taskId: "t1", state: "finished" },
    ]);
    expect(text(".task-divider")).toBe("Marked done");
    act(() => {
      document
        .querySelector<HTMLButtonElement>(".task-divider h2 button")
        ?.click();
    });
    await settle();
    expect(text(".task-divider")).toContain("0 files changed");
    expect(text(".task-divider")).toContain("No checks ran");
    expect(document.querySelector(".task-divider code")).toBeNull();
    expect(document.querySelectorAll(".task-divider")).toHaveLength(1);
    expect(document.querySelectorAll("hr.task-start")).toHaveLength(1);
  });

  test("T-P2.6-71 g a queued message inside a task gets no divider; the next task gets one", async () => {
    await chat([
      ...TASK.slice(0, 2),
      {
        type: "userMessage",
        messageId: "u2",
        spans: [{ text: "also", origin: "typed" }],
      },
      { type: "taskState", taskId: "t1", state: "waiting" },
      {
        type: "userMessage",
        messageId: "u3",
        spans: [{ text: "next", origin: "typed" }],
      },
      { type: "taskState", taskId: "t2", state: "running" },
    ]);
    expect(document.querySelectorAll("hr.task-start")).toHaveLength(2);
  });

  test("T-P2.6-71 e (Q6) an unknown flag gets a general phrase, never its raw name", async () => {
    await chat([
      ...TASK,
      finished("agent", "done", { flags: ["someNewFlag" as TaskFlag] }),
    ]);
    const f = text(".task-flags");
    expect(f).not.toBe("");
    expect(f).not.toContain("someNewFlag");
  });

  test("T-P2.6-72 reminder, closed and discarded notes are quiet lines, never the model's text; a handoff note adds no row", async () => {
    await chat([
      ...TASK.slice(0, 2),
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "reminder",
        text: "[svapna harness note, not from the user] You have changes. MODEL-ONLY-1",
      },
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "closed",
        text: "[svapna harness note, not from the user] The user closed the previous task; MODEL-ONLY-2",
      },
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "discarded",
        text: "[svapna harness note, not from the user] Read before you edit. MODEL-ONLY-3",
      },
      {
        type: "harnessNote",
        taskId: "t1",
        text: "[svapna harness note, not from the user] The previous answer was cut off by a restart.",
      },
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "handoff",
        text: "[svapna harness note, not from the user] The previous task is finished. HANDOFF-ONLY",
      },
    ]);
    const body = document.body.textContent;
    expect(body).toContain("svapna reminded the agent to finish the task");
    expect(body).not.toMatch(
      /MODEL-ONLY|HANDOFF-ONLY|not from the user|Read before you edit|previous task is finished/,
    );
    const quiet = Array.from(document.querySelectorAll(".row.quiet")).map(
      (e) => e.textContent,
    );
    expect(new Set(quiet).size).toBe(quiet.length);
    expect(
      Array.from(document.querySelectorAll(".row-slot")).filter(
        (e) => e.querySelector(".row.quiet") !== null,
      ),
    ).toHaveLength(4);
    expect(body).toContain("The previous answer was cut off by a restart.");
  });

  test("T-P2.6-73 when the task actions show", async () => {
    const shown = () =>
      ["Mark done", "Close task", "Discard"].filter(hasButton);
    const rows: [Partial<ChatInfo>, ChatEvent[], string[]][] = [
      [{ state: "idle" }, [], ["Mark done", "Close task", "Discard"]],
      [{ state: "stopped" }, [], ["Mark done", "Close task", "Discard"]],
      [{ state: "running" }, [], []],
      [{ state: "interrupted" }, [], []],
      [{ state: "idle" }, [finished("agent", "done", { commit: COMMIT })], []],
      [
        { state: "idle" },
        [{ type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] }],
        [],
      ],
    ];
    for (const [patch, extra, want] of rows) {
      await chat([...TASK, ...extra], { info: patch });
      expect(shown(), JSON.stringify(patch)).toEqual(want);
      document.body.innerHTML = "";
    }
    await setup((fr) => {
      fr.chats = [info("c1", { openTask: false })];
    }).then((s) => openChat(s, "c1"));
    expect(shown()).toEqual([]);
    document.body.innerHTML = "";
    for (const state of ["readOnly", "failed", "damaged"]) {
      const s = await chat(TASK);
      await push(s, [
        workspace("c1", {
          state,
          kind: state === "readOnly" ? "readOnly" : "clone",
          reason: state === "readOnly" ? "midOperation" : null,
        }),
      ]);
      expect(shown(), state).toEqual(["Mark done", "Close task"]);
      document.body.innerHTML = "";
    }
    const s = await chat(TASK);
    for (const k of ["m", "c", "d", "Delete"]) {
      await key(k);
    }
    expect(actionsSent(s)).toEqual([]);
  });

  test("T-P2.6-74 each action sends its method once; the divider comes from the event", async () => {
    for (const [label, method, closedAs, commit, title] of [
      ["Mark done", "task.markDone", "done", COMMIT, "Marked done"],
      [
        "Close task",
        "task.close",
        "abandoned",
        COMMIT,
        "Closed, edits kept in the private copy",
      ],
      [
        "Close task",
        "task.close",
        "abandoned",
        undefined,
        "Closed as abandoned",
      ],
    ] as const) {
      const s = await chat(TASK);
      const d = s.fr.hold(method);
      await click(buttonNamed(label));
      await click(buttonNamed(label));
      expect(s.fr.requests(method)).toEqual([{ chatId: "c1" }]);
      expect(buttonNamed(label).disabled).toBe(true);
      d.resolve({ taskId: "t1", commit });
      await settle();
      expect(document.querySelector(".task-divider")).toBeNull();
      const files = commit === undefined ? 0 : 3;
      await push(s, [
        ev("c1", 8, finished("user", closedAs, { commit, files })),
        ev("c1", 9, { type: "taskState", taskId: "t1", state: "finished" }),
      ]);
      expect(taskTitle()).toBe(title);
      expect(hasButton("Mark done")).toBe(false);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-74, 76 errors show one line and keep the buttons; commitFailed shows its message", async () => {
    const reasons = [
      "chatBusy",
      "noOpenTask",
      "workspaceBusy",
      "shuttingDown",
      "discardFailed",
      "readOnly",
      "unknownChat",
    ];
    const lines = new Set<string>();
    for (const r of reasons) {
      const s = await chat(TASK);
      s.fr.on("task.markDone", () => {
        throw rpcError(-32602, r);
      });
      await click(buttonNamed("Mark done"));
      const line = text(".task-error");
      expect(line, r).not.toBe("");
      expect(line).not.toMatch(
        /-326|\{|chatBusy|noOpenTask|workspaceBusy|discardFailed/,
      );
      lines.add(line);
      expect(buttonNamed("Mark done").disabled).toBe(false);
      document.body.innerHTML = "";
    }
    expect(lines.size).toBe(reasons.length);
    const s = await chat(TASK);
    s.fr.on("task.close", () => {
      throw Object.assign(rpcError(-32602, "commitFailed"), {
        message: "The commit failed: index.lock exists",
      });
    });
    await click(buttonNamed("Close task"));
    expect(text(".task-error")).toBe("The commit failed: index.lock exists");
    expect(hasButton("Close task")).toBe(true);
  });

  test("T-P2.6-75 Discard confirms once; Esc closes it without sending or stopping anything", async () => {
    const s = await chat(TASK);
    await click(buttonNamed("Discard"));
    const dialog = must(document.querySelector('[role="alertdialog"]'));
    expect(dialog.textContent).toContain(
      "Discard this task's changes? Files go back to how they were when the task started, and files it created are deleted.",
    );
    expect(s.fr.requests("task.discard")).toEqual([]);
    for (const k of ["y", "n", "d", "Enter"]) {
      await key(k, {}, document.body);
    }
    expect(s.fr.requests("task.discard")).toEqual([]);
    await key("Escape", {}, document.body);
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    await click(buttonNamed("Discard"));
    await click(buttonNamed("Cancel"));
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    await click(buttonNamed("Discard"));
    await click(
      buttonNamed(
        "Discard",
        must(document.querySelector('[role="alertdialog"]')),
      ),
    );
    expect(s.fr.requests("task.discard")).toEqual([{ chatId: "c1" }]);
    await push(s, [
      ev("c1", 8, {
        type: "taskDiscarded",
        taskId: "t1",
        filesDiscarded: 2,
        flags: [],
      }),
    ]);
    expect(text(".task-divider .task-title")).toBe(
      "Changes discarded (2 files)",
    );
    expect(hasButton("Mark done")).toBe(false);
  });

  test("T-P2.6-76 a commitFailed stop shows its message once and keeps the buttons", async () => {
    await chat(
      [
        ...TASK.slice(0, 5),
        {
          type: "toolResult",
          callId: "c1",
          name: "finish_task",
          outcome: "error",
          display: "Task not finished",
        },
        {
          type: "error",
          kind: "commitFailed",
          message: "The commit failed: hook refused",
        },
        {
          type: "taskState",
          taskId: "t1",
          state: "stopped",
          reason: "commitFailed",
        },
      ],
      { info: { state: "stopped" } },
    );
    expect(
      shownText().split("The commit failed: hook refused").length - 1,
    ).toBe(1);
    expect(document.querySelector(".task-divider")).toBeNull();
    expect(["Mark done", "Close task", "Discard"].every(hasButton)).toBe(true);
  });
});

describe("W: workspace header", () => {
  test("T-P2.6-78 the header line for a clone, its report and expanded details, escaped", async () => {
    const rows: [Record<string, unknown>, string][] = [
      [
        {},
        "Working on a private copy from main at a1b2c3d · 3 changed files of yours copied in, 1.1 MB",
      ],
      [
        { sourceBranch: null },
        "Working on a private copy at a1b2c3d · 3 changed files of yours copied in, 1.1 MB",
      ],
      [
        { report: { copied: 0, deleted: 0, bytes: 0, skipped: [] } },
        "Working on a private copy from main at a1b2c3d · no changed files of yours to copy in",
      ],
      [
        { report: { copied: 2, deleted: 1, bytes: 2048, skipped: [] } },
        "Working on a private copy from main at a1b2c3d · 3 changed files of yours copied in, 2.0 KB",
      ],
      [
        { report: { copied: 1, deleted: 0, bytes: 10, skipped: [] } },
        "Working on a private copy from main at a1b2c3d · 1 changed file of yours copied in, 0.0 KB",
      ],
      [
        { sourceBranch: "ma\u202ein" },
        "Working on a private copy from ma<U+202E>in at a1b2c3d · 3 changed files of yours copied in, 1.1 MB",
      ],
    ];
    for (const [patch, line] of rows) {
      const s = await chat([]);
      await push(s, [workspace("c1", patch)]);
      expect(text(".ws-line > span")).toBe(line);
      document.body.innerHTML = "";
    }
    const s = await chat([]);
    await push(s, [
      workspace("c1", {
        report: {
          copied: 1,
          deleted: 0,
          bytes: 10,
          skipped: [
            { path: ".env", reason: "secret" },
            { path: "lnk\u202e", reason: "link" },
          ],
        },
      }),
    ]);
    expect(document.querySelector(".ws-details")).toBeNull();
    await click(must(document.querySelector<HTMLButtonElement>(".ws-toggle")));
    const details = text(".ws-details");
    expect(details).toContain("svapna/c1ab");
    expect(details).toContain(".env");
    expect(details).toContain("lnk<U+202E>");
    await push(s, [workspace("c1", { sourceBranch: "dev" })]);
    expect(text(".ws-line > span")).toContain("from dev");
  });

  test("T-P2.6-79 preparing shows its line, then the clone line", async () => {
    const s = await chat([]);
    await push(s, [workspace("c1", { state: "preparing" })]);
    expect(text(".ws-line")).toBe("Preparing the workspace…");
    await push(s, [workspace("c1")]);
    expect(text(".ws-line > span")).toContain("Working on a private copy");
  });

  test("T-P2.6-80 read-only reasons and states: distinct copy; fixable ones say svapna checks again; refused edits show it", async () => {
    const reasons = [
      "notGit",
      "gitMissing",
      "gitRefused",
      "notLocal",
      "gitTooOld",
      "midOperation",
      "submodules",
      "filters",
      "shallowOrPartial",
      "insideClones",
      "safeDirectoryOnly",
      "unsupportedRepo",
    ];
    const seen = new Set<string>();
    for (const reason of reasons) {
      const s = await chat([]);
      await push(s, [
        workspace("c1", { state: "readOnly", kind: "readOnly", reason }),
      ]);
      const line = text(".ws-line");
      expect(line, reason).toContain("can only read");
      seen.add(line);
      if (reason === "midOperation") {
        expect(line).toContain(
          "Your checkout is in the middle of a merge. Finish or abort it; svapna checks again when you send your next message.",
        );
      }
      if (
        [
          "midOperation",
          "gitMissing",
          "gitTooOld",
          "gitRefused",
          "notLocal",
          "safeDirectoryOnly",
        ].includes(reason)
      ) {
        expect(line, reason).toContain(
          "svapna checks again when you send your next message.",
        );
      }
      document.body.innerHTML = "";
    }
    expect(seen.size).toBe(reasons.length);
    for (const state of ["failed", "damaged"]) {
      const s = await chat([]);
      await push(s, [workspace("c1", { state })]);
      expect(text(".ws-line"), state).toMatch(/can only read/);
      seen.add(text(".ws-line"));
      document.body.innerHTML = "";
    }
    expect(seen.size).toBe(reasons.length + 2);
    const s = await chat([
      ...TASK.slice(0, 5),
      {
        type: "toolResult",
        callId: "c1",
        name: "edit_file",
        outcome: "error",
        display: "daemon text",
      },
    ]);
    await push(s, [
      workspace("c1", {
        state: "readOnly",
        kind: "readOnly",
        reason: "midOperation",
      }),
    ]);
    expect(foldLines()).toEqual(["Edited 1 file · 1 failed"]);
    await openFolds();
    expect(text(".row.tool .fold")).toContain(text(".ws-line"));
  });

  test("T-P2.2-128 a chat on a repo that isn't local says why once, with no offer to initialise git", async () => {
    const s = await chat([]);
    await push(s, [
      workspace("c1", {
        state: "readOnly",
        kind: "readOnly",
        reason: "notLocal",
      }),
    ]);
    expect(text(".ws-line")).toBe(
      "This project's git data leads somewhere svapna doesn't follow, so this chat can only read. svapna checks again when you send your next message.",
    );
    expect(document.body.textContent).not.toMatch(/initialise git/i);
  });

  test("T-P2.6-81 bring-back: copy buttons copy exactly; commands single-quote the path and branch (Q13)", async () => {
    const writes: string[] = [];
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: (t: string) => {
          writes.push(t);
          return Promise.resolve();
        },
      },
      configurable: true,
    });
    for (const path of [
      "C:\\u\\svwt\\c1",
      "C:\\Users\\Ann O'Neil\\svwt\\c1",
      "C:\\u\\$(calc)\\svwt\\c1",
    ]) {
      writes.length = 0;
      const s = await chat([
        ...TASK,
        finished("agent", "done", { commit: COMMIT }),
      ]);
      await push(s, [workspace("c1", { path })]);
      await click(
        must(document.querySelector<HTMLButtonElement>(".ws-toggle")),
      );
      for (const b of Array.from(
        document.querySelectorAll<HTMLButtonElement>(".ws-details button.copy"),
      )) {
        await click(b);
      }
      expect(writes).toContain(path);
      expect(writes).toContain("svapna/c1ab");
      const quoted = `'${path.replaceAll("'", "'\\''")}'`;
      const fetch = writes.find((w) => w.startsWith("git fetch"));
      expect(fetch).toBe(`git fetch ${quoted} 'svapna/c1ab'`);
      expect(writes.some((w) => w.includes(`git cherry-pick ${COMMIT}`))).toBe(
        true,
      );
      expect(writes.some((w) => w.includes("git apply"))).toBe(true);
      expect(
        s.fr.calls.filter(
          (c) =>
            c.cmd !== "daemon_request" &&
            c.cmd !== "ack_events" &&
            c.cmd !== "attach_events" &&
            c.cmd !== "daemon_status",
        ),
      ).toEqual([]);
      document.body.innerHTML = "";
    }
  });
});

describe("X: Delete chat", () => {
  async function askDelete(index = 0): Promise<void> {
    fireEvent.contextMenu(must(document.querySelectorAll(".chat-row")[index]));
    await settle();
    await click(buttonNamed("Delete chat"));
    expect(text('[role="dialog"]')).toContain(
      "Delete this chat? Its messages are removed, and so is its private copy of your repo unless that holds work you haven't brought back.",
    );
  }

  test("T-P2.6-83 one confirmation; Esc and Enter elsewhere send nothing; Delete sends once", async () => {
    const s = await chat([], { others: [info("c2")] });
    await askDelete();
    await key("Escape", {}, document.body);
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    await askDelete();
    await key("Enter", {}, document.body);
    await key("y", {}, document.body);
    expect(s.fr.requests("chat.delete")).toEqual([]);
    await click(
      buttonNamed("Delete", must(document.querySelector('[role="dialog"]'))),
    );
    expect(s.fr.requests("chat.delete")).toHaveLength(1);
  });

  test("T-P2.6-84 what each delete answer shows", async () => {
    const writes: string[] = [];
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: (t: string) => {
          writes.push(t);
          return Promise.resolve();
        },
      },
      configurable: true,
    });
    const rows: [() => unknown, boolean, string | null][] = [
      [() => ({ cloneDeleted: true }), false, null],
      [
        () => ({
          cloneDeleted: false,
          keptPath: "C:\\u\\svwt\\c\u202e1",
          keptReason: "unbroughtWork",
        }),
        false,
        "Kept the chat's private copy at C:\\u\\svwt\\c<U+202E>1, because it holds work you haven't brought back. Delete that folder yourself when you're done.",
      ],
      [() => ({ cloneDeleted: false }), false, "next time it starts"],
      [
        () => {
          throw rpcError(-32602, "chatBusy");
        },
        true,
        "Stop it first",
      ],
      [
        () => {
          throw rpcError(-32602, "unknownChat");
        },
        false,
        null,
      ],
    ];
    for (const [answer, stays, notice] of rows) {
      const s = await chat([], {
        others: [info("c2", { folder: "C:\\work\\two" })],
      });
      s.fr.on("chat.delete", answer);
      await askDelete(1);
      await click(
        buttonNamed("Delete", must(document.querySelector('[role="dialog"]'))),
      );
      expect(s.fr.requests("chat.delete")).toEqual([
        { chatId: "c2", memories: [], items: [] },
      ]);
      expect(s.store.getSnapshot().sidebar.c2 !== undefined).toBe(stays);
      const body = document.body.textContent.replace(/\s+/g, " ");
      if (notice !== null) {
        expect(body).toContain(notice);
      }
      if (notice?.startsWith("Kept") === true) {
        await click(
          buttonNamed("Copy", must(document.querySelector(".main > .notice"))),
        );
        expect(writes).toContain("C:\\u\\svwt\\c\u202e1");
      }
      document.body.innerHTML = "";
    }
    const s = await chat([]);
    s.fr.on("chat.delete", () => ({ cloneDeleted: true }));
    await askDelete(0);
    await click(
      buttonNamed("Delete", must(document.querySelector('[role="dialog"]'))),
    );
    expect(s.store.getSnapshot().openChatId).toBeNull();
    expect(document.body.textContent).not.toContain("This chat was deleted");
  });

  test("T-P2.6-85 chat.deleted from another window: rows go, the open view says so and never re-subscribes", async () => {
    const s = await chat([], { others: [info("c2")] });
    await push(s, [note("chat.deleted", { chatId: "c2" })]);
    expect(s.store.getSnapshot().sidebar.c2).toBeUndefined();
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    expect(s.store.getSnapshot().sidebar.c1).toBeUndefined();
    expect(document.body.textContent).toContain("This chat was deleted");
    const subs = s.fr.requests("chat.subscribe").length;
    await push(s, [
      ev("c1", 5, { type: "harnessNote", taskId: "t", text: "x" }),
    ]);
    await push(s, [
      note("chat.subscriptionEnded", { chatId: "c1", reason: "slowConsumer" }),
    ]);
    await push(s, [conn("reconnecting"), CONNECTED]);
    expect(s.fr.requests("chat.subscribe").length).toBe(subs);
    expect(document.querySelector('textarea[aria-label="Message"]')).toBeNull();
  });

  test("T-P2.6-85 (X4 with Q16; was a code bug, fixed in dc89aae) a stale chat.list after chat.deleted does not bring the row back", async () => {
    const s = await chat([], { others: [info("c2")] });
    await push(s, [note("chat.deleted", { chatId: "c2" })]);
    await push(s, [stateChanged("c9", "idle", 1)]);
    expect(s.store.getSnapshot().sidebar.c2).toBeUndefined();
  });
});

describe("R: rules lines", () => {
  test("T-P2.6-87 one line per project: changes listed and escaped, Acknowledge, the unreadable file, ok clears; C1's sentence", async () => {
    const s = await chat([], {
      info: { folder: "C:\\work\\alpha", createdAt: "2026-12-01T10:00:00Z" },
      others: [
        info("c3", {
          projectId: "p-c1",
          folder: "C:\\work\\newest",
          createdAt: "2026-12-02T10:00:00Z",
        }),
        info("c2", { folder: "C:\\work\\beta" }),
      ],
    });
    await push(s, [
      rulesStatus("p-c1", "changedOutside", {
        changes: [
          { change: "added", ruleId: "r9", rule: "rm -rf build" },
          { change: "removed", ruleId: "r2", rule: "npm test" },
          {
            change: "changed",
            ruleId: "r3",
            rule: "git push",
            previous: "git status",
          },
          { change: "added", ruleId: "r4", rule: "echo \u202e" },
        ],
      }),
      rulesStatus("p-c2", "unreadable", { hash: null }),
    ]);
    const lines = Array.from(document.querySelectorAll(".notice.rules")).map(
      (e) => e.textContent.replace(/\s+/g, " "),
    );
    expect(lines).toHaveLength(2);
    expect(lines[0]).toContain(
      "The permission rules for newest were changed outside svapna. Until you acknowledge, svapna asks for everything the new rules would allow.",
    );
    expect(lines[0]).not.toContain("p-c1");
    for (const part of [
      "Added: rm -rf build",
      "Removed: npm test",
      "Changed: git status → git push",
      "echo <U+202E>",
    ]) {
      expect(lines[0]).toContain(part);
    }
    expect(lines[1]).toContain(
      "svapna can't read the permission rules in C:\\h\\rules\\p-c2.toml, so it asks for every action until the file is fixed.",
    );
    const c1 =
      "svapna checks commands before they run and asks you when it isn't sure. This lowers risk; it is not a security boundary.";
    expect(document.body.textContent.split(c1)).toHaveLength(2);
    expect(hasButton("Acknowledge")).toBe(true);
    await push(s, [rulesStatus("p-c1", "ok")]);
    expect(document.querySelectorAll(".notice.rules")).toHaveLength(1);
    expect(document.body.textContent).not.toContain(
      "not a security boundary.svapna checks",
    );
  });

  test("T-P2.6-88 Acknowledge sends the hash shown; a newer status changes what it sends; hashMismatch waits (Q19)", async () => {
    let s = await chat([]);
    await push(s, [rulesStatus("p-c1", "changedOutside", { hash: "h1" })]);
    const d = s.fr.hold("rules.acknowledge");
    await click(buttonNamed("Acknowledge"));
    await click(buttonNamed("Acknowledge"));
    expect(s.fr.requests("rules.acknowledge")).toEqual([
      { projectId: "p-c1", hash: "h1" },
    ]);
    expect(buttonNamed("Acknowledge").disabled).toBe(true);
    d.resolve({});
    await settle();
    expect(document.querySelectorAll(".notice.rules")).toHaveLength(0);
    document.body.innerHTML = "";

    s = await chat([]);
    await push(s, [
      rulesStatus("p-c1", "changedOutside", { hash: "h1" }),
      rulesStatus("p-c1", "changedOutside", { hash: "h2" }),
    ]);
    await click(buttonNamed("Acknowledge"));
    expect(s.fr.requests("rules.acknowledge")).toEqual([
      { projectId: "p-c1", hash: "h2" },
    ]);
    document.body.innerHTML = "";

    s = await chat([]);
    await push(s, [rulesStatus("p-c1", "changedOutside", { hash: "h1" })]);
    s.fr.on("rules.acknowledge", () => {
      throw rpcError(-32602, "hashMismatch");
    });
    await click(buttonNamed("Acknowledge"));
    expect(text(".notice.rules")).toContain("The rules changed again.");
    expect(buttonNamed("Acknowledge").disabled).toBe(true);
    await push(s, [
      rulesStatus("p-c1", "changedOutside", {
        hash: "h3",
        changes: [{ change: "added", ruleId: "r5", rule: "make" }],
      }),
    ]);
    expect(text(".notice.rules")).toContain("Added: make");
    expect(buttonNamed("Acknowledge").disabled).toBe(false);
    document.body.innerHTML = "";

    s = await chat([]);
    await push(s, [rulesStatus("p-c1", "changedOutside", { hash: null })]);
    await click(buttonNamed("Acknowledge"));
    expect(s.fr.requests("rules.acknowledge")).toEqual([
      { projectId: "p-c1", hash: null },
    ]);
  });

  test("T-P2.6-90 rules lines are rebuilt on reconnect from what that connection sends", async () => {
    const s = await chat([], { others: [info("c2")] });
    await push(s, [
      rulesStatus("p-c1", "changedOutside"),
      rulesStatus("p-c2", "unreadable"),
    ]);
    expect(document.querySelectorAll(".notice.rules")).toHaveLength(2);
    await push(s, [
      conn("reconnecting"),
      CONNECTED,
      rulesStatus("p-c2", "unreadable"),
    ]);
    expect(document.querySelectorAll(".notice.rules")).toHaveLength(1);
  });
});

describe("C, N", () => {
  test("T-P2.6-92 no app string calls permissions a sandbox, boundary or guarantee, except C1's sentence", () => {
    const sources = import.meta.glob<string>(
      ["../model/copy.ts", "../ui/*.tsx"],
      {
        query: "?raw",
        import: "default",
        eager: true,
      },
    );
    const files = Object.keys(sources);
    expect(files.length).toBeGreaterThan(5);
    const c1 =
      "svapna checks commands before they run and asks you when it isn't sure. This lowers risk; it is not a security boundary.";
    let found = false;
    for (const f of files) {
      const src = sources[f] ?? "";
      if (src.includes(c1)) {
        found = true;
      }
      const strings = src.match(/"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`/g) ?? [];
      for (const str of strings) {
        expect(
          str.replace(c1, "").replace("not a security boundary", ""),
          f,
        ).not.toMatch(/sandbox|boundary|guarantee/i);
      }
    }
    expect(found).toBe(true);
  });

  test("T-P2.6-94 N1: replay, switching chats, reconnect and other windows' events send no action", async () => {
    const s = await chat(
      [
        ...TASK,
        { type: "modeChanged", mode: "acceptEdits" },
        finished("user", "done", { commit: COMMIT }),
        { type: "harnessNote", taskId: "t1", kind: "closed", text: "x" },
      ],
      { others: [info("c2"), info("c3")] },
    );
    await push(s, [rulesStatus("p-c1", "changedOutside")]);
    await openChat(s, "c2");
    await openChat(s, "c1");
    await push(s, [conn("reconnecting"), CONNECTED]);
    await push(s, [
      note("chat.deleted", { chatId: "c3" }),
      rulesStatus("p-c1", "ok"),
    ]);
    await key("j", { ctrlKey: true }, document.body);
    for (const t of ["focus", "blur", "resize"]) {
      act(() => {
        window.dispatchEvent(new Event(t));
      });
    }
    await settle();
    expect(actionsSent(s)).toEqual([]);
  });

  test("T-P2.6-95 N2: every method the window sent in these cases is on the allow-list", async () => {
    const s = await chat(TASK);
    await click(buttonNamed("Mark done"));
    await click(must(document.querySelector<HTMLButtonElement>("button.mode")));
    for (const c of s.fr.calls.filter((x) => x.cmd === "daemon_request")) {
      expect(ALLOWED_METHODS as readonly string[]).toContain(c.method);
    }
  });

  test("T-P2.6-96 N3: no timers or animation frames with every new line on screen", async () => {
    vi.useFakeTimers({
      toFake: [
        "setTimeout",
        "clearTimeout",
        "setInterval",
        "clearInterval",
        "requestAnimationFrame",
        "cancelAnimationFrame",
      ],
    });
    const s = await chat([...TASK]);
    await push(s, [workspace("c1"), rulesStatus("p-c1", "changedOutside")]);
    await act(async () => {
      await vi.runOnlyPendingTimersAsync();
    });
    await click(must(document.querySelector<HTMLButtonElement>(".ws-toggle")));
    await act(async () => {
      await vi.runOnlyPendingTimersAsync();
    });
    expect(await appTimerCount()).toBe(0);
  });
});
