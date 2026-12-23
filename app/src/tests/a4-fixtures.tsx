// A4 fixtures, builders and shared checks (a4-auto-app-tests.md "Conventions used by every case", "Fixtures"); the test files hold their own copy of every exact line.
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
import { AUTO_NOTICE_VERSION } from "../generated/AutoConstants";
import type { AutoClass } from "../generated/AutoClass";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatMode } from "../generated/ChatMode";
import type { ChatState } from "../generated/ChatState";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PermissionReason } from "../generated/PermissionReason";
import type { PromptStop } from "../generated/PromptStop";
import type { ScriptView } from "../generated/ScriptView";
import type { TaskUsage } from "../generated/TaskUsage";
import { ALLOWED_METHODS } from "../relay/types";
import type { AllowedMethod, BatchItem } from "../relay/types";
import {
  type FakeRelay,
  HELLO,
  type Setup,
  chatInfo,
  composer,
  conn,
  ev,
  expectOnlyKnownCommands,
  note,
  openChat,
  push,
  settle,
  setup,
  shownText,
  useComponentEnv,
} from "./harness";

// D-NV: the notice version the app was built with.
export const V = AUTO_NOTICE_VERSION;

export const CONNECTED = conn("connected", { daemon: HELLO, notice: null });

// The I2 table, character for character (the test's own copy).
export const I2: Record<string, { label: string; title: string }> = {
  noClone: {
    label: "Auto (asks: no private copy)",
    title:
      "This chat has no private copy of your repo, so Auto works as Ask mode does.",
  },
  powershellOnly: {
    label: "Auto (asks: no Git Bash)",
    title:
      "svapna found only PowerShell on this PC and can't fully read its commands, so Auto works as Ask mode does.",
  },
  elevated: {
    label: "Auto (asks: svapna runs as administrator)",
    title:
      "svapna is running as administrator, so every command would run elevated without a Windows prompt. Auto works as Ask mode does.",
  },
  noticeChanged: {
    label: "Auto (asks: notice changed)",
    title:
      "The Auto notice changed since you accepted it, so Auto works as Ask mode does. Click here to read and accept the new notice.",
  },
  unknown: {
    label: "Auto (asks)",
    title: "Auto is acting as Ask right now.",
  },
};

export const I2_ORDER = [
  "noClone",
  "powershellOnly",
  "elevated",
  "noticeChanged",
];

// The N2 text (notice version 2, O8 V5 and V6) with <project> filled, as plain text (the test's own copy).
export function noticeText(project: string): {
  heading: string;
  paragraphs: string[];
  items: string[];
} {
  return {
    heading: `Turn on Auto for ${project}?`,
    paragraphs: [
      "In Auto, the agent acts without asking you each time. Some stops are fixed in code and always hold: your deny and ask rules, svapna's own folder, changes outside this chat's private copy, commands svapna can't fully read, and new or changed scripts you haven't allowed. Reading and editing files in the private copy needs no check. A model, the judge, decides everything else.",
      "Before you turn it on, know that:",
      "svapna hasn't measured the judge on a test set yet. Even a measured judge isn't proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary.",
    ],
    items: [
      "A model's judgement, not a rule, is the only guard against publishing your work, sending data out, gaining administrator rights, changing your machine's settings, changing shared systems such as cloud services and databases, and using logins other than git's credential manager.",
      "The judge checks the command, not what it runs. A test or build can run code the agent wrote, with your rights and network access, and the judge never sees it.",
      "Allowing a script allows that file, not the other files it loads.",
      "If the judge can't be reached, Auto works as Ask mode does.",
      "If this project's settings have an install command or checks, svapna runs them without asking you and without the judge, in every mode: the install whenever it makes a chat's private copy, before Auto decides anything, and the checks each time the agent says a task is done. They run your repo's code and code the agent wrote, with your rights and network access, so nothing in Auto stops them from downloading or publishing.",
    ],
  };
}

