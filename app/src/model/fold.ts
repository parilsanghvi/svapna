// TR1: the display rows built from a view's rows in their own step: runs of tool calls as tool groups (TF1 to TF6), finish summaries as closing messages (TC1, TC2).
import { type AskRow, type Row, isOutsideTool } from "./chat";
import { TOOL_GROUP_COPY } from "./copy";
import { type AnswerFiles, namedFiles } from "./fileNames";
import { type Ways, providerOf } from "./models";
import type { UndoState } from "./store";

export type Undos = Readonly<Record<string, UndoState>>;

type ToolRow = Extract<Row, { kind: "tool" }>;
export type TaskEndRow = Extract<Row, { kind: "taskEnd" }>;

export interface ToolGroup {
  id: string;
  rows: Row[];
  line: string;
  at?: string;
}

export type DisplayRow =
  | {
      kind: "row";
      key: string;
      row: Row;
      inGroup: boolean;
      afterAnswer?: true;
      taskAbove?: true;
      // A short remark of Claude's beside a tool call looks like its notes (Claude C5 C2).
      asNote?: true;
      // The wait ended because the chat moved to another model.
      isLeft?: true;
      ways?: Ways;
    }
  | { kind: "ways"; key: string; ways: Ways }
  | { kind: "toolGroup"; key: string; group: ToolGroup; open: boolean }
  | { kind: "closing"; key: string; rowId: string; text: string; at?: string }
  | { kind: "helped"; key: string; row: TaskEndRow };

export interface ToolGroupCounts {
  read: number;
  listed: number;
  searched: number;
  wrote: number;
  edited: number;
  ran: number;
  other: number;
  failed: number;
  blocked: number;
}

const KIND_ORDER = [
  "read",
  "listed",
  "searched",
  "wrote",
  "edited",
  "ran",
  "other",
] as const;

type PathKind = "read" | "listed" | "wrote" | "edited";

const BY_PATH: Partial<Record<string, PathKind>> = {
  read_file: "read",
  list: "listed",
  write_file: "wrote",
  edit_file: "edited",
};

const BY_CALL: Partial<Record<string, "searched" | "ran">> = {
  search: "searched",
  run_shell: "ran",
};

const FINISH_TASK = "finish_task";

const closingKey = (row: TaskEndRow) => `closing:${row.id}`;

function pathOf(row: ToolRow): string {
  const path = row.args.path;
  return typeof path === "string" ? path : ".";
}

export function toolGroupCounts(rows: Row[]): ToolGroupCounts {
  const paths = {
    read: new Set<string>(),
    listed: new Set<string>(),
    wrote: new Set<string>(),
    edited: new Set<string>(),
  };
  const counts: ToolGroupCounts = {
    read: 0,
    listed: 0,
    searched: 0,
    wrote: 0,
    edited: 0,
    ran: 0,
    other: 0,
    failed: 0,
    blocked: 0,
  };
  for (const row of rows) {
    if (
      row.kind !== "tool" ||
      (row.outcome !== "ok" && row.outcome !== "error")
    ) {
      continue;
    }
    if (row.verdict?.outcome === "blocked") {
      counts.blocked += 1;
    } else if (row.outcome === "error") {
      counts.failed += 1;
    }
    if (row.name === FINISH_TASK) {
      continue;
    }
    const byPath = BY_PATH[row.name];
    const byCall = BY_CALL[row.name];
    if (byPath !== undefined) {
      paths[byPath].add(pathOf(row));
    } else if (byCall !== undefined) {
      counts[byCall] += 1;
    } else {
      counts.other += 1;
    }
  }
  counts.read = paths.read.size;
  counts.listed = paths.listed.size;
  counts.wrote = paths.wrote.size;
  counts.edited = paths.edited.size;
  return counts;
}

// V2.6 MCP5: what goes to an MCP server, and the answer to its card, are never folded away.
const isOwnLine = (row: Row): boolean =>
  (row.kind === "tool" && isOutsideTool(row.name)) ||
  (row.kind === "ask" && row.outside !== null);

// TF4: a group with nothing to count shows its rows unfolded.
export function hasCounts(counts: ToolGroupCounts): boolean {
  return (
    KIND_ORDER.some((k) => counts[k] > 0) ||
    counts.failed > 0 ||
    counts.blocked > 0
  );
}

// TF3's "N rules added", kept in this one function and its one call so it can come out alone.
function rulesAddedPart(rows: Row[], undos: Undos): string | null {
  const n = rows.filter((r) => {
    if (
      r.kind !== "ask" ||
      r.status.state !== "answered" ||
      r.status.answer !== "alwaysAllow" ||
      r.status.ruleId === null ||
      r.undone
    ) {
      return false;
    }
    const phase = undos[r.askId]?.phase;
    return phase !== "done" && phase !== "gone";
  }).length;
  return n > 0 ? TOOL_GROUP_COPY.rulesAdded(n) : null;
}

