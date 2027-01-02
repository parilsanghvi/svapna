// O9 fixtures, builders and shared checks (o9-app-tests.md "Conventions used by every case"); COPY holds the Appendix's strings by id, never read from copy.ts.
import { act, cleanup, fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, expect } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import type { ChatWorkspaceParams } from "../generated/ChatWorkspaceParams";
import type { CompletionVerdict } from "../generated/CompletionVerdict";
import type { ConfigChange } from "../generated/ConfigChange";
import type { GateCheck } from "../generated/GateCheck";
import type { GateLayer } from "../generated/GateLayer";
import type { InstallResult } from "../generated/InstallResult";
import type { ProjectCheck } from "../generated/ProjectCheck";
import type { ProjectConfig } from "../generated/ProjectConfig";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import type { ProjectConfigGetResult } from "../generated/ProjectConfigGetResult";
import type { ProjectConfigState } from "../generated/ProjectConfigState";
import type { ProjectConfigStatusParams } from "../generated/ProjectConfigStatusParams";
import type { RuleView } from "../generated/RuleView";
import type { RulesListResult } from "../generated/RulesListResult";
import type { TaskGate } from "../generated/TaskGate";
import { ALLOWED_METHODS } from "../relay/types";
import type { AllowedMethod, BatchItem } from "../relay/types";
import { V, must, neutral, overclaims } from "./a4-fixtures";
import {
  type FakeRelay,
  HELLO,
  type Setup,
  chatInfo,
  conn,
  ev,
  note,
  openChat,
  push,
  raEvents,
  settle,
  setup,
  shownText,
  stateChanged,
  useComponentEnv,
} from "./harness";

