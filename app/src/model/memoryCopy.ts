// Every string of the Memory page's first part, by the ids of M5's appendix (M5 PG, LD, SN, TR, ND, DL, HC, UN, PB).
import type { MemoryCount } from "../generated/MemoryCount";
import type { MemoryFileChange } from "../generated/MemoryFileChange";
import type { MemoryFileKind } from "../generated/MemoryFileKind";
import type { MemoryGuardFound } from "../generated/MemoryGuardFound";
import type { MemoryKind } from "../generated/MemoryKind";
import type { MemoryProblem } from "../generated/MemoryProblem";
import type { MemoryProblemCode } from "../generated/MemoryProblemCode";
import type { MemoryReason } from "../generated/MemoryReason";
import type { MemoryReasonKind } from "../generated/MemoryReasonKind";
import type { MemorySource } from "../generated/MemorySource";
import type { MemoryUncheckedCause } from "../generated/MemoryUncheckedCause";
import { capText } from "./copy";
import { escapeCode, escapedText } from "./escape";

// ES9: a sentence with what memory put in it kept apart, so the screen can set each piece off.
export type Word =
  string | { title: string } | { value: string } | { mark: string };
export type Words = readonly Word[];

export const quoted = (title: string): string => `"${title}"`;

// ES1: the same sentence for an accessible name or an announcement.
export function wordsText(words: Words): string {
  return words
    .map((w) => {
      if (typeof w === "string") {
        return w;
      }
      if ("title" in w) {
        return quoted(escapedText(capText(w.title), true));
      }
      return "value" in w ? escapedText(capText(w.value), true) : w.mark;
    })
    .join("");
}

const many = (n: number, one: string, more: string): string =>
  n === 1 ? `1 ${one}` : `${String(n)} ${more}`;

export const PAGE_COPY = {
  memory: "Memory",
  memoryFor: "Memory for ",
  allProjects: "Memory for all projects",
  userLead:
    "What svapna remembers in every project. A new task starts with the top level, and the agent can open the rest.",
  projectLead:
    "What svapna remembers in this project. A new task starts with the top level, and the agent can open the rest.",
  back: "Back",
  chatless: "Projects with no chats",
  noFolder: "A project svapna has no folder for",
  moreProjects: (n: number) =>
    `And ${many(n, "more project", "more projects")}.`,
  noFolderHeading: "Memory for a project with no folder",
};

export const LOAD_COPY = {
  loading: "Loading memory…",
  starting: "svapna's memory is starting…",
  notNow: "svapna couldn't read memory just now.",
  moving: "Memory is changing too fast to show.",
  again: "Try again",
  gone: "This memory isn't there any more.",
  seeDeleted: "See it in deleted memories",
  emptyProject: "No memories in this project yet.",
  emptyUser: "No memories for all projects yet.",
  unknownProject: "svapna doesn't know this project any more.",
  lost: "The connection dropped while saving, so svapna can't tell if it worked. Look at the list before you do it again.",
};

export const SIGN_COPY = {
  held: "needs you",
  unavailable: "not working",
  pageHeld:
    "Memory was changed outside svapna. svapna isn't using the change, and nothing can be saved until you decide.",
  seeChange: "See the change",
  pageUnavailable:
    "svapna's memory isn't working, so it can't be shown or changed.",
  seeWhy: "See why",
  chatHeld:
    "Memory was changed outside svapna. Tasks don't use the change until you accept it.",
  chatUnavailable: "svapna's memory isn't working. Tasks run without it.",
  open: "Open Memory",
  taskHeld:
    "Memory had been changed outside svapna, so this task didn't use the change.",
  taskUnavailable:
    "svapna's memory wasn't working, so this task ran without it.",
};

export const HELPED_COPY = {
  says: "The agent says these memories helped: ",
  more: (n: number) => `and ${String(n)} more`,
  noTitle: "a memory",
  inert: "svapna's memory isn't working, so this can't be opened.",
};

