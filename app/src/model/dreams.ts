// What the window knows of dreams, and what can be said of it without asking (V2.5 D10b).
import { DREAM_COPY } from "./dreamCopy";
import { type ActionId, SLASH_COMMANDS } from "./palette";
import type { DreamSize } from "../generated/DreamSize";
import type { ProviderId } from "../generated/ProviderId";
import type { DreamLearning } from "../generated/DreamLearning";
import type { DreamMarksResult } from "../generated/DreamMarksResult";
import type { DreamMemoryResult } from "../generated/DreamMemoryResult";
import type { DreamNamed } from "../generated/DreamNamed";
import type { DreamNotesResult } from "../generated/DreamNotesResult";
import type { DreamRefusedData } from "../generated/DreamRefusedData";
import type { DreamReportResult } from "../generated/DreamReportResult";
import type { DreamRunEntry } from "../generated/DreamRunEntry";
import type { DreamRunResult } from "../generated/DreamRunResult";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import type { DreamStatus } from "../generated/DreamStatus";
import type { DreamUndoLists } from "../generated/DreamUndoLists";
import type { MemoryDeletePreviewResult } from "../generated/MemoryDeletePreviewResult";
import type { MemoryNode } from "../generated/MemoryNode";
import type { MemoryScope } from "../generated/MemoryScope";
import type { PendingHiddenWhy } from "../generated/PendingHiddenWhy";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { type AllowedMethod, isRelayError, reasonOf } from "../relay/types";
import type { DreamKey } from "./dreamCopy";
import type { MemoryOrigin } from "./memory";
import type { Words } from "./memoryCopy";

// The app shows dreams only when the daemon runs them (D10b A10); a static check keeps the two equal.
export const DREAMS_ON = false;

export interface Said {
  n: number;
  text: string;
  atOnce: boolean;
}

export type DreamFault =
  | { kind: "state"; why: string | null; path: string | null }
  | { kind: "other" };

// D9 M3; a state a newer daemon knows is shown as noted.
export interface Noted {
  id: string;
  text: string;
  at: string;
  state: string;
  shown: boolean;
  hiddenWhy?: PendingHiddenWhy | null;
  learning?: string | null;
}

export interface NotedList {
  items: readonly Noted[] | null;
  fault: DreamFault | null;
  // What was said beside a row whose Remove didn't work.
  rows: Readonly<Record<string, Words>>;
  // "See the list": the item the focus goes to, once per number.
  goTo: { n: number; id: string } | null;
}

export interface BoxRefusal {
  line: number | null;
  words: (line: number) => Words;
}

export interface Box {
  stored: readonly UserMessageSpan[] | null;
  fault: DreamFault | null;
  saving: boolean;
  refusal: BoxRefusal | null;
  elsewhere: boolean;
}

export interface CommandRefusal {
  words: Words;
  see: boolean;
}

// A thing a night learned, from whichever answer holds it; `commit` is where its texts were read.
export interface Shown extends DreamLearning {
  commit: string | null;
  isMemory: boolean;
}

export interface Copy {
  id: string;
  scope: MemoryScope;
}

export type DreamPage =
  | { kind: "dreams" }
  | { kind: "night"; run: string; at: string }
  | {
      kind: "learning";
      id: string;
      run: string | null;
      title: string | null;
      // What a merge left behind.
      copies: readonly Copy[];
      // Where it is when no dream holds it any more.
      orMemory: MemoryScope | null;
    }
  | { kind: "compare"; copies: readonly Copy[] };

export interface DreamVisit {
  key: number;
  page: DreamPage;
  from: string | null;
  scroll: number;
  // Whether "Is it helping?" is open.
  helps: boolean;
  night: DreamRunResult | null;
  learning: Shown | null;
  nodes: Readonly<Record<string, MemoryNode | "gone">>;
  fault: DreamFault | "gone" | null;
  // The parts that were on screen while the window was visible.
  seen: ReadonlySet<string>;
  wasHeld: boolean;
  rejected: readonly DreamNamed[] | null;
  notice: DreamKey | null;
  refused: DreamKey | null;
}

export type DreamDialog =
  | {
      kind: "undo";
      lists: DreamUndoLists;
      changed: number;
      busy: boolean;
      error: DreamKey | null;
    }
  | {
      kind: "wrong";
      id: string;
      scope: MemoryScope;
      title: string | null;
      base: string;
      inUse: boolean;
      onMemoryPage: boolean;
      phase: "reading" | "ready" | "failed";
      preview: MemoryDeletePreviewResult | null;
      choice: "keep" | "delete";
      changed: number;
      busy: boolean;
      error: DreamKey | null;
    }
  | {
      kind: "fresh";
      seen: string;
      busy: boolean;
      error: DreamKey | null;
    };

