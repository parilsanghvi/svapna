// The Memory page's state, and what a screen works out from memory's answers (M5 PG, LD, TR, ND, HC).
import type { ChangesOf } from "./changes";
import type { DiffEntry } from "../generated/DiffEntry";
import type { MemoryCodeRef } from "../generated/MemoryCodeRef";
import type { MemoryChatNotice } from "../generated/MemoryChatNotice";
import type { MemoryCount } from "../generated/MemoryCount";
import type { MemoryCountsResult } from "../generated/MemoryCountsResult";
import type { MemoryDeletePreviewResult } from "../generated/MemoryDeletePreviewResult";
import type { MemoryDeletedItem } from "../generated/MemoryDeletedItem";
import type { MemoryGraphResult } from "../generated/MemoryGraphResult";
import type { MemoryHistoryResult } from "../generated/MemoryHistoryResult";
import type { MemoryItem } from "../generated/MemoryItem";
import type { MemoryLink } from "../generated/MemoryLink";
import type { MemoryLive } from "../generated/MemoryLive";
import type { MemoryNodeResult } from "../generated/MemoryNodeResult";
import type { MemoryNoticeState } from "../generated/MemoryNoticeState";
import type { MemoryOutsideEntry } from "../generated/MemoryOutsideEntry";
import type { MemoryProblem } from "../generated/MemoryProblem";
import type { MemoryRefState } from "../generated/MemoryRefState";
import type { MemoryRefTip } from "../generated/MemoryRefTip";
import type { MemoryRestorePreviewResult } from "../generated/MemoryRestorePreviewResult";
import type { MemoryScope } from "../generated/MemoryScope";
import type { MemoryScopesResult } from "../generated/MemoryScopesResult";
import type { MemorySeen } from "../generated/MemorySeen";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { MemoryUnexpected } from "../generated/MemoryUnexpected";
import type { MemoryVersion } from "../generated/MemoryVersion";
import type { MemoryVersionResult } from "../generated/MemoryVersionResult";
import {
  HISTORY_COPY,
  KIND_LABEL,
  LIST_COPY,
  NODE_COPY,
  LOAD_COPY,
  NOT_CHECKED,
  OUTSIDE_COPY,
  OUT_OF_DATE,
  REFUSED_COPY,
  REF_COPY,
  UNCHECKED,
  type Words,
  causeCopy,
  problemLine,
  wordsText,
} from "./memoryCopy";
import type { DreamsLeft } from "./dreams";
import { type Draft, draftKey, draftLine } from "./memoryDrafts";
import { refusedTitles } from "./memoryEdits";
import { REMOVE_COPY, WRITE_COPY } from "./memoryFormCopy";

export type MemoryPage =
  | { kind: "list" }
  | { kind: "memory"; id: string }
  | {
      kind: "version";
      id: string;
      commit: string;
      at: string | null;
      outside: boolean;
    }
  | { kind: "deleted"; id: string | null }
  | FormPage;

export type FormKind = "add" | "edit" | "restore" | "links" | "move" | "group";

// FM, LN, DR5: a form's page; `id` is the memory or `root`, and a restore names the version it brings back.
export interface FormPage {
  kind: "form";
  form: FormKind;
  id: string | null;
  under: string | null;
  commit: string | null;
  at: string | null;
}

export function formPage(
  form: FormKind,
  id: string | null = null,
  more: Partial<Pick<FormPage, "under" | "commit" | "at">> = {},
): FormPage {
  return {
    kind: "form",
    form,
    id,
    under: null,
    commit: null,
    at: null,
    ...more,
  };
}

// TL3: what was pressed in a chat, so Back can put focus on it again; `row` is its row's id.
export interface ChatPlace {
  chatId: string;
  row: string;
  key: string;
}