export const KIND_LABEL: Record<MemoryKind, string> = {
  index: "Heading",
  userPreference: "Preference",
  projectConvention: "Convention",
  projectPointer: "Pointer",
  behavior: "How you work",
  aiFailure: "Lesson learned",
};

export const LIST_COPY = {
  allProjects: "All projects",
  pinned: "Pinned",
  protected: "Protected",
  stale: "Out of date",
  shared: "Shared",
  above: "Already shown above",
  filter: "Filter by title",
  count: (n: number) => many(n, "memory", "memories"),
  noMatch: (text: string): Words => ["No title has ", { title: text }, "."],
  checking: "Checking code references…",
  notChecked: "Some code references couldn't be checked.",
  checked: (stale: number) =>
    stale === 0
      ? "Code references checked."
      : `Code references checked. ${String(stale)} out of date.`,
  checkAgain: "Check again",
  deleted: "Deleted memories",
  use: (tasks: number) =>
    `Use in the last ${many(tasks, "finished task", "finished tasks")}.`,
  used: (opened: number, declared: number) =>
    `opened ${String(opened)}, declared ${String(declared)}`,
  inAll: (tasks: number) =>
    ` in the last ${many(tasks, "task", "tasks")} in all projects`,
};

export const NODE_COPY = {
  summary: "Summary",
  openWhen: "When to open it",
  text: "Text",
  links: "Links",
  codeRefs: "Code references",
  use: "Use",
  used: (tasks: number, n: Omit<MemoryCount, "id">) =>
    `In the last ${many(tasks, "finished task", "finished tasks")}: shown at the start in ${String(n.shown)}, listed in ${String(n.listed)}, opened in ${String(n.opened)}, declared in ${String(n.declared)}.`,
  usedAll: "Counted in all projects.",
  evidence: "Evidence",
  history: "History",
  details: "Details",
  formatted: "Formatted",
  asWritten: "As written",
  outside: "Not written by svapna, so it's shown as written.",
  outsideShort: "Not written by svapna.",
  hides: "Formatting would hide part of this text, so it's shown as written.",
  noText: "No text.",
  leadsTo: "Leads to",
  conflicts: "May conflict with",
  linkedFrom: "Linked from",
  topLevel: "Top level",
  none: "None.",
  file: "File",
  name: "Name in the file",
  branch: "Branch",
  commit: "Commit",
  more: (n: number) => `And ${String(n)} more.`,
  versionBefore: "This is how the memory was on ",
  versionAfter: ".",
  linkGone: "A memory that isn't there any more",
  historyCut: "Older versions aren't listed.",
  leadsHere: "leads here",
  mayConflict: "may conflict",
};

export const DETAIL_COPY = {
  id: "Id",
  where: "Where",
  kind: "Kind",
  writtenBy: "Written by",
  model: "Model",
  dreamVersion: "Dream version",
  created: "Created",
  changed: "Changed",
  protected: "Protected",
  isProtected:
    "You wrote or changed this memory's text. svapna marks it so that its own later rewriting leaves it alone.",
  notProtected: "Not protected",
  you: "You",
  svapna: "svapna",
  allProjects: "All projects",
  thisProject: "This project",
};

export const REF_COPY = {
  checking: "Checking…",
  foundOn: (branch: string): Words => ["Found on ", { value: branch }, "."],
  foundAtCommit: ["Found at its commit."] as Words,
  fileGoneOn: (branch: string): Words => [
    "Out of date: this file isn't on ",
    { value: branch },
    " any more.",
  ],
  fileGone: ["Out of date: this file isn't there any more."] as Words,
  nameGoneOn: (name: string, branch: string): Words => [
    "Out of date: ",
    { value: name },
    " isn't in this file on ",
    { value: branch },
    " any more.",
  ],
  nameGone: (name: string): Words => [
    "Out of date: ",
    { value: name },
    " isn't in this file.",
  ],
  commitGone: [
    "The commit it was recorded at isn't in this checkout.",
  ] as Words,
};

