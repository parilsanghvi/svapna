// Claude C5 fixtures: a made-up daemon with models and keys (DAE), the half-written message box (BOX), and what the menu and the cards show.
import { act, cleanup, fireEvent } from "@testing-library/react";
import { expect } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { DeclineStop } from "../generated/DeclineStop";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import type { AuthCause } from "../generated/AuthCause";
import type { JobModel } from "../generated/JobModel";
import type { JobModels } from "../generated/JobModels";
import type { ModelJob } from "../generated/ModelJob";
import type { ProviderId } from "../generated/ProviderId";
import type { StopReason } from "../generated/StopReason";
import type { AllowedMethod, BatchItem } from "../relay/types";
import {
  type FakeRelay,
  type Setup,
  HELLO,
  caret,
  chatInfo,
  composer,
  conn,
  ev,
  note,
  openChat,
  paste,
  push,
  rpcError,
  settle,
  setup,
  stateChanged,
  type,
} from "./harness";
import { PRICES } from "./dream-prices";

export const HELIUM = "gemini-helium";
export const OPUS = "claude-opus-5-6";
export const SONNET = "claude-sonnet-5-6";
export const HYDROGEN = "gemini-4-hydrogen";
export const BOTH: ProviderId[] = ["gemini", "claude"];
export const LONG_MODEL =
  `gemini-4-${"hydrogen-preview-with-a-long-name-".repeat(6)}`.slice(0, 200);

// Split so no source line holds a key-shaped literal.
export const KEY_C = ["sk", "ant", "api03", "canary-C5-51c0"].join("-");
export const KEY_ADMIN = ["sk", "ant", "admin01", "canary-C5-ad"].join("-");
export const KEY_OAT = ["sk", "ant", "oat01", "canary-C5-oa"].join("-");

export function must<T>(value: T | null | undefined, what = "it"): T {
  if (value === null || value === undefined) {
    throw new Error(`${what} isn't there`);
  }
  return value;
}

export const providerOf = (model: string): ProviderId =>
  model.startsWith("claude-") ? "claude" : "gemini";

export interface JobsOf {
  released?: readonly ModelJob[];
  picked?: Partial<Record<ModelJob, string | null>>;
  keys?: ProviderId[];
}

export const ALL_JOBS: readonly ModelJob[] = [
  "autoChecks",
  "endCheck",
  "dreams",
];

export function jobsOf({
  released = [],
  picked = {},
  keys = BOTH,
}: JobsOf = {}): JobModels {
  const one = (id: ModelJob): JobModel => ({
    picked: picked[id] ?? (id === "dreams" ? HELIUM : null),
    onGemini: HELIUM,
    onClaude: SONNET,
    offered: released.includes(id) ? [HELIUM, SONNET] : [HELIUM],
  });
  return {
    autoChecks: one("autoChecks"),
    endCheck: one("endCheck"),
    dreams: one("dreams"),
    keys,
  };
}

export const infoOf = (
  chatId: string,
  model: string | null = HELIUM,
  patch: Partial<ChatInfo> = {},
): ChatInfo => ({
  ...chatInfo(chatId),
  model,
  provider: model === null ? null : providerOf(model),
  ...patch,
});

export const DREAMS_ON: Partial<DreamSettingsResult> = {
  enabled: true,
  agreed: ["gemini"],
};

export const dreamSettings = (
  patch: Partial<DreamSettingsResult> = {},
): DreamSettingsResult => ({
  enabled: null,
  ask: false,
  nightlyTokens: 150_000,
  usualTokens: 80_000,
  keepAwake: false,
  models: { dream: HELIUM, dreamSkeptic: HELIUM },
  providers: ["gemini"],
  agreed: [],
  prices: PRICES,
  ...patch,
});

export interface Opts extends JobsOf {
  model?: string | null;
  info?: Partial<ChatInfo>;
  events?: ChatEvent[];
  others?: ChatInfo[];
  open?: string | null;
  dreams?: Partial<DreamSettingsResult>;
  configure?: (fr: FakeRelay) => void;
}

