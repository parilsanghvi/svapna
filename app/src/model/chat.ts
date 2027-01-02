// One chat as the window shows it: rows built from its events, applied strictly in seq order (P1.6 S4, S5).
import type { AuthStop } from "../generated/AuthStop";
import type { AutoOutcome } from "../generated/AutoOutcome";
import type { AutoStage } from "../generated/AutoStage";
import type { BranchAt } from "../generated/BranchAt";
import type { BringBackClash } from "../generated/BringBackClash";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { CatchUpSkipReason } from "../generated/CatchUpSkipReason";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatMode } from "../generated/ChatMode";
import type { ChatPicture } from "../generated/ChatPicture";
import type { DeclineStop } from "../generated/DeclineStop";
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import type { GateChange } from "../generated/GateChange";
import type { GateCheck } from "../generated/GateCheck";
import type { GateLayer } from "../generated/GateLayer";
import type { GateOutput } from "../generated/GateOutput";
import type { GatePlan } from "../generated/GatePlan";
import type { LeftOut } from "../generated/LeftOut";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PermissionReason } from "../generated/PermissionReason";
import type { OutsideAsk } from "../generated/OutsideAsk";
import type { OutsideLine } from "../generated/OutsideLine";
import type { OutsideStage } from "../generated/OutsideStage";
import type { PromptGateCheck } from "../generated/PromptGateCheck";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import type { PromptStop } from "../generated/PromptStop";
import type { ProviderId } from "../generated/ProviderId";
import type { QueuedMessage } from "../generated/QueuedMessage";
import type { ResumeCause } from "../generated/ResumeCause";
import type { RetryingReason } from "../generated/RetryingReason";
import type { ReviewAnswer } from "../generated/ReviewAnswer";
import type { ReviewCardTask } from "../generated/ReviewCardTask";
import type { ReviewLevel } from "../generated/ReviewLevel";
import type { ReviewReason } from "../generated/ReviewReason";
import type { ReviewSection } from "../generated/ReviewSection";
import type { ScriptView } from "../generated/ScriptView";
import type { StopReason } from "../generated/StopReason";
import type { TaskChecks } from "../generated/TaskChecks";
import type { TaskClosedAs } from "../generated/TaskClosedAs";
import type { TaskClosedBy } from "../generated/TaskClosedBy";
import type { TaskFlag } from "../generated/TaskFlag";
import type { TaskGate } from "../generated/TaskGate";
import type { TaskMemory } from "../generated/TaskMemory";
import type { TaskUsage } from "../generated/TaskUsage";
import type { ToolResultOutcome } from "../generated/ToolResultOutcome";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import type { JsonValue } from "../generated/serde_json/JsonValue";
import { GATE_COPY, type GateProgress, ONBOARDING_COPY } from "./copy";
import { END_CHECK_NOT_READY, checkOffCopy } from "./modelCopy";

// b8 ST8: a picture of a message; its entry stays when it is deleted.
export type SentPicture = ChatPicture & { isDeleted?: true };

// `at` is when it was stored, or when an answer began; absent for older events (UI-2 TM1).
export type Row = RowBody & { at?: string };

type RowBody =
  | {
      kind: "user";
      id: string;
      spans: UserMessageSpan[];
      pictures?: SentPicture[];
      startsTask: boolean;
      taskId: string | null;
    }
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
      messageId: string | null;
      partIndex: number;
      callId: string;
      name: string;
      args: Record<string, JsonValue | undefined>;
      label: string | null;
      display: string | null;
      outcome: ToolResultOutcome | null;
      resultSeq: number | null;
      verdict: Verdict | null;
      // How a use of an MCP tool went, and where it is until then (V2.6 MCP5 D4).
      outside: OutsideLine | null;
      now: OutsideNow | null;
    }
  | {
      kind: "retry";
      id: string;
      seq: number;
      waitSeconds: number;
      reason: RetryingReason;
      provider: ProviderId;
      arrivedAt: number;
    }
  | {
      kind: "agentNote";
      id: string;
      messageId: string;
      partIndex: number;
      text: string;
    }
  | { kind: "model"; id: string; model: string; before: string | null }
  | { kind: "note"; id: string; text: string; run?: "starts" | "ended" }
  | { kind: "noted"; id: string; itemId: string; text: string }
  | {
      kind: "stop";
      id: string;
      reason: StopReason;
      message: string;
      auth: AuthStop | null;
      declined: DeclineStop | null;
      // The answer above it was cut off.
      isHalf: boolean;
    }
  | {
      kind: "proposal";
      id: string;
      seq: number;
      proposal: ProjectConfigProposal;
    }
  | {
      kind: "gateCard";
      id: string;
      cardId: string;
      taskId: string;
      failedRuns: number;
      plan: GatePlan | null;
      // b4 DM4: of the tree its checks ran on; null on a card from before that was stored.
      filesChanged: number | null;
      failure: GateFailure | null;
      status: "waiting" | "over" | GateCardAnswer;
    }
  | {
      kind: "planCard";
      id: string;
      planId: string;
      text: string;
      // The mode chosen first beside Accept (b7 CD1).
      before: ChatMode;
      status: "waiting" | "over" | "accepted";
    }
  | {
      kind: "taskEnd";
      id: string;
      by: TaskClosedBy;
      closedAs: TaskClosedAs;
      commit: string | null;
      filesChanged: number;
      files: GateChange[];
      filesMore: number;
      flags: TaskFlag[];
      nestedLeftOut: string[];
      nestedLeftOutMore: number;
      taskId: string;
      bringBack: BringBackLine | null;
      kept: boolean;
      usage: TaskUsage | null;
      checks: TaskChecks;
      gate: TaskGate | null;
      memories: readonly TaskMemory[];
      memoriesMore: number;
    }
  | {
      kind: "taskDiscarded";
      id: string;
      files: number;
      flags: TaskFlag[];
      usage: TaskUsage | null;
    }
  | {
      kind: "pickedUp";
      id: string;
      files: PickedFile[];
      total: number;
      leftOut: LeftOut[];
      leftOutTotal: number;
      movedTo: BranchAt | null;
    }
  | {
      kind: "notPickedUp";
      id: string;
      reason: CatchUpSkipReason;
      detail: string | null;
      path: string | null;
      since: string;
      triedAt: string;
      waitsFor: WaitsFor | null;
    }
  | {
      kind: "otherBranch";
      id: string;
      folder: BranchAt;
      chat: BranchAt;
      gone: boolean;
    }
  | { kind: "chatMoved"; id: string; to: BranchAt }
  | ReviewCardRow
  | AskRow;

