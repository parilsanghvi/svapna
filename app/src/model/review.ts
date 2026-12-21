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

// O9 V5: opened, and no diff opened in it is still loading or failed.
export function isRead(
  part: ReviewPart,
  opened: ReadonlySet<string> | undefined,
  diffs: DiffStates | undefined,
): boolean {
  return (
    opened?.has(part.id) === true &&
    !part.paths.some(({ path }) => {
      const diff = diffs?.get(path);
      return (
        diff?.state === "loading" ||
        diff?.state === "error" ||
        (diff?.state === "hidden" && diff.error !== null)
      );
    })
  );
}

// O9 V5, N7: what Bring back still waits for; empty at `approve`.
export function leftToOpen(
  row: ReviewCardRow,
  opened: ReadonlySet<string> | undefined,
  diffs: DiffStates | undefined,
): ReviewPart[] {
  return inspects(row)
    ? reviewParts(row).filter((p) => p.flagged && !isRead(p, opened, diffs))
    : [];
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

// O6 K4: git's header lines are plain, so `+++ b/<path>` is not an added line; a type change holds two patches.
export function diffLines(text: string): DiffLine[] {
  const lines = text.split("\n");
  if (lines.at(-1) === "") {
    lines.pop();
  }
  let inHunk = false;
  return lines.map((line) => {
    if (line.startsWith("diff --git ")) {
      inHunk = false;
    } else if (line.startsWith("@@")) {
      inHunk = true;
    } else if (inHunk && line.startsWith("+")) {
      return { text: line, op: "add" };
    } else if (inHunk && line.startsWith("-")) {
      return { text: line, op: "del" };
    }
    return { text: line, op: null };
  });
}

// P2.6 P7, O9 V9: a pending review waits for the user except while the chat runs.
export function isWaiting(info: ChatInfo): boolean {
  return (
    info.pendingAsk ||
    (info.pendingReviewId != null && info.state !== "running")
  );
}