// PG3: what was open before Memory; a settings page keeps its own way back.
export type MemoryOrigin =
  | { kind: "chat"; place: ChatPlace | null }
  | { kind: "settings"; projectId: string; back: SettingsReturn }
  | { kind: "form" }
  | { kind: "start" }
  | { kind: "servers"; projectId: string; origin: MemoryOrigin }
  | {
      kind: "changes";
      chatId: string;
      of: ChangesOf;
      place: ChatPlace | null;
    }
  | { kind: "dreams"; left: DreamsLeft }
  | { kind: "memory"; left: MemoryLeft };

// PG3: a memory page as it was left, with its whole way back.
export type MemoryLeft = Pick<MemoryState, "trail" | "origin" | "card">;

export type SettingsReturn =
  "chat" | "form" | "start" | MemoryLeft | DreamsLeft;

// `gone` is LD-6; `entry` adds LD-6b.
export interface PageError {
  words: Words;
  again: boolean;
  gone: boolean;
  entry: boolean;
}

export interface DeletedEntry {
  phase: "reading" | "done" | "failed";
  history: MemoryHistoryResult | null;
  error: Words | null;
}

export interface PageData {
  commit: string | null;
  graph: MemoryGraphResult | null;
  userGraph: MemoryGraphResult | null;
  scopes: MemoryScopesResult | null;
  node: MemoryNodeResult | null;
  history: MemoryHistoryResult | null;
  version: MemoryVersionResult | null;
  preview: MemoryRestorePreviewResult | null;
  deleted: {
    items: MemoryDeletedItem[];
    more: boolean;
    missing: boolean;
  } | null;
}

export const NO_DATA: PageData = {
  commit: null,
  graph: null,
  userGraph: null,
  scopes: null,
  node: null,
  history: null,
  version: null,
  preview: null,
  deleted: null,
};

// LD2, TR8: `due` waits for the page's first paint; `asked` while the user's own press waits for its end.
export interface RefCheck {
  phase: "none" | "due" | "running" | "done" | "failed";
  asked: boolean;
  commit: string | null;
  refs: readonly MemoryRefState[];
  tips: readonly MemoryRefTip[];
}

export const NO_CHECK: RefCheck = {
  phase: "none",
  asked: false,
  commit: null,
  refs: [],
  tips: [],
};

// LD2, TR6: `own` is the page's scope, `user` what a project's list adds for the user's memories.
export interface UseCounts {
  phase: "none" | "due" | "running" | "done" | "failed";
  own: MemoryCountsResult | null;
  user: MemoryCountsResult | null;
}

export const NO_COUNTS: UseCounts = { phase: "none", own: null, user: null };

// One page in Back's history, with what it needs to come back as it was left (PG3).
export interface MemoryVisit {
  key: number;
  scope: MemoryScope;
  page: MemoryPage;
  title: string | null;
  from: string | null;
  scroll: number;
  opened: ReadonlySet<string>;
  row: string | null;
  filter: string;
  busy: boolean;
  isChanged: boolean;
  reads: number;
  data: PageData | null;
  error: PageError | null;
  refs: RefCheck;
  counts: UseCounts;
  entries: ReadonlyMap<string, DeletedEntry>;
}

export interface FileDiff {
  open: boolean;
  state: "unread" | "waiting" | "reading" | "done" | "failed" | "unreadable";
  words: Words | null;
  entries: readonly DiffEntry[];
  cut: boolean;
  binary: boolean;
  lineEndingsOnly: boolean;
  part: "idle" | "waiting" | "reading" | "failed";
}

export const UNREAD: FileDiff = {
  open: false,
  state: "unread",
  words: null,
  entries: [],
  cut: false,
  binary: false,
  lineEndingsOnly: false,
  part: "idle",
};

// KB5: which Check this change again was pressed, so focus stays on it.
export type CheckButton = "top" | "end";

export interface OutsideCheck {
  phase:
    "none" | "due" | "running" | "passed" | "problems" | "failed" | "refused";
  problems: readonly MemoryProblem[];
  more: number;
  words: Words | null;
  asked: CheckButton | null;
}