export type FileStatus = "added" | "changed" | "deleted";

export interface PickedFile {
  path: string;
  status: FileStatus;
}

// What keeps the folder's changes out, and the row it is on (catch-up A5).
export interface WaitsFor {
  what: "press" | "review" | "clash";
  row: string;
}

// The one row that offers to move the chat, and where to (catch-up A3).
export interface MoveSpot {
  row: string;
  place: BranchAt;
  home?: true;
}

// UI-2 GC3, GC4: what failed in a task's latest failed run; `layer` and `check` are null when the run's layers don't have them.
export interface GateFailure {
  taskId: string;
  name: string | null;
  layer: GateLayer | null;
  check: GateCheck | null;
  output: GateOutput | null;
}

// The two tools that reach every MCP server (V2.6 MCP3).
const OUTSIDE_TOOLS: ReadonlySet<string> = new Set(["find_tool", "call_tool"]);

export const isOutsideTool = (name: string): boolean => OUTSIDE_TOOLS.has(name);

export interface OutsideNow {
  // `refused`: the user didn't let the program start.
  step: "waiting" | "refused" | OutsideStage;
  server: string;
  tool: string | null;
}

// O9 V1: a review card, replaced by a newer one when nobody answered it.
export interface ReviewCardRow {
  kind: "reviewCard";
  id: string;
  cardId: string;
  taskIds: string[];
  level: ReviewLevel;
  reasons: ReviewReason[];
  tasks: ReviewCardTask[];
  sections: ReviewSection[];
  status: "waiting" | "replaced" | ReviewAnswer;
}

// A4 L1, L2: what the judge made of a call, from its autoVerdict event.
export interface Verdict {
  outcome: AutoOutcome;
  label: string;
  stage: AutoStage;
  repeat: boolean;
}

// Where a finished task's changes are (P2.8 A1, H2): in the folder, held in the clone, (an abandoned task) not brought back, or answered Bring back with no outcome yet. Issue 304: of several tasks held on a clash, the last one asks for the versions and the others point to it.
export type BringBackLine =
  | {
      state: "brought";
      branch: string | null;
      paths: string[];
      kept: string[];
      replaced: string[];
      backup: { dir: string; until: string } | null;
      nothingWritten: boolean;
      allWritten: boolean;
    }
  | {
      state: "held";
      reason: BringBackHeldReason;
      paths: string[];
      detail: string | null;
      savedTo: string | null;
    }
  | {
      state: "clash";
      clashes: BringBackClash[];
      total: number;
      others: number;
    }
  | { state: "clashBelow" }
  | { state: "otherBranch"; folder: BranchAt; chat: BranchAt; gone: boolean }
  | { state: "notBrought" }
  | { state: "notBroughtYet" };

export type AskStatus =
  | { state: "waiting" }
  | { state: "answered"; answer: PermissionAnswer; ruleId: string | null }
  | { state: "cancelled" };

// A permission prompt or an init offer, with the tool call's arguments when its toolCall is in the chat (P2.6 P2, P8).
export interface AskRow {
  kind: "ask";
  id: string;
  seq: number;
  askId: string;
  callId: string;
  offer: "permission" | "init";
  tool: string;
  summary: string;
  reasons: PermissionReason[];
  description: string | null;
  alwaysAllow: string | null;
  offers: PermissionAnswer[];
  stop: PromptStop | null;
  scripts: ScriptView[];
  gitLoginOff: boolean;
  gateCheck: PromptGateCheck | null;
  // An MCP tool's call, or the start of its program (V2.6 MCP5).
  outside: OutsideAsk | null;
  folder: string;
  call: Record<string, JsonValue | undefined> | null;
  status: AskStatus;
  undone: boolean;
}

// UI-4 SP7b: where each row is, in two parts so that a new row copies only the small one.
export interface RowIndex {
  old: Readonly<Record<string, number>>;
  recent: Readonly<Record<string, number>>;
  size: number;
}
const RECENT = 64;

function indexed({ old, recent, size }: RowIndex, key: string, at: number) {
  return size < RECENT
    ? { old, recent: { ...recent, [key]: at }, size: size + 1 }
    : { old: { ...old, ...recent, [key]: at }, recent: {}, size: 0 };
}

export function placeOf(view: ChatView, key: string): number | undefined {
  return view.index.recent[key] ?? view.index.old[key];
}

export interface ChatView {
  chatId: string;
  lastSeq: number;
  rows: Row[];
  index: RowIndex;
  lastStop: StopReason | null;
  // The row of that stop.
  stopId: string | null;
  resubscribing: boolean;
  resubscribeAgain: boolean;
  pending: QueuedMessage[];
  returned: QueuedMessage[];
  queueNotice: boolean;
  replayTo: number | null;
  taskIds: Record<string, true>;
  taskOpen: boolean | null;
  taskCommits: string[];
  deleted: boolean;
  modeChanges: { seq: number; mode: ChatMode }[];
  gate: { run: number; progress: GateProgress | null } | null;
  failure: GateFailure | null;
  answerBegan: { messageId: string; at: string } | null;
  review: string | null;
  moveSpot: MoveSpot | null;
  folderLine: string | null;
  pickedUp: boolean;
  justMoved: boolean;
  // The row of each picture, and the deleted ones whose file is still there (b8 ST8).
  pictureRows: Record<string, string>;
  picturesHeld: Record<string, true>;
}

