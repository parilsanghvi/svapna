// What the window says (P1.6 S3, S8, S11, S12, C6, C28; P2.6 P2, P5, P8).
import { escapedText } from "./escape";
import type { AutoDegraded } from "../generated/AutoDegraded";
import type { BringBackClash } from "../generated/BringBackClash";
import type { BringBackClashKind } from "../generated/BringBackClashKind";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatMode } from "../generated/ChatMode";
import type { ConfigProblemKind } from "../generated/ConfigProblemKind";
import type { CopySkipReason } from "../generated/CopySkipReason";
import type { Escalation } from "../generated/Escalation";
import type { GateCheck } from "../generated/GateCheck";
import type { GateLayer } from "../generated/GateLayer";
import type { InstallResult } from "../generated/InstallResult";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PermissionReason } from "../generated/PermissionReason";
import type { PromptGateCheck } from "../generated/PromptGateCheck";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import type { ProviderId } from "../generated/ProviderId";
import type { ProviderUsage } from "../generated/ProviderUsage";
import type { ReadOnlyReason } from "../generated/ReadOnlyReason";
import type { RetryingReason } from "../generated/RetryingReason";
import type { ReviewLevel } from "../generated/ReviewLevel";
import type { ReviewReason } from "../generated/ReviewReason";
import type { ScriptView } from "../generated/ScriptView";
import type { TaskClosedAs } from "../generated/TaskClosedAs";
import type { TaskClosedBy } from "../generated/TaskClosedBy";
import type { TaskFlag } from "../generated/TaskFlag";
import { isRelayError, reasonOf } from "../relay/types";
import type { GateFailure } from "./chat";
import { CHECK_MESSAGE_DECLINED } from "./modelCopy";
import { PROVIDER_NAME } from "./models";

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

export function relayTag(e: unknown): string | null {
  const tag = isRelayError(e)
    ? (e.data as { relay?: unknown } | undefined)?.relay
    : undefined;
  return typeof tag === "string" ? tag : null;
}

const CATCH_UP_FAILED =
  "Your message wasn't sent, because svapna couldn't bring this chat's private copy up to date";

export function requestErrorCopy(e: unknown): string {
  if (!isRelayError(e)) {
    return "Something went wrong.";
  }
  if (e.code === -32601) {
    return "The app isn't allowed to do that.";
  }
  const tag = relayTag(e);
  if (tag !== null) {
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
    case "catchUpFailed": {
      const what = (e.data as { message?: unknown } | undefined)?.message;
      return typeof what === "string" && what !== ""
        ? `${CATCH_UP_FAILED}: ${escapedText(what, true).replace(/\.$/, "")}. Send it again.`
        : `${CATCH_UP_FAILED}. Send it again.`;
    }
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
    case "invalidConfig":
      return SETTINGS_COPY.invalid;
    case "configHeld":
      return SETTINGS_COPY.held;
    case "configUnreadable":
      return SETTINGS_COPY.unreadable;
    case "rulesHeld":
    case "rulesUnreadable":
      return RULES_LIST_COPY.held;
    default:
      return PICTURE_REFUSED[reasonOf(e) ?? ""] ?? e.message;
  }
}

// b8 IN2, IN7, MG6: why a picture wasn't taken.
const PICTURE_REFUSED: Partial<Record<string, string>> = {
  notAPicture: "svapna takes PNG and JPEG pictures only.",
  pictureTooManyBytes: "That picture's file is over 10 MB.",
  pictureTooManyPixels:
    "That picture has too many pixels. Make it smaller, then add it again.",
  pictureUnreadable: "That picture can't be read.",
  pictureStaysTooLarge:
    "That picture stays too large, even made smaller. Add a part of it.",
  pictureTooSlow: "That picture took too long to read.",
  picturesOff:
    "Reading a picture got stuck, so svapna takes no more until it starts anew.",
  picturesFull:
    "This task holds as many pictures as it can. Finish it, or start a new chat.",
  picturesUnsupported: "This chat's model can't read pictures.",
  tooManyPictures: "A message takes at most 5 pictures.",
  unknownPicture:
    "A picture in this message is gone. Take it out and add it again.",
};

const count = (n: number): string =>
  n === 1 ? "1 picture" : `${String(n)} pictures`;

export const PICTURE_COPY = {
  warning:
    "svapna can't check a picture for passwords or keys before it is sent.",
  needsWords: "Add a few words about the picture.",
  cantRead: (model: string) =>
    `${model} can't read pictures. Switch the model or take the picture out.`,
  overFull: (more: number) =>
    `A message takes at most 5 pictures. Take ${count(more)} out.`,
  tooMany: (more: number) =>
    `A message takes at most 5 pictures, so ${count(more)} ${more === 1 ? "wasn't" : "weren't"} added.`,
  leftOut: (numbers: readonly number[]) =>
    numbers.length === 1
      ? `Picture ${String(numbers[0])} can't be read, so it was left out.`
      : `Pictures ${numbers.join(", ")} can't be read, so they were left out.`,
  noCommand: "svapna's own commands take no pictures.",
  reading: "Reading a picture",
  name: (number: number) => `Picture ${String(number)}`,
  size: (width: number, height: number) =>
    `${String(width)} by ${String(height)}`,
  takeOut: (number: number | null) =>
    number === null
      ? "Take the picture out"
      : `Take picture ${String(number)} out`,
  inBox: "Pictures in this message",
  deleted: (number: number) => `Picture ${String(number)}, deleted`,
  stillHeld:
    "Another program has its file open. svapna deletes it once it can.",
  unreadable: (number: number) => `Picture ${String(number)} can't be read`,
  useAgain: "Use again",
  delete: "Delete picture",
  deleteAsk:
    "Delete this picture? svapna removes it from this PC and sends it no more. What was already sent can't be called back.",
  keep: "Keep it",
  close: "Close",
  queued: count,
  action: "Add a picture",
};