export const COPY = {
  S1: (name: string) => `Settings for ${name}`,
  S3: "Checks",
  S4: "Review",
  S5: "New chats",
  S6: "Rules",
  S7: ["Tests", "Constraints"] as const,
  S8: ["Name", "Command", "Folder", "Time limit (minutes)"] as const,
  S9: ["Add", "Remove", "Move up", "Move down"] as const,
  S10: "Completion criteria",
  S11: "svapna's completion judge checks each finished task against these. Leave it empty and no judge runs.",
  S12: (n: string) => `${n} of 1,000 characters`,
  S13: ["Test files", "Check config"] as const,
  S14: "Changes to these files raise the task's review and are shown on their own.",
  S15: "With both lists empty, svapna guards only its own settings for this project and the files the checks run.",
  S16: "Critical paths",
  S17: "A task that changes one of these waits until you've opened those files.",
  S18: "Review minimum",
  S19: [
    "Bring back on its own",
    "Wait for my click",
    "Wait until I open flagged files",
  ] as const,
  S20: "This can only make review stricter, never looser.",
  S21: "Default mode for new chats",
  S22: ["Ask", "Accept edits", "Auto"] as const,
  S23: "Gate retries",
  S24: "How many times failed checks go back to the agent before svapna asks you.",
  S25: "When checks keep failing",
  S26: ["Ask me", "Ask the agent for a plan, then ask me"] as const,
  S27: "Install command",
  S28: "svapna runs this once in each new chat's private copy, without asking, for up to 10 minutes.",
  S29: "Ignored files to copy",
  S30: "A file listed here, such as .env, is copied into each private copy, where any code the agent writes can read it.",
  S31: "Auto isn't available in this build, so new chats start in Ask.",
  S32: "New chats start in Ask until you accept the current Auto notice.",
  S33: "Read the notice",
  S34: ["Save", "Discard changes"] as const,
  S35: "Unsaved changes",
  S36: "Saved.",
  S37: "These settings changed somewhere else since you opened them. Reload to see them; your edits here will be lost.",
  S38: "Reload",
  S39: {
    noName: "Name this check.",
    noCommand: "Give this check a command.",
    oneLine: "Keep it on one line.",
    tooLong: (n: string) => `Use at most ${n} characters.`,
    checks: "At most 20 checks in a list.",
    globs: "At most 200 entries in a list.",
    sameName: "Another check already has this name.",
    minutes: "Use 1 to 60 minutes.",
    retries: "Use 0 to 10.",
  },
  S40: "svapna can't save this value. Check it and try again.",
  S41: "svapna ignores these keys in the settings file and keeps them: ",
  S42: "Settings file: ",
  S43: "Run onboarding again",
  S44: "A short read-only run drafts checks from the repo, at most 8 model calls. You choose what to keep.",
  S45: "svapna can only read this folder, so it can't run onboarding here.",
  S46: "Onboarding is already running for this project.",
  S47: "Answer the question about this folder's project first.",
  S48: "This value holds hidden characters: ",
  S50: "svapna couldn't find this project. Open its settings again from the sidebar.",
  H1: (p: string) =>
    `The settings for ${p} were changed outside svapna. Until you acknowledge, svapna runs none of their checks or install, holds every task for your review, and starts new chats in Ask.`,
  H2order: "The checks run in a new order.",
  H4: "Only comments or formatting changed.",
  H5: "Acknowledge",
  H6: "The settings changed again. svapna shows the newer changes when they arrive.",
  H7: (p: string, file: string, problem: string) =>
    `svapna can't read the settings for ${p} in ${file}: ${problem}. Until it's fixed, svapna runs none of their checks or install, holds every task for your review, and starts new chats in Ask.`,
  H8: {
    syntax: "it isn't valid TOML",
    notUtf8: "it isn't UTF-8 text",
    empty: "it's empty",
    version: "its version isn't one svapna knows",
    wrongType: "has the wrong type",
    invalidValue: "has a value svapna doesn't accept",
    tooLarge: "it's over 1 MB",
    locked: "another program kept it locked",
    io: "svapna couldn't open it",
  },
  H8a: "it has a problem this version of svapna doesn't recognise",
  H9: [
    (p: string) =>
      `The settings for ${p} were changed outside svapna and wait for your acknowledgement.`,
    (p: string) => `svapna can't read the settings for ${p}.`,
  ] as const,
  H10: "Open settings",
  HC1: (p: string) =>
    `The settings for ${p} were changed outside svapna. Until you acknowledge, its checks don't run and every task waits for your review.`,
  HC3: (p: string) =>
    `svapna can't read the settings for ${p}. Until it's fixed, its checks don't run and every task waits for your review.`,
  HC4: "can loosen a guard",
  HC5: "runs without asking",
  SP1: "Back",
  DF1: "Tick all",
  DF2: "Untick all",
  DF3: "Leave this draft? What you ticked and edited here will be lost.",
  DF4: "Leave",
  DF5: "Skip and drop it",
  DF6: "Keep editing",
  R1: ["Rule", "Match", "Added"] as const,
  R3: "(evidence in Auto)",
  R4: (word: string) =>
    `This rule lets ${word} run any file, including one the agent wrote.`,
  R5: "Remove",
  R6: "Remove this rule? svapna will ask again before this runs.",
  R7: "Remove this rule? What it stops or asks about may then run without asking.",
  R8: ["Remove", "Cancel"] as const,
  R9: "That rule was already removed.",
  R10: [
    "Add a rule",
    "Deny",
    "Ask",
    "Command words",
    "Path pattern",
    "Add",
  ] as const,
  R11: "Rules that allow come only from your answers to prompts.",
  R12: "svapna can't use this pattern.",
  R13: "Fix or acknowledge the rules change above before editing rules.",
  R14: [
    "Built in",
    "Secret files such as .env are denied unless you unblock one.",
    "svapna's own folder and this project's settings always ask before a change.",
    "Writes outside the chat's private copy always ask.",
  ] as const,
  R15: "No rules yet.",
  R16: "The rules changed while you were editing. Here they are now.",
  C1: "Set up checks for this project?",
  C2: "svapna reads a little of the repo, at most 8 model calls, and drafts checks for you to review. Nothing is saved until you accept.",
  C3: ["Set up", "Skip"] as const,
  C4: "Acknowledge the change to this project's settings first.",
  C5: [
    "svapna already drafted settings for this project.",
    "Review the draft",
  ] as const,
  C6: "svapna can't read this project's settings file. Fix it first.",
  B1: "Setting up checks",
  B2: (p: string) =>
    `This chat drafts checks for ${p}. It doesn't take messages.`,
  B3: [
    "svapna gave the setup run a list of the project's files",
    "svapna told the setup run to finish its draft",
  ] as const,
  B4: (counts: string) =>
    `svapna drafted settings for this project: ${counts}.`,
  B4b: "svapna found nothing to suggest for this project. You can still set it up by hand.",
  B5: "Review the draft",
  B6: "The setup run ended without a draft. You can run it again from this project's settings.",
  B6a: "The setup run couldn't start. You can run it again from this project's settings.",
  F1: (p: string) => `Settings drafted for ${p}`,
  F2: "suggested by svapna",
  F3: ["Edit", "Remove", "Add your own"] as const,
  F4: "The result does what I asked",
  F5: "With no criteria, no completion judge runs.",
  F6: "More settings",
  F7: (shell: string) => `These commands run in ${shell} on this PC.`,
  F7a: "svapna couldn't tell which shell runs these commands.",
  F8: "Checks run code the agent changed, without asking you, each time the agent says a task is done.",
  F9: ["Accept", "Skip", "Close"] as const,
  F10: "This project's settings changed since the draft opened. Reload to start from them; your ticks stay.",
  I1: "Preparing the workspace: installing",
  I2: "Stop install",
  I3: {
    changed: (n: string) =>
      `The install ran and changed ${n} files, kept in their own commit.`,
    changedOne: "The install ran and changed 1 file, kept in its own commit.",
    ran: "The install ran.",
    failed: (n: string) => `The install failed (exit code ${n}).`,
    timedOut: "The install stopped after 10 minutes.",
    couldNotStart: "The install couldn't start.",
    stopped: "You stopped the install.",
    cutOff: "A restart cut the install off.",
    jobNotEmpty: "The install failed: a process it started wouldn't stop.",
    configHeld:
      "svapna didn't run the install, because this project's settings wait for your acknowledgement.",
    autoPending:
      "svapna didn't run the install, because Auto can't run it yet.",
  },
  I3a: "The install ended in a way this version of svapna doesn't recognise.",
  I4: "The chat goes on without it, and the agent can run it itself.",
  I5: {
    copied: (n: string, size: string) => `${n} ignored files copied, ${size}`,
    copiedOne: (size: string) => `1 ignored file copied, ${size}`,
    held: "No ignored files were copied, because this project's settings wait for your acknowledgement.",
    more: (n: string) => `and ${n} more not listed`,
  },
  I6: {
    sizeCap: "over the 200 MB limit",
    countCap: "over the 20,000-file limit",
    notIgnored: "not ignored in the private copy",
    copyStopped: "copying stopped",
    ioError: "couldn't be copied",
  },
  I6a: "a reason this version of svapna doesn't recognise",
  I7: ["Changed by the install", "Put back after the install"] as const,
  I8: (n: string) => `${n} items left out by the copy limits`,
  I8one: "1 item left out by the copy limits",
  I9: "Copying stopped at the time limit; the rest wasn't copied.",
  I10: "svapna couldn't list this project's ignored files, so none were copied.",
  I11: "svapna left a copied ignored file out of the commit",
  G1: {
    running: "Running the checks",
    tests: (name: string, i: string, n: string) =>
      `Running tests: ${name} (${i} of ${n})`,
    constraints: (name: string, i: string, n: string) =>
      `Running constraints: ${name} (${i} of ${n})`,
    judge: "The completion judge is checking the result",
  },
  G3: (n: string) => `Checks still fail after ${n} tries`,
  G3one: "Checks still fail after 1 try",
  G4: ["Let it try again", "Mark done anyway", "Keep working"] as const,
  G5: "svapna couldn't get a plan from the agent.",
  G6: [
    "You let the agent try again",
    "You marked the task done anyway",
    "You kept working",
    "No longer waiting",
  ] as const,
  G7: [
    "This card isn't waiting any more.",
    "The agent is busy. Try again when it stops.",
  ] as const,
  G8: [
    "You let the agent try the checks again",
    "svapna asked the agent for a plan",
  ] as const,
  G9: {
    testsPassed: "Tests passed",
    testsFailed: (name: string) => `Tests failed: ${name}`,
    testsNotRun: "Tests not run: you declined a check",
    constraintsPassed: "Constraints passed",
    constraintsFailed: (name: string) => `Constraints failed: ${name}`,
    constraintsNotRun: "Constraints not run: you declined a check",
    done: "Judge: done",
    notDone: "Judge: not done",
    stillNotDone: "Judge: still not done",
    notSure: "Judge: not sure",
    couldNotRun: "Judge couldn't run",
    stopped: "Judge stopped",
    after: (n: string) => `after ${n} failed runs`,
    afterOne: "after 1 failed run",
  },
  G9a: {
    passed: "passed",
    failed: (code: string) => `failed (exit code ${code})`,
    timedOut: "timed out",
    couldNotStart: "couldn't start",
    stopped: "stopped",
  },
  G9b: "A check svapna can't describe ran",
  G10: ["Changed by the checks", "The completion judge says:"] as const,
  G11: "You changed this project's checks while this task was open.",
  G12: (calls: string, input: string, cached: string, out: string) =>
    `Completion judge: ${calls} calls · ${input} in (${cached} cached) · ${out} out`,
  G12one: (input: string, cached: string, out: string) =>
    `Completion judge: 1 call · ${input} in (${cached} cached) · ${out} out`,
  G13: "checks failed: completion judge",
  G2: (name: string, layer: string) =>
    `This is the project's check ${name} (${layer}).`,
  V1: [
    (folder: string) =>
      `This task waits for your review before it goes into ${folder}.`,
    (folder: string) =>
      `These tasks wait for your review before they go into ${folder}.`,
  ] as const,
  V2: "Open each flagged section, then bring this back.",
  V2a: "Open the change, then bring this back.",
  V3: {
    criticalPath: "Touches a critical path",
    testChange: "Changes tests or check config",
    agentWrite: "An agent action you allowed wrote this project's settings",
    outside:
      "This project's settings were changed outside svapna during the task",
    riskyPath: "Touches files tools may run",
    copiedPathLeftOut: "A copied ignored file was left out of the commit",
    disputed: "The completion judge doubted the task is done",
    couldNotRun: "The completion judge couldn't run",
    layerNotRun: (layer: string) =>
      `You declined a check, so ${layer} didn't run`,
    configHeld: "This project's settings wait for your acknowledgement",
    failedRuns: (n: string) => `The checks failed ${n} times`,
    judgeNotDone: "The completion judge said it wasn't done",
    judgeUnsure: "The completion judge wasn't sure",
    thirdBlock: "The judge blocked 3 or more actions",
    agent: "The agent asked for this review",
    minimum: {
      approve: "This project's settings ask you to approve every change",
      inspect: "This project's settings ask you to look at every change",
    },
    other: "svapna holds this for review",
  },
  V4: "The agent says:",
  V5: [
    "Critical paths",
    "Weakened tests",
    "Tests and check config",
    "Files tools may run",
    "Changed by the checks",
    "Other changed files",
    "Show the whole change",
  ] as const,
  V6: "Open this before bringing back.",
  V7: (n: string) => `${n} files`,
  V7one: "1 file",
  V7a: (n: string) => `and at least ${n} more`,
  V7b: (n: string) =>
    `At least ${n} more files aren't listed here. Bring back writes them too.`,
  V7b1: "At least 1 more file isn't listed here. Bring back writes it too.",
  V8: [
    "Binary file",
    "Secret file, hidden",
    "Show this file",
    "Cut here: the rest is too long to show.",
    "This file isn't in the change.",
    "svapna couldn't load this diff.",
  ] as const,
  V9a: "Open the change to bring this back.",
  V10: ["Bring back", "Keep in the private copy"] as const,
  V11: "To ask for changes, write in the chat below.",
  V12: [
    "You chose to bring this back",
    "Kept in the private copy",
    "Replaced by the review below",
  ] as const,
  V13: [
    "Open every flagged section first.",
    "This review isn't waiting any more.",
    "The agent is busy. Try again when it stops.",
  ] as const,
  V13a: "Open the change first.",
  V14: ["Waiting for your review below", "Kept in the private copy"] as const,
  V14a: "Not brought back yet",
  V15: "You can answer this once the agent stops.",
  V16: {
    added: "added",
    modified: "changed",
    deleted: "deleted",
    typeChanged: "type changed",
  },
};

