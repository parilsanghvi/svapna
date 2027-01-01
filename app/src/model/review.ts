// What a review card shows and what is left to open on it, and what chat shows the "waiting on you" pill (O9 V).
import type { ChatInfo } from "../generated/ChatInfo";
import type { GateChange } from "../generated/GateChange";
import type { ReviewDiffResult } from "../generated/ReviewDiffResult";
import type { ReviewSection } from "../generated/ReviewSection";
import type { ReviewCardRow } from "./chat";

export const WHOLE_CHANGE = "diff";

export type DiffState =
  | { state: "loading"; reveal: boolean }
  | { state: "text"; text: string; cut: boolean; secret: boolean }
  | { state: "binary"; secret: boolean }
  | { state: "hidden"; error: string | null }
  | { state: "error"; text: string };

export type DiffStates = ReadonlyMap<string, DiffState>;

export interface ReviewPart {
  id: string;
  kind: string;
  flagged: boolean;
  paths: GateChange[];
  omitted: number;
}

// O9 V2: a level this window doesn't know is held to the stricter one.
export function inspects(row: ReviewCardRow): boolean {
  return row.level !== "approve";
}

// O6 K2: at least this many paths are in no section's list; the sections overlap, so their counts never add up.
function omittedOverall(sections: ReviewSection[], listed: number): number {
  const total = Math.max(0, ...sections.map((s) => s.paths.length + s.omitted));
  return Math.max(0, total - listed);
}

// O9 V4, V5: the card's sections, then the whole change at `inspect` with none flagged.
export function reviewParts(row: ReviewCardRow): ReviewPart[] {
  if (!inspects(row) || row.sections.some((s) => s.flagged)) {
    return row.sections;
  }
  const paths = new Map<string, GateChange>();
  for (const change of row.sections.flatMap((s) => s.paths)) {
    if (!paths.has(change.path)) {
      paths.set(change.path, change);
    }
  }
  return [
    ...row.sections,
    {
      id: WHOLE_CHANGE,
      kind: WHOLE_CHANGE,
      flagged: true,
      paths: [...paths.values()],
      omitted: omittedOverall(row.sections, paths.size),
    },
  ];
}

// pol3 CE7: whether the card has one section, but for the whole change.
export function isOnlySection(parts: readonly ReviewPart[]): boolean {
  return parts.filter((p) => p.id !== WHOLE_CHANGE).length === 1;
}

// O9 V5: what a file shows counts as looked at, a hidden secret's line included; a loading or failed diff doesn't.
function hasArrived(diff: DiffState | undefined): boolean {
  return (
    diff !== undefined && diff.state !== "loading" && diff.state !== "error"
  );
}

// O9 V5: opened, and the diff of every file it lists has arrived.
export function isRead(
  part: ReviewPart,
  opened: ReadonlySet<string> | undefined,
  diffs: DiffStates | undefined,
): boolean {
  return (
    opened?.has(part.id) === true &&
    part.paths.every(({ path }) => hasArrived(diffs?.get(path)))
  );
}

// O9 V5: the parts of an `inspect` card that load their files' diffs once unfolded; none at `approve`.
export function partsToOpen(row: ReviewCardRow): ReviewPart[] {
  return inspects(row) ? reviewParts(row).filter((p) => p.flagged) : [];
}

// O9 V5: the next diffs to ask for, each file once however many sections list it, with at most `atOnce` in flight.
export function diffsToLoad(
  row: ReviewCardRow,
  unfolded: ReadonlySet<string>,
  diffs: DiffStates,
  atOnce: number,
): string[] {
  const paths = new Set(
    partsToOpen(row)
      .filter((p) => unfolded.has(p.id))
      .flatMap((p) => p.paths.map(({ path }) => path)),
  );
  const loading = [...diffs.values()].filter((d) => d.state === "loading");
  return [...paths]
    .filter((path) => !diffs.has(path))
    .slice(0, Math.max(0, atOnce - loading.length));
}

// O9 V5, N7: what Bring back still waits for; empty at `approve`.
export function leftToOpen(
  row: ReviewCardRow,
  opened: ReadonlySet<string> | undefined,
  diffs: DiffStates | undefined,
): ReviewPart[] {
  return partsToOpen(row).filter((p) => !isRead(p, opened, diffs));
}

// O9 V5: at least this many files Bring back writes are in no list the user had to open; sections overlap, so the largest count stands.
export function notListed(row: ReviewCardRow): number {
  return Math.max(0, ...partsToOpen(row).map((p) => p.omitted));
}

// O6 K4: `secret` is read first, since a hidden file's `binary` and `cut` say nothing; null for an answer with nothing to show.
export function diffStateOf(
  r: Partial<ReviewDiffResult>,
  reveal: boolean,
): DiffState | null {
  const secret = r.secret === true;
  if (secret && !reveal) {
    return { state: "hidden", error: null };
  }
  if (r.binary === true) {
    return { state: "binary", secret };
  }
  return typeof r.text === "string" && r.text !== ""
    ? { state: "text", text: r.text, cut: r.cut === true, secret }
    : null;
}

// O9 V4: a file with a secret's name goes back to its hidden line once the card is out of view.
export function hideSecrets(diffs: DiffStates): DiffStates {
  return new Map(
    [...diffs].map(([path, d]): [string, DiffState] => [
      path,
      d.state === "hidden" ||
      (d.state === "loading" && d.reveal) ||
      ((d.state === "text" || d.state === "binary") && d.secret)
        ? { state: "hidden", error: null }
        : d,
    ]),
  );
}

export interface DiffLine {
  text: string;
  op: "add" | "del" | null;
}

const HIDDEN_HEADER = /^(?:diff --git |index |--- |\+\+\+ )/;

// O6 K4, UI-1 RV2: a file's header runs to its first hunk; its four path and blob lines go unless nothing else is left, so a hunk's line never does.
export function diffLines(text: string): DiffLine[] {
  const lines = text.split("\n");
  if (lines.at(-1) === "") {
    lines.pop();
  }
  const shown: DiffLine[] = [];
  let file: DiffLine[] = [];
  let inHunk = false;
  const endFile = () => {
    if (inHunk) {
      return;
    }
    const kept = file.filter((line) => !HIDDEN_HEADER.test(line.text));
    shown.push(...(kept.length > 0 ? kept : file));
    file = [];
  };
  for (const line of lines) {
    if (line.startsWith("diff --git ")) {
      endFile();
      inHunk = false;
    }
    if (!inHunk && line.startsWith("@@")) {
      shown.push(...file.filter((l) => !HIDDEN_HEADER.test(l.text)));
      file = [];
      inHunk = true;
    }
    if (!inHunk) {
      file.push({ text: line, op: null });
    } else {
      const op = line.startsWith("+")
        ? "add"
        : line.startsWith("-")
          ? "del"
          : null;
      shown.push({ text: line, op });
    }
  }
  endFile();
  return shown;
}

// P2.6 P7, O9 V9, UI-2 GC2: a pending review or gate card waits for the user except while the chat runs.
export function isWaiting(info: ChatInfo): boolean {
  return (
    info.pendingAsk ||
    ((info.pendingReviewId != null || info.pendingGateCardId != null) &&
      info.state !== "running") ||
    (info.waitsFor != null &&
      info.state !== "running" &&
      info.state !== "interrupted")
  );
}