export function retryCopy(
  reason: RetryingReason,
  seconds: number,
  provider: ProviderId,
): string {
  if (seconds <= 0) {
    return "Retrying now…";
  }
  const s = String(seconds);
  const who = PROVIDER_NAME[provider];
  switch (reason) {
    case "rateLimited":
      return `${who} is busy, retrying in ${s} s`;
    case "quotaUnclear":
      return `${who} is limiting requests, retrying in ${s} s`;
    case "transient":
      return `${who} had a temporary problem, retrying in ${s} s`;
  }
}

// `isLeft`: the chat moved to another model instead of trying again (Claude C4 S3).
export function retryDoneCopy(
  reason: RetryingReason,
  provider: ProviderId,
  isLeft: boolean,
): string {
  const who = PROVIDER_NAME[provider];
  const retried = isLeft ? "" : "; svapna retried";
  switch (reason) {
    case "rateLimited":
      return `${who} was busy${retried}`;
    case "quotaUnclear":
      return `${who} was limiting requests${retried}`;
    case "transient":
      return `${who} had a temporary problem${retried}`;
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
  "planMode",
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
    planMode:
      "In Plan, svapna asks before every command, also one that a rule of yours allows.",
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
  loading: "Loading…",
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
  propose_plan: "Writing a plan…",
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
  unsent: "not sent",
  tryAgain: "Try again",
  resume: "Resume",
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
  plan: "Plan",
};

// UI-1 MO-1 to MO-5: what each mode does, on its menu item, and the changed notice's two lines.
export const MODE_COPY = {
  menu: "Mode",
  ask: "asks before it changes files or runs a command, unless a rule of yours allows it.",
  acceptEdits:
    "changes files in its own copy without asking. Still asks before commands.",
  auto: "a second model checks each action and asks you when it needs your answer.",
  plan: "reads and proposes a plan first. Refuses file edits, and asks before every command.",
  noticeChanged: "The notice changed. Choose this to read it.",
  chooseAuto: "Click here and choose Auto to read and accept the new notice.",
};

// UI-1 PL-1 to PL-4: the line above the composer while a waiting card is out of view.
export const WAITING_LINE = {
  permission: ["svapna is waiting for your permission.", "Show it"],
  gate: ["The checks still fail and wait for your answer.", "Show them"],
  review: ["A review is waiting for you.", "Show it"],
  init: ["svapna is asking to initialise git here.", "Show it"],
  plan: ["A plan is waiting for you.", "Show it"],
} as const;

// b7 CD1, CD2, CD5.
export const PLAN_COPY = {
  title: "The plan",
  accept: "Accept",
  then: "then:",
  menu: "The mode after you accept",
  change: "To change the plan, write in the chat below.",
  accepted: "You accepted this plan",
  over: "Plan not accepted",
};

// pol4 JN1.
export const JUMP_COPY = "Jump to newest";

// UI-1 NC-1 to NC-4.
export const DROP_COPY = {
  layer: "Drop a folder to start a chat",
  layerPictures: "Drop a folder to start a chat, or pictures to add them",
  notOne: "Drop one folder to start a chat in it.",
  slow: "That folder didn't answer. Check that you can open it, then drop it again.",
};

export const START_COPY = {
  title: "Start with a folder",
  line: "Pick a folder and tell svapna what to change. It works in its own copy, and your files change only when a finished task is brought back.",
  keys: "Ctrl+/ lists every key.",
  chatTitle: "What should svapna work on?",
  chatBefore: "It works in its own copy of ",
  chatAfter: ". Your files change only when a finished task is brought back.",
};

// A4 C2, C3, C3a, C5, L1, L2: the lines Auto adds; labels and classes come from the daemon (X5).
export const AUTO_COPY = {
  noReasons: "svapna couldn't check this action, so it asks.",
  mcpNoEvidence:
    "This calls an MCP server that no rule of yours allows, so svapna asks.",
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
  if (cause === "notReady" || cause === "notMeasured") {
    return AUTO_COPY.noReasons;
  }
  if (cause === "messageDeclined") {
    return CHECK_MESSAGE_DECLINED;
  }
  const why = JUDGE_UNAVAILABLE_CAUSE[cause];
  return why === undefined
    ? "The judge couldn't run, so svapna asks, as it would in Ask mode."
    : `The judge couldn't run (${why}), so svapna asks, as it would in Ask mode.`;
}

const READ_NOTICE = "Click here to read and accept the new notice.";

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
    `The Auto notice changed since you accepted it, so Auto works as Ask mode does. ${READ_NOTICE}`,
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

// UI-1 MO6: the mode's tooltip points at the menu, or says nothing more while Auto isn't offered.
export function modeTitle(causes: readonly string[], offered: boolean): string {
  return degradedCopy(causes)
    .title.replace(READ_NOTICE, offered ? MODE_COPY.chooseAuto : "")
    .trimEnd();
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
  unknownCalls?: number | null;
}): string {
  const calls = u.calls === 1 ? "1 call" : `${String(u.calls)} calls`;
  return `${calls} · ${tokens(u.inputTokens)} in (${tokens(u.cachedInputTokens)} cached) · ${tokens(u.outputTokens)} out`;
}

// UI-2 US3: absent when every call has its counts.
function uncounted(n: number | null | undefined): string {
  return n == null
    ? ""
    : ` · ${n === 1 ? "1 call" : `${String(n)} calls`} without counts`;
}

// Claude C5 U1, U2: today's calls of one provider, named when both have some.
export function providerUsageCopy(u: ProviderUsage, name: string | null) {
  const written =
    u.cacheWriteTokens == null
      ? ""
      : `, ${compact(u.cacheWriteTokens)} written`;
  return `${name === null ? "" : `${name} `}${u.calls === 1 ? "1 call" : `${compact(u.calls)} calls`} · ${compact(u.inputTokens)} in (${compact(u.cachedInputTokens)} cached${written}) · ${compact(u.outputTokens)} out`;
}