export function emptyView(chatId: string): ChatView {
  return {
    chatId,
    lastSeq: 0,
    rows: [],
    index: { old: {}, recent: {}, size: 0 },
    lastStop: null,
    stopId: null,
    resubscribing: false,
    resubscribeAgain: false,
    pending: [],
    returned: [],
    queueNotice: false,
    replayTo: null,
    taskIds: {},
    taskOpen: null,
    taskCommits: [],
    deleted: false,
    modeChanges: [],
    gate: null,
    failure: null,
    answerBegan: null,
    review: null,
    moveSpot: null,
    folderLine: null,
    pickedUp: false,
    justMoved: false,
    pictureRows: {},
    picturesHeld: {},
  };
}

const HARNESS_PREFIX = "[svapna harness note, not from the user]";
const NOTE_LINES: Record<string, string> = {
  reminder: "svapna reminded the agent to finish the task",
  closed: "svapna told the agent you closed the task",
  discarded: "svapna told the agent you discarded the task's changes",
  gateRetry: GATE_COPY.retryNote,
  planRequest: GATE_COPY.planNote,
  onboardingListing: ONBOARDING_COPY.listing,
  onboardingLastCall: ONBOARDING_COPY.lastCall,
};

// CH4, issue 304 K7, catch-up N1 and B4: a divider or a line of the chat already says what these notes tell the model.
const SHOWN_ELSEWHERE: ReadonlySet<string> = new Set([
  "handoff",
  "kept",
  "caughtUp",
  "folderBranch",
  "planBegan",
  "planEnded",
]);

const REMEMBER = "/remember";

const RESUMED: Record<ResumeCause, string> = {
  restart: "Resuming after a restart",
  providerError: "Continuing after a provider error",
  stopped: "Continuing",
};

// O3 E6: the notes that start a run, or that follow one that has ended.
const NOTE_RUNS: Record<string, "starts" | "ended"> = {
  gateRetry: "starts",
  closed: "ended",
  discarded: "ended",
};

function push(view: ChatView, key: string, row: Row): ChatView {
  return {
    ...view,
    rows: [...view.rows, row],
    index: indexed(view.index, key, view.rows.length),
  };
}

function update(view: ChatView, key: string, f: (row: Row) => Row): ChatView {
  const at = placeOf(view, key);
  const row = at === undefined ? undefined : view.rows[at];
  if (at === undefined || row === undefined) {
    return view;
  }
  const rows = [...view.rows];
  rows[at] = f(row);
  return { ...view, rows };
}

// O9 G6: a card nobody answered stops waiting at its task's end, its task's next run or a user message.
function endCards(view: ChatView, taskId: string | null): ChatView {
  const over = (row: Row) =>
    row.kind === "gateCard" &&
    row.status === "waiting" &&
    (taskId === null || row.taskId === taskId);
  return view.rows.some(over)
    ? {
        ...view,
        rows: view.rows.map((row) =>
          row.kind === "gateCard" && over(row)
            ? { ...row, status: "over" }
            : row,
        ),
      }
    : view;
}

// b7 PL4: what answers a plan without accepting it.
function endPlans(view: ChatView): ChatView {
  const at = view.rows.findLast((r) => r.kind === "planCard");
  return at?.kind === "planCard" && at.status === "waiting"
    ? update(view, `p:${at.planId}`, () => ({ ...at, status: "over" }))
    : view;
}

// b7 MD4: in Plan a command's card keeps two answers, also after Plan is left.
function narrowed(row: Row): Row {
  return row.kind === "ask" &&
    row.status.state === "waiting" &&
    row.gateCheck === null &&
    (row.tool === "run_shell" || row.tool === "call_tool")
    ? {
        ...row,
        alwaysAllow: null,
        offers: row.offers.filter((a) => a === "allowOnce" || a === "deny"),
      }
    : row;
}

const isInPlan = (view: ChatView): boolean =>
  view.modeChanges.at(-1)?.mode === "plan";

// b7 question 1, A: the mode from before Plan, if it asks before commands.
function modeBeforePlan(view: ChatView): ChatMode {
  const before = view.modeChanges.findLast(({ mode }) => mode !== "plan");
  return before?.mode === "acceptEdits" ? "acceptEdits" : "ask";
}

function failureOf(
  event: Extract<ChatEvent, { type: "gateFinished" }>,
): GateFailure {
  const kind = event.failed?.layer;
  const name = event.failed?.name ?? null;
  const layer = event.layers.find((l) => l.layer === kind) ?? null;
  const named = layer?.checks.filter((c) => c.name === name) ?? [];
  return {
    taskId: event.taskId,
    name,
    layer,
    check: named.find((c) => c.result !== "passed") ?? named[0] ?? null,
    output: event.failedOutput ?? null,
  };
}

// Applies one event already known to be the next seq (S4), giving a row it starts the time it was stored.
export function applyEvent(
  view: ChatView,
  seq: number,
  event: ChatEvent,
  now: number,
  storedAt?: string | null,
): ChatView {
  const next = applyBody(view, seq, event, now);
  const row = next.rows[view.rows.length];
  const at =
    event.type === "textDelta"
      ? view.answerBegan?.messageId === event.messageId
        ? view.answerBegan.at
        : null
      : storedAt;
  if (event.type === "messageStarted") {
    return {
      ...next,
      answerBegan:
        typeof at === "string" ? { messageId: event.messageId, at } : null,
    };
  }
  return row === undefined || typeof at !== "string"
    ? next
    : { ...next, rows: [...next.rows.slice(0, -1), { ...row, at }] };
}