// The daemon's side: what a window that starts now would be told.
export class Dae {
  jobs: JobModels;
  readonly seq = new Map<string, number>();

  constructor(
    readonly fr: FakeRelay,
    o: Opts,
  ) {
    this.jobs = jobsOf(o);
    fr.models = this.jobs;
  }

  next(chatId: string): number {
    const seq = (this.seq.get(chatId) ?? 0) + 1;
    this.seq.set(chatId, seq);
    this.patch(chatId, { lastSeq: seq });
    return seq;
  }

  patch(chatId: string, patch: Partial<ChatInfo>): void {
    this.fr.chats = this.fr.chats.map((chat) =>
      chat.chatId === chatId ? { ...chat, ...patch } : chat,
    );
  }

  modelOf(chatId: string): string | null {
    return this.fr.chats.find((chat) => chat.chatId === chatId)?.model ?? null;
  }

  events(chatId: string, list: ChatEvent[]): BatchItem[] {
    return list.map((event) => ev(chatId, this.next(chatId), event));
  }

  // The chat's model changes; the caller sends the event.
  move(chatId: string, model: string): BatchItem {
    const before = this.modelOf(chatId);
    this.patch(chatId, { model, provider: providerOf(model) });
    const event: ChatEvent = {
      type: "modelChanged",
      model,
      ...(before !== null && { before }),
    };
    return must(this.events(chatId, [event])[0]);
  }

  set(patch: Partial<JobModels>): BatchItem {
    this.jobs = { ...this.jobs, ...patch };
    this.fr.models = this.jobs;
    return note("models.changed", this.jobs);
  }

  setJob(job: ModelJob, picked: string | null): BatchItem {
    return this.set({ [job]: { ...this.jobs[job], picked } });
  }
}

export type Win = Setup & { dae: Dae };

const DEFAULT_CHAT = "c1";

// The window on the made-up daemon, which does at once what it is asked and tells it, unless a case holds or refuses the call.
export async function win(o: Opts = {}): Promise<Win> {
  let dae: Dae | undefined;
  const s = await setup(
    (fr) => {
      dae = new Dae(fr, o);
      const d = dae;
      fr.chats = [
        infoOf(DEFAULT_CHAT, o.model === undefined ? HELIUM : o.model, o.info),
        ...(o.others ?? []),
      ];
      fr.on("chat.setModel", (p) => {
        fr.push([d.move(p.chatId as string, p.model as string)]);
        return {};
      });
      fr.on("models.set", (p) => {
        fr.push([d.setJob(p.job as ModelJob, p.model as string | null)]);
        return {};
      });
      fr.on("provider.removeKey", (p) => {
        const keys = d.jobs.keys.filter((name) => name !== p.provider);
        fr.push([d.set({ keys })]);
        return {};
      });
      fr.on("dream.settings", () => dreamSettings(o.dreams));
      o.configure?.(fr);
    },
    { dreams: o.dreams !== undefined },
  );
  const w = { ...s, dae: must(dae) };
  const open = o.open === undefined ? DEFAULT_CHAT : o.open;
  if (open !== null) {
    await openChat(w, open);
  }
  if (o.events !== undefined) {
    await tell(w, o.events, open ?? DEFAULT_CHAT);
  }
  return w;
}

export async function tell(
  w: Win,
  list: ChatEvent[],
  chatId = DEFAULT_CHAT,
): Promise<void> {
  await push(w, w.dae.events(chatId, list));
}

// The same daemon in a new window: the old one is gone, and every stored event comes again.
export async function reload(
  w: Win,
  stored: ChatEvent[],
  chatId = DEFAULT_CHAT,
): Promise<Win> {
  cleanup();
  const s = await setup((fr) => {
    fr.chats = w.fr.chats;
    fr.models = w.dae.jobs;
  });
  const again = { ...s, dae: new Dae(s.fr, {}) };
  again.dae.jobs = w.dae.jobs;
  s.fr.models = w.dae.jobs;
  await openChat(again, chatId);
  await push(
    again,
    stored.map((event, i) => ev(chatId, i + 1, event)),
  );
  return again;
}