export function toolGroupLine(rows: Row[], undos: Undos = {}): string {
  const counts = toolGroupCounts(rows);
  const kinds = KIND_ORDER.filter((k) => counts[k] > 0)
    .map((k) => TOOL_GROUP_COPY[k](counts[k]))
    .join(TOOL_GROUP_COPY.kindsJoin);
  const parts = [
    kinds,
    counts.failed > 0 ? TOOL_GROUP_COPY.failed(counts.failed) : null,
    counts.blocked > 0 ? TOOL_GROUP_COPY.blocked(counts.blocked) : null,
    rulesAddedPart(rows, undos),
  ];
  return parts
    .filter((p): p is string => p !== null && p !== "")
    .join(TOOL_GROUP_COPY.partsJoin);
}

function atOf(row: Row): { at?: string } {
  return row.at === undefined ? {} : { at: row.at };
}

function isWaiting(row: Row): row is AskRow {
  return row.kind === "ask" && row.status.state === "waiting";
}

function plain(row: Row, inGroup: boolean, afterAnswer = false): DisplayRow {
  return {
    kind: "row",
    key: row.id,
    row,
    inGroup,
    ...(afterAnswer && { afterAnswer }),
  };
}

// b7 CD1: the plan's own card says it all.
const isShownPlan = (row: Row): boolean =>
  row.kind === "tool" &&
  row.name === "propose_plan" &&
  (row.outcome === null || row.outcome === "ok");

const isNote = (row: Row | undefined): boolean =>
  row?.kind === "agentNote" || row?.kind === "text";

const lineOf = (row: Row, inGroup: boolean): DisplayRow => ({
  ...plain(row, inGroup),
  ...(row.kind === "text" && { asNote: true as const }),
});

// TF1 to TF6: one run of tool rows, the ask rows among them and Claude's notes; the last run of a chat at work keeps its newest note in view.
function pushGroup(
  out: DisplayRow[],
  run: Row[],
  running: boolean,
  isLast: boolean,
  open: Readonly<Record<string, true>>,
  undos: Undos,
): void {
  const first = run.find((row) => row.kind === "tool") ?? run[0];
  if (first === undefined) {
    return;
  }
  if (!hasCounts(toolGroupCounts(run))) {
    for (const row of run) {
      out.push(lineOf(row, false));
    }
    return;
  }
  const callRow = (callId: string) =>
    run.find((r) => r.kind === "tool" && r.callId === callId);
  const pending = running
    ? run.find((r) => r.kind === "tool" && r.outcome === null)
    : undefined;
  const waiting = run.filter(isWaiting);
  const outside = new Set<Row>(waiting);
  if (pending !== undefined) {
    outside.add(pending);
  }
  for (const ask of waiting) {
    const call = callRow(ask.callId);
    if (call !== undefined) {
      outside.add(call);
    }
  }
  const isOpen = open[first.id] === true;
  const newest =
    running && isLast && !isOpen ? run.findLast(isNote) : undefined;
  if (newest !== undefined) {
    outside.add(newest);
  }
  const inside = run.filter((r) => !outside.has(r));
  out.push({
    kind: "toolGroup",
    key: `g:${first.id}`,
    group: {
      id: first.id,
      rows: inside,
      line: toolGroupLine(run, undos),
      ...atOf(first),
    },
    open: isOpen,
  });
  if (isOpen) {
    for (const row of inside) {
      out.push(lineOf(row, true));
    }
  }
  if (newest !== undefined) {
    out.push(lineOf(newest, false));
  }
  if (pending !== undefined) {
    out.push(plain(pending, false));
  }
  for (const ask of waiting) {
    const call = callRow(ask.callId);
    if (call !== undefined && call !== pending) {
      out.push(plain(call, false));
    }
    out.push(plain(ask, false));
  }
}

// TC1, TC2: the summary of the finish_task that closed the task ending at `end`, unless the model answered in text after its last other tool call, or in text alone.
export function closingText(rows: Row[], end: number): string | null {
  return closingOf(rows, end)?.text ?? null;
}

function taskStart(rows: Row[], end: number): number {
  let start = end;
  while (start > 0) {
    const prev = rows[start - 1];
    if (prev?.kind === "taskEnd" || prev?.kind === "taskDiscarded") {
      break;
    }
    start -= 1;
  }
  return start;
}

// V2.6 MCP5 D6: the calls to MCP tools that went out since the last task ended; Discard can't take them back.
export const sentCalls = (rows: Row[]): number =>
  rows
    .slice(taskStart(rows, rows.length))
    .filter((row) => row.kind === "tool" && row.outside?.sent === true).length;

