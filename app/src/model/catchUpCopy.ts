// The lines about the user's folder and the chat's branch, in the words of catch-up A1 to A6.
import type { BranchAt } from "../generated/BranchAt";
import type { CatchUpSkipReason } from "../generated/CatchUpSkipReason";
import type { BringBackLine, FileStatus, Row, WaitsFor } from "./chat";
import { BRING_BACK_COPY, bringBackErrorCopy, countedFiles } from "./copy";
import { isRelayError, reasonOf } from "../relay/types";
import { dateOf, timeCopy } from "./times";

export type Part = string | { code: string };

type SkippedRow = Extract<Row, { kind: "notPickedUp" }>;
type AwayRow = Extract<Row, { kind: "otherBranch" }>;
type PickedRow = Extract<Row, { kind: "pickedUp" }>;
type HeldAway = Extract<BringBackLine, { state: "otherBranch" }>;

export function plainText(parts: readonly Part[]): string {
  return parts.map((p) => (typeof p === "string" ? p : p.code)).join("");
}

// A branch by its name, a folder on no branch by its commit (B2).
export function placeParts({ branch, headCommit }: BranchAt): Part[] {
  if (branch !== null) {
    return [{ code: branch }];
  }
  return headCommit === null
    ? ["no branch"]
    : ["commit ", { code: headCommit.slice(0, 7) }];
}

export function samePlace(a: BranchAt, b: BranchAt): boolean {
  return a.branch === null && b.branch === null
    ? a.headCommit === b.headCommit
    : a.branch === b.branch;
}

export const CATCH_UP_COPY = {
  showMore: (n: number) => `Show ${String(n)} more`,
  moreFiles: (n: number) =>
    `and ${String(n)} more changed ${n === 1 ? "file" : "files"}`,
  leftOut: "Not copied in:",
  moreLeftOut: (n: number) => `and ${String(n)} more not copied in`,
  checking: (folder: string) => `Checking ${folder} for changes…`,
  whyDisabled: "You can move the chat once this task is finished or closed.",
};

const FILE_STATUS: Record<FileStatus, string> = {
  added: "new",
  changed: "changed",
  deleted: "deleted",
};

export function fileStatusCopy(status: FileStatus): string {
  return FILE_STATUS[status];
}

export function pickedUpParts(row: PickedRow, folder: string): Part[] {
  const files = `Picked up ${countedFiles(row.total)}`;
  return row.movedTo === null
    ? [`${files} that changed in ${folder}`]
    : [`${files} from `, ...placeParts(row.movedTo)];
}

export function otherBranchParts(row: AwayRow, folder: string): Part[] {
  const own = placeParts(row.chat);
  const still: Part[] = [
    " This chat still works with the files from ",
    ...own,
    ".",
  ];
  if (row.gone) {
    return [
      ...own,
      ` is gone, and ${folder} is on `,
      ...placeParts(row.folder),
      " now.",
      ...still,
    ];
  }
  return row.folder.branch === null
    ? [`${folder} is on `, ...placeParts(row.folder), " now, not on a branch."]
    : [`${folder} is on `, ...placeParts(row.folder), " now.", ...still];
}

export function moveButtonParts(place: BranchAt): Part[] {
  return ["Move this chat to ", ...placeParts(place)];
}

export function movedParts(to: BranchAt): Part[] {
  return [
    "This chat moved to ",
    ...placeParts(to),
    ". Your next task starts with its files.",
  ];
}

export function heldAwayParts(
  line: HeldAway,
  folder: string,
  closed: boolean,
): Part[] {
  const own = placeParts(line.chat);
  if (line.gone) {
    return [
      "Not brought back yet: this work was made for ",
      ...own,
      ", which is gone. It's safe in the private copy. Move the chat to bring it back.",
    ];
  }
  return [
    `Not brought back yet: ${folder} is on `,
    ...placeParts(line.folder),
    ", and this work was made for ",
    ...own,
    ". It's safe in the private copy. Move the chat, or switch the folder back to ",
    ...own,
    closed
      ? `, send a message, and then press ${BRING_BACK_COPY.bringBackNow}.`
      : " and send a message.",
  ];
}

const DAY = 24 * 60 * 60 * 1000;

// A5: a time as seen from when the line was written, so an old line keeps its words.
export function sinceCopy(since: string, seenAt: string): string | null {
  const date = dateOf(since);
  const seen = dateOf(seenAt);
  if (date === null || seen === null) {
    return null;
  }
  const time = timeCopy(date);
  const midnight = (d: Date) =>
    Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  const days = (midnight(seen) - midnight(date)) / DAY;
  if (days === 0) {
    return time;
  }
  if (days === 1) {
    return `yesterday, ${time}`;
  }
  const day = date.toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    ...(date.getFullYear() !== seen.getFullYear() && { year: "numeric" }),
  });
  return `${day}, ${time}`;
}