export const NO_OUTSIDE_CHECK: OutsideCheck = {
  phase: "none",
  problems: [],
  more: 0,
  words: null,
  asked: null,
};

// HC: the card, always of one `live` and `last`; `diffs` go by a file's place, never its path (ES8).
export interface OutsideCard {
  key: number;
  live: MemoryLive;
  last: string | null;
  phase: "reading" | "ready" | "failed" | "nothing";
  words: Words | null;
  files: readonly MemoryOutsideEntry[];
  first: number;
  more: number;
  part: "idle" | "reading" | "failed";
  capped: boolean;
  unexpected: readonly MemoryUnexpected[];
  unexpectedMore: number;
  diffs: ReadonlyMap<number, FileDiff>;
  check: OutsideCheck;
  moved: boolean;
  toProblem: number;
}

export type CardPress = "accept" | "undo" | "fresh" | "recheck";
export type MemoryPress = CardPress | "save" | "pin" | "delete";

// DR2: the dialog keeps the preview it was drawn from; `secrets` are the memories whose titles were refused.
export interface DeleteDialog {
  kind: "delete";
  scope: MemoryScope;
  id: string;
  title: string;
  phase: "reading" | "ready" | "failed";
  words: Words | null;
  preview: MemoryDeletePreviewResult | null;
  choice: "keep" | "delete";
  again: boolean;
  secrets: ReadonlyMap<string, string | null>;
  problems: readonly MemoryProblem[];
  more: number;
}

export interface MemoryState {
  status: MemoryStatus | null;
  trail: readonly MemoryVisit[];
  origin: MemoryOrigin;
  card: OutsideCard | null;
  press: MemoryPress | null;
  refused: { press: MemoryPress; words: Words } | null;
  dialog:
    | { kind: "undo" }
    | { kind: "fresh"; seen: MemorySeen }
    | DeleteDialog
    | null;
  drafts: ReadonlyMap<string, Draft>;
  saving: string | null;
  lost: boolean;
  still: boolean;
  said: { n: number; text: string; atOnce: boolean } | null;
  notices: ReadonlyMap<string, ReadonlyMap<string, MemoryNoticeState>>;
}

export const NO_MEMORY: MemoryState = {
  status: null,
  trail: [],
  origin: { kind: "start" },
  card: null,
  press: null,
  refused: null,
  dialog: null,
  drafts: new Map(),
  saving: null,
  lost: false,
  still: false,
  said: null,
  notices: new Map(),
};

// HC4: how many changes open by themselves.
export const FIRST_CHANGES = 20;
// LO5, HC2, HC5: how many of a list show before Show more.
export const LIST_CUT = 10;
export const PROBLEM_CUT = 5;

export function sameScope(a: MemoryScope, b: MemoryScope): boolean {
  return a.kind === "user"
    ? b.kind === "user"
    : b.kind === "project" && a.projectId === b.projectId;
}

export function sameLive(a: MemoryLive, b: MemoryLive): boolean {
  return a.kind === "at"
    ? b.kind === "at" && a.commit === b.commit
    : a.kind === b.kind;
}

export function visitOf(m: MemoryState): MemoryVisit | null {
  return m.trail[m.trail.length - 1] ?? null;
}

export function onUserList(visit: MemoryVisit | null): boolean {
  return visit?.page.kind === "list" && visit.scope.kind === "user";
}

// LD7: memory has something accepted to read.
export function canRead(status: MemoryStatus | null): boolean {
  return (
    status !== null &&
    (status.state === "ok" ||
      (status.state === "held" && typeof status.commit === "string"))
  );
}

export function gitIsWhy(status: MemoryStatus): boolean {
  const kind = status.reason?.kind;
  return kind === "gitMissing" || kind === "gitTooOld";
}