// P2.5 AO4: the end of a task that only answered shows its memories, if any; one that wrote no answer keeps its line.
function onlyAnswered(rows: Row[], end: number, row: TaskEndRow): boolean {
  return (
    row.by !== "user" &&
    row.closedAs === "done" &&
    row.filesChanged === 0 &&
    row.commit === null &&
    row.checks !== "ran" &&
    row.flags.length === 0 &&
    row.bringBack === null &&
    answerOf(rows, end).answered
  );
}

// TC1, TC2: the task's finish_task call, and whether the model wrote text after its last other tool call, stop and user message.
function answerOf(
  rows: Row[],
  end: number,
): { finish: ToolRow | null; answered: boolean } {
  const start = taskStart(rows, end);
  let finish: ToolRow | null = null;
  let answered = false;
  for (let i = start; i < end; i += 1) {
    const row = rows[i];
    if (row?.kind === "tool") {
      if (row.name !== FINISH_TASK) {
        answered = false;
      } else if (row.outcome === "ok") {
        finish = row;
      }
    } else if (row?.kind === "stop" || row?.kind === "user") {
      answered = false;
    } else if (row?.kind === "text" && row.text.trim() !== "") {
      answered = true;
    }
  }
  return { finish, answered };
}

function closingOf(
  rows: Row[],
  end: number,
): { text: string; at?: string } | null {
  const divider = rows[end];
  if (divider?.kind !== "taskEnd" || divider.by !== "agent") {
    return null;
  }
  const { finish, answered } = answerOf(rows, end);
  const summary = finish?.args.summary;
  return finish !== null && !answered && typeof summary === "string"
    ? { text: summary, ...atOf(finish) }
    : null;
}

// b4 CV1: what the agent said when it finished the task, whether the chat shows it or not.
export function summaryOf(rows: Row[], taskId: string): string | null {
  const end = rows.findIndex(
    (row) => row.kind === "taskEnd" && row.taskId === taskId,
  );
  const summary = answerOf(rows, Math.max(end, 0)).finish?.args.summary;
  return typeof summary === "string" ? summary : null;
}

const answerLinks = new WeakMap<TaskEndRow, AnswerFiles | null>();

// b4 FN2: the last answer of the newest finished task, when its files are known; the same object while the task's row is the same.
export function answerFiles(rows: Row[]): AnswerFiles | null {
  const end = rows.findLastIndex((row) => row.kind === "taskEnd");
  const row = rows[end];
  if (row?.kind !== "taskEnd") {
    return null;
  }
  const known = answerLinks.get(row);
  const links = known === undefined ? linksOf(rows, end, row) : known;
  answerLinks.set(row, links);
  return links;
}

function linksOf(
  rows: Row[],
  end: number,
  row: TaskEndRow,
): AnswerFiles | null {
  if (row.commit === null) {
    return null;
  }
  const paths = namedFiles(row);
  if (paths.size === 0) {
    return null;
  }
  const { taskId } = row;
  if (closingOf(rows, end) !== null) {
    return { key: closingKey(row), row: row.id, taskId, paths };
  }
  const answer = rows
    .slice(taskStart(rows, end), end)
    .findLast((one) => one.kind === "text" && one.text.trim() !== "");
  return answer === undefined
    ? null
    : { key: answer.id, row: answer.id, taskId, paths };
}

const BEFORE_TASK: ReadonlySet<Row["kind"]> = new Set([
  "pickedUp",
  "notPickedUp",
  "otherBranch",
]);

// Catch-up A1: what svapna found in the folder belongs to the task it comes before, so the task's line is above it.
function ruleAbove(rows: Row[], user: number): number {
  let at = user;
  while (at > 0) {
    const kind = rows[at - 1]?.kind;
    if (kind === undefined || !BEFORE_TASK.has(kind)) {
      break;
    }
    at -= 1;
  }
  return at;
}

type Part = Extract<Row, { messageId: string | null; partIndex: number }>;

const isPart = (row: Row | undefined): row is Part =>
  row?.kind === "tool" || row?.kind === "text" || row?.kind === "agentNote";

// Claude C3 T1: notes are stored at their message's end, so the parts of one message go back into their order.
function inOrder(rows: Row[]): Row[] {
  if (!rows.some((row) => row.kind === "agentNote")) {
    return rows;
  }
  const out: Row[] = [];
  for (const row of rows) {
    let at = out.length;
    while (row.kind === "agentNote" && at > 0) {
      const before = out[at - 1];
      if (
        !isPart(before) ||
        before.messageId !== row.messageId ||
        before.partIndex <= row.partIndex
      ) {
        break;
      }
      at -= 1;
    }
    out.splice(at, 0, row);
  }
  return out;
}

