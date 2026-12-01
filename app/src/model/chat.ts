// One chat as the window shows it: rows built from its events, applied strictly in seq order (P1.6 S4, S5).
import type { ChatEvent } from "../generated/ChatEvent";
import type { QueuedMessage } from "../generated/QueuedMessage";
import type { RetryingReason } from "../generated/RetryingReason";
import type { StopReason } from "../generated/StopReason";
import type { ToolResultOutcome } from "../generated/ToolResultOutcome";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import type { JsonValue } from "../generated/serde_json/JsonValue";

export type Row =
  | { kind: "user"; id: string; spans: UserMessageSpan[] }
  | {
      kind: "text";
      id: string;
      messageId: string;
      partIndex: number;
      text: string;
      done: boolean;
    }
  | {
      kind: "tool";
      id: string;
      callId: string;
      name: string;
      args: Record<string, JsonValue | undefined>;
      display: string | null;
      outcome: ToolResultOutcome | null;
      resultSeq: number | null;
    }
  | {
      kind: "retry";
      id: string;
      seq: number;
      waitSeconds: number;
      reason: RetryingReason;
      arrivedAt: number;
    }
  | { kind: "note"; id: string; text: string }
  | { kind: "stop"; id: string; reason: StopReason; message: string };

export interface ChatView {
  chatId: string;
  lastSeq: number;
  rows: Row[];
  index: Record<string, number>;
  lastStop: StopReason | null;
  resubscribing: boolean;
  resubscribeAgain: boolean;
  pending: QueuedMessage[];
  returned: QueuedMessage[];
  queueNotice: boolean;
}

export function emptyView(chatId: string): ChatView {
  return {
    chatId,
    lastSeq: 0,
    rows: [],
    index: {},
    lastStop: null,
    resubscribing: false,
    resubscribeAgain: false,
    pending: [],
    returned: [],
    queueNotice: false,
  };
}

const HARNESS_PREFIX = "[svapna harness note, not from the user]";

function push(view: ChatView, key: string, row: Row): ChatView {
  return {
    ...view,
    rows: [...view.rows, row],
    index: { ...view.index, [key]: view.rows.length },
  };
}

function update(view: ChatView, key: string, f: (row: Row) => Row): ChatView {
  const at = view.index[key];
  const row = at === undefined ? undefined : view.rows[at];
  if (at === undefined || row === undefined) {
    return view;
  }
  const rows = [...view.rows];
  rows[at] = f(row);
  return { ...view, rows };
}

// Applies one event already known to be the next seq (S4).
export function applyEvent(
  view: ChatView,
  seq: number,
  event: ChatEvent,
  now: number,
): ChatView {
  const id = `s${String(seq)}`;
  const v = { ...view, lastSeq: seq };
  switch (event.type) {
    case "userMessage":
      return push(v, id, { kind: "user", id, spans: event.spans });
    case "textDelta": {
      const key = `t:${event.messageId}:${String(event.partIndex)}`;
      if (v.index[key] === undefined) {
        return push(v, key, {
          kind: "text",
          id,
          messageId: event.messageId,
          partIndex: event.partIndex,
          text: event.text,
          done: false,
        });
      }
      return update(v, key, (row) =>
        row.kind === "text" ? { ...row, text: row.text + event.text } : row,
      );
    }
    case "partEnd":
      return update(
        v,
        `t:${event.messageId}:${String(event.partIndex)}`,
        (row) => (row.kind === "text" ? { ...row, done: true } : row),
      );
    case "messageEnded": {
      let next = v;
      for (const row of v.rows) {
        if (
          row.kind === "text" &&
          row.messageId === event.messageId &&
          !row.done
        ) {
          next = update(
            next,
            `t:${row.messageId}:${String(row.partIndex)}`,
            (r) => (r.kind === "text" ? { ...r, done: true } : r),
          );
        }
      }
      return next;
    }
    case "toolCall":
      return push(v, `c:${event.callId}`, {
        kind: "tool",
        id,
        callId: event.callId,
        name: event.name,
        args: event.args,
        display: null,
        outcome: null,
        resultSeq: null,
      });
    case "toolResult": {
      const key = `c:${event.callId}`;
      if (v.index[key] === undefined) {
        return push(v, key, {
          kind: "tool",
          id,
          callId: event.callId,
          name: event.name,
          args: {},
          display: event.display,
          outcome: event.outcome,
          resultSeq: seq,
        });
      }
      return update(v, key, (row) =>
        row.kind === "tool"
          ? {
              ...row,
              display: event.display,
              outcome: event.outcome,
              resultSeq: seq,
            }
          : row,
      );
    }
    case "retrying":
      return push(v, id, {
        kind: "retry",
        id,
        seq,
        waitSeconds: event.waitSeconds,
        reason: event.reason,
        arrivedAt: now,
      });
    case "layer1Reask":
      return push(v, id, {
        kind: "note",
        id,
        text: `The model's tool call was invalid, so svapna asked again: ${event.error}`,
      });
    case "harnessNote": {
      const text = event.text.startsWith(HARNESS_PREFIX)
        ? event.text.slice(HARNESS_PREFIX.length).trim()
        : event.text;
      return push(v, id, { kind: "note", id, text });
    }
    case "resumed":
      return push(v, id, {
        kind: "note",
        id,
        text:
          event.cause === "providerError"
            ? "Continuing after a provider error"
            : "Resuming after a restart",
      });
    case "taskState":
      return event.state === "running" ? { ...v, lastStop: null } : v;
    case "error":
      return push({ ...v, lastStop: event.kind }, id, {
        kind: "stop",
        id,
        reason: event.kind,
        message: event.message,
      });
    case "messageStarted":
    case "cancelRequested":
    case "permissionAsked":
    case "permissionAnswered":
    case "permissionCancelled":
    case "permissionRuleUndone":
    case "initGitOffered":
    case "modeChanged":
    case "taskFinished":
    case "taskDiscarded":
      return v;
  }
}

// Whether the working indicator shows: the chat runs and no model text is streaming (S4, C22).
export function isWorking(view: ChatView, running: boolean): boolean {
  if (!running) {
    return false;
  }
  const last = view.rows[view.rows.length - 1];
  return !(last?.kind === "text" && !last.done);
}