// SN5, SN6: the tasks a chat says something under, by id.
export function taskNotices(
  notices: readonly MemoryChatNotice[],
): Map<string, MemoryNoticeState> {
  return new Map(
    notices
      .filter(
        (n) => n.reasonKind !== "gitMissing" && n.reasonKind !== "gitTooOld",
      )
      .map((n) => [n.taskId, n.state]),
  );
}

// SN4, SN6: the notice a chat with no task yet shows.
export function chatNotice(
  status: MemoryStatus | null,
): "held" | "unavailable" | null {
  if (status?.state === "held") {
    return "held";
  }
  return status?.state === "unavailable" && !gitIsWhy(status)
    ? "unavailable"
    : null;
}

// LO3: only a mark the user may act on has an edge.
export interface Mark {
  stale: boolean;
  text: string;
}

// TR3: a memory's marks, in the order a row's name reads them.
export function marksOf(
  item: Pick<MemoryItem, "scope" | "kind" | "pinned" | "protected">,
  on: {
    project: boolean;
    shared: boolean;
    stale: boolean;
    unsaved: boolean;
    above: boolean;
  },
): Mark[] {
  const marks: [boolean, string][] = [
    [true, KIND_LABEL[item.kind]],
    [on.project && item.scope.kind === "user", LIST_COPY.allProjects],
    [item.pinned, LIST_COPY.pinned],
    [item.protected, LIST_COPY.protected],
    [on.shared, LIST_COPY.shared],
    [on.stale, LIST_COPY.stale],
    [on.unsaved, WRITE_COPY.unsaved],
    [on.above, LIST_COPY.above],
  ];
  return marks
    .filter(([shown]) => shown)
    .map(([, text]) => ({
      stale: text === LIST_COPY.stale || text === WRITE_COPY.unsaved,
      text,
    }));
}

export interface TreeRow {
  key: string;
  parent: string | null;
  item: MemoryItem;
  level: number;
  state: "leaf" | "closed" | "open" | "above";
  shared: boolean;
  children: TreeRow[];
}

export function itemsOf(graph: MemoryGraphResult): Map<string, MemoryItem> {
  return new Map(
    [...graph.items, ...graph.linked].map((item) => [item.id, item]),
  );
}

function opens(links: readonly MemoryLink[]): string[] {
  return links.filter((l) => l.rel === "open").map((l) => l.to);
}

// TR2: the memories with more than one `open` parent.
function sharedIn(
  graph: MemoryGraphResult,
  byId: Map<string, MemoryItem>,
): Set<string> {
  const once = new Set<string>();
  const shared = new Set<string>();
  for (const links of [graph.root, ...[...byId.values()].map((i) => i.links)]) {
    for (const to of new Set(opens(links))) {
      (once.has(to) ? shared : once).add(to);
    }
  }
  return shared;
}

// TR1, TR2: only opened branches are built, so a tree of shared memories stays as small as what is on screen.
export function treeRows(
  graph: MemoryGraphResult,
  opened: ReadonlySet<string>,
): TreeRow[] {
  const byId = itemsOf(graph);
  const shared = sharedIn(graph, byId);
  const under = (
    links: readonly MemoryLink[],
    parent: string | null,
    above: readonly string[],
  ): TreeRow[] =>
    opens(links).flatMap((id) => {
      const item = byId.get(id);
      if (item === undefined) {
        return [];
      }
      const key = parent === null ? id : `${parent}/${id}`;
      const state = above.includes(id)
        ? "above"
        : !opens(item.links).some((to) => byId.has(to))
          ? "leaf"
          : opened.has(key)
            ? "open"
            : "closed";
      return [
        {
          key,
          parent,
          item,
          level: above.length + 1,
          state,
          shared: shared.has(id),
          children:
            state === "open" ? under(item.links, key, [...above, id]) : [],
        },
      ];
    });
  return under(graph.root, null, []);
}

// KB1: the rows as Up and Down meet them.
export function flatRows(rows: readonly TreeRow[]): TreeRow[] {
  return rows.flatMap((row) => [row, ...flatRows(row.children)]);
}