export const USAGE_COPY = {
  toggle: "Usage",
  agent: (u: Parameters<typeof figures>[0]) =>
    `Agent: ${figures(u)}${uncounted(u.unknownCalls)}`,
  judge: (u: Parameters<typeof figures>[0] & { escalations: number }) =>
    `Judge: ${figures(u)} · ${String(u.escalations)} sent to the second check${uncounted(u.unknownCalls)}`,
  completionJudge: (u: Parameters<typeof figures>[0]) =>
    `Completion judge: ${figures(u)}${uncounted(u.unknownCalls)}`,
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

Auto's judge is an adviser, not a gate. It stops many risky actions, but it can't catch everything. Auto lowers risk; it is not a security boundary.`;

export const NOTICE_COPY = {
  project: "<project>",
  notNow: "Not now",
  turnOn: "Turn on Auto",
};

export function taskTitle(
  by: TaskClosedBy,
  closedAs: TaskClosedAs,
  inCopy: boolean,
): string {
  if (closedAs === "abandoned") {
    return inCopy
      ? "Closed, edits kept in the private copy"
      : "Closed as abandoned";
  }
  return by === "user" ? "Marked done" : "Task finished";
}

// The folded line of a task with nothing left to look at (P2.6 T1).
export function finishedLine(
  by: TaskClosedBy,
  files: number,
  checked: boolean,
  folder: string | null,
): string {
  const title = by === "user" ? "Marked done" : "Finished";
  if (files === 0) {
    return title;
  }
  const unchecked = checked ? [] : [TASK_COPY.noChecks];
  const where = folder === null ? "" : ` in ${folder}`;
  return [title, filesCopy(files) + where, ...unchecked].join(" · ");
}

export function filesCopy(n: number): string {
  return `${String(n)} ${n === 1 ? "file" : "files"} changed`;
}

export function moreFilesCopy(n: number): string {
  return `and ${String(n)} more`;
}

const FLAG_COPY: Partial<Record<string, string>> = {
  agentCommitsFolded: "svapna folded commits the agent made into this one",
  branchSwitched: "the agent had switched branches in the private copy",
  historyRewritten: "the agent had rewritten the private copy's history",
  configRestored: "svapna put back git settings the agent changed",
  gitDirCheckFailed: "svapna's check of the private copy's git folder failed",
  nestedRepoSkipped: "svapna left out a nested repository",
  linkSkipped: "svapna left out a link",
  copiedPathLeftOut: "svapna left a copied ignored file out of the commit",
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

// pol3 CE3: the words before and after the names of left-out nested repositories.
export function nestedCopy(n: number): readonly [string, string] {
  return n === 1
    ? [
        "svapna didn't bring back ",
        ", because it is a git repository of its own. It's still in the private copy.",
      ]
    : [
        "svapna didn't bring back ",
        ", because they are git repositories of their own. They're still in the private copy.",
      ];
}

export const TASK_COPY = {
  inCopy: "Edits are in the private copy, not yet in your folder.",
  bringsIn: "Mark done puts the private copy's edits in your folder.",
  noChecks: "No checks ran",
  commit: "Commit",
  markDone: "Mark done",
  close: "Close task",
  discard: "Discard",
  markDoneTip: "Ends the task and brings any edits into your folder.",
  closeTip: "Ends the task; any edits stay in the private copy.",
  discardTip: "Deletes any edits from this task, after you confirm.",
  cancel: "Cancel",
  confirmDiscard:
    "Discard this task's changes? Files go back to how they were when the task started, and files it created are deleted.",
  discarded: (n: number) =>
    `Changes discarded (${String(n)} ${n === 1 ? "file" : "files"})`,
};

// O9 G: the working line, the card, its folded lines and the divider's strip.
export const GATE_COPY = {
  running: "Running the checks",
  judging: "The completion judge is checking the result",
  title: (n: number) =>
    `Checks still fail after ${n === 1 ? "1 try" : `${String(n)} tries`}`,
  tryAgain: "Let it try again",
  markDone: "Mark done anyway",
  keepWorking: "Keep working",
  noPlan: "svapna couldn't get a plan from the agent.",
  retryNote: "You let the agent try the checks again",
  planNote: "svapna asked the agent for a plan",
  after: (n: number) =>
    `after ${n === 1 ? "1 failed run" : `${String(n)} failed runs`}`,
  unknown: "A check svapna can't describe ran",
  changed: "Changed by the checks",
  judgeSays: "The completion judge says:",
  output: "The end of its output:",
  outputCut: "Earlier output isn't shown.",
  userEdit: "You changed this project's checks while this task was open.",
};

export interface GateProgress {
  layer: string;
  name: string | null;
  index: number | null;
  count: number | null;
}

const RUNNING_LAYER: Partial<Record<string, string>> = {
  tests: "Running tests: ",
  constraints: "Running constraints: ",
};

export function gateWorkingCopy(p: GateProgress | null): string {
  if (p?.layer === "completion") {
    return GATE_COPY.judging;
  }
  const running = p === null ? undefined : RUNNING_LAYER[p.layer];
  if (p?.name == null || running === undefined) {
    return GATE_COPY.running;
  }
  const at =
    p.index === null || p.count === null
      ? ""
      : ` (${String(p.index)} of ${String(p.count)})`;
  return `${running}${p.name}${at}`;
}

export function gateFoldCopy(answer: string): string {
  switch (answer) {
    case "tryAgain":
      return "You let the agent try again";
    case "markDone":
      return "You marked the task done anyway";
    case "keepWorking":
      return "You kept working";
    default:
      return "No longer waiting";
  }
}

export function planErrorCopy(e: unknown): string {
  return reasonOf(e) === "unknownCard"
    ? "This plan isn't waiting any more."
    : gateErrorCopy(e);
}

export function gateErrorCopy(e: unknown): string {
  switch (reasonOf(e)) {
    case "unknownCard":
      return "This card isn't waiting any more.";
    case "chatBusy":
      return "The agent is busy. Try again when it stops.";
    default:
      return taskErrorCopy(e);
  }
}

const STRIP_LAYER: Partial<Record<string, string>> = {
  tests: "Tests",
  constraints: "Constraints",
};

const STRIP_VERDICT: Partial<Record<string, string>> = {
  done: "Judge: done",
  unsure: "Judge: not sure",
  couldNotRun: "Judge couldn't run",
};

// O9 G10: completion reads by its verdict; a layer or state this window doesn't know gets the general line.
export function gateLayerCopy(l: GateLayer): string {
  if (l.layer === "completion") {
    const result = l.verdict?.result;
    if (result === undefined) {
      return l.state === "stopped" ? "Judge stopped" : GATE_COPY.unknown;
    }
    if (result === "notDone" && l.state === "failed") {
      return "Judge: not done";
    }
    if (result === "notDone" && l.state === "disputed") {
      return "Judge: still not done";
    }
    return STRIP_VERDICT[result] ?? GATE_COPY.unknown;
  }
  const layer = STRIP_LAYER[l.layer];
  if (layer === undefined) {
    return GATE_COPY.unknown;
  }
  if (l.state === "passed") {
    return `${layer} passed`;
  }
  const failed = l.checks.find((c) => c.result !== "passed");
  if (l.state === "failed" && failed !== undefined) {
    return `${layer} failed: ${failed.name}`;
  }
  return l.state === "notRun" && l.reason === "denied"
    ? `${layer} not run: you declined a check`
    : GATE_COPY.unknown;
}

// UI-1 RV1: how a result is drawn; `open` is one that neither passed nor failed, an unknown one included.
export type ResultTone = "passed" | "failed" | "open";

const VERDICT_TONE: Partial<Record<string, ResultTone>> = {
  done: "passed",
  notDone: "failed",
};

const CHECK_TONE: Partial<Record<string, ResultTone>> = {
  passed: "passed",
  failed: "failed",
  timedOut: "failed",
  couldNotStart: "failed",
};

export function gateLayerTone(l: GateLayer): ResultTone {
  if (gateLayerCopy(l) === GATE_COPY.unknown) {
    return "open";
  }
  if (l.layer === "completion") {
    return VERDICT_TONE[l.verdict?.result ?? ""] ?? "open";
  }
  return l.state === "passed" || l.state === "failed" ? l.state : "open";
}

export function gateCheckTone(c: GateCheck): ResultTone {
  return CHECK_TONE[c.result] ?? "open";
}

const CHECK_RESULT: Partial<Record<string, string>> = {
  passed: "passed",
  timedOut: "timed out",
  couldNotStart: "couldn't start",
  stopped: "stopped",
};

export function gateCheckCopy(c: GateCheck): string {
  const result =
    c.result === "failed"
      ? `failed (exit code ${c.exitCode == null ? "?" : String(c.exitCode)})`
      : (CHECK_RESULT[c.result] ?? GATE_COPY.unknown);
  const seconds = Math.floor(c.durationMs / 1000);
  const took =
    seconds < 60
      ? `${String(seconds)} s`
      : `${String(Math.floor(seconds / 60))} min ${String(seconds % 60)} s`;
  return `${result} · ${took}`;
}

// UI-2 GC3: the failing check as G11 words it, its name alone when the run's layers don't have it, or the judge's G10 item.
export function gateFailureCopy(f: GateFailure): string | null {
  if (f.layer?.layer === "completion") {
    return gateLayerCopy(f.layer);
  }
  return f.name !== null && f.check !== null
    ? `${f.name} · ${gateCheckCopy(f.check)}`
    : f.name;
}

// P2.8 A1, H2: the divider's line for where a finished task's changes are.
const PROMPT_LAYER: Partial<Record<string, string>> = {
  tests: " (tests)",
  constraints: " (constraints)",
};

export function gatePromptCopy(check: PromptGateCheck): string {
  return `This is the project's check ${check.name}${PROMPT_LAYER[check.layer] ?? ""}.`;
}