export const UP = conn("connected", { daemon: HELLO, notice: null });

export async function drop(w: Win): Promise<void> {
  await push(w, [conn("reconnecting")]);
}
export async function reconnect(w: Win): Promise<void> {
  await push(w, [UP]);
}

export const refuse = (
  w: Setup,
  method: AllowedMethod,
  reason?: string,
): void => {
  w.fr.on(method, () => Promise.reject(rpcError(-32602, reason)));
};

// What must never go out by itself (UN2).
export const picksSent = (fr: FakeRelay): string[] =>
  fr.calls
    .map((call) => call.method ?? call.cmd)
    .filter((name) =>
      [
        "chat.setModel",
        "models.set",
        "dream.consent",
        "provider.removeKey",
        "set_key",
      ].includes(name),
    );

// --- As a person does it ---

// A press of the mouse: the focus moves before the click, and nothing happens on a disabled button.
export async function click(el: Element): Promise<void> {
  act(() => {
    if (fireEvent.mouseDown(el)) {
      const takes = el.closest<HTMLElement>(
        "button:enabled, input, textarea, a[tabindex], [tabindex]",
      );
      if (takes === null) {
        (document.activeElement as HTMLElement | null)?.blur();
      } else {
        takes.focus();
      }
    }
    fireEvent.mouseUp(el);
    (el as HTMLElement).click();
  });
  await turn();
}

// One turn of the timer queue, for what waits with setTimeout 0.
export async function turn(): Promise<void> {
  await settle();
  await act(async () => {
    await new Promise((go) => setTimeout(go, 0));
  });
  await settle();
}

export async function key(
  name: string,
  init: KeyboardEventInit = {},
): Promise<void> {
  const at = document.activeElement ?? document.body;
  act(() => {
    const goesOn = fireEvent.keyDown(at, { key: name, ...init });
    if (goesOn && name === "Enter" && at instanceof HTMLButtonElement) {
      at.click();
    }
  });
  await turn();
}

export const focused = (): Element | null => document.activeElement;

export const text = (el: Element | null | undefined): string =>
  (el?.textContent ?? "").replace(/\s+/g, " ").trim();

export function buttons(root: ParentNode = document): HTMLButtonElement[] {
  return [...root.querySelectorAll("button")];
}

export function button(
  name: string,
  root: ParentNode = document,
): HTMLButtonElement {
  const found = buttons(root).filter((b) => text(b) === name);
  if (found.length !== 1) {
    throw new Error(`${String(found.length)} buttons "${name}"`);
  }
  return must(found[0]);
}

export const hasButton = (name: string, root: ParentNode = document) =>
  buttons(root).some((b) => text(b) === name);

export const isOff = (b: HTMLButtonElement): boolean =>
  b.disabled || b.getAttribute("aria-disabled") === "true";

// --- BOX ---

const PASTED = Array.from({ length: 40 }, (_, i) => `pasted ${String(i)}`).join(
  "\n",
);

export interface Kept {
  value: string;
  spans: string;
  at: [number, number];
}

const kept = (w: Setup, chatId: string): Kept => {
  const el = composer();
  return {
    value: el.value,
    spans: JSON.stringify(w.store.draft(chatId).spans()),
    at: [el.selectionStart, el.selectionEnd],
  };
};

// BOX: two lines, a pasted block, and the cursor inside the first line.
export function fillBox(w: Setup, chatId = DEFAULT_CHAT): Kept {
  const el = composer();
  act(() => {
    el.focus();
  });
  type(el, "first line\nand ");
  paste(el, PASTED);
  type(el, " more");
  caret(el, 5);
  const now = kept(w, chatId);
  expect(now.spans).toContain("pasted 39");
  expect(now.value).toContain("first line\nand ");
  return now;
}