// TR4: each memory of the answer once, in title order.
export function filterRows(graph: MemoryGraphResult, text: string): TreeRow[] {
  const wanted = text.toLowerCase();
  const byId = itemsOf(graph);
  const shared = sharedIn(graph, byId);
  return [...byId.values()]
    .filter((item) => item.title.toLowerCase().includes(wanted))
    .sort((a, b) => a.title.localeCompare(b.title) || (a.id < b.id ? -1 : 1))
    .map((item) => ({
      key: item.id,
      parent: null,
      item,
      level: 1,
      state: "leaf",
      shared: shared.has(item.id),
      children: [],
    }));
}

// KB1: where a key takes the tree: to another row, to a branch opened or closed, or into the page.
export function treeKey(
  rows: readonly TreeRow[],
  at: string,
  key: string,
): { to: string } | { toggle: string } | { enter: string } | null {
  const flat = flatRows(rows);
  const i = flat.findIndex((row) => row.key === at);
  const row = flat[i];
  if (row === undefined) {
    return null;
  }
  const to = (next: TreeRow | undefined) =>
    next === undefined ? null : { to: next.key };
  switch (key) {
    case "ArrowDown":
      return to(flat[i + 1]);
    case "ArrowUp":
      return to(flat[i - 1]);
    case "Home":
      return to(flat[0]);
    case "End":
      return to(flat[flat.length - 1]);
    case "ArrowRight":
      return row.state === "closed" ? { toggle: at } : to(row.children[0]);
    case "ArrowLeft":
      return row.state === "open"
        ? { toggle: at }
        : row.parent === null
          ? null
          : { to: row.parent };
    case "Enter":
      return { enter: at };
    default:
      return null;
  }
}

// TR3: the memories with a code reference that is out of date.
export function staleIds(check: RefCheck): ReadonlySet<string> {
  return new Set(check.refs.filter((r) => r.stale).map((r) => r.id));
}

export interface Use {
  tasks: number;
  count: Omit<MemoryCount, "id">;
}

// TR6: a memory's numbers come only from its own scope's answer.
function answerFor(
  { scope, counts }: MemoryVisit,
  item: { scope: MemoryScope },
): MemoryCountsResult | null {
  return sameScope(item.scope, scope)
    ? counts.own
    : item.scope.kind === "user"
      ? counts.user
      : null;
}

// TR6, ND5: one with no use has zeros; a scope with no finished task has no numbers at all.
export function useOf(
  visit: MemoryVisit,
  item: { id: string; scope: MemoryScope },
): Use | null {
  const answer = answerFor(visit, item);
  return answer === null || answer.tasks === 0
    ? null
    : {
        tasks: answer.tasks,
        count: answer.items.find((c) => c.id === item.id) ?? {
          shown: 0,
          listed: 0,
          opened: 0,
          declared: 0,
        },
      };
}

// TR6, TR-11: a row's numbers; a user memory on a project's list names its own count of tasks.
export function useLine(
  visit: MemoryVisit,
  item: { id: string; scope: MemoryScope },
): string | null {
  const use = useOf(visit, item);
  return use === null ? null : useText(visit, item, use);
}

function useText(
  visit: MemoryVisit,
  item: { scope: MemoryScope },
  { tasks, count: { opened, declared } }: Use,
): string {
  return `${LIST_COPY.used(opened, declared)}${
    sameScope(item.scope, visit.scope) ? "" : LIST_COPY.inAll(tasks)
  }`;
}

// TR6: about as long as the numbers, to keep their place.
const ROOM: Use = {
  tasks: 50,
  count: { shown: 9, listed: 9, opened: 9, declared: 9 },
};

// TR6: a row's room follows its own scope, and stays after a failed read, so that no row moves.
export function lineRoom(
  visit: MemoryVisit,
  item: { scope: MemoryScope },
): string | null {
  return answerFor(visit, item) === null ? useText(visit, item, ROOM) : null;
}