// ND-22, ND-23: how the lines that say a reference is out of date start.
export const OUT_OF_DATE: ReadonlySet<unknown> = new Set(
  [
    REF_COPY.fileGoneOn(""),
    REF_COPY.fileGone,
    REF_COPY.nameGoneOn("", ""),
    REF_COPY.nameGone(""),
  ].map(([start]) => start),
);

const NO_CHECKOUT =
  "Not checked: svapna doesn't know where this project's folder is now.";
const NO_GIT = "Not checked: git is missing or too old.";

const CAUSE_COPY: Partial<Record<MemoryUncheckedCause, string>> = {
  noCheckout: NO_CHECKOUT,
  mismatched: NO_CHECKOUT,
  notGit: "Not checked: the project's folder isn't a git repository.",
  gitMissing: NO_GIT,
  gitTooOld: NO_GIT,
  partialClone: "Not checked: the file isn't downloaded in this checkout.",
  noDefaultBranch:
    "Not checked: its branch is gone, and svapna found no main branch.",
  invalid: "Can't be checked: the reference doesn't point to anything here.",
};

export const NOT_CHECKED = "Not checked this time.";

export function causeCopy(cause: MemoryUncheckedCause | null): string {
  return (cause === null ? undefined : CAUSE_COPY[cause]) ?? NOT_CHECKED;
}

// ND-25 to ND-30: the lines that say a reference wasn't checked.
export const UNCHECKED: ReadonlySet<unknown> = new Set([
  NOT_CHECKED,
  ...Object.entries(CAUSE_COPY).flatMap(([cause, text]) =>
    cause === "invalid" ? [] : [text],
  ),
]);

export const HISTORY_COPY = {
  outside: "Changed outside svapna",
  outsideRemoved: "Removed outside svapna",
  added: "You added it",
  addedUnder: "You added or grouped memories under it",
  edited: "You edited it",
  pinned: "You pinned or unpinned it",
  relinked: "You changed its links",
  deleted: "You deleted it",
  deletedOther: "Its links changed when you deleted another memory",
  restored: "You restored it",
  restoredUnder: "You restored a memory under it",
  svapna: "Changed by svapna",
  unreadable: "This version can't be read.",
  other: "You changed it",
};

export const EVIDENCE_COPY = {
  date: "Date",
  source: "Source",
  project: "Project",
  snippet: "Snippet",
  hash: "Fingerprint",
  otherSource: "Other",
};

const SOURCE_LABEL: Record<MemorySource, string> = {
  userTyped: "You typed it",
  userPasted: "You pasted it",
  repo: "From the project's files",
  toolOutput: "From a tool's output",
  userReply: "Your reply to svapna",
  harnessFact: "svapna saw it happen",
};

export function sourceCopy(source: string): string {
  return Object.hasOwn(SOURCE_LABEL, source)
    ? SOURCE_LABEL[source as MemorySource]
    : EVIDENCE_COPY.otherSource;
}

export const DELETED_COPY = {
  title: "Deleted memories",
  empty: "No deleted memories.",
  cut: "Older ones aren't listed.",
  lead: "svapna doesn't use these. Their text stays in the memory history on this PC, so you can restore them.",
  deleted: (date: string) => `Deleted ${date}`,
};

export const CHANGE_LABEL: Record<MemoryFileChange, string> = {
  added: "Added",
  removed: "Removed",
  changed: "Changed",
};

export const FILE_LABEL: Record<MemoryFileKind, string> = {
  memory: "memory",
  root: "top level",
  deletedEntry: "deleted entry",
  bench: "set-aside memory: svapna won't use it or show it.",
};

