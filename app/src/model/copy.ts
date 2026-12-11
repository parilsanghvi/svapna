// What the window says (P1.6 S3, S8, S11, S12, C6, C28; P2.6 P2, P5, P8).
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatMode } from "../generated/ChatMode";
import type { CopySkipReason } from "../generated/CopySkipReason";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PermissionReason } from "../generated/PermissionReason";
import type { ReadOnlyReason } from "../generated/ReadOnlyReason";
import type { RetryingReason } from "../generated/RetryingReason";
import type { TaskClosedAs } from "../generated/TaskClosedAs";
import type { TaskClosedBy } from "../generated/TaskClosedBy";
import type { TaskFlag } from "../generated/TaskFlag";
import { isRelayError, reasonOf } from "../relay/types";

export function connectErrorCopy(kind: string): string {
  switch (kind) {
    case "olderDaemonBusyIncompatible":
      return "An older svapna daemon is still working and can't talk to this app. Let its answers finish, or quit it.";
    case "newerDaemonIncompatible":
      return "A newer svapna daemon is running. Update the app.";
    case "incompatibleDaemon":
    case "versionMismatchAfterReplace":
      return "The running svapna daemon doesn't match this app.";
    case "replaceNeeded":
      return "An older svapna daemon is running. Try again to replace it.";
    case "replaceTimedOut":
      return "The old svapna daemon didn't stop in time.";
    case "daemonBinaryMissing":
      return "svapna's daemon program wasn't found next to the app.";
    case "spawnFailed":
      return "svapna's daemon couldn't be started.";
    case "connectTimedOut":
      return "svapna's daemon didn't answer in time.";
    case "handshakeRejected":
    case "tokenUnreadable":
      return "The app couldn't prove itself to svapna's daemon.";
    case "handshakeTimedOut":
      return "svapna's daemon didn't finish connecting in time.";
    case "pipeOwnerRefused":
      return "svapna's daemon connection belongs to another Windows user, so the app refused it.";
    case "home":
      return "svapna's data folder couldn't be found.";
    case "callerRefused":
      return "svapna can't connect from here. It doesn't accept connections from its own agent commands, and this window was started by one, or from a process svapna couldn't check. Open svapna from the Start menu or a normal terminal.";
    default:
      return "The app couldn't connect to svapna's daemon.";
  }
}

function relayErrorCopy(tag: string): string {
  switch (tag) {
    case "disconnected":
      return "svapna's daemon isn't connected. Try again once it reconnects.";
    case "unavailable":
      return "That isn't available right now.";
    case "invalidParams":
    case "invalidResult":
      return "The app and svapna's daemon didn't understand each other. Try again.";
    case "refused":
      return "Only web links can be opened.";
    case "openFailed":
      return "That couldn't be opened.";
    default:
      return connectErrorCopy(tag);
  }
}

export function requestErrorCopy(e: unknown): string {
  if (!isRelayError(e)) {
    return "Something went wrong.";
  }
  if (e.code === -32601) {
    return "The app isn't allowed to do that.";
  }
  const tag = (e.data as { relay?: unknown } | undefined)?.relay;
  if (typeof tag === "string") {
    return relayErrorCopy(tag);
  }
  if (e.code === -32010) {
    const data = e.data as { file?: unknown; reason?: unknown } | undefined;
    const file = typeof data?.file === "string" ? data.file : "a file";
    if (data?.reason === "newerFormat") {
      return `svapna can't read ${file}: it was written by a newer version.`;
    }
    if (data?.reason === "locked") {
      return `svapna can't open ${file}: another program has it locked.`;
    }
    return `svapna can't read ${file}: it looks damaged.`;
  }
  switch (reasonOf(e)) {
    case "folderNotFound":
      return "That folder doesn't exist any more.";
    case "notAFolder":
      return "That's a file, not a folder. Pick a folder.";
    case "unknownAsk":
      return "That question expired. Pick the folder again.";
    case "invalidChoice":
      return "That choice isn't available any more. Pick the folder again.";
    case "unknownChat":
      return "That chat no longer exists.";
    case "invalidMessage":
      return "That message can't be sent.";
    case "shuttingDown":
      return "svapna's daemon is shutting down.";
    case "notResumable":
      return "There is nothing to resume.";
    case "notRunning":
      return "Nothing is running.";
    case "notOffered":
      return "That choice isn't offered for this.";
    default:
      return e.message;
  }
}