// PG3's way back for the dream pages.
export interface DreamsLeft {
  trail: readonly DreamVisit[];
  origin: MemoryOrigin;
}

export type FocusOn = "heading" | "card" | "notice" | "limit";

export interface NowSaid {
  why: string;
  fault: DreamFault | null;
  // With a reason about a daily limit: whose, and what a dream needs (b6 D5c, D8).
  provider?: ProviderId | undefined;
  size?: DreamSize | undefined;
}

export interface DreamsState {
  on: boolean;
  said: Said | null;
  settings: DreamSettingsResult | null;
  settingsFault: DreamFault | null;
  // `isNew`: the answer was for other providers than the ones now asked for.
  consent: { busy: boolean; failed: boolean; isNew: boolean };
  // What was said beside a setting whose save didn't work, and whether a higher limit was saved.
  settingSaid: { at: "off" | "keepAwake" | "limit"; key: DreamKey } | null;
  raised: boolean;
  status: DreamStatus | null;
  statusFault: DreamFault | null;
  // Why "Dream now" started nothing, until the next status or change.
  nowSaid: NowSaid | null;
  stop: "none" | "stopping" | "stopped" | "nothing";
  notes: { value: DreamNotesResult; readAt: number } | null;
  notesFault: DreamFault | null;
  // The newest night whose note was closed in this window, by its time.
  closed: string | null;
  runs: { entries: readonly DreamRunEntry[]; left: number } | null;
  runsFault: DreamFault | null;
  undo: DreamUndoLists | null;
  undoSaid: DreamKey | null;
  report: DreamReportResult | null;
  reportFault: DreamFault | null;
  scores: Readonly<Record<string, DreamMemoryResult>>;
  marks: Readonly<Record<string, DreamMarksResult>>;
  origin: MemoryOrigin;
  trail: readonly DreamVisit[];
  dialog: DreamDialog | null;
  focus: { n: number; on: FocusOn } | null;
  // The line of the note that Back puts the focus on again.
  noteFocus: { n: number; key: string; index: number } | null;
  lists: Readonly<Record<string, NotedList>>;
  boxes: Readonly<Record<string, Box>>;
  refusals: Readonly<Record<string, CommandRefusal>>;
}

export const NO_LIST: NotedList = {
  items: null,
  fault: null,
  rows: {},
  goTo: null,
};

export const NO_BOX: Box = {
  stored: null,
  fault: null,
  saving: false,
  refusal: null,
  elsewhere: false,
};

export const NO_DREAMS: DreamsState = {
  on: false,
  said: null,
  settings: null,
  settingsFault: null,
  consent: { busy: false, failed: false, isNew: false },
  settingSaid: null,
  raised: false,
  status: null,
  statusFault: null,
  nowSaid: null,
  stop: "none",
  notes: null,
  notesFault: null,
  closed: null,
  runs: null,
  runsFault: null,
  undo: null,
  undoSaid: null,
  report: null,
  reportFault: null,
  scores: {},
  marks: {},
  origin: { kind: "start" },
  trail: [],
  dialog: null,
  focus: null,
  noteFocus: null,
  lists: {},
  boxes: {},
  refusals: {},
};

export interface DreamsHost {
  req: <T>(method: AllowedMethod, params: object) => Promise<T>;
  connected: () => boolean;
  dreams: () => DreamsState;
  set: (patch: Partial<DreamsState>) => void;
  say: (text: string, atOnce: boolean) => void;
}

export function refusedOf(e: unknown): Partial<DreamRefusedData> {
  return isRelayError(e) && reasonOf(e) !== null
    ? (e.data as Partial<DreamRefusedData>)
    : {};
}

export function faultOf(e: unknown): DreamFault {
  const { reason, why, path } = refusedOf(e);
  return reason === "dreamStateUnavailable"
    ? { kind: "state", why: why ?? null, path: path ?? null }
    : { kind: "other" };
}

export const visitNow = (d: DreamsState): DreamVisit | null =>
  d.trail.at(-1) ?? null;

export const scopeOf = (word: string): MemoryScope =>
  word === "user" ? { kind: "user" } : { kind: "project", projectId: word };

export const marksKey = (projectId: string | null): string => projectId ?? "";

// CS1: a dream may not run before the user said yes to every provider it would use.
export function needsYes(s: DreamSettingsResult): boolean {
  return s.enabled !== true || newProviders(s).length > 0;
}

// Claude C8 X4: the yes to the provider of the model that learns is enough to dream; the first one named is that.
export function mayDream(s: DreamSettingsResult): boolean {
  const [first] = s.providers;
  return s.enabled === true && first !== undefined && s.agreed.includes(first);
}