export const HA = "a".repeat(64);
export const HB = "b".repeat(64);
export const HC = "c".repeat(64);
export const F1 = "C:\\tmp\\home\\projects\\p1.config.toml";
export const F2 = "C:\\tmp\\home\\projects\\p2.config.toml";
export const RF1 = "C:\\tmp\\home\\projects\\p1.rules.toml";

export const HS = "a\u202Eb\u200Bc <b>x</b> [a](http://x)";
export const HS_SHOWN = "a<U+202E>b<U+200B>c <b>x</b> [a](http://x)";
export const HSL = "line1\r\nline2\u202E\nline3";
export const HSL_SHOWN = "line1<U+000D>\nline2<U+202E>\nline3";
// A Windows folder name can't hold HS's slashes or angle brackets.
export const HS_NAME = "a\u202Eb\u200Bc **d** [a](x)";
export const HS_NAME_SHOWN = "a<U+202E>b<U+200B>c **d** [a](x)";

// P2.6 P2 for the characters these cases use, written apart from escape.ts.
export function esc(s: string, oneLine = false): string {
  return Array.from(s)
    .map((ch) => {
      const hidden =
        "\r\u200B\u202E\u2066\u00A0\uFEFF".includes(ch) ||
        (oneLine && (ch === "\n" || ch === "\t"));
      return hidden
        ? `<U+${(ch.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}>`
        : ch;
    })
    .join("");
}