export function retryCopy(reason: RetryingReason, seconds: number): string {
  if (seconds <= 0) {
    return "Retrying now…";
  }
  const s = String(seconds);
  switch (reason) {
    case "rateLimited":
      return `Gemini is busy, retrying in ${s} s`;
    case "quotaUnclear":
      return `Gemini is limiting requests, retrying in ${s} s`;
    case "transient":
      return `Gemini had a temporary problem, retrying in ${s} s`;
  }
}

export function retryDoneCopy(reason: RetryingReason): string {
  switch (reason) {
    case "rateLimited":
      return "Gemini was busy; svapna retried";
    case "quotaUnclear":
      return "Gemini was limiting requests; svapna retried";
    case "transient":
      return "Gemini had a temporary problem; svapna retried";
  }
}

// 950, 1.2k, 3.4M (C28).
export function compact(n: number): string {
  if (n < 1000) {
    return String(n);
  }
  const [value, unit] = n < 1_000_000 ? [n / 1000, "k"] : [n / 1_000_000, "M"];
  const text =
    value >= 100 ? value.toFixed(0) : value.toFixed(1).replace(/\.0$/, "");
  return `${text}${unit}`;
}

// The ask reasons a card explains, highest priority first (P2.6 P2).
const REASON_ORDER: PermissionReason[] = [
  "alwaysAsk",
  "userAsk",
  "scriptChanged",
  "secretFile",
  "notFullyParsed",
  "powershell",
  "outsideWorkspace",
  "gitFolder",
  "defaultAsk",
];

type ToolKind = "shell" | "write" | "read" | "other";

export function toolKind(tool: string): ToolKind {
  switch (tool) {
    case "run_shell":
      return "shell";
    case "edit_file":
    case "write_file":
      return "write";
    case "read_file":
    case "list":
    case "search":
      return "read";
    default:
      return "other";
  }
}

const REASON_COPY: Record<
  ToolKind,
  Partial<Record<PermissionReason, string>>
> = {
  shell: {
    alwaysAsk:
      "This command involves svapna's own data folder, so svapna always asks.",
    userAsk: "One of your permission rules says to ask before this command.",
    scriptChanged: "This runs a script the agent changed, so svapna asks.",
    secretFile:
      "This command names a file that may hold secrets, so svapna asks.",
    notFullyParsed: "This command couldn't be fully read, so svapna asks.",
    powershell: "svapna can't fully read PowerShell commands, so it asks.",
    outsideWorkspace:
      "This command uses a path outside the chat's copy of your repo.",
    gitFolder: "This command uses the repo's .git folder.",
    defaultAsk: "svapna asks before running a command no rule allows.",
  },
  write: {
    alwaysAsk:
      "This writes in svapna's own data folder, so svapna always asks.",
    userAsk: "One of your permission rules says to ask before this change.",
    secretFile: "This writes a file that may hold secrets, so svapna asks.",
    outsideWorkspace: "This writes outside the chat's copy of your repo.",
    gitFolder: "This writes in the repo's .git folder.",
    defaultAsk: "svapna asks before changing files.",
  },
  read: {
    alwaysAsk: "This reads svapna's own data folder, so svapna always asks.",
    userAsk: "One of your permission rules says to ask before this read.",
    secretFile: "This reads a file that may hold secrets, so svapna asks.",
    outsideWorkspace: "This reads outside the chat's copy of your repo.",
    gitFolder: "This reads the repo's .git folder.",
    defaultAsk: "svapna asks before reading this.",
  },
  other: {
    defaultAsk: "svapna asks before this action.",
  },
};