export function newProviders(s: DreamSettingsResult): string[] {
  return s.providers.filter((p) => !s.agreed.includes(p));
}

// CP3: whether to say that nothing noted becomes a memory for now.
export function saysOff(d: DreamsState): boolean {
  return d.on && d.settings !== null && d.settings.enabled !== true;
}

export type Command =
  { kind: "remember" } | { kind: "empty" } | { kind: "dreamNow" };

// CP1: decided from the whole text alone; whose letters those are is the daemon's to judge.
export function commandOf(text: string, on: boolean): Command | null {
  if (/^\/remember\s*$/.test(text)) {
    return { kind: "empty" };
  }
  if (text.startsWith("/remember ")) {
    return { kind: "remember" };
  }
  return on && /^\/dream now *$/.test(text) ? { kind: "dreamNow" } : null;
}

export interface CommandRow {
  name: string;
  line: string;
  fills: string;
  // What must be possible now for the list to show it (B2 PA9).
  action: ActionId | null;
}

export const DREAM_NOW = DREAM_COPY["CP1.dreamNow"];

export const COMMANDS: readonly CommandRow[] = [
  {
    name: DREAM_COPY["CP1.remember"],
    line: DREAM_COPY["CP1.remember.line"],
    fills: "remember ",
    action: null,
  },
  {
    name: DREAM_NOW,
    line: DREAM_COPY["CP1.dreamNow.line"],
    fills: "dream now",
    action: null,
  },
  ...SLASH_COMMANDS.map(({ name, line, action }) => ({
    name,
    line,
    fills: name.slice(1),
    action,
  })),
  {
    name: "/search",
    line: "Search all chats for the words after it",
    fills: "search ",
    action: null,
  },
];

export function textOf(spans: readonly UserMessageSpan[]): string {
  return spans.map((s) => s.text).join("");
}

export function sameSpans(
  a: readonly UserMessageSpan[],
  b: readonly UserMessageSpan[],
): boolean {
  const [one, other] = [merged(a), merged(b)];
  return (
    one.length === other.length &&
    one.every(
      (s, i) => s.text === other[i]?.text && s.origin === other[i].origin,
    )
  );
}

function merged(spans: readonly UserMessageSpan[]): UserMessageSpan[] {
  const out: UserMessageSpan[] = [];
  for (const span of spans) {
    const last = out.at(-1);
    if (span.text === "") {
      continue;
    }
    if (last?.origin === span.origin) {
      last.text += span.text;
    } else {
      out.push({ ...span });
    }
  }
  return out;
}

// PB1: the lines that make no item, since the user didn't type all of them; a line break counts by neither.
export function pastedLines(spans: readonly UserMessageSpan[]): number[] {
  const lines = [{ text: "", typed: true }];
  for (const span of spans) {
    for (const [i, part] of span.text.split("\n").entries()) {
      if (i > 0) {
        lines.push({ text: "", typed: true });
      }
      const line = lines.at(-1);
      if (line !== undefined && part !== "") {
        line.text += part;
        line.typed &&= span.origin === "typed";
      }
    }
  }
  return lines.flatMap(({ text, typed }, i) =>
    text.trim() !== "" && (!typed || text.trimStart().startsWith(">"))
      ? [i + 1]
      : [],
  );
}

// PB2: where line `line` of `old` stands after [start, end) became `inserted`; null once it was changed.
export function movedLine(
  old: string,
  line: number,
  start: number,
  end: number,
  inserted: string,
): number | null {
  const lines = old.split("\n");
  const own = lines[line - 1];
  if (own === undefined) {
    return null;
  }
  const from = lines.slice(0, line - 1).reduce((n, l) => n + l.length + 1, 0);
  const to = from + own.length;
  const at =
    end <= from
      ? from + inserted.length - (end - start)
      : start >= to
        ? from
        : null;
  if (at === null) {
    return null;
  }
  const next = old.slice(0, start) + inserted + old.slice(end);
  const whole =
    (at === 0 || next[at - 1] === "\n") &&
    next.slice(at, at + own.length) === own &&
    (at + own.length === next.length || next[at + own.length] === "\n");
  return whole ? next.slice(0, at).split("\n").length : null;
}

const PROVIDERS: Readonly<Record<string, string>> = {
  gemini: "Google Gemini",
  claude: "Anthropic Claude",
};

// A name svapna doesn't know is shown set off, as it came.
export function providersNamed(names: readonly string[]): Words {
  return names.flatMap((name, i) => {
    const known = PROVIDERS[name];
    return [
      ...(i === 0 ? [] : [i === names.length - 1 ? " and " : ", "]),
      known ?? { value: name },
    ];
  });
}