export const OUTSIDE_COPY = {
  title: "Memory was changed outside svapna",
  notOurs:
    "Something other than svapna changed the memory on this PC. svapna did not write the text below.",
  until:
    "Until you decide, tasks use memory as it was before, and nothing can be saved.",
  untilNoLast:
    "svapna has no earlier memory to go back to. Until you decide, tasks run without memory.",
  unexpected: "Files that don't belong in memory. svapna didn't read them.",
  moreChanges: (n: number) => `And ${many(n, "more change", "more changes")}.`,
  moreFiles: (n: number) => `And ${many(n, "more file", "more files")}.`,
  showMore: "Show more",
  showMoreOfChange: "Show more of this change",
  reading: "Reading the change…",
  notInTime: (canRevert: boolean) =>
    canRevert
      ? "svapna couldn't read the change in time. You can try again, or undo it."
      : "svapna couldn't read the change in time. You can try again.",
  capped:
    "This change is too large to show in full, so svapna can't accept it.",
  absent: "svapna's memory no longer points to any version.",
  foreign: "svapna's memory points to something svapna can't read.",
  passed:
    "svapna's checks found no problem in how this change is written. They don't judge what it says. Read it before you accept it.",
  problems: "svapna can't accept this change:",
  checkFailed:
    "svapna couldn't finish checking this change. It checks again when you accept.",
  checkAgain: "Check this change again",
  checking: "Checking the change…",
  accept: "Accept the change",
  undo: "Undo the change",
  aboveUndo:
    "Undo puts memory back as it was before. svapna keeps the undone version on this PC, but this page can't bring it back.",
  moved: "Memory changed again. This is the change as it is now.",
  accepted: "Change accepted.",
  undone: "Change undone.",
  ended: "The change is gone.",
  cut: "Cut here: the change is longer than svapna shows.",
  binary: "This isn't text, so svapna can't show it.",
  lineEndings: "Only the line endings changed.",
  hasUnexpected:
    "It has files that don't belong in memory, so svapna can't accept it.",
  undoTitle: "Undo this change?",
  undoText:
    "Memory goes back to how it was before the change. svapna keeps the undone version on this PC, but this page can't bring it back.",
  cancel: "Cancel",
  cantAccept: "svapna can't accept this change.",
  accepting: "Accepting…",
  undoing: "Undoing…",
  pathCut: "This path is longer than svapna shows.",
  toEnd: "Go to the end of the change",
  notAllListed:
    "svapna can't accept this change until all of it is listed. Show more, above, lists the rest.",
};

export const BROKEN_COPY = {
  title: "svapna's memory isn't working",
  chats: "Chats and tasks still work, without memory.",
  checkAgain: "Check again",
  startFresh: "Start memory fresh",
  openLog: "Open the log",
  checking: "Checking…",
  still: "It still isn't working.",
  works: "svapna's memory is working again.",
  freshTitle: "Start memory fresh?",
  freshText: (folder: string | null): Words => [
    "All memory, for every project, is set aside, and svapna starts with an empty one. The old files move to a new folder in ",
    folder === null ? "svapna's data folder" : { value: folder },
    ", with a name that starts with memory.broken-. svapna doesn't delete them, and can't load them again. If they hold a password or key, it stays in that folder.",
  ],
  cancel: "Cancel",
  fresh: "Start fresh",
  freshFailed:
    "svapna couldn't move the old memory aside. Another program may have it open. Try again.",
  starting: "Starting fresh…",
};

const REASON_COPY: Record<MemoryReasonKind, string> = {
  gitMissing:
    "svapna's memory needs git, and git isn't installed. Install it, then check again.",
  gitTooOld: "svapna's memory needs a newer git. Update it, then check again.",
  guardFailed:
    "svapna found something in its memory folder that it didn't put there, so it stopped using memory.",
  repoMissing: "The memory folder is missing from svapna's data folder.",
  newerFormat:
    "This memory was written by a newer version of svapna. Update svapna, then check again.",
  corruptObject: "Part of the memory is damaged, so svapna stopped using it.",
  readerFailed: "svapna couldn't read its memory.",
  startCheckFailed:
    "svapna checked its memory and found problems, so it isn't using it:",
  ioFailed:
    "svapna couldn't use its memory folder. Another program may have it open, or the disk may be full.",
};

const NO_LOG: ReadonlySet<string> = new Set([
  "gitMissing",
  "gitTooOld",
  "repoMissing",
  "newerFormat",
  "startCheckFailed",
]);