// The highest-priority known reason's line; anything else shows defaultAsk's line for the tool.
export function reasonCopy(tool: string, reasons: PermissionReason[]): string {
  const copy = REASON_COPY[toolKind(tool)];
  const fallback = copy.defaultAsk ?? "svapna asks before this action.";
  const top = REASON_ORDER.find((r) => reasons.includes(r));
  return top === undefined ? fallback : (copy[top] ?? fallback);
}

export const LIVE_COPY = {
  working: "Working…",
  escToStop: "Esc to stop",
  seconds: (n: number) => `${String(n)} s`,
  finished: "Finished.",
  resuming: "Resuming…",
};

const TOOL_VERB: Record<string, string> = {
  read_file: "Reading a file…",
  list: "Listing a folder…",
  search: "Searching…",
  edit_file: "Editing a file…",
  write_file: "Writing a file…",
  run_shell: "Running a command…",
  finish_task: "Finishing the task…",
};

// U6: a pending tool line names the tool by a verb, never by its raw name.
export function pendingToolLabel(name: string): string {
  return TOOL_VERB[name] ?? "Using a tool…";
}

export const CARD_COPY = {
  agentSays: "The agent says:",
  rule: "Always allow adds this rule:",
  cantShow: "svapna can't show this change, so you can only deny it.",
  lines: (n: number) => (n === 1 ? "1 line" : `${String(n)} lines`),
  allowOnce: "Allow once",
  allowForTask: "Allow for this task",
  alwaysAllow: "Always allow",
  deny: "Deny",
  yes: "Yes",
  no: "No",
  undo: "Undo",
  initQuestion:
    "This folder isn't a git repository. svapna works on a private copy of your repo, which needs git. Initialise git here?",
  initWhere: ["A ", ".git", " folder will be created in ", "."] as const,
  waiting: "waiting for your answer",
  badge: "waiting on you",
  ruleRemoved: "Rule removed",
  ruleGone: "That rule was already removed.",
};

export function foldCopy(
  offer: "permission" | "init",
  status:
    | { state: "answered"; answer: PermissionAnswer; ruleId: string | null }
    | { state: "cancelled" },
): string {
  if (status.state === "cancelled") {
    return "Not answered (stopped)";
  }
  if (offer === "init") {
    return status.answer === "deny"
      ? "Kept read-only"
      : "You chose to initialise git";
  }
  switch (status.answer) {
    case "allowOnce":
      return "Allowed once";
    case "allowForTask":
      return "Allowed for this task";
    case "alwaysAllow":
      return status.ruleId === null
        ? "Allowed once (the rule couldn't be saved)"
        : "Always allowed:";
    case "deny":
      return "Denied";
  }
}

// TF3: a tool group's line, each part only when its count isn't zero.
export const TOOL_GROUP_COPY = {
  read: (n: number) => (n === 1 ? "Read 1 file" : `Read ${String(n)} files`),
  listed: (n: number) =>
    n === 1 ? "Listed 1 folder" : `Listed ${String(n)} folders`,
  searched: (n: number) =>
    n === 1 ? "Searched once" : `Searched ${String(n)} times`,
  wrote: (n: number) => (n === 1 ? "Wrote 1 file" : `Wrote ${String(n)} files`),
  edited: (n: number) =>
    n === 1 ? "Edited 1 file" : `Edited ${String(n)} files`,
  ran: (n: number) => (n === 1 ? "Ran 1 command" : `Ran ${String(n)} commands`),
  other: (n: number) => `${String(n)} other`,
  failed: (n: number) => `${String(n)} failed`,
  rulesAdded: (n: number) =>
    n === 1 ? "1 rule added" : `${String(n)} rules added`,
  kindsJoin: ", ",
  partsJoin: " · ",
};

