// The P1.6 component harness (p1.6-app-tests.md "FR", "Span model driving", "IDLE check", "N3 window sweep").
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
import type { ChatAddPictureResult } from "../generated/ChatAddPictureResult";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import type { HelloResult } from "../generated/HelloResult";
import type { JobModels } from "../generated/JobModels";
import type { ModelThinking } from "../generated/ModelThinking";
import type { ProjectConfigGetResult } from "../generated/ProjectConfigGetResult";
import type { QueuedMessage } from "../generated/QueuedMessage";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { AppStore } from "../model/store";
import type {
  AllowedMethod,
  BatchItem,
  ConnectionItem,
  DaemonStatus,
  EventBatch,
  HoldClose,
  PictureSet,
  Relay,
  RelayError,
} from "../relay/types";
import { App } from "../ui/App";

// Split so no source line holds a key-shaped literal.
export const CANARY_KEY =
  "AI" + "zaCanaryKey-P16-7f3a9c2e1b0d4f68a5e3c1b9d7f0a2c4";

export interface Call {
  cmd: string;
  method?: string;
  params?: unknown;
}

type Answer = (params: Record<string, unknown>) => unknown;

export class Deferred<T> {
  resolve!: (v: T) => void;
  reject!: (e: unknown) => void;
  readonly promise = new Promise<T>((res, rej) => {
    this.resolve = res;
    this.reject = rej;
  });
}

// A relay or daemon error as the store sees it (code, message, data), thrown as an Error object.
export class RelayFailure extends Error implements RelayError {
  constructor(
    readonly code: number,
    message: string,
    readonly data?: unknown,
  ) {
    super(message);
  }
}

export function rpcError(
  code: number,
  reason?: string,
  extra?: object,
): RelayFailure {
  return reason === undefined
    ? new RelayFailure(code, "error")
    : new RelayFailure(code, "error", { reason, ...extra });
}

export function disconnected(): RelayFailure {
  return new RelayFailure(-32603, "disconnected", { relay: "disconnected" });
}

export const HELLO: HelloResult = {
  protocolVersion: 4,
  daemonVersion: { semver: "0.1.0", buildId: "abc1234def5678" },
  runningTasks: 0,
};

export function connectedStatus(
  patch: Partial<DaemonStatus> = {},
): DaemonStatus {
  return {
    connection: { state: "connected", detail: { daemon: HELLO, notice: null } },
    daemon: HELLO,
    dataFolder: { path: "C:\\tmp\\home", isDefault: false },
    configWarning: null,
    usage: null,
    notices: [],
    ...patch,
  };
}

export function chatInfo(
  chatId: string,
  state: ChatState = "idle",
  lastSeq = 0,
  createdAt = "2026-11-29T10:00:00Z",
): ChatInfo {
  return {
    chatId,
    projectId: `p-${chatId}`,
    folder: `C:\\work\\${chatId}-folder`,
    kind: "chat",
    state,
    createdAt,
    lastSeq,
    mode: "ask",
    pendingAsk: false,
    openTask: false,
    autoNoticeVersion: null,
    autoDegraded: [],
    title: `${chatId}-folder`,
    model: "gemini-helium",
    provider: "gemini",
  };
}

// O1 P1: a project whose settings file is there and holds every default.
function configAnswer(projectId: string): ProjectConfigGetResult {
  return {
    status: {
      projectId,
      state: "ok",
      exists: true,
      hash: "0".repeat(64),
      file: `C:\\tmp\\home\\projects\\${projectId}.config.toml`,
      unknownKeys: [],
    },
    config: {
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
    },
  };
}