const FOUND_COPY: Record<MemoryGuardFound, { first?: string; what: string }> = {
  extra: {
    what: "svapna didn't put this here. Don't open it. Move it out of the memory folder, then check again.",
  },
  link: {
    what: "This is a link, not a real file or folder, and svapna doesn't follow links in its memory folder. If you put it there, put the real file or folder back in its place. Otherwise delete the link, which leaves what it points to alone. Then check again.",
  },
  shared: {
    first:
      "A file in svapna's memory folder is shared with another place on the same disk, so svapna stopped using memory.",
    what: "Don't delete this file: it is most likely part of svapna's memory. A second copy of the memory folder on this disk shares it. Copying the folder with git clone or some backup tools does that. Delete that copy, or move it to another disk, then check again.",
  },
};

// M4 ST1 cuts a path at 1,024 bytes on a character boundary, so a cut one is longer than this.
const LONG_PATH_BYTES = 1020;

// UN1: what a file svapna can name is, and what to do about it; null when svapna named none.
export function foundCopy(reason: MemoryReason | null): {
  first: string;
  path: string;
  long: boolean;
  what: string | null;
} | null {
  if (
    reason?.kind !== "guardFailed" ||
    reason.found == null ||
    reason.path == null
  ) {
    return null;
  }
  const copy = Object.hasOwn(FOUND_COPY, reason.found)
    ? FOUND_COPY[reason.found]
    : null;
  return {
    first: copy?.first ?? REASON_COPY.guardFailed,
    path: reason.path,
    long:
      reason.pathCut === true &&
      new TextEncoder().encode(reason.path).length > LONG_PATH_BYTES,
    what: copy?.what ?? null,
  };
}

// UN1: one line per reason, and whether the log button goes with it.
export function reasonCopy(kind: string | null): {
  text: string;
  log: boolean;
} {
  return {
    text:
      kind !== null && Object.hasOwn(REASON_COPY, kind)
        ? REASON_COPY[kind as MemoryReasonKind]
        : "svapna can't use its memory right now.",
    log: kind === null || !NO_LOG.has(kind),
  };
}

export const REFUSED_COPY = {
  moreProblems: (n: number) =>
    `And ${many(n, "more problem", "more problems")}.`,
  problemCount: (n: number) => many(n, "problem", "problems"),
  failed: "Something went wrong in svapna's memory. Try again.",
  busy: "svapna's memory is busy, so nothing was saved. Try again in a moment.",
  unreadable: (path: string | null): Words =>
    path === null
      ? ["svapna couldn't read this change, so svapna can't accept it."]
      : [
          "svapna couldn't read this part of the change, so svapna can't accept it: ",
          { value: path },
        ],
  newer: (path: string): Words => [
    "This part was written by a newer version of svapna: ",
    { value: path },
  ],
  noSecrets:
    "svapna couldn't check the text for your keys, so the change wasn't accepted. Try again.",
};

const FIELD_LABEL: Record<string, string> = {
  title: "Title",
  summary: NODE_COPY.summary,
  openWhen: NODE_COPY.openWhen,
  body: NODE_COPY.text,
  links: NODE_COPY.links,
  codeRefs: NODE_COPY.codeRefs,
  path: NODE_COPY.file,
  symbol: NODE_COPY.name,
  branch: NODE_COPY.branch,
  commit: NODE_COPY.commit,
  pinned: LIST_COPY.pinned,
  kind: DETAIL_COPY.kind,
  scope: DETAIL_COPY.where,
  evidence: NODE_COPY.evidence,
  snippet: EVIDENCE_COPY.snippet,
  project: EVIDENCE_COPY.project,
  model: DETAIL_COPY.model,
  dreamLogic: DETAIL_COPY.dreamVersion,
};

// PB1: the field's label, when it has one.
export function problemLabel(p: MemoryProblem): string | null {
  if (p.code === "codeRefNotFound") {
    return NODE_COPY.codeRefs;
  }
  const field = p.field ?? "";
  return Object.hasOwn(FIELD_LABEL, field)
    ? (FIELD_LABEL[field] ?? null)
    : null;
}