// mulberry32, a fixed seed.
export function randomStrings(count: number): string[] {
  let seed = 0x09a;
  const roll = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const alphabet = [
    ...Array.from("abz09 <>[]()*_`&\"'/\r\n\t\u200B\u202E\u2066\u00A0\uFEFF"),
    "😀",
    "<b>",
    "](http://x)",
    "<img src=x>",
  ];
  return Array.from({ length: count }, (_, i) =>
    [
      `${String(i)}:`,
      ...Array.from(
        { length: 1 + Math.floor(roll() * 12) },
        () => alphabet[Math.floor(roll() * alphabet.length)],
      ),
    ].join(""),
  );
}

export const DEF: ProjectConfig = {
  test: [],
  constraint: [],
  criteria: "",
  testFiles: [],
  checkConfig: [],
  criticalPaths: [],
  copyIgnored: [],
  install: "",
  defaultMode: "ask",
  gateRetries: 2,
  escalation: "ask",
  reviewMinimum: "auto",
};

export function check(
  name: string,
  command: string,
  folder = ".",
  timeoutMinutes = 10,
): ProjectCheck {
  return { name, command, folder, timeoutMinutes };
}

export const CFG_A: ProjectConfig = {
  ...DEF,
  test: [check("unit", "pnpm test"), check("e2e", "pnpm e2e", "web", 20)],
  constraint: [check("types", "pnpm tsc --noEmit")],
  criteria: "Keep the public API stable.",
  testFiles: ["tests/**"],
  checkConfig: ["jest.config.*"],
  criticalPaths: ["src/auth/**"],
  copyIgnored: [".env"],
  install: "pnpm install --frozen-lockfile",
};

