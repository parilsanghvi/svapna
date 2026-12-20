// What the window says (P1.6 S3, S8, S11, S12, C6, C28; P2.6 P2, P5, P8).
import type { AutoDegraded } from "../generated/AutoDegraded";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatMode } from "../generated/ChatMode";
import type { CopySkipReason } from "../generated/CopySkipReason";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PermissionReason } from "../generated/PermissionReason";
import type { ReadOnlyReason } from "../generated/ReadOnlyReason";
import type { RetryingReason } from "../generated/RetryingReason";
import type { ScriptView } from "../generated/ScriptView";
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
    case "staleNotice":
      return "This window and svapna's background service are from different versions. Restart svapna, then try again.";
    case "unknownProject":
      return "svapna couldn't find this chat's project, so Auto can't be turned on here.";
    case "noticeNotAcknowledged":
      return "Auto needs the risk notice accepted first.";
    case "autoUnavailable":
      return "Auto isn't available yet.";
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

// The ask reasons a card explains, highest priority first (P2.6 P2, A4 C2).
const REASON_ORDER: PermissionReason[] = [
  "alwaysAsk",
  "unpinnedRun",
  "userAsk",
  "scriptChanged",
  "secretFile",
  "notFullyParsed",
  "powershell",
  "outsideWorkspace",
  "gitFolder",
  "hardLink",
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
  return reasonLines(tool, reasons, [])[0] ?? "";
}

const UNHELD_WHY: Record<string, string> = {
  link: "it's a link",
  multiLink: "it has more than one hard link",
  tooLarge: "it's over 64 MB",
  folder: "it's a folder",
};

// A4 C2: why one script of an unpinnedRun stop asks.
function unpinnedLine(script: ScriptView | undefined): string {
  const unheld = script?.unheld ?? null;
  if (unheld === "missing") {
    return "This runs a file that doesn't exist yet, so svapna can't show it or hold it while it runs. svapna asks.";
  }
  if (unheld !== null) {
    const why = UNHELD_WHY[unheld];
    return why === undefined
      ? "svapna can't hold this file still while it runs, so it could change after you allow it. svapna asks every time."
      : `svapna can't hold this file still while it runs (${why}), so it could change after you allow it. svapna asks every time.`;
  }
  switch (script?.diffAgainst) {
    case "pin":
      return "This script changed since you allowed it, so svapna asks again.";
    case "baseline":
      return "This script changed since the chat's starting copy and you haven't allowed it, so svapna asks.";
    default:
      return "This runs a file that wasn't in the chat's starting copy and that you haven't allowed, so svapna asks.";
  }
}

const HARD_LINK_LINE =
  "This file has another hard link, so a change to it could reach a file outside this chat's private copy. svapna asks.";