// PB1: what a problem is about: the title when there is one, the top level for a root, else the path.
export function problemAbout(
  p: MemoryProblem,
): { title: string } | { root: true } | { path: string } {
  if (typeof p.title === "string") {
    return { title: p.title };
  }
  return p.id === "root" ? { root: true } : { path: p.path };
}

// PB1: the subject of a problem's sentence; "This memory" is only the one the form or the card's line is about.
function where(p: MemoryProblem, own: boolean): Word {
  if (p.id === "root") {
    return "The top level";
  }
  if (own && typeof p.id === "string") {
    return "This memory";
  }
  return !own && typeof p.title === "string"
    ? { title: p.title }
    : { value: p.path };
}

const LINK_GONE = " links to a memory that isn't there.";
const BAD_LINK = " has a link that isn't allowed or is there twice.";
const BY_HAND =
  ": svapna's record of this memory was removed or changed by hand.";
const DETAILS = " has details svapna doesn't allow.";
const NOT_MEMORY = " can't be read as a memory.";
const NO_ROOT = "The top level is missing.";
const SECRET =
  " Memory never stores those. Take it out. A version saved earlier still holds it.";

function sizes(p: MemoryProblem): string {
  return `${String(p.actual ?? "?")}, and the limit is ${String(p.limit ?? "?")}.`;
}

function refCopy(p: MemoryProblem, card: boolean): string {
  switch (p.result) {
    case "commitMissing":
      return "That commit isn't in this project's folder.";
    case "pathMissing":
      return "That file isn't in the project at that commit.";
    case "symbolMissing":
      return "That name isn't in the file at that commit.";
    case "symbolOnFolder":
      return "A folder can't have a name in it. Leave the name out.";
    default:
      return card
        ? "svapna couldn't check this reference, so the change can't be accepted. Check this change again later."
        : "svapna couldn't check this reference, so it can't be saved. Remove it, or try again later.";
  }
}

// SE1, SE4: the checker names a private key and a key svapna holds in these two words.
function secretCopy(name: string | null): Words {
  if (name === "private key") {
    return [`This holds a private key.${SECRET}`];
  }
  if (name === null || name === "svapna key") {
    return [`This holds a key saved in svapna.${SECRET}`];
  }
  return ["This holds the value of ", { value: name }, `.${SECRET}`];
}

const LINE: Partial<
  Record<
    MemoryProblemCode,
    (p: MemoryProblem, who: Word, card: boolean) => Words
  >
