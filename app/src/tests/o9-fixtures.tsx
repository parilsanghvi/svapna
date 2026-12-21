// O9 fixtures, builders and shared checks (o9-app-tests.md "Conventions used by every case"); COPY holds the Appendix's strings by id, never read from copy.ts.
import { act, cleanup, fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, expect } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatWorkspaceParams } from "../generated/ChatWorkspaceParams";
import type { ConfigChange } from "../generated/ConfigChange";
import type { InstallResult } from "../generated/InstallResult";
import type { ProjectCheck } from "../generated/ProjectCheck";
import type { ProjectConfig } from "../generated/ProjectConfig";
import type { ProjectConfigGetResult } from "../generated/ProjectConfigGetResult";
import type { ProjectConfigState } from "../generated/ProjectConfigState";
import type { ProjectConfigStatusParams } from "../generated/ProjectConfigStatusParams";
import type { RuleView } from "../generated/RuleView";
import type { RulesListResult } from "../generated/RulesListResult";
import { ALLOWED_METHODS } from "../relay/types";
import type { BatchItem } from "../relay/types";
import { V, must, neutral, overclaims } from "./a4-fixtures";
import {
  type FakeRelay,
  type Setup,
  chatInfo,
  note,
  openChat,
  push,
  raEvents,
  settle,
  setup,
  shownText,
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
  H9: [
    (p: string) =>
      `The settings for ${p} were changed outside svapna and wait for your acknowledgement.`,
    (p: string) => `svapna can't read the settings for ${p}.`,
  ] as const,
  H10: "Open settings",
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
  I7: ["Changed by the install", "Put back after the install"] as const,
  I8: (n: string) => `${n} items left out by the copy limits`,
  I8one: "1 item left out by the copy limits",
  I9: "Copying stopped at the time limit; the rest wasn't copied.",
  I10: "svapna couldn't list this project's ignored files, so none were copied.",
  I11: "svapna left a copied ignored file out of the commit",
};

export const HA = "a".repeat(64);
export const HB = "b".repeat(64);
export const HC = "c".repeat(64);
export const F1 = "C:\\tmp\\home\\projects\\p1.config.toml";
export const F2 = "C:\\tmp\\home\\projects\\p2.config.toml";
export const RF1 = "C:\\tmp\\home\\projects\\p1.rules.toml";

export const HS = "a\u202Eb\u200Bc <b>x</b> [a](http://x)";
export const HS_SHOWN = "a<U+202E>b<U+200B>c <b>x</b> [a](http://x)";
// A Windows folder name can't hold HS's slashes or angle brackets.
export const HS_NAME = "a\u202Eb\u200Bc **d** [a](x)";
export const HS_NAME_SHOWN = "a<U+202E>b<U+200B>c **d** [a](x)";

// P2.6 P2 for the characters these cases use, written apart from escape.ts.
export function esc(s: string, oneLine = false): string {
  return Array.from(s)
    .map((ch) => {
      const hidden =
        "\r\u200B\u202E\u2066\u00A0\uFEFF".includes(ch) ||
        (oneLine && ch === "\n");
      return hidden
        ? `<U+${(ch.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}>`
        : ch;
    })
    .join("");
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
    workspaceState: "ready",
    autoNoticeVersion: V,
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
  p1?: ProjectConfig;
  p2?: ProjectConfig;
  configure?: (fr: FakeRelay, srv: Server) => void;
}

export const WRITES = [
  "projectConfig.set",
  "projectConfig.acknowledge",
  "rules.add",
  "rules.remove",
  "rules.acknowledge",
  "onboarding.start",
  "autoNotice.acknowledge",
  "gate.answer",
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
  const s = await setup((fr) => {
    fr.chats = chats;
    fr.availability = "availability" in o ? o.availability : "on";
    fr.on("chat.subscribe", (p) => ({
      lastSeq: chats.find((c) => c.chatId === p.chatId)?.lastSeq ?? 0,
    }));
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
      if (WRITES.includes(method) && !userActs) {
        unasked.push(method);
      }
      return send(method, params);
    };
    o.configure?.(fr, srv);
  });
  const s9 = { ...s, srv };
  setups.push(s9);
  const open = o.open === undefined ? "c1" : o.open;
  if (open !== null) {
    await openChat(s, open);
    if (open !== "c1") {
      await push(s, raEvents(open));
    }
  }
  neutral();
  return s9;
}

async function byUser(act9: () => void): Promise<void> {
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

export function sent(s: Setup, method: string): Record<string, unknown>[] {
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
  return button(page(), COPY.S34[0]);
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

// The held card in the page or above the composer, never the status line's one line.
export function held(root: ParentNode = page()): HTMLElement | null {
  return root.querySelector<HTMLElement>(".held-config");
}

export function chatPane(): HTMLElement {
  return must(document.querySelector<HTMLElement>("section.chat"));
}

export function heldLines(): HTMLElement[] {
  return Array.from(
    must(document.querySelector("footer.statusbar")).querySelectorAll(
      ".held-config",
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
  /changedOutside|unreadable|configHeld|configUnreadable|hashMismatch|invalidConfig|invalidRule|rulesHeld|rulesUnreadable|unknownProject|unknownRule|jobNotEmpty|autoPending|copiedPathLeftOut|ioError|timedOut|listFailed|couldNotStart|cutOff|-3260\d|undefined|\[object/;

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

// The component env plus KC, NW and NO for every window a case made.
export function useO9Env(): void {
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