function withNow(
  view: ChatView,
  callId: string,
  now: OutsideNow | null,
): ChatView {
  return update(view, `c:${callId}`, (row) =>
    row.kind === "tool" && row.outcome === null ? { ...row, now } : row,
  );
}

// The line of an MCP tool's call says that its card waits; a start's card has no tool to name.
function asking(
  view: ChatView,
  { callId, outside }: Extract<ChatEvent, { type: "permissionAsked" }>,
): ChatView {
  return outside == null
    ? view
    : withNow(
        view,
        callId,
        outside.kind === "call"
          ? { step: "waiting", server: outside.server, tool: outside.tool }
          : null,
      );
}

function answered(
  view: ChatView,
  { askId, answer }: Extract<ChatEvent, { type: "permissionAnswered" }>,
): ChatView {
  const at = placeOf(view, `a:${askId}`);
  const ask = at === undefined ? undefined : view.rows[at];
  if (ask?.kind !== "ask" || ask.outside === null) {
    return view;
  }
  const { server, kind } = ask.outside;
  const isRefused = kind === "start" && answer === "deny";
  return withNow(
    view,
    ask.callId,
    isRefused ? { step: "refused", server, tool: null } : null,
  );
}

function applyBody(
  view: ChatView,
  seq: number,
  event: ChatEvent,
  now: number,
): ChatView {
  const id = `s${String(seq)}`;
  const v = { ...view, lastSeq: seq };
  switch (event.type) {
    case "userMessage": {
      const pictures = event.pictures ?? [];
      const rows = pictures.map((p) => [p.id, id] as const);
      const pictureRows = { ...v.pictureRows, ...Object.fromEntries(rows) };
      const ended = { ...endPlans(endCards(v, null)), gate: null, pictureRows };
      return push(ended, id, {
        kind: "user",
        id,
        spans: event.spans,
        ...(pictures.length > 0 ? { pictures } : {}),
        startsTask: false,
        taskId: null,
      });
    }
    case "pictureDeleted": {
      const held =
        v.replayTo !== null && seq > v.replayTo
          ? { picturesHeld: { ...v.picturesHeld, [event.id]: true as const } }
          : {};
      return update({ ...v, ...held }, v.pictureRows[event.id] ?? "", (row) =>
        row.kind === "user" && row.pictures !== undefined
          ? {
              ...row,
              pictures: row.pictures.map((p) =>
                p.id === event.id ? { ...p, isDeleted: true } : p,
              ),
            }
          : row,
      );
    }
    case "pictureFileGone":
      return view;
    case "textDelta": {
      const key = `t:${event.messageId}:${String(event.partIndex)}`;
      if (placeOf(v, key) === undefined) {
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
        messageId: event.messageId,
        partIndex: event.partIndex,
        callId: event.callId,
        name: event.name,
        args: event.args,
        label: event.label ?? null,
        display: null,
        outcome: null,
        resultSeq: null,
        verdict: null,
        outside: null,
        now: null,
      });
    case "toolResult": {
      const key = `c:${event.callId}`;
      if (placeOf(v, key) === undefined) {
        return push(v, key, {
          kind: "tool",
          id,
          messageId: null,
          partIndex: 0,
          callId: event.callId,
          name: event.name,
          args: {},
          label: null,
          display: event.display,
          outcome: event.outcome,
          resultSeq: seq,
          verdict: null,
          outside: event.outside ?? null,
          now: null,
        });
      }
      return update(v, key, (row) =>
        row.kind === "tool"
          ? {
              ...row,
              display: event.display,
              outcome: event.outcome,
              resultSeq: seq,
              outside: event.outside ?? null,
              now: row.now?.step === "refused" ? row.now : null,
            }
          : row,
      );
    }
    case "toolProgress":
      return withNow(v, event.callId, {
        step: event.stage,
        server: event.server,
        tool: event.tool ?? null,
      });
    case "retrying":
      return push(v, id, {
        kind: "retry",
        id,
        seq,
        waitSeconds: event.waitSeconds,
        reason: event.reason,
        provider: event.provider ?? "gemini",
        arrivedAt: now,
      });
    case "agentNote":
      return push(v, id, {
        kind: "agentNote",
        id,
        messageId: event.messageId,
        partIndex: event.partIndex,
        text: event.text,
      });
    case "modelChanged":
      return push(v, id, {
        kind: "model",
        id,
        model: event.model,
        before: event.before ?? null,
      });
    case "autoCheckOff":
      return push(v, id, {
        kind: "note",
        id,
        text: checkOffCopy(event.cause, event.model),
      });
    case "layer1Reask":
      return push(v, id, {
        kind: "note",
        id,
        text: `The model's tool call was invalid, so svapna asked again: ${event.error}`,
      });
    case "harnessNote": {
      if (SHOWN_ELSEWHERE.has(event.kind ?? "")) {
        return v;
      }
      const line =
        event.kind === undefined || event.kind === null
          ? undefined
          : NOTE_LINES[event.kind];
      if (line !== undefined) {
        const run = NOTE_RUNS[event.kind ?? ""];
        return push(v, id, {
          kind: "note",
          id,
          text: line,
          ...(run !== undefined && { run }),
        });
      }
      const text = event.text.startsWith(HARNESS_PREFIX)
        ? event.text.slice(HARNESS_PREFIX.length).trim()
        : event.text;
      return push(v, id, { kind: "note", id, text });
    }
    case "remembered":
      return push(v, id, {
        kind: "noted",
        id,
        itemId: event.itemId,
        text: event.spans
          .map((s) => s.text)
          .join("")
          .slice(REMEMBER.length)
          .trim(),
      });
    case "resumed":
      return push(endPlans(v), id, {
        kind: "note",
        id,
        text: RESUMED[event.cause ?? "restart"],
      });
    case "taskState": {
      if (event.state !== "running") {
        const ended = event.state === "stopped" ? endPlans(v) : v;
        return { ...ended, gate: null };
      }
      const running = {
        ...v,
        lastStop: null,
        stopId: null,
        taskOpen: true,
        justMoved: v.taskIds[event.taskId] === true && v.justMoved,
      };
      return v.taskIds[event.taskId] === true
        ? running
        : markTaskStart(
            { ...running, taskIds: { ...v.taskIds, [event.taskId]: true } },
            event.taskId,
          );
    }
    case "taskFinished": {
      const commit = event.commit ?? null;
      const pushed = push(
        {
          ...endPlans(endCards(v, event.taskId)),
          gate: null,
          taskOpen: false,
          taskCommits:
            commit === null ? v.taskCommits : [...v.taskCommits, commit],
        },
        id,
        {
          kind: "taskEnd",
          id,
          by: event.by,
          closedAs: event.closedAs,
          commit,
          filesChanged: event.filesChanged,
          files: event.files ?? [],
          filesMore: event.filesMore ?? 0,
          flags: event.flags,
          nestedLeftOut: event.nestedLeftOut ?? [],
          nestedLeftOutMore: event.nestedLeftOutMore ?? 0,
          taskId: event.taskId,
          bringBack:
            event.closedAs === "abandoned" && commit !== null
              ? { state: "notBrought" }
              : null,
          kept: false,
          usage: event.usage ?? null,
          checks: event.checks,
          gate: event.gate ?? null,
          memories: event.memories ?? [],
          memoriesMore: event.memoriesMore ?? 0,
        },
      );
      const next = {
        ...pushed,
        index: indexed(pushed.index, `f:${event.taskId}`, v.rows.length),
      };
      return event.closedAs === "abandoned" && commit !== null
        ? askBelow(next, [event.taskId])
        : next;
    }
    case "taskBroughtBack":
      return setBringBack({ ...v, moveSpot: null }, event.taskIds, (last) => ({
        state: "brought",
        branch: event.branch ?? null,
        paths: event.paths,
        kept: last ? (event.kept ?? []) : [],
        replaced: last ? (event.replaced ?? []) : [],
        backup:
          event.backupDir != null && event.backupUntil != null
            ? { dir: event.backupDir, until: event.backupUntil }
            : null,
        nothingWritten: event.nothingWritten === true,
        allWritten:
          event.nothingWritten !== true && (event.kept ?? []).length === 0,
      }));
    case "taskBringBackHeld": {
      if (event.folderBranch != null && event.chatBranch != null) {
        const line: BringBackLine = {
          state: "otherBranch",
          folder: event.folderBranch,
          chat: event.chatBranch,
          gone: event.chatBranchGone === true,
        };
        const held = setBringBack(v, event.taskIds, () => line);
        const at = placeOf(held, `f:${event.taskIds.at(-1) ?? ""}`);
        const row = at === undefined ? undefined : held.rows[at];
        return row === undefined
          ? held
          : { ...held, moveSpot: { row: row.id, place: event.folderBranch } };
      }
      const seen = HELD_ANYWHERE.has(event.reason) ? v : seenAtHome(v);
      return setBringBack(seen, event.taskIds, (last) => {
        const clashes = event.clashes ?? [];
        if (event.reason === "clash" && clashes.length > 0) {
          return last
            ? {
                state: "clash",
                clashes,
                total: event.total ?? clashes.length,
                others: event.others ?? 0,
              }
            : { state: "clashBelow" };
        }
        return {
          state: "held",
          reason: event.reason,
          paths: event.paths,
          detail: event.detail ?? null,
          savedTo: event.savedTo ?? null,
        };
      });
    }
    case "taskDiscarded":
      return push(
        {
          ...endPlans(endCards(v, event.taskId)),
          gate: null,
          taskOpen: false,
        },
        id,
        {
          kind: "taskDiscarded",
          id,
          files: event.filesDiscarded,
          flags: event.flags,
          usage: event.usage ?? null,
        },
      );
    case "error":
      return push({ ...v, lastStop: event.kind, stopId: id, gate: null }, id, {
        kind: "stop",
        id,
        reason: event.kind,
        message: event.message,
        auth: event.auth ?? null,
        declined: event.declined ?? null,
        isHalf: event.kind === "declined" && v.rows.at(-1)?.kind === "text",
      });
    case "onboardingProposal":
      return push(v, id, {
        kind: "proposal",
        id,
        seq,
        proposal: event.proposal,
      });
    case "permissionAsked": {
      const row: Row = {
        kind: "ask",
        id,
        seq,
        askId: event.askId,
        callId: event.callId,
        offer: "permission",
        tool: event.tool,
        summary: event.summary,
        reasons: event.reasons,
        description: event.description ?? null,
        alwaysAllow: event.alwaysAllow,
        offers: event.offers,
        stop: event.stop ?? null,
        scripts: event.scripts ?? [],
        gitLoginOff: event.gitLoginOff === true,
        gateCheck: event.gateCheck ?? null,
        outside: event.outside ?? null,
        folder: "",
        call: callArgs(v, event.callId),
        status: { state: "waiting" },
        undone: false,
      };
      return push(
        asking(v, event),
        `a:${event.askId}`,
        isInPlan(v) ? narrowed(row) : row,
      );
    }
    case "initGitOffered":
      return push(v, `a:${event.askId}`, {
        kind: "ask",
        id,
        seq,
        askId: event.askId,
        callId: event.callId,
        offer: "init",
        tool: "",
        summary: "",
        reasons: [],
        description: null,
        alwaysAllow: null,
        offers: ["allowOnce", "deny"],
        stop: null,
        scripts: [],
        gitLoginOff: false,
        gateCheck: null,
        outside: null,
        folder: event.folder,
        call: callArgs(v, event.callId),
        status: { state: "waiting" },
        undone: false,
      });
    case "permissionAnswered":
      return update(answered(v, event), `a:${event.askId}`, (row) =>
        row.kind === "ask"
          ? {
              ...row,
              status: {
                state: "answered",
                answer: event.answer,
                ruleId: event.ruleId ?? null,
              },
            }
          : row,
      );
    case "permissionCancelled":
      return update(v, `a:${event.askId}`, (row) =>
        row.kind === "ask" ? { ...row, status: { state: "cancelled" } } : row,
      );
    case "permissionRuleUndone":
      return update(v, `a:${event.askId}`, (row) =>
        row.kind === "ask" ? { ...row, undone: true } : row,
      );
    case "modeChanged": {
      const at = v.rows.findLastIndex(
        (r) => r.kind === "ask" && r.status.state === "waiting",
      );
      const after = {
        ...(event.mode === "plan"
          ? {
              ...v,
              rows:
                at < 0
                  ? v.rows
                  : v.rows.map((row, i) => (i === at ? narrowed(row) : row)),
            }
          : endPlans(v)),
      };
      return {
        ...after,
        modeChanges: [...v.modeChanges, { seq, mode: event.mode }],
      };
    }
    case "planProposed":
      return push(endPlans(v), `p:${event.planId}`, {
        kind: "planCard",
        id,
        planId: event.planId,
        text: event.text,
        before: modeBeforePlan(v),
        status: "waiting",
      });
    case "planAccepted":
      return {
        ...update(v, `p:${event.planId}`, (row) =>
          row.kind === "planCard" ? { ...row, status: "accepted" } : row,
        ),
        modeChanges: [...v.modeChanges, { seq, mode: event.mode }],
      };
    case "autoVerdict":
      return update(v, `c:${event.callId}`, (row) =>
        row.kind === "tool"
          ? {
              ...row,
              verdict: {
                outcome: event.outcome,
                label: event.class.label,
                stage: event.stage,
                repeat: event.repeat === true,
              },
            }
          : row,
      );
    case "caughtUp":
      return push(
        {
          ...v,
          moveSpot: null,
          folderLine: id,
          pickedUp: true,
          justMoved: false,
        },
        id,
        {
          kind: "pickedUp",
          id,
          files: pickedFiles(event),
          total:
            event.totals.added + event.totals.changed + event.totals.deleted,
          leftOut: event.leftOut,
          leftOutTotal: event.totals.leftOut,
          movedTo: event.moved?.to ?? null,
        },
      );
    case "catchUpSkipped":
      return push(
        {
          ...(SKIPPED_ANYWHERE.has(event.reason) ? v : seenAtHome(v)),
          folderLine: id,
        },
        id,
        {
          kind: "notPickedUp",
          id,
          reason: event.reason,
          detail: event.detail ?? null,
          path: event.paths?.[0] ?? null,
          since: event.since,
          triedAt: event.at,
          waitsFor: event.reason === "waiting" ? waitsFor(v) : null,
        },
      );
    case "folderBranch": {
      const folder = { branch: event.branch, headCommit: event.headCommit };
      return push(
        { ...v, moveSpot: { row: id, place: folder }, folderLine: id },
        id,
        {
          kind: "otherBranch",
          id,
          folder,
          chat: event.chatBranch,
          gone: event.chatBranchGone,
        },
      );
    }
    case "chatMoved":
      return push({ ...heldBeforeMove(v), justMoved: true }, id, {
        kind: "chatMoved",
        id,
        to: { branch: event.branch, headCommit: event.headCommit },
      });
    case "messageStarted":
    case "cancelRequested":
    case "thinkingLevelChanged":
      return v;
    case "reviewCard":
      return push(
        {
          ...setReviewStatus(v, v.review, "replaced"),
          review: event.cardId,
        },
        `r:${event.cardId}`,
        {
          kind: "reviewCard",
          id,
          cardId: event.cardId,
          taskIds: event.taskIds,
          level: event.level,
          reasons: event.reasons,
          tasks: event.tasks,
          sections: event.sections,
          status: "waiting",
        },
      );
    case "reviewCardAnswered":
      return answerReviewCard(v, event.cardId, event.answer);
    case "gateStarted":
      return {
        ...endCards(v, event.taskId),
        gate: { run: event.run, progress: null },
      };
    case "gateProgress":
      return v.gate?.run === event.run
        ? {
            ...v,
            gate: {
              run: event.run,
              progress: {
                layer: event.layer,
                name: event.name ?? null,
                index: event.index ?? null,
                count: event.count ?? null,
              },
            },
          }
        : v;
    case "gateFinished": {
      const ended = {
        ...v,
        gate: null,
        failure: event.result === "failed" ? failureOf(event) : v.failure,
      };
      return event.layers.some((l) => l.verdict?.cause === "notReady") &&
        !isNotReadySaid(v)
        ? push(ended, id, { kind: "note", id, text: END_CHECK_NOT_READY })
        : ended;
    }
    case "gateCard":
      return push(v, `g:${event.cardId}`, {
        kind: "gateCard",
        id,
        cardId: event.cardId,
        taskId: event.taskId,
        failedRuns: event.failedRuns,
        plan: event.plan ?? null,
        filesChanged: event.filesChanged ?? null,
        failure: v.failure?.taskId === event.taskId ? v.failure : null,
        status: "waiting",
      });
    case "gateCardAnswered":
      return update(v, `g:${event.cardId}`, (row) =>
        row.kind === "gateCard" ? { ...row, status: event.answer } : row,
      );
  }
}