// The fake relay (FR): records every command, answers from a script, pushes batches through the attached channel.
export class FakeRelay implements Relay {
  readonly calls: Call[] = [];
  readonly acks: number[] = [];
  chats: ChatInfo[] = [];
  status: DaemonStatus = connectedStatus();
  hasKey = true;
  folder: string | null = "C:\\work\\picked";
  // A4 M2: chat.list's autoAvailability; undefined leaves the key out.
  availability: string | undefined = undefined;
  // O7 P2: chat.list's shell; undefined leaves the key out.
  shell: string | undefined = undefined;
  // Claude C4 J5: chat.list's models, whose keys then answer provider.hasKey; undefined leaves both as an older daemon has them.
  models: JobModels | undefined = undefined;
  // B5 TL7: chat.list's levels; undefined leaves the key out.
  thinking: ModelThinking[] | undefined = undefined;
  // b8 MG8: chat.list's models that read pictures; undefined leaves the key out.
  pictureModels: string[] | undefined = undefined;
  // b8 IN1, IN3: what the dialog for pictures gives, and how a dropped file is added.
  picked: PictureSet | null = null;
  addsDropped: Relay["addDroppedPicture"] = () =>
    Promise.reject(rpcError(-32602, "notAPicture"));
  private readonly answers = new Map<string, Answer>();
  private readonly holds = new Map<string, Deferred<unknown>[]>();
  private onBatch: ((b: EventBatch) => void) | null = null;
  private nextBatch = 1;

  on(method: AllowedMethod, answer: Answer): void {
    this.answers.set(method, answer);
  }

  // The next call of `method` waits until the test settles the returned promise.
  hold(method: AllowedMethod | "set_key"): Deferred<unknown> {
    const d = new Deferred<unknown>();
    const list = this.holds.get(method) ?? [];
    list.push(d);
    this.holds.set(method, list);
    return d;
  }

  requests(method: string): Record<string, unknown>[] {
    return this.calls
      .filter((c) => c.cmd === "daemon_request" && c.method === method)
      .map((c) => c.params as Record<string, unknown>);
  }

  commands(cmd: string): Call[] {
    return this.calls.filter((c) => c.cmd === cmd);
  }

  get attached(): boolean {
    return this.onBatch !== null;
  }

  // Pushes one batch; returns its id.
  push(items: BatchItem[]): number {
    const id = this.nextBatch;
    this.nextBatch += 1;
    const deliver = this.onBatch;
    if (deliver === null) {
      throw new Error("no channel attached");
    }
    deliver({ batchId: id, items });
    return id;
  }

  async daemonRequest(method: AllowedMethod, params: object): Promise<unknown> {
    this.calls.push({ cmd: "daemon_request", method, params });
    const held = this.holds.get(method)?.shift();
    if (held !== undefined) {
      return held.promise;
    }
    const p = params as Record<string, unknown>;
    const answer = this.answers.get(method);
    if (answer !== undefined) {
      return Promise.resolve().then(() => answer(p));
    }
    return Promise.resolve(this.defaultAnswer(method, p));
  }

  private defaultAnswer(method: string, p: Record<string, unknown>): unknown {
    switch (method) {
      case "chat.list":
        return {
          chats: this.chats,
          ...(this.availability === undefined
            ? {}
            : { autoAvailability: this.availability }),
          ...(this.shell === undefined ? {} : { shell: this.shell }),
          ...(this.models === undefined ? {} : { models: this.models }),
          ...(this.thinking === undefined ? {} : { thinking: this.thinking }),
          ...(this.pictureModels === undefined
            ? {}
            : { pictureModels: this.pictureModels }),
        };
      case "provider.hasKey":
        return {
          hasKey:
            this.models === undefined
              ? this.hasKey
              : this.models.keys.some((name) => name === p.provider),
        };
      case "chat.subscribe":
        return { lastSeq: typeof p.afterSeq === "number" ? p.afterSeq : 0 };
      case "chat.send":
        return { seq: 1, taskId: "t1" };
      case "chat.queue":
        return { queueId: `q-${String(this.calls.length)}`, delivered: false };
      case "chat.resume":
        return { taskId: "t1" };
      case "projectConfig.get":
        return configAnswer(p.projectId as string);
      // D10b: a home where nothing was noted or learned, and dreams that nobody can answer for yet.
      case "pending.list":
        return { items: [] };
      case "project.preferences":
        return { spans: [] };
      case "chat.deletePreview":
        return {
          memories: [],
          items: [],
          goes: { candidates: 0, benched: 0, lines: 0 },
          stays: [],
          left: 0,
        };
      case "dream.marks":
        return { stale: [], fading: [], notWorking: [], left: 0 };
      case "dream.memory":
        return {
          id: p.id,
          score: null,
          confidence: null,
          state: null,
          lastUsed: null,
          history: [],
          left: 0,
        };
      case "dream.notes":
        return { notes: [], needsYou: [], left: 0 };
      case "dream.settings":
        return {
          enabled: null,
          ask: false,
          nightlyTokens: 150_000,
          usualTokens: 80_000,
          keepAwake: false,
          models: { dream: "gemini-helium", dreamSkeptic: "gemini-helium" },
          providers: ["gemini"],
          agreed: [],
        };
      default:
        return {};
    }
  }