// ND-13, ND-14: a memory's own page, where one for all projects says that its numbers cover them all.
export function usedText(
  { scope }: MemoryVisit,
  { tasks, count }: Use,
): string {
  const text = NODE_COPY.used(tasks, count);
  return scope.kind === "user" ? `${text} ${NODE_COPY.usedAll}` : text;
}

export function useRoom(visit: MemoryVisit): string | null {
  const { phase, own } = visit.counts;
  return own === null && phase !== "failed" ? usedText(visit, ROOM) : null;
}

// TR8: what the list says of its code check.
export function checkLine(check: RefCheck): "running" | "failed" | null {
  if (check.phase === "due" || check.phase === "running") {
    return "running";
  }
  return check.phase === "failed" ||
    (check.phase === "done" &&
      check.refs.some(
        (r) =>
          r.cause !== "commitMissing" &&
          [r.atCommit, r.atTip, r.symbol].includes("unchecked"),
      ))
    ? "failed"
    : null;
}

// ND4: a tip as a branch's name; no `refs/` is ever shown.
export function branchOf(ref: string): string {
  return ref.replace(/^refs\/(?:heads\/|remotes\/)?/, "");
}

// ND4: the line for where a reference is now, then ND-24 when its commit is gone.
export function refLines(
  ref: MemoryCodeRef,
  check: RefCheck,
  index: number,
): Words[] {
  if (check.phase === "due" || check.phase === "running") {
    return [[REF_COPY.checking]];
  }
  const s = check.refs.find((r) => r.index === index);
  if (check.phase !== "done" || s === undefined) {
    return [[NOT_CHECKED]];
  }
  const tip = typeof s.tip === "number" ? check.tips[s.tip] : undefined;
  const branch = tip === undefined ? null : branchOf(tip.ref);
  const now = (): Words | null => {
    if (
      s.stale &&
      (s.atTip === "pathMissing" || s.atCommit === "pathMissing")
    ) {
      return s.atTip === "pathMissing" && branch !== null
        ? REF_COPY.fileGoneOn(branch)
        : REF_COPY.fileGone;
    }
    if (s.stale && s.symbol === "missing") {
      const name = ref.symbol ?? "";
      return s.atTip === "present" && branch !== null
        ? REF_COPY.nameGoneOn(name, branch)
        : REF_COPY.nameGone(name);
    }
    if (
      s.cause === "commitMissing" ||
      (s.atTip === "none" && s.atCommit === "commitMissing")
    ) {
      return null;
    }
    if (
      s.atTip === "unchecked" ||
      s.symbol === "unchecked" ||
      s.symbol === "notCheckedYet"
    ) {
      return [causeCopy(s.cause ?? null)];
    }
    if (s.atTip === "present") {
      return branch === null
        ? REF_COPY.foundAtCommit
        : REF_COPY.foundOn(branch);
    }
    switch (s.atCommit) {
      case "present":
        return REF_COPY.foundAtCommit;
      case "pathMissing":
        return REF_COPY.fileGone;
      case "commitMissing":
        return null;
      case "unchecked":
        return [causeCopy(s.cause ?? null)];
    }
  };
  const line = now();
  return [
    ...(line === null ? [] : [line]),
    ...(s.commitGone || line === null ? [REF_COPY.commitGone] : []),
  ];
}

// ND-30: a reference this check didn't settle, so Check again shows.
export function notSettled(lines: readonly Words[]): boolean {
  return lines.some((line) => line[0] === NOT_CHECKED);
}

// KB5, TR-13b: what the end of a pressed code check says, once for the page.
export function checkEnd({ page, data, refs }: MemoryVisit): string {
  const list = page.kind === "list";
  const shown = (data?.node?.node.codeRefs ?? []).map((ref, i) =>
    refLines(ref, refs, i),
  );
  const saying = (starts: ReadonlySet<unknown>) =>
    shown.filter((lines) => lines.some(([start]) => starts.has(start))).length;
  const unchecked = list ? checkLine(refs) === "failed" : saying(UNCHECKED) > 0;
  return unchecked
    ? LIST_COPY.notChecked
    : LIST_COPY.checked(list ? staleIds(refs).size : saying(OUT_OF_DATE));
}