export function status(
  projectId: string,
  state: ProjectConfigState,
  o: Partial<ProjectConfigStatusParams> = {},
): ProjectConfigStatusParams {
  return {
    projectId,
    state,
    exists: true,
    hash: HA,
    file: projectId === "p1" ? F1 : F2,
    unknownKeys: [],
    ...(state === "changedOutside" ? { changes: [] } : {}),
    ...o,
  };
}

export function cfgStatus(
  projectId: string,
  state: ProjectConfigState,
  o: Partial<ProjectConfigStatusParams> = {},
): BatchItem {
  return note("projectConfig.status", status(projectId, state, o));
}

export function change(o: Partial<ConfigChange>): ConfigChange {
  return { field: "test", change: "changed", ...o };
}

export function ruleView(o: Partial<RuleView>): RuleView {
  return {
    ruleId: "r0",
    verdict: "allow",
    class: "shell",
    display: "allow x",
    interpreter: null,
    ...o,
  };
}

export const RA1 = ruleView({
  ruleId: "r1",
  display: "allow npm test",
  exact: true,
  createdAt: "2026-12-01T10:00:00Z",
});
export const RA2 = ruleView({
  ruleId: "ra2",
  display: "allow python *",
  exact: false,
  createdAt: "2026-12-02T10:00:00Z",
  interpreter: "python",
});
export const RD1 = ruleView({
  ruleId: "rd1",
  verdict: "deny",
  class: "write",
  display: "deny write secrets/**",
  createdAt: "2026-12-03T10:00:00Z",
});
export const RK1 = ruleView({
  ruleId: "rk1",
  verdict: "ask",
  class: "read",
  display: "ask read docs/**",
  createdAt: "2026-12-04T10:00:00Z",
});
export const RL: RulesListResult = {
  state: "ok",
  hash: HC,
  file: RF1,
  rules: [RA1, RA2, RD1, RK1],
};

export function o9Info(
  chatId: "c1" | "c2" | "c3",
  patch: Partial<ChatInfo> = {},
): ChatInfo {
  const alpha = chatId !== "c3";
  const path = alpha ? "C:\\work\\alpha" : "C:\\work\\beta";
  return {
    ...chatInfo(chatId, "idle", chatId === "c1" ? 0 : 16),
    projectId: alpha ? "p1" : "p2",
    folder: path,
    projectPath: path,
    title: chatId === "c1" ? null : alpha ? "alpha" : "beta",
    workspaceState: "ready",
    autoNoticeVersion: V,
    ...patch,
  };
}

export const PROP: ProjectConfigProposal = {
  test: [
    { name: "unit", command: "pnpm test" },
    { name: "lint", command: "pnpm lint" },
  ],
  constraint: [{ name: "types", command: "pnpm tsc --noEmit" }],
  testFiles: ["tests/**", "**/*.spec.ts"],
  checkConfig: ["jest.config.*"],
  criticalPaths: ["src/auth/**"],
  install: "pnpm install",
  copyIgnored: [".env"],
};

export const PROP0: ProjectConfigProposal = {
  test: [],
  constraint: [],
  testFiles: [],
  checkConfig: [],
  criticalPaths: [],
  install: null,
  copyIgnored: [],
};

export function noteEv(
  kind: "onboardingListing" | "onboardingLastCall",
  words: string,
): ChatEvent {
  return { type: "harnessNote", taskId: "to", kind, text: words };
}

export function proposalEv(proposal: ProjectConfigProposal): ChatEvent {
  return { type: "onboardingProposal", taskId: "to", callId: "ko", proposal };
}

// O7 R9's records of a run that proposed.
export function drafted(proposal: ProjectConfigProposal = PROP): ChatEvent[] {
  return [
    noteEv("onboardingListing", "src/main.rs"),
    { type: "taskState", taskId: "to", state: "running" },
    noteEv("onboardingLastCall", "Finish now."),
    proposalEv(proposal),
    {
      type: "taskFinished",
      taskId: "to",
      by: "agent",
      closedAs: "done",
      filesChanged: 0,
      checks: "noneRan",
      flags: [],
    },
  ];
}

export function o1Info(patch: Partial<ChatInfo> = {}): ChatInfo {
  return {
    ...o9Info("c1"),
    chatId: "o1",
    kind: "onboarding",
    title: null,
    lastSeq: 5,
    createdAt: "2026-11-29T09:00:00Z",
    ...patch,
  };
}

// The daemon's side: what `projectConfig.get` and `rules.list` answer now, edited by a case as it goes.
export interface Server {
  configs: Record<string, ProjectConfigGetResult>;
  rules: Record<string, RulesListResult>;
}