  setKey(provider: string, key: string): Promise<void> {
    this.calls.push({ cmd: "set_key", params: { provider, key } });
    const held = this.holds.get("set_key")?.shift();
    return held === undefined
      ? Promise.resolve()
      : held.promise.then(() => undefined);
  }

  daemonStatus(): Promise<DaemonStatus> {
    this.calls.push({ cmd: "daemon_status" });
    return Promise.resolve(this.status);
  }

  attachEvents(onBatch: (batch: EventBatch) => void): Promise<void> {
    this.calls.push({ cmd: "attach_events" });
    this.onBatch = onBatch;
    return Promise.resolve();
  }

  ackEvents(batchId: number): Promise<void> {
    this.calls.push({ cmd: "ack_events", params: { batchId } });
    this.acks.push(batchId);
    return Promise.resolve();
  }

  daemonRestart(): Promise<DaemonStatus> {
    this.calls.push({ cmd: "daemon_restart" });
    return Promise.resolve(this.status);
  }

  quitOldDaemon(): Promise<DaemonStatus> {
    this.calls.push({ cmd: "quit_old_daemon" });
    return Promise.resolve(this.status);
  }

  openDiagnosticsLog(): Promise<void> {
    this.calls.push({ cmd: "open_diagnostics_log" });
    return Promise.resolve();
  }

  pickFolder(): Promise<string | null> {
    this.calls.push({ cmd: "pick_folder" });
    return Promise.resolve(this.folder);
  }

  openUrl(url: string): Promise<void> {
    this.calls.push({ cmd: "open_url", params: { url } });
    return Promise.resolve();
  }

  holdClose(hold: HoldClose): Promise<void> {
    this.calls.push({ cmd: "hold_close", params: { hold } });
    return Promise.resolve();
  }

  notifyWaiting(pendingAskId: string): Promise<void> {
    this.calls.push({ cmd: "notify_waiting", params: { pendingAskId } });
    return Promise.resolve();
  }

  pickPictures(): Promise<PictureSet | null> {
    this.calls.push({ cmd: "pick_pictures" });
    return Promise.resolve(this.picked);
  }

  addDroppedPicture(
    token: number,
    index: number,
    chatId: string,
  ): Promise<ChatAddPictureResult> {
    const params = { token, index, chatId };
    this.calls.push({ cmd: "add_dropped_picture", params });
    return this.addsDropped(token, index, chatId);
  }
}

// V2.5 D10b: the methods the window's list gains with the dream screens.
export const D10B_METHODS = [
  "chat.deletePreview",
  "dream.accept",
  "dream.consent",
  "dream.dropRejection",
  "dream.items",
  "dream.marks",
  "dream.memory",
  "dream.noteSeen",
  "dream.notes",
  "dream.now",
  "dream.reject",
  "dream.report",
  "dream.run",
  "dream.runs",
  "dream.setSettings",
  "dream.settings",
  "dream.startFresh",
  "dream.status",
  "dream.stop",
  "dream.undo",
  "dream.undoPreview",
  "pending.add",
  "pending.drop",
  "pending.list",
  "project.preferences",
  "project.setPreferences",
] as const;

export const KNOWN_COMMANDS = [
  "daemon_request",
  "set_key",
  "daemon_status",
  "attach_events",
  "ack_events",
  "daemon_restart",
  "quit_old_daemon",
  "open_diagnostics_log",
  "pick_folder",
  "open_url",
  "notify_waiting",
  "hold_close",
  "pick_pictures",
  "add_dropped_picture",
];

// Lets pending promise chains run (relay answers, store awaits) inside act.
export async function settle(rounds = 30): Promise<void> {
  await act(async () => {
    for (let i = 0; i < rounds; i += 1) {
      await Promise.resolve();
    }
  });
}