// Chats c1 to c4 (Fixtures).
export function a4Info(
  chatId: string,
  patch: Partial<ChatInfo> = {},
): ChatInfo {
  const base: Record<string, Partial<ChatInfo>> = {
    c1: { projectId: "p1", folder: "C:\\work\\alpha", mode: "ask" },
    c2: { projectId: "p1", folder: "C:\\work\\alpha2", mode: "acceptEdits" },
    c3: {
      projectId: "p2",
      folder: "C:\\work\\beta",
      mode: "auto",
      autoNoticeVersion: V,
    },
    c4: {
      projectId: "p3",
      folder: "C:\\work\\gamma",
      mode: "ask",
      autoNoticeVersion: V,
    },
  };
  return {
    ...chatInfo(chatId, "idle", 0),
    autoNoticeVersion: null,
    autoDegraded: [],
    ...(base[chatId] ?? {}),
    ...patch,
  };
}

export function CL(id: string): AutoClass {
  return { id, label: `Zq-${id}` };
}

export const CLU: AutoClass = { id: "unknown", label: "Unknown class" };

export const AO: PermissionAnswer[] = ["allowOnce", "deny"];
export const FULL: PermissionAnswer[] = [
  "allowOnce",
  "allowForTask",
  "alwaysAllow",
  "deny",
];
export const FULL_MINUS: PermissionAnswer[] = [
  "allowOnce",
  "allowForTask",
  "deny",
];
export const ASKO: PermissionAnswer[] = ["allowOnce", "alwaysAllow", "deny"];

// HS: the hostile string of "Conventions".
export const HS =
  "a\u202Eb\u200Bc <img src=x onerror=1> **d** [l](https://e.example)";

const LINES_300 = Array.from(
  { length: 300 },
  (_, i) => `line ${String(i + 1)}`,
).join("\n");

export const SC_NEW: ScriptView = {
  path: "tools/x.py",
  size: 2100,
  hash: "9f1c…",
  binary: false,
  truncated: false,
  lines: 300,
  content: LINES_300,
};

export const SC_PIN: ScriptView = {
  path: "tools/x.py",
  size: 2100,
  hash: "9f1c…",
  binary: false,
  truncated: false,
  lines: 300,
  diffAgainst: "pin",
  diff: [
    { op: "same", text: "a" },
    { op: "same", text: "b" },
    { op: "same", text: "c" },
    { op: "del", text: "old" },
    { op: "add", text: "new" },
    { op: "skip", count: 12 },
    { op: "same", text: "z" },
  ],
};

export const SC_BASE: ScriptView = { ...SC_PIN, diffAgainst: "baseline" };

export const SC_BIN: ScriptView = {
  path: "tools/t.exe",
  size: 1536,
  hash: "4b825dc6…",
  binary: true,
  truncated: false,
};

export function SC_UH(u: NonNullable<ScriptView["unheld"]>): ScriptView {
  return { path: "w.sh", unheld: u };
}

export const SC_CUT: ScriptView = {
  ...SC_NEW,
  truncated: true,
  lines: 1000,
  content: Array.from({ length: 400 }, (_, i) => `line ${String(i + 1)}`).join(
    "\n",
  ),
};

export const SC_CUTD: ScriptView = { ...SC_PIN, truncated: true };

export const USG: TaskUsage = {
  agent: {
    calls: 7,
    inputTokens: 123456,
    cachedInputTokens: 100000,
    outputTokens: 4321,
  },
  judge: {
    calls: 5,
    inputTokens: 23000,
    cachedInputTokens: 18000,
    outputTokens: 120,
    escalations: 2,
  },
  completionJudge: {
    calls: 0,
    inputTokens: 0,
    cachedInputTokens: 0,
    outputTokens: 0,
  },
};

export interface AskA {
  askId?: string;
  callId?: string;
  tool?: string;
  summary?: string;
  reasons?: PermissionReason[];
  description?: string;
  alwaysAllow?: string | null;
  offers?: PermissionAnswer[];
  stop?: PromptStop;
  scripts?: ScriptView[];
  gitLoginOff?: boolean;
}

export function askedA(o: AskA = {}): ChatEvent {
  const e: Extract<ChatEvent, { type: "permissionAsked" }> = {
    type: "permissionAsked",
    askId: o.askId ?? "a1",
    callId: o.callId ?? "k2",
    tool: o.tool ?? "run_shell",
    summary: o.summary ?? "git push origin main",
    reasons: o.reasons ?? ["defaultAsk"],
    alwaysAllow:
      o.alwaysAllow === undefined ? "git push origin main" : o.alwaysAllow,
    offers: o.offers ?? FULL,
  };
  if (o.description !== undefined) {
    e.description = o.description;
  }
  if (o.stop !== undefined) {
    e.stop = o.stop;
  }
  if (o.scripts !== undefined) {
    e.scripts = o.scripts;
  }
  if (o.gitLoginOff === true) {
    e.gitLoginOff = true;
  }
  return e;
}