// Claude C3 J5: said once until the chat's model changes.
function isNotReadySaid(view: ChatView): boolean {
  const last = view.rows.findLast(
    (row) =>
      row.kind === "model" ||
      (row.kind === "note" && row.text === END_CHECK_NOT_READY),
  );
  return last?.kind === "note";
}

// The folder was read on the chat's branch; svapna won't send the same other branch again (catch-up B3), so its spot is kept.
function seenAtHome(view: ChatView): ChatView {
  return view.moveSpot === null
    ? view
    : { ...view, moveSpot: { ...view.moveSpot, home: true } };
}

// Work held for the chat's old branch only waits for its press once the chat has moved (catch-up A4).
function heldBeforeMove(view: ChatView): ChatView {
  const held = view.rows.flatMap((row) =>
    row.kind === "taskEnd" && row.bringBack?.state === "otherBranch"
      ? [row.taskId]
      : [],
  );
  return setBringBack({ ...view, moveSpot: null }, held, () => ({
    state: "notBroughtYet",
  }));
}

// The reasons that don't say the folder is on the chat's branch.
const HELD_ANYWHERE: ReadonlySet<BringBackHeldReason> = new Set([
  "checkoutNotReady",
  "earlierNotBroughtBack",
  "interrupted",
  "riskyPath",
]);
const SKIPPED_ANYWHERE: ReadonlySet<CatchUpSkipReason> = new Set([
  "checkoutNotReady",
  "changing",
  "tooSlow",
  "failed",
  "interrupted",
]);