// The page's text without the live regions, which repeat what the window shows for screen readers (U6).
export function shownText(): string {
  const copy = document.body.cloneNode(true) as HTMLElement;
  copy.querySelectorAll("[aria-live]").forEach((e) => {
    e.remove();
  });
  return copy.textContent;
}

// The app's pending timers, less a mounted sidebar's one 60 s timer while the window is visible (sidebar T4, checked by T-P1.6-216, 220); blurring first stops jsdom's own focus-fixup interval.
export async function appTimerCount(): Promise<number> {
  act(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(20);
  });
  const sidebar =
    document.querySelector("nav.sidebar") === null ||
    document.visibilityState === "hidden"
      ? 0
      : 1;
  return vi.getTimerCount() - sidebar;
}

// Layout mock: a 800 x 600 rows viewport and 40 px rows, so TanStack Virtual computes a real window.
export function mockLayout(rowHeight = 40, viewport = 600): void {
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(
    function (this: HTMLElement) {
      return this.classList.contains("rows") ? viewport : 0;
    },
  );
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(
    function (this: HTMLElement) {
      return this.classList.contains("rows") ? 800 : 0;
    },
  );
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(
    function (this: HTMLElement) {
      return this.classList.contains("row-slot") ? rowHeight : 0;
    },
  );
}

export interface Setup {
  fr: FakeRelay;
  store: AppStore;
}

export async function setup(
  configure?: (fr: FakeRelay) => void,
  options?: { dreams: boolean },
): Promise<Setup> {
  const fr = new FakeRelay();
  configure?.(fr);
  const store =
    options === undefined ? new AppStore(fr) : new AppStore(fr, options);
  render(<App store={store} />);
  await settle();
  return { fr, store };
}

export async function openChat(s: Setup, chatId: string): Promise<void> {
  act(() => {
    s.store.openChat(chatId);
  });
  await settle();
}

export function ev(chatId: string, seq: number, event: ChatEvent): BatchItem {
  return {
    kind: "notification",
    method: "chat.event",
    params: { chatId, seq, event },
  };
}

export function stateChanged(
  chatId: string,
  state: ChatState,
  lastSeq: number,
  pendingAsk = false,
): BatchItem {
  return {
    kind: "notification",
    method: "chat.stateChanged",
    params: { chatId, state, lastSeq, pendingAsk },
  };
}

export function queueChanged(
  chatId: string,
  pending: QueuedMessage[],
  returned: QueuedMessage[],
  notice?: string,
): BatchItem {
  const params: Record<string, unknown> = { chatId, pending, returned };
  if (notice !== undefined) {
    params.notice = notice;
  }
  return { kind: "notification", method: "chat.queueChanged", params };
}

export function note(method: string, params: unknown): BatchItem {
  return { kind: "notification", method, params };
}

export function conn(
  state: ConnectionItem["state"],
  detail: ConnectionItem["detail"] = null,
): BatchItem {
  return { kind: "connection", state, detail };
}

export async function push(s: Setup, items: BatchItem[]): Promise<number> {
  let id = 0;
  act(() => {
    id = s.fr.push(items);
  });
  await settle();
  return id;
}

// P1.5's RA run: two tool calls, then text (seqs 1 to 16).
export function raEvents(chatId: string): BatchItem[] {
  const m1 = "m1";
  const m2 = "m2";
  const list: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [{ text: "hi", origin: "typed" }],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: m1, role: "model" },
    { type: "textDelta", messageId: m1, partIndex: 0, text: "Looking." },
    { type: "partEnd", messageId: m1, partIndex: 0 },
    {
      type: "toolCall",
      messageId: m1,
      partIndex: 1,
      callId: "c1",
      name: "list",
      args: {},
    },
    {
      type: "toolCall",
      messageId: m1,
      partIndex: 2,
      callId: "c2",
      name: "read_file",
      args: { path: "README.md" },
    },
    { type: "messageEnded", messageId: m1, finishReason: "STOP" },
    {
      type: "toolResult",
      callId: "c1",
      name: "list",
      outcome: "ok",
      display: "list . (3 entries)",
    },
    {
      type: "toolResult",
      callId: "c2",
      name: "read_file",
      outcome: "ok",
      display: "read README.md (3 lines)",
    },
    { type: "messageStarted", messageId: m2, role: "model" },
    { type: "textDelta", messageId: m2, partIndex: 0, text: "It says" },
    { type: "textDelta", messageId: m2, partIndex: 0, text: " hi." },
    { type: "partEnd", messageId: m2, partIndex: 0 },
    { type: "messageEnded", messageId: m2, finishReason: "STOP" },
    { type: "taskState", taskId: "t1", state: "waiting" },
  ];
  return list.map((e, i) => ev(chatId, i + 1, e));
}