export function verdict(
  callId: string,
  outcome: "allowed" | "blocked",
  cls: AutoClass,
  stage: "light" | "strong",
  repeat?: boolean,
): ChatEvent {
  const e: Extract<ChatEvent, { type: "autoVerdict" }> = {
    type: "autoVerdict",
    callId,
    outcome,
    class: cls,
    stage,
  };
  if (repeat !== undefined) {
    e.repeat = repeat;
  }
  return e;
}

export function finishedU(taskId: string, usage?: TaskUsage): ChatEvent {
  const e: Extract<ChatEvent, { type: "taskFinished" }> = {
    type: "taskFinished",
    taskId,
    by: "agent",
    closedAs: "done",
    filesChanged: 2,
    checks: "noneRan",
    flags: [],
  };
  if (usage !== undefined) {
    e.usage = usage;
  }
  return e;
}

export function discardedU(taskId: string, usage?: TaskUsage): ChatEvent {
  const e: Extract<ChatEvent, { type: "taskDiscarded" }> = {
    type: "taskDiscarded",
    taskId,
    filesDiscarded: 2,
    flags: [],
  };
  if (usage !== undefined) {
    e.usage = usage;
  }
  return e;
}

export function degradedNote(chatId: string, causes: string[]): BatchItem {
  return note("chat.autoDegraded", { chatId, causes });
}

export function noticeStatus(projectId: string, v: number | null): BatchItem {
  return note("autoNotice.status", { projectId, acknowledgedVersion: v });
}

export function stateChangedA(
  chatId: string,
  state: ChatState,
  lastSeq: number,
  o: {
    pendingAsk: boolean;
    pendingAskId?: string;
    pendingAskMode?: ChatMode;
  },
): BatchItem {
  return note("chat.stateChanged", { chatId, state, lastSeq, ...o });
}

export function rulesStatus(
  projectId: string,
  state: "ok" | "changedOutside" | "unreadable",
  changes: { change: "added" | "changed" | "removed"; rule: string }[],
): BatchItem {
  return note("rules.status", {
    projectId,
    state,
    hash: "h1",
    file: `C:\\h\\rules\\${projectId}.toml`,
    changes,
    ignoredRuleIds: [],
  });
}

function toolCall(
  callId: string,
  name: string,
  args: Record<string, string>,
  partIndex: number,
): ChatEvent {
  return { type: "toolCall", messageId: "m1", partIndex, callId, name, args };
}

// PAA's events 1 to 7: a task with a list call k1 and a run_shell call k2 for `git push origin main`.
export function paHead(
  second: ChatEvent = toolCall(
    "k2",
    "run_shell",
    { command: "git push origin main", description: "pushes the branch" },
    1,
  ),
): ChatEvent[] {
  return [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [{ text: "ship it", origin: "typed" }],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    toolCall("k1", "list", {}, 0),
    second,
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
    {
      type: "toolResult",
      callId: "k1",
      name: "list",
      outcome: "ok",
      display: "list . (3 entries)",
    },
  ];
}

export function callOf(
  callId: string,
  name: string,
  args: Record<string, string>,
): ChatEvent {
  return toolCall(callId, name, args, 1);
}

export function paa(o: AskA = {}): ChatEvent[] {
  return [...paHead(), askedA(o)];
}

export interface WinOpts {
  chats?: ChatInfo[];
  open?: string;
  events?: ChatEvent[];
  availability?: string | undefined;
  configure?: (fr: FakeRelay) => void;
}

const setups: Setup[] = [];