> = {
  empty: () => ["This can't be blank."],
  tooLong: (p) => [`Too long: ${sizes(p)}`],
  tooMany: (p, who) => [who, ` has too many items: ${sizes(p)}`],
  badCharacter: (p) => [
    "This has a hidden or control character memory doesn't store: ",
    { mark: escapeCode(p.codePoint ?? 0) },
    ". Remove it.",
  ],
  duplicateTitle: (p) =>
    typeof p.title === "string"
      ? [
          "Another memory here already has this title: ",
          { title: p.title },
          ".",
        ]
      : ["More than one memory here has this title: ", { value: p.path }],
  rootTooLarge: () => [
    "The top level is full. Group some memories under a heading, move them lower, or shorten their titles and hints.",
  ],
  openOutputTooLarge: (_, who) => [
    who,
    " is too long to open, counting the titles and hints of what it leads to. Shorten it or link fewer memories.",
  ],
  orphan: (p) =>
    typeof p.title === "string"
      ? [
          "Nothing would lead to ",
          { title: p.title },
          " any more. List it somewhere first.",
        ]
      : ["Nothing would lead to this memory any more: ", { value: p.path }],
  rootMissing: () => [NO_ROOT],
  rootRemoved: () => [NO_ROOT],
  linkTargetMissing: (_, who) => [who, LINK_GONE],
  linkToTombstone: (_, who) => [who, LINK_GONE],
  linkToBench: (_, who) => [who, LINK_GONE],
  linkToOtherProject: (_, who) => [who, " links to another project's memory."],
  userLinksToProject: () => [
    "A memory for all projects can't link to one project's memory.",
  ],
  linkToRoot: (_, who) => [who, BAD_LINK],
  selfLink: (_, who) => [who, BAD_LINK],
  duplicateLink: (_, who) => [who, BAD_LINK],
  rootLinkKind: (_, who) => [who, BAD_LINK],
  codeRefNotFound: (p, _who, card) => [refCopy(p, card)],
  badRefPath: () => [
    'Use a path inside the project, with "/" between folders.',
  ],
  secretRefPath: () => [
    "This file may hold secrets, so memory can't point to it.",
  ],
  badRefCommit: () => ["That isn't a full commit id."],
  badRefBranch: () => ["That isn't a branch name."],
  duplicateRef: () => ["This reference is already here."],
  codeRefOnUserNode: () => ["A memory for all projects can't point to code."],
  secret: (p) => secretCopy(p.name ?? null),
  duplicateId: (_, who) => [who, BY_HAND],
  idVanished: (_, who) => [who, BY_HAND],
  idMoved: (_, who) => [who, BY_HAND],
  tombstoneMismatch: (_, who) => [who, BY_HAND],
  tombstoneChanged: (_, who) => [who, BY_HAND],
  wrongScope: (_, who) => [who, DETAILS],
  foreignEvidence: (_, who) => [who, DETAILS],
  evidenceMissing: (_, who) => [who, DETAILS],
  evidenceKind: (_, who) => [who, DETAILS],
  statedNeedsUser: (_, who) => [who, DETAILS],
  holdsNotAllowed: (_, who) => [who, DETAILS],
  dreamChangedText: (_, who) => [who, BY_HAND],
  dreamTouchedKept: (_, who) => [who, BY_HAND],
  dreamWroteOther: (_, who) => [who, BY_HAND],
  userScopeNeedsUser: (_, who) => [who, DETAILS],
  reservedField: (_, who) => [who, DETAILS],
  notCanonical: (_, who) => [who, NOT_MEMORY],
  invalidPath: (_, who) => [who, NOT_MEMORY],
  tooLarge: (_, who) => [who, NOT_MEMORY],
  unreadable: (_, who) => [who, NOT_MEMORY],
  newerFormat: (_, who) => [who, NOT_MEMORY],
};

// PB2: the words of a problem; a code the app doesn't know never shows its name.
export function problemCopy(
  p: MemoryProblem,
  card: boolean,
  own = true,
): Words {
  const who = where(p, own);
  const line = Object.hasOwn(LINE, p.code) ? LINE[p.code] : undefined;
  return (
    line?.(p, who, card) ?? [
      who,
      " has a problem this version of svapna can't describe.",
    ]
  );
}

// HC6, KB5: a problem as one line, after what it is about and its field.
export function problemLine(p: MemoryProblem, card: boolean): Words {
  const about = problemAbout(p);
  const label = problemLabel(p);
  return [
    "title" in about
      ? { title: about.title }
      : "root" in about
        ? NODE_COPY.topLevel
        : { value: about.path },
    ". ",
    ...(label === null ? [] : [`${label}. `]),
    ...problemCopy(p, card),
  ];
}

// ND6: a time in the window's own zone; one that can't be read shows as it came.
export function timeCopy(at: string): string {
  const t = new Date(at);
  return Number.isNaN(t.getTime())
    ? at
    : t.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

export function dateCopy(at: string): string {
  const t = new Date(at);
  return Number.isNaN(t.getTime())
    ? at
    : t.toLocaleDateString(undefined, { dateStyle: "medium" });
}

// ND8: a day with no time is the same day in every zone.
export function dayCopy(day: string): string {
  const t = new Date(day);
  return Number.isNaN(t.getTime())
    ? day
    : t.toLocaleDateString(undefined, { dateStyle: "medium", timeZone: "UTC" });
}