// The rendered rows of the open chat, in order: each row's text, less the Copy button beside an answer (UI-1 CB2).
// An element's text with each icon read as its name, such as "[check] Task finished".
export function faceOf(el: Element): string {
  const copy = el.cloneNode(true) as Element;
  copy.querySelectorAll("svg[data-icon]").forEach((icon) => {
    icon.replaceWith(`[${icon.getAttribute("data-icon") ?? ""}]`);
  });
  return copy.textContent.replace(/\s+/g, " ").trim();
}

export function rowTexts(): string[] {
  return Array.from(document.querySelectorAll(".row-slot")).map((el) => {
    const row = el.cloneNode(true) as Element;
    row.querySelectorAll(".answer .copy").forEach((b) => {
      b.remove();
    });
    return faceOf(row);
  });
}

// TF2: opens every closed tool fold in the mounted rows, one click each, as a reader would.
export async function openFolds(): Promise<void> {
  for (let i = 0; i < 1000; i += 1) {
    const closed = document.querySelector<HTMLButtonElement>(
      '.tool-group .fold[aria-expanded="false"]',
    );
    if (closed === null) {
      return;
    }
    fireEvent.click(closed);
    await settle();
  }
}

// TF3: the fold lines in the mounted rows, each without its caret.
export function foldLines(): string[] {
  return Array.from(document.querySelectorAll(".tool-group .fold")).map((el) =>
    el.textContent.trim(),
  );
}

export function composer(): HTMLTextAreaElement {
  return screen.getByLabelText("Message");
}

// Simulates the browser's edit of the textarea: beforeinput, the value change, input (span model driving).
export function edit(
  el: HTMLTextAreaElement,
  inserted: string,
  inputType: string,
  range?: [number, number],
): void {
  const start = range?.[0] ?? el.selectionStart;
  const end = range?.[1] ?? el.selectionEnd;
  act(() => {
    el.setSelectionRange(start, end);
    el.dispatchEvent(
      new InputEvent("beforeinput", {
        inputType,
        data: inserted,
        bubbles: true,
        cancelable: true,
      }),
    );
    el.value = el.value.slice(0, start) + inserted + el.value.slice(end);
    el.setSelectionRange(start + inserted.length, start + inserted.length);
    el.dispatchEvent(
      new InputEvent("input", { inputType, data: inserted, bubbles: true }),
    );
  });
}

export function type(el: HTMLTextAreaElement, text: string): void {
  for (const ch of Array.from(text)) {
    edit(el, ch, ch === "\n" ? "insertLineBreak" : "insertText");
  }
}

export function backspace(el: HTMLTextAreaElement): void {
  const s = el.selectionStart;
  const e = el.selectionEnd;
  edit(
    el,
    "",
    "deleteContentBackward",
    s === e ? [Math.max(0, s - 1), s] : [s, e],
  );
}

// A paste: the component's onPaste sees the clipboard first; a short paste then gets the browser's default insert.
export function paste(
  el: HTMLTextAreaElement,
  text: string,
  html?: string,
): void {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  if (html !== undefined) {
    data.setData("text/html", html);
  }
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", { value: data });
  act(() => {
    el.dispatchEvent(event);
  });
  if (!event.defaultPrevented && text !== "") {
    edit(el, text, "insertFromPaste");
  }
}

export function select(
  el: HTMLTextAreaElement,
  start: number,
  end: number,
): void {
  act(() => {
    el.setSelectionRange(start, end);
  });
}

export function caret(el: HTMLTextAreaElement, at: number): void {
  select(el, at, at);
}