// Claude C5 C2: Claude's texts in a message that also called a tool, told by the model of their time; beside finish_task stands the answer.
function remarks(rows: Row[], now: string | null): ReadonlySet<Row> {
  const found = new Set<Row>();
  const calling = new Set<string>();
  let model = now;
  for (const row of rows.toReversed()) {
    if (row.kind === "model") {
      model = row.before;
    } else if (row.kind === "tool" && row.messageId !== null) {
      if (row.name === FINISH_TASK) {
        continue;
      }
      calling.add(row.messageId);
    } else if (
      row.kind === "text" &&
      calling.has(row.messageId) &&
      model !== null &&
      providerOf(model) === "claude"
    ) {
      found.add(row);
    }
  }
  return found;
}

// Claude C5 C3: what the chat's newest stop offers, on its line or below the last change of model after it.
function putWays(out: DisplayRow[], stopId: string, ways: Ways): void {
  const at = out.findIndex((d) => d.kind === "row" && d.row.id === stopId);
  const stop = out[at];
  if (stop?.kind !== "row") {
    return;
  }
  const change = out.findLastIndex(
    (d) => d.kind === "row" && d.row.kind === "model",
  );
  if (change > at) {
    out.splice(change + 1, 0, { kind: "ways", key: `w:${stopId}`, ways });
  } else {
    out[at] = { ...stop, ways };
  }
}

export interface Around {
  // The chat's model now.
  model: string | null;
  stopId: string | null;
  ways: Ways | null;
}

const NOTHING_AROUND: Around = { model: null, stopId: null, ways: null };

// TR1: the virtualiser's rows; a closed group is one row, an open one its line and then its rows.
export function displayRows(
  stored: Row[],
  running: boolean,
  open: Readonly<Record<string, true>>,
  undos: Undos = {},
  around: Around = NOTHING_AROUND,
): DisplayRow[] {
  const small = remarks(stored, around.model);
  const rows = inOrder(stored).filter(
    (row) =>
      !(row.kind === "text" && small.has(row) && row.text.trim() === "") &&
      !isShownPlan(row),
  );
  const joins = (row: Row) => row.kind === "agentNote" || small.has(row);
  const out: DisplayRow[] = [];
  const ruled = new Set<Row>();
  rows.forEach((row, at) => {
    const above =
      row.kind === "user" && row.startsTask
        ? rows[ruleAbove(rows, at)]
        : undefined;
    if (above !== undefined && above !== row) {
      ruled.add(above).add(row);
    }
  });
  let afterAnswer = false;
  let i = 0;
  while (i < rows.length) {
    const row = rows[i];
    if (row === undefined) {
      break;
    }
    if (row.kind === "model") {
      let last = row;
      for (i += 1; i < rows.length; i += 1) {
        const next = rows[i];
        if (next?.kind !== "model") {
          break;
        }
        last = next;
      }
      if (last.model !== row.before) {
        out.push(plain(last, false));
      }
      continue;
    }
    if ((row.kind !== "tool" && !joins(row)) || isOwnLine(row)) {
      if (row.kind === "taskEnd") {
        afterAnswer = onlyAnswered(rows, i, row);
        if (afterAnswer) {
          if (row.memories.length > 0) {
            out.push({ kind: "helped", key: row.id, row });
          }
          i += 1;
          continue;
        }
        const closing = closingOf(rows, i);
        if (closing !== null) {
          out.push({
            kind: "closing",
            key: closingKey(row),
            rowId: row.id,
            ...closing,
          });
        }
      }
      const isUser = row.kind === "user";
      out.push({
        ...plain(row, false, isUser && (afterAnswer || ruled.has(row))),
        ...(!isUser &&
          !afterAnswer &&
          ruled.has(row) && { taskAbove: true as const }),
        ...(row.kind === "retry" &&
          rows[i + 1]?.kind === "model" && { isLeft: true as const }),
      });
      if (row.kind === "user" || row.kind === "taskDiscarded") {
        afterAnswer = false;
      }
      i += 1;
      continue;
    }
    let end = i + 1;
    while (end < rows.length) {
      const next = rows[end];
      if (
        next === undefined ||
        (next.kind !== "tool" && next.kind !== "ask" && !joins(next)) ||
        isOwnLine(next)
      ) {
        break;
      }
      end += 1;
    }
    const run = rows.slice(i, end);
    pushGroup(out, run, running, end === rows.length, open, undos);
    i = end;
  }
  if (around.stopId !== null && around.ways !== null) {
    putWays(out, around.stopId, around.ways);
  }
  return out;
}