export function expectBox(w: Setup, was: Kept, chatId = DEFAULT_CHAT): void {
  expect(kept(w, chatId)).toEqual(was);
}

// --- The menu ---

export const modelButton = (): HTMLButtonElement =>
  must(
    document.querySelector<HTMLButtonElement>(".model-anchor > button"),
    "the model's button",
  );

export const modelShown = (): string => text(modelButton());

export const menu = (): HTMLElement | null =>
  document.querySelector<HTMLElement>('.model-anchor [role="menu"]');

export async function openMenu(): Promise<HTMLElement> {
  if (menu() === null) {
    await click(modelButton());
  }
  return must(menu(), "the menu");
}

export interface Line {
  el: HTMLButtonElement;
  name: string;
  hint: string | null;
  isOn: boolean | null;
}

const lineOf = (el: HTMLButtonElement): Line => {
  const copy = el.cloneNode(true) as Element;
  const hint = copy.querySelector(".menu-hint");
  hint?.remove();
  const on = el.getAttribute("aria-checked");
  return {
    el,
    name: text(copy),
    hint: hint === null ? null : text(hint),
    isOn: on === null ? null : on === "true",
  };
};

export const groupOf = (head: string): HTMLElement =>
  must(
    [
      ...must(menu(), "the menu").querySelectorAll<HTMLElement>("[role=group]"),
    ].find((g) => g.getAttribute("aria-label") === head),
    `the group ${head}`,
  );

export const linesOf = (root: ParentNode = must(menu(), "the menu")): Line[] =>
  buttons(root)
    .filter((b) => !b.classList.contains("menu-back"))
    .map(lineOf);

export const notesOf = (root: ParentNode = must(menu(), "the menu")) =>
  [...root.querySelectorAll(".menu-note")].map(text);

export const line = (name: string, root?: ParentNode): Line => {
  const found = linesOf(root).filter((l) => l.name === name);
  if (found.length !== 1) {
    throw new Error(
      `${String(found.length)} lines "${name}" in ${linesOf(root)
        .map((l) => l.name)
        .join(" | ")}`,
    );
  }
  return must(found[0]);
};

export const table = (root?: ParentNode): [string, string | null, boolean?][] =>
  linesOf(root).map((l) =>
    l.isOn === null ? [l.name, l.hint] : [l.name, l.hint, l.isOn],
  );

export async function pick(name: string): Promise<void> {
  await openMenu();
  await click(line(name).el);
}

export async function pickJob(job: string, name: string): Promise<void> {
  await openMenu();
  await click(line(job).el);
  await click(line(name).el);
}

export const jobHintOf = async (job: string): Promise<string | null> => {
  await openMenu();
  const { hint } = line(job);
  await key("Escape");
  return hint;
};

export const failure = (): string | null => {
  const el = document.querySelector(".composer-error");
  return el === null ? null : text(el);
};

// --- The cards ---

export const card = (): HTMLElement | null => {
  const all = document.querySelectorAll<HTMLElement>("dialog[open]");
  expect(all.length).toBeLessThan(2);
  return all[0] ?? null;
};
export const theCard = (): HTMLElement => must(card(), "a card");
export const cardTitle = (): string | null =>
  card() === null ? null : text(theCard().querySelector("h2"));
export const keyField = (): HTMLInputElement =>
  must(
    theCard().querySelector<HTMLInputElement>("input[type=password]"),
    "the key's field",
  );
export const cardError = (): string | null => {
  const el = card()?.querySelector("[role=alert]") ?? null;
  return el === null ? null : text(el);
};

export async function enterKey(value: string): Promise<void> {
  const el = keyField();
  act(() => {
    el.focus();
  });
  fireEvent.input(el, { target: { value } });
  await settle();
}

export async function saveKey(value: string): Promise<void> {
  await enterKey(value);
  await click(button("Save key", theCard()));
}