// ND7a: what a version did, in words that never credit the user with another memory's change.
export function historyWords(v: MemoryVersion): string {
  if (v.state === "unreadable" || typeof v.at !== "string") {
    return HISTORY_COPY.unreadable;
  }
  if (v.outside) {
    return v.state === "removed"
      ? HISTORY_COPY.outsideRemoved
      : HISTORY_COPY.outside;
  }
  if (v.actor !== "user") {
    return HISTORY_COPY.svapna;
  }
  const own = v.own === true;
  switch (v.action) {
    case "create":
      return own ? HISTORY_COPY.added : HISTORY_COPY.addedUnder;
    case "edit":
      return HISTORY_COPY.edited;
    case "pin":
      return HISTORY_COPY.pinned;
    case "relink":
      return HISTORY_COPY.relinked;
    case "delete":
      return own ? HISTORY_COPY.deleted : HISTORY_COPY.deletedOther;
    case "restore":
      return own ? HISTORY_COPY.restored : HISTORY_COPY.restoredUnder;
    default:
      return HISTORY_COPY.other;
  }
}

export function versionOpens(v: MemoryVersion): boolean {
  return v.state === "present" && typeof v.at === "string";
}

// M1 F3, ES9: an id is a link only in its closed form.
export function isMemoryId(id: string): boolean {
  return /^[0-9a-hjkmnp-tv-z]{8}$/.test(id);
}

// P1.2 D4, ES9: the same for a project's.
export function isProjectId(id: string): boolean {
  return /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(id);
}

// HC4: the changes that must be read before Accept.
function firstDiffs(card: OutsideCard): FileDiff[] {
  return Array.from(
    { length: card.first },
    (_, i) => card.diffs.get(i) ?? UNREAD,
  );
}

export function hasUnexpected(card: OutsideCard): boolean {
  return card.unexpected.length > 0 || card.unexpectedMore > 0;
}

// HC5: the check isn't sent for a change that can't be accepted anyway.
export function mayCheck(card: OutsideCard, can: boolean): boolean {
  return can && !card.capped && !hasUnexpected(card);
}

export function problemCount(check: OutsideCheck): number {
  return check.problems.length + check.more;
}

export interface AcceptLine {
  on: boolean;
  words: Words | null;
  again: "files" | "check" | null;
}

// HC6: whether Accept is on, and the one line beside it, the first cause in the spec's order.
export function acceptLine(card: OutsideCard, can: boolean): AcceptLine {
  const off = (words: Words, again: AcceptLine["again"] = null) => ({
    on: false,
    words,
    again,
  });
  if (card.phase === "failed") {
    return off(card.words ?? [LOAD_COPY.notNow]);
  }
  if (card.capped) {
    return off([OUTSIDE_COPY.capped]);
  }
  if (hasUnexpected(card)) {
    return off([OUTSIDE_COPY.hasUnexpected]);
  }
  const { check } = card;
  if (check.phase === "refused") {
    return off(check.words ?? [OUTSIDE_COPY.cantAccept]);
  }
  const unreadable = [...card.diffs.values()].find(
    (d) => d.state === "unreadable",
  );
  if (unreadable !== undefined) {
    return off(unreadable.words ?? [OUTSIDE_COPY.cantAccept]);
  }
  if (check.phase === "problems") {
    const [problem] = check.problems;
    const others = problemCount(check) - 1;
    return off([
      OUTSIDE_COPY.problems,
      ...(problem === undefined ? [] : [" ", ...problemLine(problem, true)]),
      ...(others > 0 ? [` ${REFUSED_COPY.moreProblems(others)}`] : []),
    ]);
  }
  if (!can) {
    return off([OUTSIDE_COPY.cantAccept]);
  }
  const first = firstDiffs(card);
  if (first.some((d) => d.state === "failed")) {
    return off([LOAD_COPY.notNow], "files");
  }
  if (card.more > 0) {
    return off([OUTSIDE_COPY.notAllListed]);
  }
  if (card.phase === "reading" || first.some((d) => d.state !== "done")) {
    return off([OUTSIDE_COPY.reading]);
  }
  switch (check.phase) {
    case "passed":
      return { on: true, words: [OUTSIDE_COPY.passed], again: null };
    case "failed":
      return { on: true, words: [OUTSIDE_COPY.checkFailed], again: "check" };
    default:
      return off([OUTSIDE_COPY.checking]);
  }
}

