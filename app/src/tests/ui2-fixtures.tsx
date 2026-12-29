// UI-2 stage 1 fixtures (ui2-stage1-daemon-tests.md); COPY2 holds the spec's copy table, typed from it.
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import type { BatchItem } from "../relay/types";
import { must } from "./a4-fixtures";
import { note, push, settle } from "./harness";
import {
  type Opts,
  type Setup9,
  chatPane,
  chatRow,
  lastSeq,
  o9Info,
  open9,
  sent,
  text,
} from "./o9-fixtures";

export const COPY2 = {
  GC1: "The end of its output:",
  GC2: "Earlier output isn't shown.",
  US1: ["1 call without counts", "2 calls without counts"],
  FL1: "and 20 more",
  TL1: [
    ["edit_file", "path", "Editing "],
    ["write_file", "path", "Writing "],
    ["read_file", "path", "Reading "],
    ["list", "path", "Listing "],
    ["search", "pattern", "Searching for "],
    ["run_shell", "command", "Running "],
  ],
};

export const LS = "x".repeat(200);
export const BADGE = "waiting on you";
export const SAYS_WAITING = "waiting for your answer";
export const SAYS_FINISHED = "Finished.";
export const MARK = ["Mark done", "Close task", "Discard"];
export const ID = "g1";

type GateFinished = Extract<ChatEvent, { type: "gateFinished" }>;

// A failed run of the constraints whose check `name` failed.
export function failedRun(
  name = "lint",
  o: Partial<GateFinished> = {},
): GateFinished {
  return {
    type: "gateFinished",
    taskId: "t1",
    run: 1,
    result: "failed",
    layers: [
      {
        layer: "constraints",
        state: "failed",
        checks: [{ name, result: "failed", exitCode: 1, durationMs: 12_000 }],
      },
    ],
    failed: { layer: "constraints", name },
    ...o,
  };
}

export function gateCard(
  o: Partial<Extract<ChatEvent, { type: "gateCard" }>> = {},
): ChatEvent {
  return {
    type: "gateCard",
    taskId: "t1",
    cardId: ID,
    failedRuns: 3,
    allowance: 2,
    ...o,
  };
}

export const WAITING: ChatEvent = {
  type: "taskState",
  taskId: "t1",
  state: "waiting",
};

export const CALL: ChatEvent = {
  type: "toolCall",
  messageId: "m1",
  partIndex: 1,
  callId: "k1",
  name: "run_shell",
  args: { command: "npm test" },
};

export const ASK: ChatEvent = {
  type: "permissionAsked",
  askId: "a1",
  callId: "k1",
  tool: "run_shell",
  summary: "npm test",
  reasons: ["defaultAsk"],
  alwaysAllow: null,
  offers: ["allowOnce", "deny"],
};

export const REVIEW: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t0"],
  headCommit: "c".repeat(40),
  mode: "ask",
  level: "approve",
  reasons: [],
  tasks: [{ taskId: "t0", level: "approve" }],
  sections: [],
};

export function said(
  id: string,
  spoken = `message ${id}`,
  origin: "typed" | "pasted" = "typed",
): ChatEvent {
  return {
    type: "userMessage",
    messageId: id,
    spans: [{ text: spoken, origin }],
  };
}

export function answer(id: string, words: string): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: id, role: "model" },
    { type: "textDelta", messageId: id, partIndex: 0, text: words },
    { type: "partEnd", messageId: id, partIndex: 0 },
    { type: "messageEnded", messageId: id, finishReason: "STOP" },
  ];
}