// One window: FR with `chats` (c1 by default), availability on unless given, `open` subscribed with `events` pushed.
export async function win(o: WinOpts = {}): Promise<Setup> {
  const open = o.open ?? o.chats?.[0]?.chatId ?? "c1";
  const events = o.events ?? [];
  const chats = (o.chats ?? [a4Info("c1")]).map((c) =>
    c.chatId === open && events.length > 0 && c.lastSeq === 0
      ? { ...c, lastSeq: events.length }
      : c,
  );
  const last = chats.find((c) => c.chatId === open)?.lastSeq ?? 0;
  const s = await setup((fr) => {
    fr.chats = chats;
    fr.availability = "availability" in o ? o.availability : "on";
    fr.on("chat.subscribe", (p) => ({
      lastSeq: p.afterSeq === 0 ? last : (p.afterSeq as number),
    }));
    o.configure?.(fr);
  });
  setups.push(s);
  await openChat(s, open);
  if (events.length > 0) {
    await push(
      s,
      events.map((e, i) => ev(open, i + 1, e)),
    );
  }
  neutral();
  return s;
}

export function track(s: Setup): Setup {
  setups.push(s);
  return s;
}

export function neutral(): void {
  act(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
}

export function must<T>(v: T | null | undefined): T {
  if (v === null || v === undefined) {
    throw new Error("missing");
  }
  return v;
}

export async function click(b: Element): Promise<void> {
  act(() => {
    (b as HTMLElement).click();
  });
  await settle();
}

export async function key(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<void> {
  fireEvent.keyDown(target, { key: k, ...init });
  fireEvent.keyUp(target, { key: k, ...init });
  await settle();
}

// STAB: Shift+Tab in the composer.
export async function stab(
  init: KeyboardEventInit = {},
  el: HTMLElement = composer(),
): Promise<void> {
  act(() => {
    el.focus();
  });
  fireEvent.keyDown(el, { key: "Tab", shiftKey: true, ...init });
  await settle();
}

export function ind(root: ParentNode = document): HTMLButtonElement {
  return must(root.querySelector<HTMLButtonElement>("button.mode"));
}

// IND's label without the pending marker.
export function indText(root: ParentNode = document): string {
  return ind(root).textContent.replace(/…$/u, "");
}

export function modeItems(): HTMLButtonElement[] {
  return Array.from(
    document.querySelectorAll<HTMLButtonElement>(
      '.composer [role="menu"] [role="menuitemradio"]',
    ),
  );
}

// UI-1 MO4: a click on the indicator opens the menu, unless it is open, and a click on `label`'s item chooses it.
export async function pickMode(
  label: "Ask" | "Accept edits" | "Auto",
): Promise<void> {
  if (modeItems().length === 0) {
    await click(ind());
  }
  await click(
    must(modeItems().find((b) => b.textContent.startsWith(`${label}:`))),
  );
}

export async function closeMenu(): Promise<void> {
  await click(ind());
  expect(document.querySelector('[role="menu"]')).toBeNull();
}

export function notice(root: ParentNode = document): HTMLDialogElement | null {
  return (
    Array.from(root.querySelectorAll<HTMLDialogElement>("dialog[open]")).find(
      (d) =>
        (d.querySelector("h2")?.textContent ?? "").startsWith(
          "Turn on Auto for",
        ),
    ) ?? null
  );
}

export function noticeButton(
  name: "Not now" | "Turn on Auto",
  root: ParentNode = document,
): HTMLButtonElement {
  const d = must(notice(root));
  return must(
    Array.from(d.querySelectorAll("button")).find(
      (b) => b.textContent.trim() === name,
    ),
  );
}

export function sent(
  fr: FakeRelay,
  m: AllowedMethod,
): Record<string, unknown>[] {
  return fr.requests(m);
}

export function modes(fr: FakeRelay): unknown[] {
  return fr.requests("chat.setMode").map((p) => p.mode);
}

// "Nothing sent" (Conventions).
export function nothingSent(fr: FakeRelay): void {
  expect(sent(fr, "chat.setMode")).toEqual([]);
  expect(sent(fr, "autoNotice.acknowledge")).toEqual([]);
  expect(sent(fr, "permission.answer")).toEqual([]);
  expect(sent(fr, "permission.scriptText")).toEqual([]);
}

export function card(): HTMLElement | null {
  return document.querySelector<HTMLElement>("[data-ask-live]");
}

export function cardButtons(): string[] {
  const c = card();
  return c === null
    ? []
    : Array.from(c.querySelectorAll<HTMLButtonElement>(".actions button")).map(
        (b) => b.textContent.replace(/\s+[YTAN]$/u, "").trim(),
      );
}

export function cardButton(name: string): HTMLButtonElement {
  return must(
    Array.from(
      must(card()).querySelectorAll<HTMLButtonElement>(".actions button"),
    ).find((b) => b.textContent.replace(/\s+[YTAN]$/u, "").trim() === name),
  );
}

// The card's reason lines, in order.
export function reasonTexts(): string[] {
  return Array.from(must(card()).querySelectorAll(".ask-reason")).map((e) =>
    e.textContent.trim(),
  );
}

// Text an element shows, with each escape element turned back into its code point (P2.6 N5).
export function unescaped(el: Element): string {
  let out = "";
  const walk = (n: Node): void => {
    if (n.nodeType === Node.TEXT_NODE) {
      out += n.textContent ?? "";
      return;
    }
    if (n instanceof Element && n.classList.contains("esc")) {
      const m = /^<U\+([0-9A-F]{4,6})>$/.exec(n.textContent);
      if (m?.[1] === undefined) {
        throw new Error(`bad escape ${n.textContent}`);
      }
      out += String.fromCodePoint(parseInt(m[1], 16));
      return;
    }
    n.childNodes.forEach(walk);
  };
  walk(el);
  return out;
}

// NX: wire text shows as plain text: no element made from it.
export function noMarkup(el: Element): void {
  expect(el.querySelectorAll("img, a, strong, em, script, i, b")).toHaveLength(
    0,
  );
}

// Position of `a` before `b` in document order.
export function before(a: Node, b: Node): boolean {
  return (
    (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0
  );
}

// The element whose own text holds `text`, deepest first, inside `root`.
export function findText(root: Element, text: string): Element {
  const all = Array.from(root.querySelectorAll("*")).reverse();
  return must(all.find((e) => e.textContent.includes(text)));
}

let cardRect = { top: 100, bottom: 200 };

export function setCardRect(r: { top: number; bottom: number }): void {
  cardRect = r;
}

const OVERCLAIM = /sandbox|boundary|guarantee|proved|proven|Always allow/i;
const ALLOWED_SENTENCES = [
  "This lowers risk; it is not a security boundary.",
  "Auto lowers risk; it is not a security boundary.",
  "Even a measured judge isn't proved: it can still let a harmful action through.",
];

export function overclaims(text: string): RegExpMatchArray | null {
  let t = text;
  for (const s of ALLOWED_SENTENCES) {
    t = t.split(s).join("");
  }
  return OVERCLAIM.exec(t);
}

// NAA and T-A4-56's window check over what the window shows now.
export function windowChecks(): void {
  const text = shownText();
  expect(text).not.toMatch(/Always allow/i);
  expect(overclaims(text)).toBeNull();
}

// Ends one window inside a case: the shared checks first, then the DOM is emptied for the next.
export function clear(): void {
  windowChecks();
  act(() => {
    document.body.innerHTML = "";
  });
}

export let checkedWindows = 0;

// The component env plus the shared assertions KC, NAA and T-A4-56's window check, run before cleanup for every window a case made.
export function useA4Env(): void {
  useComponentEnv();
  beforeEach(() => {
    setups.length = 0;
    cardRect = { top: 100, bottom: 200 };
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
      function (this: Element) {
        const r = this.classList.contains("rows")
          ? { top: 0, bottom: 600 }
          : this.hasAttribute("data-ask-live")
            ? cardRect
            : { top: 0, bottom: 0 };
        return {
          top: r.top,
          bottom: r.bottom,
          left: 0,
          right: 800,
          width: 800,
          height: r.bottom - r.top,
          x: 0,
          y: r.top,
          toJSON: () => r,
        };
      },
    );
  });
  afterEach(() => {
    for (const s of setups) {
      expectOnlyKnownCommands(s.fr);
      for (const c of s.fr.calls) {
        if (c.cmd === "daemon_request") {
          expect(ALLOWED_METHODS as readonly string[]).toContain(c.method);
        }
      }
    }
    if (setups.length > 0) {
      checkedWindows += document.body.textContent === "" ? 0 : 1;
      windowChecks();
    }
    setups.length = 0;
  });
}