export const MODE_LABEL: Record<ChatMode, string> = {
  ask: "Ask",
  acceptEdits: "Accept edits",
  auto: "Auto",
};

export function taskTitle(by: TaskClosedBy, closedAs: TaskClosedAs): string {
  if (closedAs === "abandoned") {
    return "Closed as abandoned";
  }
  return by === "user" ? "Marked done" : "Task finished";
}

export function filesCopy(n: number): string {
  return `${String(n)} ${n === 1 ? "file" : "files"} changed`;
}

const FLAG_COPY: Partial<Record<string, string>> = {
  agentCommitsFolded: "svapna folded commits the agent made into this one",
  branchSwitched: "the agent had switched branches in the private copy",
  historyRewritten: "the agent had rewritten the private copy's history",
  configRestored: "svapna put back git settings the agent changed",
  gitDirCheckFailed: "svapna's check of the private copy's git folder failed",
  nestedRepoSkipped: "svapna left out a nested repository",
  linkSkipped: "svapna left out a link",
};

// Q6: each flag in plain words; an unknown flag gets a general phrase, never its raw name.
export function flagsCopy(flags: TaskFlag[]): string {
  return flags
    .map(
      (f) =>
        FLAG_COPY[f] ?? "svapna noticed something unusual in the private copy",
    )
    .join("; ");
}

export const TASK_COPY = {
  noChecks: "No checks ran",
  markDone: "Mark done",
  close: "Close task",
  discard: "Discard",
  cancel: "Cancel",
  confirmDiscard:
    "Discard this task's changes? Files go back to how they were when the task started, and files it created are deleted.",
  discarded: (n: number) =>
    `Changes discarded (${String(n)} ${n === 1 ? "file" : "files"})`,
};

// P2.8 A1, H2: the divider's line for where a finished task's changes are.
export const BRING_BACK_COPY = {
  brought: (folder: string, branch: string | null) =>
    branch === null
      ? `In ${folder} as uncommitted changes (no branch checked out)`
      : `In ${folder} as uncommitted changes on ${branch}`,
  stillCant: "Still can't bring these changes back.",
  held: (folder: string, reason: string) =>
    `Couldn't bring this task's changes into ${folder}: ${reason}. They're safe in the private copy.`,
  notBrought: "Not brought back",
  bringBackNow: "Bring back now",
  savedTo: (path: string) =>
    `Files svapna found changed were saved to ${path} before it put the folder back.`,
  manual:
    "You can also bring them back yourself with the commands in the workspace details.",
};

const HELD_REASON_COPY: Record<BringBackHeldReason, string> = {
  changedSince: "these files changed since svapna last saw them",
  addedExists:
    "this task created these files, but files with the same names are already in the folder, and svapna won't overwrite them",
  link: "these paths go through a link or junction",
  unsupportedChange:
    "the change holds a link, a submodule, a case-only rename or a filter setting, which svapna can't write as plain edits",
  riskyPath:
    "the change touches files tools may run, so it waits for you to bring it back",
  checkoutNotReady: "the folder isn't ready",
  applyFailed:
    "the changes didn't apply cleanly, so svapna put every file back as it was",
  interrupted:
    "svapna was stopped while writing them, so it put every file back as it was",
  earlierNotBroughtBack: "an earlier task's changes aren't brought back yet",
};

const MANUAL_HIDDEN: ReadonlySet<BringBackHeldReason> = new Set([
  "changedSince",
  "unsupportedChange",
  "applyFailed",
]);

// P2.8 R2.4: the manual sentence gives way to the line for these reasons.
export function manualHidden(reason: BringBackHeldReason): boolean {
  return MANUAL_HIDDEN.has(reason);
}