export function stateNote(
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

// One event of chat c3 with the time it was stored; `at` undefined leaves the key out.
export type Timed = readonly [event: ChatEvent, at?: unknown];

export function timedItem(
  chatId: string,
  seq: number,
  [event, at]: Timed,
): BatchItem {
  return note("chat.event", {
    chatId,
    seq,
    event,
    ...(at === undefined ? {} : { storedAt: at }),
  });
}

export async function tellAt(s: Setup9, ...events: Timed[]): Promise<void> {
  const from = lastSeq(s) + 1;
  await push(
    s,
    events.map((e, i) => timedItem("c3", from + i, e)),
  );
}

// c3 with `events` stored, opened and replayed.
export function openAt(
  events: Timed[],
  state: ChatState = "idle",
  o: Opts = {},
  info: Partial<ChatInfo> = {},
): Promise<Setup9> {
  return open9({
    chats: [
      o9Info("c2"),
      o9Info("c3", { state, openTask: true, lastSeq: events.length, ...info }),
    ],
    open: null,
    ...o,
    configure: (fr, srv) => {
      fr.on("chat.subscribe", (p) => {
        if (p.chatId !== "c3") {
          return { lastSeq: p.afterSeq };
        }
        const from = p.afterSeq as number;
        const items = events.map((e, i) => timedItem("c3", i + 1, e));
        queueMicrotask(() => {
          if (items.length > from) {
            fr.push(items.slice(from));
          }
        });
        return { lastSeq: Math.max(from, events.length) };
      });
      o.configure?.(fr, srv);
    },
  }).then(async (s) => {
    act(() => {
      s.store.openChat("c3");
    });
    await settle();
    return s;
  });
}

export function pill(chatId: string): string | null {
  const el = chatRow(chatId).querySelector(".state");
  return el === null ? null : text(el);
}

export function gates(): HTMLElement[] {
  return Array.from(
    chatPane().querySelectorAll<HTMLElement>("[data-card]"),
  ).filter((el) => text(el).includes("Checks still fail"));
}

export function gate(): HTMLElement {
  return must(gates()[0]);
}

export function taskActions(): HTMLButtonElement[] {
  return Array.from(
    document.querySelectorAll<HTMLButtonElement>(
      ".task-actions > .actions button",
    ),
  );
}

export function divider(at = 0): HTMLElement {
  return must(document.querySelectorAll<HTMLElement>(".task-divider")[at]);
}

export function rowsBox(): HTMLElement {
  return must(chatPane().querySelector<HTMLElement>(".rows"));
}

export async function press(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<void> {
  act(() => {
    fireEvent.keyDown(target, { key: k, ...init });
    fireEvent.keyUp(target, { key: k, ...init });
  });
  await settle();
}

export const ctrlJ = (target?: Element) =>
  press("j", { ctrlKey: true }, target);

export function openId(s: Setup9): string | null {
  return s.store.getSnapshot().openChatId;
}

// Everything the polite live region says from now on.
export function polite(): string[] {
  const list: string[] = [];
  const watch = new MutationObserver((all) => {
    for (const { target } of all) {
      list.push(text(target as Element));
    }
  });
  watch.observe(must(document.querySelector('[aria-live="polite"]')), {
    childList: true,
  });
  return list;
}

// Every case's end: nothing was answered for the user, and no gate card was notified.
export function nothingAnswered(s: Setup9): void {
  for (const m of [
    "gate.answer",
    "permission.answer",
    "review.answer",
    "task.markDone",
    "task.close",
    "task.discard",
    "task.bringBack",
  ] as const) {
    expect(sent(s, m), m).toEqual([]);
  }
  for (const c of s.fr.commands("notify_waiting")) {
    expect(c.params).not.toEqual({ pendingAskId: ID });
  }
}

const TEXTS = ["toLocaleString", "toLocaleDateString", "toLocaleTimeString"];
const REAL = Intl.DateTimeFormat;

// The PC's own time zone and format, for this file's cases.
export function usePc(zone = "Asia/Kolkata", locale = "en-GB"): void {
  const env = (
    globalThis as unknown as { process: { env: Record<string, string> } }
  ).process.env;
  const was = env.TZ;
  beforeEach(() => {
    setPc(zone, locale);
  });
  afterEach(() => {
    if (was === undefined) {
      delete env.TZ;
    } else {
      env.TZ = was;
    }
  });
}

export function setPc(zone: string, locale: string): void {
  (
    globalThis as unknown as { process: { env: Record<string, string> } }
  ).process.env.TZ = zone;
  for (const name of TEXTS as "toLocaleString"[]) {
    vi.spyOn(Date.prototype, name).mockImplementation(function (
      this: Date,
      asked?: Intl.LocalesArgument,
      o?: Intl.DateTimeFormatOptions,
    ) {
      const parts: Intl.DateTimeFormatOptions = o ?? {
        [name.includes("Time") ? "timeStyle" : "dateStyle"]: "medium",
      };
      return new REAL(asked ?? locale, { timeZone: zone, ...parts }).format(
        this,
      );
    });
  }
  vi.stubGlobal(
    "Intl",
    Object.assign(Object.create(Intl) as typeof Intl, {
      DateTimeFormat: function (
        asked?: Intl.LocalesArgument,
        o?: Intl.DateTimeFormatOptions,
      ) {
        return new REAL(asked ?? locale, { timeZone: zone, ...o });
      },
    }),
  );
}