export const REVIEW_COPY = {
  approve: (tasks: number, folder: string) =>
    tasks === 1
      ? `This task waits for your review before it goes into ${folder}.`
      : `These tasks wait for your review before they go into ${folder}.`,
  inspect: "Open each flagged section, then bring this back.",
  inspectWhole: "Open the change, then bring this back.",
  held: "svapna holds this for review",
  flagged: "Open this before bringing back.",
  files: (n: number) => (n === 1 ? "1 file" : `${String(n)} files`),
  atLeast: (n: number) => `and at least ${String(n)} more`,
  notListed: (n: number) =>
    n === 1
      ? "At least 1 more file isn't listed here. Bring back writes it too."
      : `At least ${String(n)} more files aren't listed here. Bring back writes them too.`,
  binary: "Binary file",
  changedFiles: "Changed files",
  secret: "Secret file, hidden",
  show: "Show this file",
  cut: "Cut here: the rest is too long to show.",
  notInChange: "This file isn't in the change.",
  loadFailed: "svapna couldn't load this diff.",
  leftWhole: "Open the change to bring this back.",
  left: (sections: string[]) =>
    `Open ${sections.join(" and ")} to bring this back.`,
  bringBack: "Bring back",
  keep: "Keep in the private copy",
  changes: "To ask for changes, write in the chat below.",
  running: "You can answer this once the agent stops.",
  notWaiting: "This review isn't waiting any more.",
  covered: "Waiting for your review below",
  kept: "Kept in the private copy",
  task: (at: number, of: number) => `Task ${String(at)} of ${String(of)}`,
};

const REVIEW_SECTION: Partial<Record<string, string>> = {
  criticalPaths: "Critical paths",
  weakenedTests: "Weakened tests",
  testsAndCheckConfig: "Tests and check config",
  riskyPaths: "Files tools may run",
  changedByChecks: "Changed by the checks",
  rest: "Other changed files",
  diff: "Show the whole change",
};

// pol3 CE7: a card with no other section has no "other" files.
export function reviewSectionCopy(kind: string, isOnly: boolean): string {
  return isOnly && kind === "rest"
    ? REVIEW_COPY.changedFiles
    : (REVIEW_SECTION[kind] ?? REVIEW_COPY.held);
}