function pickedFiles(
  event: Extract<ChatEvent, { type: "caughtUp" }>,
): PickedFile[] {
  const all = (["added", "changed", "deleted"] as const).flatMap((status) =>
    event[status].map((path) => ({ path, status })),
  );
  return all.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
}

const EDITS: ReadonlySet<string> = new Set(["edit_file", "write_file"]);

// pol3 CE1: whether a file edit of the chat's last task went through; what a shell command changed isn't known here.
export function hasEdits(view: ChatView): boolean {
  for (const row of view.rows.toReversed()) {
    if (row.kind === "taskEnd" || row.kind === "taskDiscarded") {
      return false;
    }
    if (row.kind === "tool" && row.outcome === "ok" && EDITS.has(row.name)) {
      return true;
    }
  }
  return false;
}

// Catch-up A5: the review card, the clash or the finished task that waits, the newest first.
function waitsFor(view: ChatView): WaitsFor | null {
  const at =
    view.review === null ? undefined : placeOf(view, `r:${view.review}`);
  const card = at === undefined ? undefined : view.rows[at];
  if (card !== undefined) {
    return { what: "review", row: card.id };
  }
  const task = view.rows.findLast(
    (row) =>
      row.kind === "taskEnd" &&
      row.bringBack !== null &&
      row.bringBack.state !== "brought",
  );
  if (task?.kind !== "taskEnd") {
    return null;
  }
  return {
    what: task.bringBack?.state === "clash" ? "clash" : "press",
    row: task.id,
  };
}