// P2.8 R2.3: what to do after a refused click.
export function refusedCopy(
  reason: BringBackHeldReason,
  folder: string,
  heldBefore: boolean,
): string {
  const what = REFUSED_WHAT[reason](folder);
  return heldBefore ? `${BRING_BACK_COPY.stillCant} ${what}` : what;
}

const TRY_AGAIN =
  "Try again. If it fails again, use the commands in the workspace details.";

const REFUSED_WHAT: Record<BringBackHeldReason, (folder: string) => string> = {
  addedExists: (folder) =>
    `Move or rename the files listed above in ${folder}, then press Bring back now again.`,
  changedSince: () =>
    "svapna won't overwrite the files listed above, because they changed since it last saw them. Keep your version and use the commands in the workspace details, or put those files back as they were and press Bring back now again.",
  link: () =>
    "Replace the link or junction with a plain folder, then press Bring back now again.",
  unsupportedChange: () =>
    "Trying again won't help. Use the commands in the workspace details.",
  checkoutNotReady: () =>
    "Fix what's named above (for example finish or abort the merge), then press Bring back now again.",
  applyFailed: () => TRY_AGAIN,
  riskyPath: () => TRY_AGAIN,
  interrupted: () => TRY_AGAIN,
  earlierNotBroughtBack: () => TRY_AGAIN,
};

export function heldReasonCopy(
  reason: BringBackHeldReason,
  detail: string | null,
): string {
  const text = HELD_REASON_COPY[reason];
  return reason === "checkoutNotReady" && detail !== null
    ? `${text}: ${detail}`
    : text;
}

export function bringBackErrorCopy(e: unknown): string {
  switch (reasonOf(e)) {
    case "chatBusy":
      return "svapna is busy with this chat. Stop the answer first, then try again.";
    case "noTaskToBringBack":
      return "Every finished task is already brought back.";
    case "readOnly":
      return "This chat can only read, so there is nothing to bring back.";
    default:
      return requestErrorCopy(e);
  }
}

export function taskErrorCopy(e: unknown): string {
  switch (reasonOf(e)) {
    case "chatBusy":
      return "svapna is busy with this chat. Stop the answer first, then try again.";
    case "noOpenTask":
      return "There is no open task.";
    case "workspaceBusy":
      return "The workspace is still being prepared. Try again when it's ready.";
    case "commitFailed":
      return isRelayError(e) ? e.message : "The task's commit failed.";
    case "discardFailed":
      return "svapna couldn't discard the changes, so the task is still open.";
    case "readOnly":
      return "This chat can only read, so there is nothing to discard.";
    default:
      return requestErrorCopy(e);
  }
}

const FIXABLE_SUFFIX = " svapna checks again when you send your next message.";

const READ_ONLY_COPY: Record<ReadOnlyReason, [string, boolean]> = {
  notGit: [
    "This folder isn't a git repository. svapna offers to initialise git at the first edit.",
    true,
  ],
  gitMissing: ["git isn't installed. Install git;", true],
  gitRefused: ["git refused this folder.", true],
  gitTooOld: ["The installed git is too old for svapna. Update git;", true],
  midOperation: [
    "Your checkout is in the middle of a merge. Finish or abort it;",
    true,
  ],
  submodules: [
    "svapna can't make a private copy of a repo with submodules.",
    false,
  ],
  filters: [
    "svapna can't make a private copy of a repo that uses Git LFS or other filters.",
    false,
  ],
  shallowOrPartial: [
    "Your checkout is a shallow or partial clone. Fetch its full history;",
    true,
  ],
  insideClones: [
    "This folder is inside one of svapna's private copies. Open the original folder instead.",
    false,
  ],
  safeDirectoryOnly: [
    "svapna can't copy a repo that git trusts only through your safe.directory setting.",
    true,
  ],
  unsupportedRepo: [
    "svapna can't make a private copy of a bare repo or a folder inside a .git folder.",
    false,
  ],
};