export const keysSent = (fr: FakeRelay): unknown[] =>
  fr.commands("set_key").map((call) => call.params);

// --- Events ---

export const START: ChatEvent[] = [
  {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "Fix the login redirect", origin: "typed" }],
  },
  { type: "taskState", taskId: "t1", state: "running" },
];

export const changed = (model: string, before: string | null): ChatEvent => ({
  type: "modelChanged",
  model,
  ...(before !== null && { before }),
});

let made = 0;
export const newId = (): string => `m-${String((made += 1))}`;

export interface Part {
  text?: string;
  note?: string;
  call?: string;
  args?: Record<string, string>;
  isEnded?: boolean;
  messageId?: string;
}

// One message as the daemon stores it: its text, its call, its note at the end, then the call's result.
export function message({
  text: words,
  note: noted,
  call,
  args = { path: "src/login.ts" },
  isEnded = true,
  messageId = newId(),
}: Part): ChatEvent[] {
  const callId = `call-${messageId}`;
  return [
    { type: "messageStarted", messageId, role: "model" },
    ...(words === undefined
      ? []
      : ([
          { type: "textDelta", messageId, partIndex: 1, text: words },
          { type: "partEnd", messageId, partIndex: 1 },
        ] satisfies ChatEvent[])),
    ...(call === undefined
      ? []
      : ([
          {
            type: "toolCall",
            messageId,
            partIndex: 2,
            callId,
            name: call,
            args,
          },
        ] satisfies ChatEvent[])),
    ...(noted === undefined
      ? []
      : ([
          { type: "agentNote", messageId, partIndex: 0, text: noted },
        ] satisfies ChatEvent[])),
    ...(isEnded
      ? ([
          { type: "messageEnded", messageId, finishReason: "STOP" },
        ] satisfies ChatEvent[])
      : []),
    ...(isEnded && call !== undefined
      ? ([
          {
            type: "toolResult",
            callId,
            name: call,
            outcome: "ok",
            display: `did ${call}`,
          },
        ] satisfies ChatEvent[])
      : []),
  ];
}

export const stopped = (
  kind: StopReason,
  more: Partial<Extract<ChatEvent, { type: "error" }>> = {},
): ChatEvent[] => [
  { type: "error", kind, message: "The daemon's own words.", ...more },
  { type: "taskState", taskId: "t1", state: "stopped", reason: kind },
];

export const declined = (patch: Partial<DeclineStop> = {}): ChatEvent[] =>
  stopped("declined", {
    message: "The daemon's own words.",
    declined: { model: OPUS, needsGemini: true, ...patch },
  });

export const noKey = (
  provider: ProviderId | null,
  cause: AuthCause = "keyMissing",
): ChatEvent[] => stopped("authFailed", { auth: { cause, provider } });

// The chat's state after what was told.
export async function be(
  w: Win,
  state: ChatInfo["state"],
  chatId = DEFAULT_CHAT,
): Promise<void> {
  w.dae.patch(chatId, { state });
  await push(w, [stateChanged(chatId, state, w.dae.seq.get(chatId) ?? 0)]);
}

export const rowsShown = (): string[] =>
  [...document.querySelectorAll(".row-slot")].map((el) => {
    const copy = el.cloneNode(true) as Element;
    copy.querySelectorAll(".copy, time, .row-time").forEach((x) => {
      x.remove();
    });
    return text(copy);
  });

// The buttons of the newest stop, or of the line below the last change of model.
export const ways = (): string[] =>
  buttons()
    .filter((b) => b.dataset.way !== undefined)
    .map(text);
export const way = (name: string): HTMLButtonElement =>
  must(
    buttons().find((b) => b.dataset.way !== undefined && text(b) === name),
    name,
  );
export const stopText = (): string[] =>
  [...document.querySelectorAll(".stop-text .long-text, .stop-text")]
    .filter((el) => el.querySelector(".long-text") === null)
    .map(text);