export interface ChangeGroup {
  scope: MemoryScope | null;
  rows: { at: number; file: MemoryOutsideEntry }[];
}

// HC2: grouped by scope in the daemon's order, never sorted here.
export function changeGroups(
  files: readonly MemoryOutsideEntry[],
): ChangeGroup[] {
  const groups: ChangeGroup[] = [];
  files.forEach((file, at) => {
    const scope = file.scope ?? null;
    const last = groups[groups.length - 1];
    if (
      last !== undefined &&
      (last.scope === null || scope === null
        ? last.scope === scope
        : sameScope(last.scope, scope))
    ) {
      last.rows.push({ at, file });
    } else {
      groups.push({ scope, rows: [{ at, file }] });
    }
  });
  return groups;
}

// LO5: what a cut list shows, what the press would add, and what the daemon left out.
export function cutList<T>(
  items: readonly T[],
  cut: number,
  all: boolean,
  left: number,
): { shown: readonly T[]; hidden: number; left: number } {
  const hidden = all ? 0 : Math.max(0, items.length - cut);
  return {
    shown: hidden === 0 ? items : items.slice(0, cut),
    hidden,
    left: hidden === 0 ? left : 0,
  };
}

// KB5: every error line the page shows, for the region that speaks at once.
export function memoryErrors(m: MemoryState): Map<string, string> {
  const all = new Map<string, string>();
  const add = (key: string, words: Words | null) => {
    if (words !== null) {
      all.set(key, wordsText(words));
    }
  };
  const visit = visitOf(m);
  if (visit === null) {
    return all;
  }
  add("page", visit.error?.words ?? null);
  if (visit.page.kind === "form") {
    const draft = m.drafts.get(draftKey(visit.scope, visit.page));
    add("draft", draft === undefined ? null : draftLine(draft));
    add("head", draft?.head ?? null);
  }
  if (m.dialog?.kind === "delete") {
    const { again, words } = m.dialog;
    add("delete", again ? [REMOVE_COPY.again] : words);
    for (const { id, name } of refusedTitles(m.dialog)) {
      add(`secret:${id}`, REMOVE_COPY.secret(name));
    }
  }
  add("refused", m.refused?.words ?? null);
  add("lost", m.lost ? [LOAD_COPY.lost] : null);
  for (const [id, entry] of visit.entries) {
    add(`entry:${id}`, entry.error);
  }
  const { card } = m;
  if (card !== null && onUserList(visit)) {
    add("card", card.phase === "failed" ? card.words : null);
    add("part", card.part === "failed" ? [LOAD_COPY.notNow] : null);
    add(
      "check",
      card.check.phase === "failed"
        ? [OUTSIDE_COPY.checkFailed]
        : card.check.phase === "refused"
          ? card.check.words
          : null,
    );
    for (const [at, diff] of card.diffs) {
      add(
        `file:${String(at)}`,
        diff.state === "failed" || diff.part === "failed"
          ? [LOAD_COPY.notNow]
          : diff.state === "unreadable"
            ? diff.words
            : null,
      );
    }
  }
  return all;
}