export type Setup9 = Setup & { srv: Server };

export interface Opts {
  chats?: ChatInfo[];
  open?: string | null;
  availability?: string | undefined;
  shell?: string | undefined;
  stored?: Record<string, ChatEvent[]>;
  p1?: ProjectConfig;
  p2?: ProjectConfig;
  configure?: (fr: FakeRelay, srv: Server) => void;
  dreams?: boolean;
}

export const WRITES: readonly AllowedMethod[] = [
  "projectConfig.set",
  "projectConfig.acknowledge",
  "rules.add",
  "rules.remove",
  "rules.acknowledge",
  "onboarding.start",
  "autoNotice.acknowledge",
  "gate.answer",
  "plan.accept",
  "review.answer",
  "task.markDone",
  "task.close",
  "task.discard",
  "task.bringBack",
  "chat.setMode",
];

const setups: Setup9[] = [];
let userActs = false;
let unasked: string[] = [];

export async function open9(o: Opts = {}): Promise<Setup9> {
  const srv: Server = {
    configs: {
      p1: {
        status: status("p1", "ok", { exists: false, hash: null }),
        config: o.p1 ?? DEF,
      },
      p2: { status: status("p2", "ok"), config: o.p2 ?? CFG_A },
    },
    rules: {
      p1: RL,
      p2: { state: "ok", hash: null, file: RF1, rules: [] },
    },
  };
  const chats = o.chats ?? [o9Info("c1"), o9Info("c2"), o9Info("c3")];
  const configure = (fr: FakeRelay): void => {
    fr.chats = chats;
    fr.availability = "availability" in o ? o.availability : "on";
    fr.shell = "shell" in o ? o.shell : "gitBash";
    fr.on("chat.subscribe", (p) => {
      const id = p.chatId as string;
      const events = o.stored?.[id];
      if (events === undefined) {
        return { lastSeq: chats.find((c) => c.chatId === id)?.lastSeq ?? 0 };
      }
      const from = p.afterSeq as number;
      const items = events.map((e, i) => ev(id, i + 1, e)).slice(from);
      queueMicrotask(() => {
        if (items.length > 0) {
          fr.push(items);
        }
      });
      return { lastSeq: events.length };
    });
    fr.on("projectConfig.get", (p) => srv.configs[p.projectId as string]);
    fr.on("rules.list", (p) => srv.rules[p.projectId as string]);
    fr.on("projectConfig.set", (p) => {
      const id = p.projectId as string;
      srv.configs[id] = {
        status: status(id, "ok", { hash: HB }),
        config: p.config as ProjectConfig,
      };
      return { hash: HB };
    });
    const send = fr.daemonRequest.bind(fr);
    fr.daemonRequest = (method, params) => {
      const reveals = (params as { reveal?: unknown }).reveal === true;
      if (
        ((WRITES as readonly string[]).includes(method) || reveals) &&
        !userActs
      ) {
        unasked.push(method);
      }
      return send(method, params);
    };
    o.configure?.(fr, srv);
  };
  const s = await (o.dreams === undefined
    ? setup(configure)
    : setup(configure, { dreams: o.dreams }));
  const s9 = { ...s, srv };
  setups.push(s9);
  const open = o.open === undefined ? "c1" : o.open;
  if (open !== null) {
    await openChat(s, open);
    if (open !== "c1" && o.stored?.[open] === undefined) {
      await push(s, raEvents(open));
    }
  }
  neutral();
  return s9;
}

// The user's own press in another fixture's words.
export async function asUser<T>(does: () => Promise<T>): Promise<T> {
  userActs = true;
  try {
    return await does();
  } finally {
    userActs = false;
  }
}

export async function byUser(act9: () => void): Promise<void> {
  userActs = true;
  act(act9);
  await settle();
  userActs = false;
}

export async function click(el: Element): Promise<void> {
  await byUser(() => {
    (el as HTMLElement).click();
  });
}

export async function key(
  k: string,
  target: Element = document.activeElement ?? document.body,
): Promise<void> {
  await byUser(() => {
    fireEvent.keyDown(target, { key: k });
    fireEvent.keyUp(target, { key: k });
  });
}

export async function fill(el: Element, value: string): Promise<void> {
  act(() => {
    fireEvent.change(el, { target: { value } });
  });
  await settle();
}

export function sent(
  s: Setup,
  method: AllowedMethod,
): Record<string, unknown>[] {
  return s.fr.requests(method);
}

export function nothingWritten(s: Setup): void {
  for (const m of WRITES) {
    expect(sent(s, m)).toEqual([]);
  }
}

export function button(
  root: ParentNode,
  name: string,
  at = 0,
): HTMLButtonElement {
  return must(buttons(root, name)[at]);
}