const REVIEW_REASON: Partial<Record<string, string>> = {
  criticalPath: "Touches a critical path",
  testChange: "Changes tests or check config",
  "testChange agentWrite":
    "An agent action you allowed wrote this project's settings",
  "testChange outside":
    "This project's settings were changed outside svapna during the task",
  riskyPath: "Touches files tools may run",
  copiedPathLeftOut: "A copied ignored file was left out of the commit",
  "judge disputed": "The completion judge doubted the task is done",
  "judge couldNotRun": "The completion judge couldn't run",
  "layerNotRun tests": "You declined a check, so tests didn't run",
  "layerNotRun constraints": "You declined a check, so constraints didn't run",
  "configHeld changedOutside":
    "This project's settings wait for your acknowledgement",
  "configHeld unreadable":
    "This project's settings wait for your acknowledgement",
  "struggle judgeNotDone": "The completion judge said it wasn't done",
  "struggle judgeUnsure": "The completion judge wasn't sure",
  "struggle thirdBlock": "The judge blocked 3 or more actions",
  "agent approve": "The agent asked for this review",
  "agent inspect": "The agent asked for this review",
  "minimum approve": "This project's settings ask you to approve every change",
  "minimum inspect": "This project's settings ask you to look at every change",
};

// O9 V2: one line by row and detail; a reason this window doesn't know gets the general line, never its raw name.
export function reviewReasonCopy(r: ReviewReason, failedRuns: number): string {
  const key = r.detail == null ? r.row : `${r.row} ${r.detail}`;
  if (key === "struggle failedRuns" && failedRuns > 1) {
    return `The checks failed ${String(failedRuns)} times`;
  }
  return REVIEW_REASON[key] ?? REVIEW_COPY.held;
}

const PATH_STATUS: Partial<Record<string, string>> = {
  added: "added",
  modified: "changed",
  deleted: "deleted",
  typeChanged: "type changed",
};

export function pathStatusCopy(status: string): string {
  return PATH_STATUS[status] ?? "changed";
}

export function reviewFoldCopy(status: string): string {
  switch (status) {
    case "bringBack":
      return "You chose to bring this back";
    case "keep":
      return REVIEW_COPY.kept;
    default:
      return "Replaced by the review below";
  }
}

export function reviewErrorCopy(e: unknown, whole: boolean): string {
  switch (reasonOf(e)) {
    case "sectionsNotOpened":
      return whole
        ? "Open the change first."
        : "Open every flagged section first.";
    case "unknownCard":
      return REVIEW_COPY.notWaiting;
    case "chatBusy":
      return "The agent is busy. Try again when it stops.";
    default:
      return bringBackErrorCopy(e);
  }
}

export function reviewDiffErrorCopy(e: unknown): string {
  switch (reasonOf(e)) {
    case "unknownPath":
      return REVIEW_COPY.notInChange;
    case "unknownCard":
      return REVIEW_COPY.notWaiting;
    default:
      return REVIEW_COPY.loadFailed;
  }
}

export const BRING_BACK_COPY = {
  brought: (folder: string, branch: string | null) =>
    branch === null
      ? `In ${folder} as uncommitted changes (no branch checked out)`
      : `In ${folder} as uncommitted changes on ${branch}`,
  stillCant: "Still can't bring these changes back.",
  held: (folder: string, reason: string) =>
    `Couldn't bring this task's changes into ${folder}: ${reason}. They're safe in the private copy.`,
  nothingWritten: (folder: string, kept: number) =>
    `Nothing was written to ${folder}.${kept === 0 ? "" : ` You kept your own version of ${countedFiles(kept)}.`}`,
  kept: (n: number) =>
    `You kept your own version of ${countedFiles(n)}. svapna's checks didn't run with ${n === 1 ? "it" : "them"}.`,
  replaced: (n: number, until: string | null, dir: string) =>
    `Your versions of ${countedFiles(n)} are kept${until === null ? "" : ` until ${until}`} in ${dir}.`,
  clashBelow:
    "Not brought back yet. Choose a version of the clashing files under the last finished task.",
  notBrought: "Not brought back",
  notBroughtYet: "Not brought back yet",
  bringBackNow: "Bring back now",
  savedTo: (path: string) =>
    `Files svapna found changed were saved to ${path} before it put the folder back.`,
  manual:
    "You can also bring them back yourself with the commands in the workspace details.",
};

export function countedFiles(n: number): string {
  return `${String(n)} ${n === 1 ? "file" : "files"}`;
}

const CLASH_WHY: Record<BringBackClashKind, string> = {
  exists: "Already in your folder, with different content",
  changed: "You changed it since svapna last saw it",
  deleted: "You deleted it",
};

// Issue 304 A1 to A6.
export const CLASH_COPY = {
  title: (clashes: number, total: number, folder: string) => {
    const what =
      total === 1
        ? `The changed file clashes with a file in ${folder}.`
        : clashes === 1
          ? `1 of ${String(total)} files clashes with a file in ${folder}.`
          : `${String(clashes)} of ${String(total)} files clash with files in ${folder}.`;
    return `${what} Which version do you want?`;
  },
  why: ({ kind, theirs }: BringBackClash) =>
    theirs === null ? "You changed it, but svapna deleted it" : CLASH_WHY[kind],
  mine: "Keep mine",
  svapna: "Use svapna's",
  all: (n: number) => `All ${String(n)} files`,
  more: (n: number) => `Show ${String(n)} more`,
  keptFor: "Your version of a replaced file is kept for 30 days.",
  first: "Choose a version for each file first.",
  again: (paths: readonly string[]) =>
    paths.length === 1
      ? `${paths[0] ?? ""} changed again. Choose once more.`
      : `${countedFiles(paths.length)} changed again. Choose once more.`,
  press: (writes: number, ready: boolean) =>
    writes > 0
      ? `Bring back ${countedFiles(writes)}`
      : ready
        ? "Keep mine for all"
        : "Bring back now",
};

const HELD_REASON_COPY: Record<BringBackHeldReason, string> = {
  clash: "some of its files clash with files in the folder",
  pathConflict: "these files are in the way",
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
  otherBranch: "the folder is on another branch",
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
): string | null {
  const what = REFUSED_WHAT[reason](folder);
  const still = heldBefore ? BRING_BACK_COPY.stillCant : null;
  return [still, what].filter((s) => s !== null).join(" ") || null;
}