const IN_PROGRESS =
  "a merge, rebase, cherry-pick or revert is in progress there";

function notReadyCopy(folder: string, detail: string | null): string {
  if (detail === IN_PROGRESS) {
    return `finish or abort the merge in ${folder}`;
  }
  return detail === null
    ? `${folder} isn't ready`
    : `${folder} isn't ready, because ${detail}`;
}

const CANT = "Couldn't pick up the latest changes";
const NEW_CHAT = "Start a new chat to work on";

type SkipWords = (
  folder: string,
  detail: string | null,
  path: string,
) => string;

const AGAIN: SkipWords = () =>
  `${CANT}. svapna tries again with your next task.`;

const SKIPPED: Record<Exclude<CatchUpSkipReason, "waiting">, SkipWords> = {
  checkoutNotReady: (folder, detail) =>
    `${CANT}: ${notReadyCopy(folder, detail)}.`,
  unsupportedChange: (folder, detail) =>
    `${CANT}: ${folder} now uses ${detail ?? "something"}, which svapna can't copy.`,
  lineEndings: (folder) =>
    `The line-ending settings of ${folder} changed. ${NEW_CHAT} its files.`,
  tooMuch: (folder) =>
    `Too much changed in ${folder} to pick it up here. ${NEW_CHAT} it.`,
  changing: AGAIN,
  tooSlow: AGAIN,
  failed: AGAIN,
  interrupted: AGAIN,
  locked: (_folder, _detail, path) =>
    `${CANT}: another program has ${path} open.`,
  inTheWay: (_folder, _detail, path) =>
    `${CANT}: ${path} is in the way in the private copy. ${NEW_CHAT} it.`,
};

export const WAITS_FOR: Record<WaitsFor["what"], string> = {
  press: `Press ${BRING_BACK_COPY.bringBackNow} on that task`,
  review: "Answer the review above first",
  clash: "Choose the versions above first",
};

// A5's `waiting`, around the words that lead to the card.
export function waitingParts(folder: string): [string, string] {
  return [
    `${folder} changed, but a finished task isn't brought back yet. `,
    ", and your next task gets the changes.",
  ];
}

export function skippedCopy(row: SkippedRow, folder: string): string {
  if (row.reason === "waiting") {
    const [before, after] = waitingParts(folder);
    return `${before}${WAITS_FOR[row.waitsFor?.what ?? "press"]}${after}`;
  }
  const said = SKIPPED[row.reason](folder, row.detail, row.path ?? "a file");
  const since = sinceCopy(row.since, row.triedAt);
  return since === null
    ? said
    : `${said} svapna works with the files from ${since}.`;
}

export function folderLineCopy(row: Row, folder: string): string | null {
  switch (row.kind) {
    case "pickedUp":
      return plainText(pickedUpParts(row, folder));
    case "notPickedUp":
      return skippedCopy(row, folder);
    case "otherBranch":
      return plainText(otherBranchParts(row, folder));
    default:
      return null;
  }
}

export function backOnBranchParts(folder: string, own: BranchAt): Part[] {
  return [
    `${folder} is back on `,
    ...placeParts(own),
    ", so this chat stays on ",
    ...placeParts(own),
    ".",
  ];
}

// The branch a refused press found the folder on (M2).
export function changedPlaceOf(e: unknown): BranchAt | null {
  if (!isRelayError(e) || reasonOf(e) !== "branchChanged") {
    return null;
  }
  const at = (e.data as { folderBranch?: Partial<BranchAt> } | undefined)
    ?.folderBranch;
  return at === undefined
    ? null
    : { branch: at.branch ?? null, headCommit: at.headCommit ?? null };
}

export function moveErrorParts(e: unknown, folder: string): Part[] {
  const changed = changedPlaceOf(e);
  if (changed !== null) {
    return [`${folder} is on `, ...placeParts(changed), " now."];
  }
  switch (reasonOf(e)) {
    case "taskOpen":
      return ["Finish or close the open task first."];
    case "checkoutNotReady": {
      const data = isRelayError(e)
        ? (e.data as { message?: unknown } | undefined)
        : undefined;
      const detail = typeof data?.message === "string" ? data.message : null;
      return [`Couldn't move this chat: ${notReadyCopy(folder, detail)}.`];
    }
    case "readOnly":
      return ["This chat can only read, so it can't be moved."];
    default:
      return [bringBackErrorCopy(e)];
  }
}
