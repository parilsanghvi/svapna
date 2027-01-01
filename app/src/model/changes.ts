// The page that shows what one task, or one waiting review card, changed: what it holds, its lines and its words (b4 CV).
import type { HiddenWhy } from "../generated/HiddenWhy";
import type { TaskChange } from "../generated/TaskChange";
import {
  type ChatView,
  type ReviewCardRow,
  pendingReview,
  waitingGate,
} from "./chat";
import { REVIEW_COPY } from "./copy";
import type { ChatPlace } from "./memory";
import { type DiffState, type DiffStates, shownHeader } from "./review";

export const CHANGES_AT_ONCE = 100;

// CV2: whose change it is; `held` is a task that a gate card holds.
export type ChangesOf =
  | { kind: "finished"; taskId: string }
  | { kind: "held"; taskId: string }
  | { kind: "card"; cardId: string };

export interface ChatMoment {
  newestTask: string | null;
  // The review or gate card that waits.
  card: string | null;
}

export function momentOf(view: ChatView | undefined): ChatMoment {
  return {
    newestTask: Object.keys(view?.taskIds ?? {}).at(-1) ?? null,
    card: pendingReview(view)?.cardId ?? waitingGate(view)?.cardId ?? null,
  };
}

export interface ChangesState {
  // Tells a late answer from one of this opening.
  key: number;
  chatId: string;
  of: ChangesOf;
  // Where Back leads: the row and the link it was opened from.
  place: ChatPlace | null;
  first: string | null;
  summary: string | null;
  files: readonly TaskChange[];
  total: number;
  // At least this many files of a card stand in no list.
  atLeast: number;
  phase: "reading" | "done" | "failed";
  error: string | null;
  more: "idle" | "reading" | "failed";
  // How many of a card's files are shown, which are all at hand.
  shown: number;
  open: ReadonlySet<string>;
  // The chat when it was opened: notes go out only while it is the same.
  start: ChatMoment;
  // A card's diffs are in the card's own record instead.
  diffs: DiffStates;
}

export const CHANGES_COPY = {
  title: "Changes",
  back: "Back",
  open: "Open in Changes",
  tasks: (n: number) => `${String(n)} tasks`,
  more: "Show 100 more",
  moreFailed: "svapna couldn't load more files.",
  listFailed: "svapna couldn't load this change.",
  copyGone: "The private copy of this task can't be read any more.",
  noChange: "svapna has no stored change for this task any more.",
  offline: "Not connected",
  reviewOver:
    "This review isn't waiting any more, so nothing more is loaded here.",
  heldOver:
    "This task doesn't wait for you any more, so nothing more is loaded here.",
  notLoaded: "This diff wasn't loaded.",
  show: "Show",
  leftOut: "\u2026",
};

const HIDDEN_LINE: Partial<Record<string, string>> = {
  secretName: "This file may hold secrets, so its text is hidden.",
  denyRule: "You told svapna not to read this file.",
  rulesUnreadable:
    "svapna can't read your rules file, so every file is hidden.",
  besideHidden:
    "This change removes a hidden file, and this may be the same text.",
};

const HIDDEN_SHORT: Partial<Record<string, string>> = {
  secretName: "may hold secrets",
  denyRule: "you told svapna not to read it",
  rulesUnreadable: "your rules can't be read",
  besideHidden: "may be a hidden file's text",
};

// PP4; a reason this window doesn't know gets the first one's words.
export function hiddenLine(why: HiddenWhy): string {
  return HIDDEN_LINE[why] ?? HIDDEN_LINE.secretName ?? "";
}

export function hiddenShort(why: HiddenWhy): string {
  return HIDDEN_SHORT[why] ?? HIDDEN_SHORT.secretName ?? "";
}

// CV3: "+12 -3", "+48"; nothing for a change without lines.
export function countsCopy(added: number, removed: number): string {
  return [
    ...(added > 0 ? [`+${String(added)}`] : []),
    ...(removed > 0 ? [`-${String(removed)}`] : []),
  ].join(" ");
}

export type ChangeLine =
  | { kind: "gap" }
  // A line of git's own, such as a new mode.
  | { kind: "plain"; text: string }
  | { kind: "line"; sign: "+" | "-" | " "; n: number; text: string };

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

// CV4, PP2, PP3: each line with its number in the new file, or in the old one for a removed line.
export function changeLines(text: string): ChangeLine[] {
  const lines = text.split("\n");
  if (lines.at(-1) === "") {
    lines.pop();
  }
  const shown: ChangeLine[] = [];
  let header: string[] = [];
  let inHunk = false;
  let [old, now] = [0, 0];
  const endFile = () => {
    if (!inHunk) {
      shown.push(
        ...shownHeader(header).map((line): ChangeLine => ({
          kind: "plain",
          text: line,
        })),
      );
    }
    header = [];
  };
  for (const line of lines) {
    if (line.startsWith("diff --git ")) {
      endFile();
      inHunk = false;
    }
    const hunk = HUNK.exec(line);
    if (hunk !== null) {
      [old, now] = [Number(hunk[1]), Number(hunk[2])];
      if (inHunk || Math.max(old, now) > 1) {
        shown.push({ kind: "gap" });
      }
      inHunk = true;
    } else if (!inHunk) {
      header.push(line);
    } else if (line.startsWith("\\")) {
      shown.push({ kind: "plain", text: line.slice(2) });
    } else {
      const sign = line.startsWith("+")
        ? "+"
        : line.startsWith("-")
          ? "-"
          : " ";
      const n = sign === "-" ? old : now;
      old += sign === "+" ? 0 : 1;
      now += sign === "-" ? 0 : 1;
      shown.push({ kind: "line", sign, n, text: line.slice(1) });
    }
  }
  endFile();
  return shown;
}

// CV3: what a diff that was answered whole says of its lines.
export function countsOf(
  diff: DiffState | undefined,
): { added: number; removed: number } | null {
  if (diff?.state !== "text" || diff.cut) {
    return null;
  }
  const lines = changeLines(diff.text);
  const count = (sign: string) =>
    lines.filter((l) => l.kind === "line" && l.sign === sign).length;
  return { added: count("+"), removed: count("-") };
}

// CV3: a card's files in its order, each once.
export function cardFiles(row: ReviewCardRow): TaskChange[] {
  const files = new Map<string, TaskChange>();
  for (const { path, status } of row.sections.flatMap((s) => s.paths)) {
    if (!files.has(path)) {
      files.set(path, { path, status });
    }
  }
  return [...files.values()];
}

// CV11: why nothing more is loaded, once what it shows was answered or thrown away.
export function overCopy(
  view: ChatView | undefined,
  of: ChangesOf,
): string | null {
  switch (of.kind) {
    case "finished":
      return null;
    case "held":
      return waitingGate(view)?.taskId === of.taskId
        ? null
        : CHANGES_COPY.heldOver;
    case "card":
      return pendingReview(view)?.cardId === of.cardId
        ? null
        : CHANGES_COPY.reviewOver;
  }
}

// CV11: why a list or a diff can't be shown.
export function changesErrorCopy(reason: string | null, other: string): string {
  switch (reason) {
    case "readOnly":
      return CHANGES_COPY.copyGone;
    case "noChange":
      return CHANGES_COPY.noChange;
    case "unknownPath":
      return REVIEW_COPY.notInChange;
    default:
      return other;
  }
}