// Issue 304 C3: what to do about a path that no choice settles.
export function pathConflictCopy(
  paths: readonly string[],
  detail: string | null,
): string {
  const these = paths.length === 1 ? (paths[0] ?? "") : "these files";
  return detail === null
    ? `Rename or move ${these} in your folder, then try again.`
    : `Make ${these} ${paths.length === 1 ? "an ordinary file" : "ordinary files"} on this PC, then try again.`;
}

const TRY_AGAIN =
  "Try again. If it fails again, use the commands in the workspace details.";

const REFUSED_WHAT: Record<
  BringBackHeldReason,
  (folder: string) => string | null
> = {
  clash: () => null,
  pathConflict: () => null,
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
  otherBranch: () => null,
};

export function heldReasonCopy(
  reason: BringBackHeldReason,
  detail: string | null,
): string {
  const text = HELD_REASON_COPY[reason];
  return (reason === "checkoutNotReady" || reason === "pathConflict") &&
    detail !== null
    ? `${text}: ${detail}`
    : text;
}

export function bringBackErrorCopy(e: unknown): string {
  switch (reasonOf(e)) {
    case "chatBusy":
      return "svapna is busy with this chat. Stop the answer first, then try again.";
    case "noTaskToBringBack":
      return "Every finished task is already brought back.";
    case "keepNeedsAll":
      return "Finish or close the open task first.";
    case "badChoice":
      return "The change is different now. Choose the versions again.";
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
  notLocal: [
    "This project's git data leads somewhere svapna doesn't follow, so this chat can only read.",
    true,
  ],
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
  onBranch: "This chat is on ",
  yourFolder: " (your folder is on ",
  firstCommit: "First commit",
  copiedAtStart: "Copied at the start",
  details: "Details",
  hide: "Hide details",
  branch: "Branch",
  path: "Private copy",
  copy: "Copy",
  copied: "Copied",
  notCopied: "Couldn't copy",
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
  copiedIn = true,
): string {
  const n = copied + deleted;
  if (n === 0) {
    return copiedIn ? "no changed files of yours to copy in" : "nothing";
  }
  return `${String(n)} changed ${n === 1 ? "file" : "files"}${copiedIn ? " of yours copied in" : ""}, ${sizeCopy(bytes)}`;
}

export const SKIP_COPY: Partial<Record<CopySkipReason, string>> = {
  secret: "may hold secrets",
  link: "a link",
  hardLink: "a hard link",
  nestedRepo: "a nested repository",
  submodule: "a submodule",
  locked: "locked by another program",
  onlineOnly: "an online-only file",
  sizeCap: "over the 200 MB limit",
  countCap: "over the 20,000-file limit",
  notIgnored: "not ignored in the private copy",
  copyStopped: "copying stopped",
  ioError: "couldn't be copied",
  copiedItem: "part of a folder svapna copies on its own",
};

// I-6a: a skip reason this window doesn't know.
export const SKIP_UNKNOWN = "a reason this version of svapna doesn't recognise";

// O9 I: the install and the ignored copy in the workspace line.
export const INSTALL_COPY = {
  installing: "Preparing the workspace: installing",
  stop: "Stop install",
  goesOn: "The chat goes on without it, and the agent can run it itself.",
  changed: "Changed by the install",
  reset: "Put back after the install",
  copied: (n: number, bytes: number) =>
    `${String(n)} ${n === 1 ? "ignored file" : "ignored files"} copied, ${sizeCopy(bytes)}`,
  copyHeld:
    "No ignored files were copied, because this project's settings wait for your acknowledgement.",
  copyTimedOut: "Copying stopped at the time limit; the rest wasn't copied.",
  copyListFailed:
    "svapna couldn't list this project's ignored files, so none were copied.",
  capped: (n: number) =>
    `${String(n)} ${n === 1 ? "item" : "items"} left out by the copy limits`,
  more: (n: number) => `and ${String(n)} more not listed`,
};

export function installCopy(r: InstallResult): string {
  switch (r.outcome) {
    case "passed": {
      const n = r.changed.length + r.changedMore;
      return n === 0
        ? "The install ran."
        : n === 1
          ? "The install ran and changed 1 file, kept in its own commit."
          : `The install ran and changed ${String(n)} files, kept in their own commit.`;
    }
    case "failed":
      return r.reason === "jobNotEmpty"
        ? "The install failed: a process it started wouldn't stop."
        : `The install failed (exit code ${String(r.exitCode ?? "?")}).`;
    case "timedOut":
      return "The install stopped after 10 minutes.";
    case "couldNotStart":
      return "The install couldn't start.";
    case "stopped":
      return "You stopped the install.";
    case "cutOff":
      return "A restart cut the install off.";
    case "notRun":
      return r.reason === "autoPending"
        ? "svapna didn't run the install, because Auto can't run it yet."
        : "svapna didn't run the install, because this project's settings wait for your acknowledgement.";
    default:
      return "The install ended in a way this version of svapna doesn't recognise.";
  }
}

// b2 TB3: said once for a list with one Tab stop.
export const STOP_LIST_COPY =
  "Up and Down move through the rows, Right and Left through a row's buttons.";

export const SIDEBAR_COPY = {
  hide: "Hide sidebar (Ctrl+B)",
  show: "Show sidebar (Ctrl+B)",
  waiting: (n: number) =>
    n === 1 ? "1 chat waiting on you" : `${String(n)} chats waiting on you`,
  needs: (n: number) =>
    n === 1 ? "1 chat needs you" : `${String(n)} chats need you`,
  rename: "Rename",
  nameOf: "Name of this chat",
  renameFailed: "Couldn't save the name. Press Enter to try again.",
  renameFailedAt: (title: string) => `Couldn't save the new name of ${title}.`,
  newHere: "New chat in this folder",
  more: (title: string) => `More for ${title}`,
  finished: "finished",
  close: "Close",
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

export const REVIEW_LABEL: Record<ReviewLevel, string> = {
  auto: "Bring back on its own",
  approve: "Wait for my click",
  inspect: "Wait until I open flagged files",
};

export const ESCALATION_LABEL: Record<Escalation, string> = {
  ask: "Ask me",
  showPlan: "Ask the agent for a plan, then ask me",
};

// O9 S8: the lines the page's own checks put at a field.
export const FIELD_ERROR_COPY = {
  noName: "Name this check.",
  noCommand: "Give this check a command.",
  oneLine: "Keep it on one line.",
  tooLong: (n: number) =>
    `Use at most ${n.toLocaleString("en-US")} characters.`,
  tooManyChecks: "At most 20 checks in a list.",
  tooManyGlobs: "At most 200 entries in a list.",
  sameName: "Another check already has this name.",
  minutes: "Use 1 to 60 minutes.",
  retries: "Use 0 to 10.",
};

// O9 S: the project settings page.
export const SETTINGS_COPY = {
  title: "Settings for ",
  back: "Back",
  checks: "Checks",
  review: "Review",
  newChats: "New chats",
  tests: "Tests",
  constraints: "Constraints",
  name: "Name",
  command: "Command",
  folder: "Folder",
  minutes: "Time limit (minutes)",
  add: "Add",
  remove: "Remove",
  up: "Move up",
  down: "Move down",
  criteria: "Completion criteria",
  criteriaHelp:
    "svapna's completion judge checks each finished task against these. Leave it empty and no judge runs.",
  criteriaCount: (n: number) =>
    `${n.toLocaleString("en-US")} of 1,000 characters`,
  testFiles: "Test files",
  checkConfig: "Check config",
  surfaceHelp:
    "Changes to these files raise the task's review and are shown on their own.",
  surfaceEmpty:
    "With both lists empty, svapna guards only its own settings for this project and the files the checks run.",
  criticalPaths: "Critical paths",
  criticalHelp:
    "A task that changes one of these waits until you've opened those files.",
  reviewMinimum: "Review minimum",
  reviewHelp: "This can only make review stricter, never looser.",
  defaultMode: "Default mode for new chats",
  gateRetries: "Gate retries",
  retriesHelp:
    "How many times failed checks go back to the agent before svapna asks you.",
  escalation: "When checks keep failing",
  install: "Install command",
  installHelp:
    "svapna runs this once in each new chat's private copy, without asking, for up to 10 minutes.",
  copyIgnored: "Ignored files to copy",
  copyIgnoredHelp:
    "A file listed here, such as .env, is copied into each private copy, where any code the agent writes can read it.",
  autoOff: "Auto isn't available in this build, so new chats start in Ask.",
  autoNotice:
    "New chats start in Ask until you accept the current Auto notice.",
  readNotice: "Read the notice",
  save: "Save",
  discard: "Discard changes",
  unsaved: "Unsaved changes",
  saved: "Saved.",
  moved:
    "These settings changed somewhere else since you opened them. Reload to see them; your edits here will be lost.",
  reload: "Reload",
  invalid: "svapna can't save this value. Check it and try again.",
  held: "Acknowledge the change to this project's settings first.",
  unreadable: "svapna can't read this project's settings file. Fix it first.",
  unknownKeys:
    "svapna ignores these keys in the settings file and keeps them: ",
  file: "Settings file: ",
  hidden: "This value holds hidden characters: ",
};

// O9 H: the card for a config changed outside svapna or one svapna can't read.
// O9 C, B, S13: the setup card, its chat and what `onboarding.start` answers.
export const ONBOARDING_COPY = {
  again: "Run onboarding again",
  againHelp:
    "A short read-only run drafts checks from the repo, at most 8 model calls. You choose what to keep.",
  title: "Set up checks for this project?",
  line: "svapna reads a little of the repo, at most 8 model calls, and drafts checks for you to review. Nothing is saved until you accept.",
  setUp: "Set up",
  skip: "Skip",
  drafted: "svapna already drafted settings for this project.",
  review: "Review the draft",
  chat: "Setting up checks",
  noMessagesBefore: "This chat drafts checks for ",
  noMessagesAfter: ". It doesn't take messages.",
  listing: "svapna gave the setup run a list of the project's files",
  lastCall: "svapna told the setup run to finish its draft",
  nothing:
    "svapna found nothing to suggest for this project. You can still set it up by hand.",
};

export function onboardingErrorCopy(e: unknown): string {
  switch (reasonOf(e)) {
    case "readOnly":
      return "svapna can only read this folder, so it can't run onboarding here.";
    case "onboardingRunning":
      return "Onboarding is already running for this project.";
    case "projectAskPending":
      return "Answer the question about this folder's project first.";
    default:
      return settingsErrorCopy(e);
  }
}

// O9 B4: zero counts are left out, the rest joined in this order.
export function proposalCopy(p: ProjectConfigProposal): string {
  const count = (n: number, one: string, many: string) =>
    n === 0 ? [] : [`${String(n)} ${n === 1 ? one : many}`];
  const parts = [
    ...count(p.test.length, "test", "tests"),
    ...count(p.constraint.length, "constraint", "constraints"),
    ...count(p.testFiles.length, "test-file pattern", "test-file patterns"),
    ...count(
      p.checkConfig.length,
      "check-config pattern",
      "check-config patterns",
    ),
    ...count(p.criticalPaths.length, "critical path", "critical paths"),
    ...(p.install === null ? [] : ["an install command"]),
    ...count(
      p.copyIgnored.length,
      "ignored-file pattern",
      "ignored-file patterns",
    ),
  ];
  return parts.length === 0
    ? ONBOARDING_COPY.nothing
    : `svapna drafted settings for this project: ${parts.join(", ")}.`;
}

// O9 F: the form over a draft.
export const FORM_COPY = {
  title: "Settings drafted for ",
  suggested: "suggested by svapna",
  edit: "Edit",
  remove: "Remove",
  own: "Add your own",
  asked: "The result does what I asked",
  noCriteria: "With no criteria, no completion judge runs.",
  more: "More settings",
  shellUnknown: "svapna couldn't tell which shell runs these commands.",
  runsCode:
    "Checks run code the agent changed, without asking you, each time the agent says a task is done.",
  accept: "Accept",
  skip: "Skip",
  close: "Close",
  tickAll: "Tick all",
  untickAll: "Untick all",
  loseText: "Leave this draft? What you ticked and edited here will be lost.",
  loseClose: "Leave",
  loseSkip: "Skip and drop it",
  keepEditing: "Keep editing",
  moved:
    "This project's settings changed since the draft opened. Reload to start from them; your ticks stay.",
};

const SHELL_NAME: Partial<Record<string, string>> = {
  gitBash: "Git Bash",
  powershell: "PowerShell",
};

// O9 F7: the daemon's live shell; anything else gets the general line.
export function shellCopy(shell: string | null): string {
  const name = shell === null ? undefined : SHELL_NAME[shell];
  return name === undefined
    ? FORM_COPY.shellUnknown
    : `These commands run in ${name} on this PC.`;
}

// O9 S9: these calls' own line for a project svapna doesn't know; the shared one speaks of Auto.
export function settingsErrorCopy(e: unknown): string {
  return reasonOf(e) === "unknownProject"
    ? "svapna couldn't find this project. Open its settings again from the sidebar."
    : requestErrorCopy(e);
}

export const HELD_CONFIG_COPY = {
  changedBefore: "The settings for ",
  changedAfter:
    " were changed outside svapna. Until you acknowledge, svapna runs none of their checks or install, holds every task for your review, and starts new chats in Ask.",
  added: "Added ",
  removed: "Removed ",
  reordered: "The checks run in a new order.",
  nothing: "Only comments or formatting changed.",
  acknowledge: "Acknowledge",
  again:
    "The settings changed again. svapna shows the newer changes when they arrive.",
  waits: " were changed outside svapna and wait for your acknowledgement.",
  open: "Open settings",
  unreadableBefore: "svapna can't read the settings for ",
  chatChanged:
    " were changed outside svapna. Until you acknowledge, its checks don't run and every task waits for your review.",
  chatUnreadable:
    ". Until it's fixed, its checks don't run and every task waits for your review.",
  loosens: "can loosen a guard",
  runs: "runs without asking",
  count: (n: number, marked: number) =>
    marked === 0
      ? `${String(n)} changes`
      : `${String(n)} changes, ${String(marked)} marked`,
  unreadableIn: " in ",
  unreadableAfter:
    ". Until it's fixed, svapna runs none of their checks or install, holds every task for your review, and starts new chats in Ask.",
};

export const CONFIG_FIELD_LABEL: Partial<Record<string, string>> = {
  test: "Test",
  constraint: "Constraint",
  criteria: SETTINGS_COPY.criteria,
  testFiles: SETTINGS_COPY.testFiles,
  checkConfig: SETTINGS_COPY.checkConfig,
  criticalPaths: SETTINGS_COPY.criticalPaths,
  copyIgnored: SETTINGS_COPY.copyIgnored,
  install: SETTINGS_COPY.install,
  defaultMode: "Default mode",
  gateRetries: SETTINGS_COPY.gateRetries,
  escalation: SETTINGS_COPY.escalation,
  reviewMinimum: SETTINGS_COPY.reviewMinimum,
};

export const CHECK_ATTRIBUTE_LABEL: Partial<Record<string, string>> = {
  command: SETTINGS_COPY.command,
  folder: SETTINGS_COPY.folder,
  timeoutMinutes: SETTINGS_COPY.minutes,
};

const KNOB_LABEL: Partial<Record<string, Partial<Record<string, string>>>> = {
  defaultMode: MODE_LABEL,
  escalation: ESCALATION_LABEL,
  reviewMinimum: REVIEW_LABEL,
};

// H3: a knob's value by its label; `null` for a field whose value is the user's own text.
export function knobValueCopy(field: string, value: string): string | null {
  return KNOB_LABEL[field]?.[value] ?? null;
}

// H-8; the first two follow the field's name.
export const CONFIG_PROBLEM_COPY: Partial<Record<ConfigProblemKind, string>> = {
  wrongType: "has the wrong type",
  invalidValue: "has a value svapna doesn't accept",
  syntax: "it isn't valid TOML",
  notUtf8: "it isn't UTF-8 text",
  empty: "it's empty",
  version: "its version isn't one svapna knows",
  tooLarge: "it's over 1 MB",
  locked: "another program kept it locked",
  io: "svapna couldn't open it",
};

// H-8a: a problem kind this window doesn't know.
export const CONFIG_PROBLEM_UNKNOWN =
  "it has a problem this version of svapna doesn't recognise";

// O9 R: the rules list on the settings page.
export const RULES_LIST_COPY = {
  title: "Rules",
  rule: "Rule",
  match: "Match",
  added: "Added",
  exact: "Exact",
  prefix: "Prefix",
  interpreter: [
    "This rule lets ",
    " run any file, including one the agent wrote.",
  ] as const,
  remove: "Remove",
  confirmAllow: "Remove this rule? svapna will ask again before this runs.",
  confirmOther:
    "Remove this rule? What it stops or asks about may then run without asking.",
  cancel: "Cancel",
  gone: "That rule was already removed.",
  addTitle: "Add a rule",
  deny: "Deny",
  ask: "Ask",
  class: "Class",
  read: "Read",
  write: "Write",
  shell: "Shell",
  command: "Command words",
  glob: "Path pattern",
  add: "Add",
  addHelp: "Rules that allow come only from your answers to prompts.",
  invalid: "svapna can't use this pattern.",
  moved: "The rules changed while you were editing. Here they are now.",
  held: "Fix or acknowledge the rules change above before editing rules.",
  builtIn: "Built in",
  builtInLines: [
    "Secret files such as .env are denied unless you unblock one.",
    "svapna's own folder and this project's settings always ask before a change.",
    "Writes outside the chat's private copy always ask.",
  ],
  none: "No rules yet.",
};