export function buttons(root: ParentNode, name: string): HTMLButtonElement[] {
  return Array.from(root.querySelectorAll("button")).filter(
    (b) => (b.getAttribute("aria-label") ?? b.textContent).trim() === name,
  );
}

export function gear(name: string): HTMLButtonElement {
  return button(must(document.querySelector("nav.sidebar")), COPY.S1(name));
}

export function pages(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>("section.settings"));
}

export function page(): HTMLElement {
  return must(pages()[0]);
}

// The setup card above the open chat's composer.
export function setupCard(): HTMLElement | null {
  return within(document.body).queryByRole("group", { name: COPY.C1 });
}

export function composerBox(): Element | null {
  return document.querySelector(".composer textarea");
}

export function chatRow(chatId: string): Element {
  return must(document.querySelector(`[data-chat="${chatId}"] .chat-row`));
}

export async function openPage(name: string): Promise<HTMLElement> {
  await click(gear(name));
  return page();
}

export function group(name: string, root = page()): HTMLElement {
  return within(root).getByRole("group", { name });
}

// A labelled control: the page's own, or the `at`th in a list.
export function field(
  label: string,
  root: HTMLElement = page(),
  at = 0,
): HTMLInputElement | HTMLTextAreaElement {
  return must(within(root).getAllByLabelText(label, { exact: true })[at]) as
    HTMLInputElement | HTMLTextAreaElement;
}

// The line that sits at a control, tied to it for a screen reader.
export function lineAt(el: Element): string | null {
  const id = el.getAttribute("aria-describedby");
  return id === null ? null : must(document.getElementById(id)).textContent;
}

export function picked(knob: string): string | null {
  const on = group(knob).querySelector<HTMLInputElement>("input:checked");
  return on?.closest("label")?.textContent ?? null;
}

export function choices(knob: string, root = page()): HTMLInputElement[] {
  return Array.from(group(knob, root).querySelectorAll("input"));
}

export function choice(
  knob: string,
  label: string,
  root = page(),
): HTMLInputElement {
  return must(
    choices(knob, root).find((i) => i.closest("label")?.textContent === label),
  );
}

export function save(): HTMLButtonElement {
  return button(must(page().querySelector(".save-bar")), COPY.S34[0]);
}

export function lastSet(s: Setup): Record<string, unknown> {
  const all = sent(s, "projectConfig.set");
  return must(all[all.length - 1]);
}

export function lastConfig(s: Setup): ProjectConfig {
  return lastSet(s).config as ProjectConfig;
}

export async function retries(n: number): Promise<void> {
  await fill(field(COPY.S23), String(n));
}

export const UP = conn("connected", { daemon: HELLO, notice: null });

export const ASKED: ChatEvent = {
  type: "userMessage",
  messageId: "u1",
  spans: [{ text: "fix it", origin: "typed" }],
};

export const START: ChatEvent[] = [
  ASKED,
  { type: "taskState", taskId: "t1", state: "running" },
];

export function gStarted(run = 1, taskId = "t1"): ChatEvent {
  return { type: "gateStarted", taskId, run, callId: "f1" };
}

export function checked(name: string, o: Partial<GateCheck> = {}): GateCheck {
  return { name, result: "passed", durationMs: 1200, ...o };
}

export const LT_P: GateLayer = {
  layer: "tests",
  state: "passed",
  checks: [checked("unit"), checked("e2e", { durationMs: 65_000 })],
};

export const LC_F: GateLayer = {
  layer: "constraints",
  state: "failed",
  checks: [
    checked("types", { result: "failed", exitCode: 2, durationMs: 3000 }),
  ],
};

export function LJ(
  state: GateLayer["state"],
  verdict?: Partial<CompletionVerdict>,
): GateLayer {
  return {
    layer: "completion",
    state,
    checks: [],
    ...(verdict === undefined
      ? {}
      : { verdict: { result: "done", model: "zq-model", ...verdict } }),
  };
}

export function gateOf(o: Partial<TaskGate> = {}): TaskGate {
  return {
    runs: 3,
    failedRuns: 0,
    last: "passed",
    layers: [LT_P],
    changedByChecks: [],
    surface: null,
    ...o,
  };
}

export function finishedG(
  o: Partial<Extract<ChatEvent, { type: "taskFinished" }>> = {},
): ChatEvent {
  return {
    type: "taskFinished",
    taskId: "t1",
    by: "agent",
    closedAs: "done",
    filesChanged: 2,
    checks: "ran",
    flags: [],
    ...o,
  };
}

// c3 (Ask, project beta) with `events` stored, opened and replayed.
export async function openC3(
  events: ChatEvent[],
  state: ChatState = "idle",
  o: Opts = {},
  info: Partial<ChatInfo> = {},
): Promise<Setup9> {
  return open9({
    chats: [
      o9Info("c1"),
      o9Info("c3", {
        state,
        openTask: true,
        lastSeq: events.length,
        ...info,
      }),
    ],
    stored: { c3: events },
    open: "c3",
    ...o,
  });
}