// P2.6 P2, A4 C2: the highest-priority reason's line, or for unpinnedRun one line per script in order, equal lines once.
export function reasonLines(
  tool: string,
  reasons: PermissionReason[],
  scripts: ScriptView[],
): string[] {
  const copy = REASON_COPY[toolKind(tool)];
  const fallback = copy.defaultAsk ?? "svapna asks before this action.";
  const top = REASON_ORDER.find((r) => reasons.includes(r));
  if (top === "unpinnedRun") {
    const lines = (scripts.length === 0 ? [undefined] : scripts).map(
      unpinnedLine,
    );
    return [...new Set(lines)];
  }
  if (top === "hardLink") {
    return [HARD_LINK_LINE];
  }
  return [top === undefined ? fallback : (copy[top] ?? fallback)];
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
  rule: "Allow and remember adds this rule:",
  cantShow: "svapna can't show this change, so you can only deny it.",
  lines: (n: number) => (n === 1 ? "1 line" : `${String(n)} lines`),
  allowOnce: "Allow once",
  allowForTask: "Allow for this task",
  alwaysAllow: "Allow and remember",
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
        : "Allowed and remembered:";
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
  blocked: (n: number) => `${String(n)} blocked`,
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

// A4 C2, C3, C3a, C5, L1, L2: the lines Auto adds; labels and classes come from the daemon (X5).
export const AUTO_COPY = {
  noReasons: "svapna couldn't check this action, so it asks.",
  mcpNoEvidence:
    "This calls a tool server that no rule of yours allows, so svapna asks.",
  deniedInTask:
    "You denied this exact action earlier in this task, so svapna asks again.",
  blockedInTask:
    "The judge blocked this exact action earlier in this task, so svapna asks before it runs.",
  askAlways: (label: string) =>
    `${label}: svapna always asks for this in Auto.`,
  judgeAsk: (label: string) => `The judge wants your answer on this: ${label}.`,
  thirdBlock: (n: number) =>
    `The judge has blocked ${String(n)} actions in this task, so svapna asks before going on:`,
  blockedLabel: (label: string) => `Blocked: ${label}`,
  degraded: (title: string) => `Auto is acting as Ask: ${title}`,
  gitLoginOff:
    "Auto keeps your git login off, so a fetch or push you allow here can't sign in.",
  ruleInAuto:
    "In Auto, the judge sees it as evidence; it doesn't skip the judge.",
  evidence: "(evidence in Auto)",
  autoAllowed: (label: string) => `Auto allowed · ${label}`,
  lightStage: "Allowed by the judge's first check.",
  strongStage: "Allowed by the judge's second check.",
  blockedDetail:
    "The judge blocked this. The agent was told why and can try another way.",
  blockedRepeat: "It was already blocked earlier in this task.",
};

const JUDGE_FAILED_CAUSE: Record<string, string> = {
  inputTooLarge: "it's too long for the judge to read",
  requestTooLarge: "the request was too large",
  malformedVerdict: "its answer couldn't be read",
  blocked: "its provider refused the request",
  invalidRequest: "its provider rejected the request",
};

const JUDGE_UNAVAILABLE_CAUSE: Record<string, string> = {
  transient: "its provider didn't answer",
  timeout: "it took too long",
  quotaExhausted: "your quota for the judge model is used up",
  rateLimited: "its per-minute limit was reached",
  authFailed: "its API key was refused",
  modelNotFound: "its model wasn't found",
};

// A4 C2: any other cause drops the parentheses.
export function judgeFailedCopy(cause: string): string {
  const why = JUDGE_FAILED_CAUSE[cause];
  return why === undefined
    ? "The judge couldn't decide this, so svapna asks."
    : `The judge couldn't decide this (${why}), so svapna asks.`;
}

// A4 C3: any other cause drops the parentheses.
export function judgeUnavailableCopy(cause: string): string {
  const why = JUDGE_UNAVAILABLE_CAUSE[cause];
  return why === undefined
    ? "The judge couldn't run, so svapna asks, as it would in Ask mode."
    : `The judge couldn't run (${why}), so svapna asks, as it would in Ask mode.`;
}

// A4 I2's table, in its order; an unknown cause takes the last row.
const DEGRADED_ROWS: [AutoDegraded, string, string][] = [
  [
    "noClone",
    "Auto (asks: no private copy)",
    "This chat has no private copy of your repo, so Auto works as Ask mode does.",
  ],
  [
    "powershellOnly",
    "Auto (asks: no Git Bash)",
    "svapna found only PowerShell on this PC and can't fully read its commands, so Auto works as Ask mode does.",
  ],
  [
    "elevated",
    "Auto (asks: svapna runs as administrator)",
    "svapna is running as administrator, so every command would run elevated without a Windows prompt. Auto works as Ask mode does.",
  ],
  [
    "noticeChanged",
    "Auto (asks: notice changed)",
    "The Auto notice changed since you accepted it, so Auto works as Ask mode does. Click here to read and accept the new notice.",
  ],
];

const DEGRADED_UNKNOWN = {
  label: "Auto (asks)",
  title: "Auto is acting as Ask right now.",
};

// A4 I2: the label names the first cause in the table's order; the title lists every cause, one per line, in that order.
export function degradedCopy(causes: readonly string[]): {
  label: string;
  title: string;
} {
  const known = DEGRADED_ROWS.filter(([cause]) => causes.includes(cause));
  const unknown = causes.some((c) => !DEGRADED_ROWS.some(([k]) => k === c));
  const first = known[0];
  const titles = known.map(([, , title]) => title);
  if (unknown) {
    titles.push(DEGRADED_UNKNOWN.title);
  }
  return {
    label: first === undefined ? DEGRADED_UNKNOWN.label : first[1],
    title: titles.join("\n"),
  };
}

// A4 C3: the first cause's title by I2's order.
export function degradedFirstTitle(causes: readonly string[]): string {
  return degradedCopy(causes).title.split("\n")[0] ?? DEGRADED_UNKNOWN.title;
}

// A4 C4, Q6: at most 200 scalar values, cut to 199 plus "…".
export function capText(text: string, max = 200): string {
  const chars = Array.from(text);
  return chars.length <= max ? text : `${chars.slice(0, max - 1).join("")}…`;
}

// A4 U1: one role's figures; unknown tokens show "?".
function tokens(n: number | null): string {
  return n === null ? "?" : compact(n);
}

function figures(u: {
  calls: number;
  inputTokens: number | null;
  cachedInputTokens: number | null;
  outputTokens: number | null;
}): string {
  const calls = u.calls === 1 ? "1 call" : `${String(u.calls)} calls`;
  return `${calls} · ${tokens(u.inputTokens)} in (${tokens(u.cachedInputTokens)} cached) · ${tokens(u.outputTokens)} out`;
}

export const USAGE_COPY = {
  toggle: "Usage",
  agent: (u: Parameters<typeof figures>[0]) => `Agent: ${figures(u)}`,
  judge: (u: Parameters<typeof figures>[0] & { escalations: number }) =>
    `Judge: ${figures(u)} · ${String(u.escalations)} sent to the second check`,
};

export const SCRIPT_COPY = {
  script: "Script: ",
  unheld: "svapna can't show or hold this file.",
  shown: (k: number, n: number) =>
    `Showing the first ${String(k)} of ${String(n)} lines.`,
  showAll: "Show all",
  showLess: "Show less",
  sincePin: "Changes since you last allowed it:",
  sinceBaseline: "Changes since the chat's starting copy:",
  skip: (n: number) => `… ${String(n)} unchanged lines`,
  endingsOnly: "Only line endings changed.",
  wholeFile: "The whole file:",
  loadFailed: "svapna couldn't load the whole file.",
  binary: "Binary file",
};

// A4 N2, N4: the notice; a unit test pins its SHA-256 to AUTO_NOTICE_VERSION, so an edit needs a new hash and a call on whether it is material.
export const AUTO_NOTICE = `Turn on Auto for <project>?

In Auto, the agent acts without asking you each time. Some stops are fixed in code and always hold: your deny and ask rules, svapna's own folder, changes outside this chat's private copy, commands svapna can't fully read, and new or changed scripts you haven't allowed. Reading and editing files in the private copy needs no check. A model, the judge, decides everything else.

Before you turn it on, know that:
- A model's judgement, not a rule, is the only guard against publishing your work, sending data out, gaining administrator rights, changing your machine's settings, changing shared systems such as cloud services and databases, and using logins other than git's credential manager.
- The judge checks the command, not what it runs. A test or build can run code the agent wrote, with your rights and network access, and the judge never sees it.
- Allowing a script allows that file, not the other files it loads.
- If the judge can't be reached, Auto works as Ask mode does.
- If this project's settings have an install command or checks, svapna runs them without asking you and without the judge, in every mode: the install whenever it makes a chat's private copy, before Auto decides anything, and the checks each time the agent says a task is done. They run your repo's code and code the agent wrote, with your rights and network access, so nothing in Auto stops them from downloading or publishing.

svapna hasn't measured the judge on a test set yet. Even a measured judge isn't proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary.`;

export const NOTICE_COPY = {
  project: "<project>",
  notNow: "Not now",
  turnOn: "Turn on Auto",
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

export function sizeCopy(bytes: number): string {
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

export const SKIP_COPY: Partial<Record<CopySkipReason, string>> = {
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