// P2.6 T1: a task starts at the user message before its first taskState running.
// P2.8 A1: each named task's divider shows where its changes are now.
function setBringBack(
  view: ChatView,
  taskIds: string[],
  lineFor: (last: boolean) => BringBackLine,
): ChatView {
  let next = view;
  for (const taskId of taskIds) {
    const bringBack = lineFor(taskId === taskIds.at(-1));
    next = update(next, `f:${taskId}`, (row) =>
      row.kind === "taskEnd" ? { ...row, bringBack, kept: false } : row,
    );
  }
  return askBelow(next, taskIds);
}

// Issue 304 A7: a press covers every waiting task, so once a later one waits too, an earlier list of clashing files is out of date and points to it.
function askBelow(view: ChatView, taskIds: string[]): ChatView {
  const stale = (row: Row): boolean =>
    row.kind === "taskEnd" &&
    row.bringBack?.state === "clash" &&
    !taskIds.includes(row.taskId);
  return view.rows.some(stale)
    ? {
        ...view,
        rows: view.rows.map((row) =>
          stale(row) ? { ...row, bringBack: { state: "clashBelow" } } : row,
        ),
      }
    : view;
}

function setReviewStatus(
  view: ChatView,
  cardId: string | null,
  status: ReviewCardRow["status"],
): ChatView {
  return cardId === null
    ? view
    : update(view, `r:${cardId}`, (row) =>
        row.kind === "reviewCard" ? { ...row, status } : row,
      );
}

// O9 V6, V8: an answer folds the card, and its tasks' dividers say they were kept, or not brought back yet until their own event arrives.
function answerReviewCard(
  view: ChatView,
  cardId: string,
  answer: ReviewAnswer,
): ChatView {
  const at = placeOf(view, `r:${cardId}`);
  const card = at === undefined ? undefined : view.rows[at];
  let next = setReviewStatus(
    { ...view, review: view.review === cardId ? null : view.review },
    cardId,
    answer,
  );
  for (const taskId of card?.kind === "reviewCard" ? card.taskIds : []) {
    next = update(next, `f:${taskId}`, (row) =>
      row.kind === "taskEnd"
        ? {
            ...row,
            kept: answer === "keep",
            bringBack:
              answer === "keep"
                ? (row.bringBack ?? { state: "notBrought" })
                : { state: "notBroughtYet" },
          }
        : row,
    );
  }
  return next;
}

function markTaskStart(view: ChatView, taskId: string): ChatView {
  for (let i = view.rows.length - 1; i >= 0; i -= 1) {
    const row = view.rows[i];
    if (row?.kind === "user") {
      if (row.startsTask) {
        return view;
      }
      const rows = [...view.rows];
      rows[i] = { ...row, startsTask: true, taskId };
      return { ...view, rows };
    }
  }
  return view;
}

function callArgs(
  view: ChatView,
  callId: string,
): Record<string, JsonValue | undefined> | null {
  const at = placeOf(view, `c:${callId}`);
  const row = at === undefined ? undefined : view.rows[at];
  return row?.kind === "tool" ? row.args : null;
}

export type AskChange =
  | { kind: "edit"; oldString: string; newString: string }
  | { kind: "write"; content: string }
  | { kind: "none" }
  | { kind: "missing" };