// jsdom has no DataTransfer; a minimal one for clipboard and drop events.
class MiniDataTransfer {
  private readonly data = new Map<string, string>();
  readonly files: File[] = [];
  setData(kind: string, value: string): void {
    this.data.set(kind, value);
  }
  getData(kind: string): string {
    return this.data.get(kind) ?? "";
  }
  get types(): string[] {
    return Array.from(this.data.keys());
  }
}

// The canary must be nowhere in the window's state: DOM, inputs, web storage, store, React fibers (N3).
export function n3Sweep(store: AppStore, canary: string): void {
  expect(document.documentElement.outerHTML).not.toContain(canary);
  for (const input of Array.from(
    document.querySelectorAll("input, textarea"),
  )) {
    expect((input as HTMLInputElement).value).not.toContain(canary);
  }
  for (const storage of [window.localStorage, window.sessionStorage]) {
    for (let i = 0; i < storage.length; i += 1) {
      const k = storage.key(i) ?? "";
      expect(k + (storage.getItem(k) ?? "")).not.toContain(canary);
    }
  }
  expect(JSON.stringify(store.getSnapshot())).not.toContain(canary);
  expect(fiberStrings(document.body).some((s) => s.includes(canary))).toBe(
    false,
  );
}

// Every string reachable from React fibers' props and state under `root`, walked with a visited set.
function fiberStrings(root: Element): string[] {
  const out: string[] = [];
  const seen = new Set<unknown>();
  const walk = (value: unknown, depth: number): void => {
    if (depth > 12 || value === null || value === undefined) {
      return;
    }
    if (typeof value === "string") {
      out.push(value);
      return;
    }
    if (
      typeof value !== "object" ||
      seen.has(value) ||
      value instanceof Node ||
      value instanceof FakeRelay
    ) {
      return;
    }
    seen.add(value);
    for (const v of Object.values(value as Record<string, unknown>)) {
      walk(v, depth + 1);
    }
  };
  const fibers = new Set<unknown>();
  for (const el of [root, ...Array.from(root.querySelectorAll("*"))]) {
    for (const key of Object.keys(el)) {
      if (key.startsWith("__reactFiber$") || key.startsWith("__reactProps$")) {
        fibers.add((el as unknown as Record<string, unknown>)[key]);
      }
    }
  }
  for (const f of fibers) {
    let node = f as
      | { memoizedProps?: unknown; memoizedState?: unknown; return?: unknown }
      | undefined;
    let hops = 0;
    while (node !== undefined && hops < 200) {
      walk(node.memoizedProps, 0);
      walk(node.memoizedState, 0);
      const next = node.return;
      node = next === null ? undefined : next;
      hops += 1;
    }
  }
  return out;
}

export function spans(
  ...parts: [string, "typed" | "pasted"][]
): UserMessageSpan[] {
  return parts.map(([text, origin]) => ({ text, origin }));
}

export function sentMessage(fr: FakeRelay): unknown {
  const sends = fr.requests("chat.send");
  return sends[sends.length - 1]?.message;
}

// jsdom has no modal dialogs: showModal sets open (a no-op when already open), close removes it and fires close.
function stubDialogs(): void {
  Object.defineProperty(HTMLDialogElement.prototype, "showModal", {
    configurable: true,
    writable: true,
    value: function (this: HTMLDialogElement) {
      if (!this.hasAttribute("open")) {
        this.setAttribute("open", "");
      }
    },
  });
  Object.defineProperty(HTMLDialogElement.prototype, "close", {
    configurable: true,
    writable: true,
    value: function (this: HTMLDialogElement) {
      if (!this.hasAttribute("open")) {
        return;
      }
      this.removeAttribute("open");
      this.dispatchEvent(new Event("close"));
    },
  });
}

export function useComponentEnv(): void {
  beforeEach(() => {
    if (typeof globalThis.DataTransfer === "undefined") {
      (globalThis as Record<string, unknown>).DataTransfer = MiniDataTransfer;
    }
    stubDialogs();
    mockLayout();
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });
}

export function expectOnlyKnownCommands(fr: FakeRelay): void {
  for (const c of fr.calls) {
    expect(KNOWN_COMMANDS).toContain(c.cmd);
  }
}