export function lastSeq(s: Setup9): number {
  return must(s.store.getSnapshot().views.c3).lastSeq;
}

export async function tell(s: Setup9, ...events: ChatEvent[]): Promise<void> {
  const from = lastSeq(s) + 1;
  await push(
    s,
    events.map((e, i) => ev("c3", from + i, e)),
  );
}

export async function turns(s: Setup9, state: ChatState): Promise<void> {
  await push(s, [stateChanged("c3", state, lastSeq(s))]);
}

// The innermost element whose text is exactly `s`.
export function exact(root: Element, s: string): Element {
  const all = Array.from(root.querySelectorAll("*")).filter(
    (e) => e.textContent === s,
  );
  return must(all[all.length - 1]);
}

// UI-1 HC1: the one line above a composer, over B-2's line or at the draft form's top.
export function paneLine(root: ParentNode = chatPane()): HTMLElement | null {
  const all = root.querySelectorAll<HTMLElement>(".held-line");
  expect(all.length).toBeLessThan(2);
  return all[0] ?? null;
}

// What DF3 and DF4 ask, or null.
export function asking(): HTMLElement | null {
  return document.querySelector<HTMLElement>('[role="alertdialog"]');
}

// The held card on the settings page (UI-1 HC2), never the status line's one line.
export function held(root: ParentNode = page()): HTMLElement | null {
  return root.querySelector<HTMLElement>(".held-config");
}

export function chatPane(): HTMLElement {
  return must(document.querySelector<HTMLElement>("section.chat"));
}

export function heldLines(): HTMLElement[] {
  return Array.from(
    must(document.querySelector("footer.statusbar")).querySelectorAll(
      ".held-line",
    ),
  );
}

export function text(el: Element | null): string {
  return must(el).textContent.replace(/\s+/g, " ").trim();
}

export function plainText(el: Element): void {
  expect(el.querySelectorAll("a, b, strong, em, i, img, script")).toHaveLength(
    0,
  );
}

export function wsNote(
  chatId: string,
  o: Partial<ChatWorkspaceParams> = {},
): BatchItem {
  return note("chat.workspace", {
    chatId,
    state: "ready",
    kind: "clone",
    path: "C:\\home\\w\\c1",
    branch: "svapna/c1",
    ...o,
  });
}

export function install(o: Partial<InstallResult> = {}): InstallResult {
  return {
    outcome: "passed",
    changed: [],
    changedMore: 0,
    reset: [],
    resetMore: 0,
    flags: [],
    ...o,
  };
}

const RAW =
  /changedOutside|unreadable|configHeld|configUnreadable|hashMismatch|invalidConfig|invalidRule|rulesHeld|rulesUnreadable|unknownProject|unknownRule|jobNotEmpty|autoPending|copiedPathLeftOut|onboardingLimit|onboardingRunning|projectAskPending|ioError|timedOut|listFailed|couldNotStart|couldNotRun|cutOff|notDone|noneRan|tryAgain|keepWorking|unknownCard|chatBusy|workspaceBusy|commitFailed|shuttingDown|sectionsNotOpened|unknownPath|badChoice|keepNeedsAll|pathConflict|readOnly|bringBack|criticalPath|testChange|riskyPath|layerNotRun|agentWrite|failedRuns|judgeNotDone|judgeUnsure|thirdBlock|weakenedTests|changedByChecks|typeChanged|-3260\d|undefined|\[object/;

export function windowChecks9(): void {
  const shown = shownText();
  expect(shown).not.toMatch(/Always allow/i);
  expect(overclaims(shown)).toBeNull();
  expect(shown).not.toMatch(RAW);
}

// Ends one window inside a case with the shared checks, then empties the DOM for the next.
export function next(): void {
  windowChecks9();
  cleanup();
}

// The component env plus KC, NW and NO for every window a case made; `commands` are the ones a file's cases also expect.
export function useO9Env(commands: string[] = []): void {
  useComponentEnv();
  beforeEach(() => {
    setups.length = 0;
    unasked = [];
    userActs = false;
  });
  afterEach(() => {
    expect(unasked).toEqual([]);
    for (const s of setups) {
      for (const c of s.fr.calls) {
        expect([
          "daemon_request",
          "daemon_status",
          "attach_events",
          "ack_events",
          ...commands,
        ]).toContain(c.cmd);
        if (c.cmd === "daemon_request") {
          expect(ALLOWED_METHODS as readonly string[]).toContain(c.method);
        }
      }
    }
    if (setups.length > 0) {
      windowChecks9();
    }
  });
}

export async function readRepo(rel: string): Promise<string> {
  const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as {
    readFileSync: (path: URL, encoding: "utf8") => string;
  };
  const path = "../../../" + rel;
  return fs.readFileSync(new URL(path, import.meta.url), "utf8");
}