// The change an edit or write ask holds, from its toolCall's arguments; missing when the toolCall isn't in the chat (P2.6 P2).
export function changeOf(ask: AskRow): AskChange {
  const a = ask.call;
  if (ask.tool === "edit_file") {
    return typeof a?.oldString === "string" && typeof a.newString === "string"
      ? { kind: "edit", oldString: a.oldString, newString: a.newString }
      : { kind: "missing" };
  }
  if (ask.tool === "write_file") {
    return typeof a?.content === "string"
      ? { kind: "write", content: a.content }
      : { kind: "missing" };
  }
  return { kind: "none" };
}

const OFFER_ORDER: PermissionAnswer[] = [
  "allowOnce",
  "allowForTask",
  "alwaysAllow",
  "deny",
];

// A4 B1: exactly the daemon's offers in B1's order; yes and no for an init offer; Deny at most when the change can't be shown (P2.6 P2, P8, Q24).
export function choicesFor(ask: AskRow): PermissionAnswer[] {
  if (ask.offer === "init") {
    return ["allowOnce", "deny"];
  }
  const offered = OFFER_ORDER.filter((a) => ask.offers.includes(a));
  if (changeOf(ask).kind === "missing") {
    return offered.filter((a) => a === "deny");
  }
  return offered;
}

// A4 Q5: the chat's mode at `seq`: the last modeChanged at or before it; with none in the chat, its current mode; before the first, ask, since a chat that starts in another mode has its modeChanged at seq 1 (O8 F5).
export function modeAt(
  view: ChatView | undefined,
  seq: number,
  current: ChatMode | null,
): ChatMode | null {
  const changes = view?.modeChanges ?? [];
  if (changes.length === 0) {
    return current;
  }
  let mode: ChatMode = "ask";
  for (const c of changes) {
    if (c.seq > seq) {
      break;
    }
    mode = c.mode;
  }
  return mode;
}

export function isReplayed(view: ChatView | undefined): view is ChatView {
  return (
    view !== undefined &&
    view.replayTo !== null &&
    view.lastSeq >= view.replayTo
  );
}

// O9 V1: the chat's one pending review card, once its events are applied up to the subscribe answer's lastSeq.
export function pendingReview(
  view: ChatView | undefined,
): ReviewCardRow | null {
  if (!isReplayed(view) || view.review === null) {
    return null;
  }
  const at = placeOf(view, `r:${view.review}`);
  const row = at === undefined ? undefined : view.rows[at];
  return row?.kind === "reviewCard" ? row : null;
}

// Catch-up A7: the newest line about the user's folder, once the chat's events are applied up to the subscribe answer's lastSeq.
export function folderLine(view: ChatView | undefined): Row | null {
  if (!isReplayed(view) || view.folderLine === null) {
    return null;
  }
  const at = placeOf(view, view.folderLine);
  return at === undefined ? null : (view.rows[at] ?? null);
}

// The newest prompt still waiting, once the chat's events are applied up to the subscribe answer's lastSeq (P2.6 P1).
export function liveAsk(view: ChatView | undefined): AskRow | null {
  if (!isReplayed(view)) {
    return null;
  }
  for (let i = view.rows.length - 1; i >= 0; i -= 1) {
    const row = view.rows[i];
    if (row?.kind === "ask" && row.status.state === "waiting") {
      return row;
    }
  }
  return null;
}

export type GateCardRow = Extract<Row, { kind: "gateCard" }>;

// O9 G: the newest gate card still waiting, once the chat's events are applied.
export function waitingGate(view: ChatView | undefined): GateCardRow | null {
  const row = isReplayed(view)
    ? view.rows.findLast((r) => r.kind === "gateCard" && r.status === "waiting")
    : undefined;
  return row?.kind === "gateCard" ? row : null;
}

export type PlanCardRow = Extract<Row, { kind: "planCard" }>;

// b7 PL4: the plan that waits, once the chat's events are applied; one whose run still ends isn't asked about yet.
export function waitingPlan(
  view: ChatView | undefined,
  isRunning: boolean,
): PlanCardRow | null {
  const row =
    isReplayed(view) && !isRunning
      ? view.rows.findLast((r) => r.kind === "planCard")
      : undefined;
  return row?.kind === "planCard" && row.status === "waiting" ? row : null;
}

// P2.6 P7, UI-2 GC2: the card Ctrl+J brings into view: a permission first, then the newest.
export function firstWaiting(view: ChatView | undefined): Row | null {
  const ask = liveAsk(view);
  if (ask !== null || view === undefined) {
    return ask;
  }
  const cards = [
    waitingGate(view),
    pendingReview(view),
    waitingPlan(view, false),
  ];
  return view.rows.findLast((row) => cards.some((c) => c === row)) ?? null;
}

const MID_RUN: ReadonlySet<Row["kind"]> = new Set([
  "tool",
  "ask",
  "retry",
  "note",
  "noted",
  "agentNote",
  "model",
]);

// UI-1 CB2: where the current run starts: after what ended the last one, or at the first user message that didn't join a run at work.
export function runStart(rows: Row[]): number {
  for (let i = rows.length - 1; i >= 0; i -= 1) {
    const row = rows[i];
    if (row?.kind === "note" && row.run === "starts") {
      return i;
    }
    if (
      row?.kind === "stop" ||
      row?.kind === "gateCard" ||
      row?.kind === "planCard" ||
      (row?.kind === "note" && row.run === "ended")
    ) {
      return i + 1;
    }
    const before = rows[i - 1]?.kind;
    if (
      row?.kind === "user" &&
      before !== "user" &&
      (before === undefined || !MID_RUN.has(before))
    ) {
      return i;
    }
  }
  return 0;
}

// Whether the working indicator shows: the chat runs and no model text is streaming (S4, C22).
export function isWorking(view: ChatView, running: boolean): boolean {
  if (!running) {
    return false;
  }
  const last = view.rows[view.rows.length - 1];
  return !(last?.kind === "text" && !last.done);
}