export const WORKSPACE_COPY = {
  preparing: "Preparing the workspace…",
  readOnly: "This chat can only read.",
  readOnlyUnknown: "svapna can't make a private copy of this folder.",
  failed: "svapna couldn't make this chat's private copy, so it can only read.",
  damaged:
    "This chat's private copy can't be trusted any more, so it can only read. Start a new chat to keep working.",
  details: "Details",
  hide: "Hide details",
  branch: "Branch",
  path: "Private copy",
  copy: "Copy",
  copied: "Copied",
  skipped: "Not copied in:",
  bringBack: "To bring work back, run these in Git Bash in your checkout.",
  cherryPick: "Fetch the branch and cherry-pick the task commits:",
  patch: "Or apply each task's changes as a plain patch:",
};

// W3: the reason, ending with the re-check sentence when the user can fix it in place (P2.2 N2).
export function readOnlyCopy(
  reason: ReadOnlyReason | null | undefined,
): string {
  const entry =
    reason === null || reason === undefined
      ? undefined
      : READ_ONLY_COPY[reason];
  if (entry === undefined) {
    return WORKSPACE_COPY.readOnlyUnknown;
  }
  const [text, fixable] = entry;
  return fixable ? `${text}${FIXABLE_SUFFIX}` : text;
}

function sizeCopy(bytes: number): string {
  return bytes < 1024 * 1024
    ? `${(bytes / 1024).toFixed(1)} KB`
    : `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

// Q10: copied plus deleted files; bytes in KB or MB with one decimal.
export function reportCopy(
  copied: number,
  deleted: number,
  bytes: number,
): string {
  const n = copied + deleted;
  if (n === 0) {
    return "nothing to copy in";
  }
  return `${String(n)} changed ${n === 1 ? "file" : "files"} copied in, ${sizeCopy(bytes)}`;
}

export const SKIP_COPY: Record<CopySkipReason, string> = {
  secret: "may hold secrets",
  link: "a link",
  hardLink: "a hard link",
  nestedRepo: "a nested repository",
  submodule: "a submodule",
  locked: "locked by another program",
  onlineOnly: "an online-only file",
};

export const SIDEBAR_COPY = {
  newHere: "New chat in this folder",
};

export const DELETE_COPY = {
  menu: "Delete chat",
  title: "Delete chat",
  confirm:
    "Delete this chat? Its messages are removed, and so is its private copy of your repo unless that holds work you haven't brought back.",
  delete: "Delete",
  cancel: "Cancel",
  keptBefore: "Kept the chat's private copy at ",
  keptUnbrought:
    ", because it holds work you haven't brought back. Delete that folder yourself when you're done.",
  keptUnchecked:
    ", because svapna couldn't confirm it holds no work you haven't brought back. Delete that folder yourself when you're done.",
  later:
    "svapna couldn't delete the chat's private copy yet. It finishes deleting it the next time it starts.",
  busy: "This chat is running. Stop it first, then delete it.",
  deleted: "This chat was deleted",
};

export const KEY_COPY = {
  label: "Gemini API key",
  empty: "Paste your key first.",
  getKey: "Get a key",
  getKeyUrl: "https://aistudio.google.com/apikey",
};

export const RULES_COPY = {
  changedBefore: "The permission rules for ",
  changedAfter:
    " were changed outside svapna. Until you acknowledge, svapna asks for everything the new rules would allow.",
  unreadableBefore: "svapna can't read the permission rules in ",
  unreadableAfter: ", so it asks for every action until the file is fixed.",
  added: "Added:",
  removed: "Removed:",
  changed: "Changed:",
  acknowledge: "Acknowledge",
  again:
    "The rules changed again. svapna shows the newer changes when they arrive.",
  hardening:
    "svapna checks commands before they run and asks you when it isn't sure. This lowers risk; it is not a security boundary.",
  inactive: "(inactive until you acknowledge the rules change)",
  someProject: "this project",
};
