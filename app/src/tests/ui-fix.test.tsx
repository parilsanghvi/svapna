// @vitest-environment jsdom
/// <reference types="vite/client" />
// UI fix round U2: button variants, the accent only on Allow once, Delete's Cancel first and focused, hit areas and states (ui-fix-round-tests.md T-UI-U2-01 to 22).
import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeAll, describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import {
  HELLO,
  type Setup,
  chatInfo,
  conn,
  ev,
  openChat,
  push,
  queueChanged,
  settle,
  setup,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const CONNECTED = conn("connected", { daemon: HELLO, notice: null });
const VARIANTS = ["primary", "accent", "danger", "ghost"] as const;

function info(chatId: string, patch: Partial<ChatInfo> = {}): ChatInfo {
  return { ...chatInfo(chatId, "idle", 0), ...patch };
}

function must<T>(v: T | null | undefined): T {
  if (v === null || v === undefined) {
    throw new Error("missing");
  }
  return v;
}

function variants(b: Element): string[] {
  return VARIANTS.filter((v) => b.classList.contains(v));
}

function allButtons(root: ParentNode = document): HTMLButtonElement[] {
  return Array.from(root.querySelectorAll<HTMLButtonElement>("button"));
}

function named(
  name: string | RegExp,
  root: ParentNode = document,
): HTMLButtonElement {
  return must(
    allButtons(root).find((b) => {
      const t = b.textContent.replace(/\s+/g, " ").trim();
      return typeof name === "string" ? t === name : name.test(t);
    }),
  );
}

function accentLabels(): string[] {
  return allButtons()
    .filter((b) => b.classList.contains("accent"))
    .map((b) => b.textContent.replace(/\s+/g, " ").trim());
}

async function click(b: HTMLElement): Promise<void> {
  act(() => {
    b.click();
  });
  await settle();
}

// Enter as the browser does it: the keydown reaches the focused element, then an unprevented Enter activates a focused button.
async function pressEnter(): Promise<void> {
  const target = document.activeElement ?? document.body;
  const unprevented = fireEvent.keyDown(target, { key: "Enter" });
  if (unprevented && target instanceof HTMLButtonElement && !target.disabled) {
    act(() => {
      target.click();
    });
  }
  fireEvent.keyUp(target, { key: "Enter" });
  await settle();
}

function toolCall(callId: string, name: string, args: object): ChatEvent {
  return {
    type: "toolCall",
    messageId: "m1",
    partIndex: 0,
    callId,
    name,
    args: args as Record<string, string>,
  };
}

function askHead(call: ChatEvent): ChatEvent[] {
  return [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [{ text: "run the tests", origin: "typed" }],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    call,
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
  ];
}

const SHELL_ASK: ChatEvent[] = [
  ...askHead(
    toolCall("c2", "run_shell", {
      command: "npm test",
      description: "runs the tests",
    }),
  ),
  {
    type: "permissionAsked",
    askId: "a1",
    callId: "c2",
    tool: "run_shell",
    summary: "npm test",
    description: "runs the tests",
    reasons: ["defaultAsk"],
    alwaysAllow: "npm test",
  },
];

const INIT_OFFER: ChatEvent[] = [
  ...askHead(
    toolCall("c2", "edit_file", {
      path: "a.txt",
      oldString: "a",
      newString: "b",
    }),
  ),
  {
    type: "initGitOffered",
    askId: "a1",
    callId: "c2",
    folder: "C:\\work\\plain",
  },
];

const TASK: ChatEvent[] = [
  {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "fix it", origin: "typed" }],
  },
  { type: "taskState", taskId: "t1", state: "running" },
  { type: "messageStarted", messageId: "m1", role: "model" },
  toolCall("c1", "edit_file", {
    path: "a.txt",
    oldString: "a",
    newString: "b",
  }),
  { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
  {
    type: "toolResult",
    callId: "c1",
    name: "edit_file",
    outcome: "ok",
    display: "edited a.txt (+1 −1 lines)",
  },
  { type: "taskState", taskId: "t1", state: "waiting" },
];

interface ChatOpts {
  info?: Partial<ChatInfo>;
  others?: ChatInfo[];
}

// Opens c1 with its history; the subscribe answer's lastSeq is the history's length, so every event is replay-complete.
async function chat(events: ChatEvent[], o: ChatOpts = {}): Promise<Setup> {
  const last = events.length;
  const s = await setup((fr) => {
    fr.chats = [info("c1", { lastSeq: last, ...o.info }), ...(o.others ?? [])];
    fr.on("chat.subscribe", (p) => ({
      lastSeq: p.afterSeq === 0 ? last : (p.afterSeq as number),
    }));
  });
  await openChat(s, "c1");
  if (events.length > 0) {
    await push(
      s,
      events.map((e, i) => ev("c1", i + 1, e)),
    );
  }
  return s;
}

function liveCard(): HTMLElement {
  return must(document.querySelector<HTMLElement>("[data-ask-live]"));
}

function deleteCard(): HTMLElement {
  return screen.getByRole("dialog", { name: "Delete chat" });
}

async function openDelete(index = 0): Promise<void> {
  fireEvent.contextMenu(must(document.querySelectorAll(".chat-row")[index]));
  await settle();
  await click(named("Delete chat"));
}

function discardConfirm(): HTMLElement {
  return must(document.querySelector<HTMLElement>('[role="alertdialog"]'));
}

describe("U2: the accent is only on Allow once", () => {
  test("T-UI-U2-01 a live shell card: Allow once is accent; Always allow and Deny are secondary", async () => {
    await chat(SHELL_ASK, { info: { state: "running", pendingAsk: true } });
    const card = liveCard();
    expect(variants(named(/^Allow once/, card))).toEqual(["accent"]);
    expect(variants(named(/^Always allow/, card))).toEqual([]);
    expect(variants(named(/^Deny/, card))).toEqual([]);
  });

  test("T-UI-U2-02 a live init offer: Yes is accent, No is not", async () => {
    await chat(INIT_OFFER, { info: { state: "running", pendingAsk: true } });
    const card = liveCard();
    expect(variants(named(/^Yes/, card))).toEqual(["accent"]);
    expect(variants(named(/^No/, card))).toEqual([]);
  });

  test("T-UI-U2-03 with a live card, the composer and the sidebar showing, Allow once is the only accent button", async () => {
    await chat(SHELL_ASK, {
      info: { state: "running", pendingAsk: true },
      others: [info("c2")],
    });
    expect(document.querySelector(".chat-row")).not.toBeNull();
    expect(accentLabels()).toEqual(["Allow once Y"]);
  });

  test("T-UI-U2-04 a replayed always-allowed answer: no accent anywhere, and Undo is ghost", async () => {
    await chat([
      ...SHELL_ASK,
      {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      },
    ]);
    expect(document.querySelector("[data-ask-live]")).toBeNull();
    expect(accentLabels()).toEqual([]);
    expect(variants(named("Undo"))).toEqual(["ghost"]);
  });
});

describe("U2: primary buttons", () => {
  test("T-UI-U2-05 Send in an open chat is primary", async () => {
    await chat([]);
    expect(variants(screen.getByRole("button", { name: "Send" }))).toEqual([
      "primary",
    ]);
  });

  test("T-UI-U2-06 New chat in the empty state is primary", async () => {
    await setup((fr) => {
      fr.chats = [info("c1")];
    });
    const empty = must(document.querySelector<HTMLElement>(".empty"));
    expect(variants(named("New chat", empty))).toEqual(["primary"]);
    expect(accentLabels()).toEqual([]);
  });

  test("T-UI-U2-07 Save key on the key card is primary; Not now is secondary", async () => {
    await setup((fr) => {
      fr.hasKey = false;
    });
    const card = screen.getByRole("dialog", { name: "Gemini key" });
    expect(variants(named("Save key", card))).toEqual(["primary"]);
    expect(variants(named("Not now", card))).toEqual([]);
  });

  test("T-UI-U2-08 Continue after a key is saved for a stopped task is primary", async () => {
    const s = await chat([], { info: { state: "stopped" } });
    await push(s, [
      ev("c1", 1, {
        type: "error",
        kind: "authFailed",
        message: "The Gemini key is missing or was rejected. Set it again.",
      }),
      ev("c1", 2, {
        type: "taskState",
        taskId: "t1",
        state: "stopped",
        reason: "authFailed",
      }),
    ]);
    const card = screen.getByRole("dialog", { name: "Gemini key" });
    const field =
      within(card).getByLabelText<HTMLInputElement>("Gemini API key");
    act(() => {
      field.value = "test-key-u2";
    });
    await click(named("Save key", card));
    const saved = screen.getByRole("dialog", { name: "Gemini key" });
    expect(variants(named("Continue", saved))).toEqual(["primary"]);
  });

  test("T-UI-U2-09 Restart on the daemon-stopped card is primary; Open the log is secondary", async () => {
    const s = await chat([]);
    await push(s, [conn("died")]);
    const card = screen.getByRole("dialog", {
      name: "svapna's daemon stopped",
    });
    expect(variants(named("Restart", card))).toEqual(["primary"]);
    expect(variants(named("Open the log", card))).toEqual([]);
    expect(accentLabels()).toEqual([]);
  });

  test("T-UI-U2-10 Try again on the connection error card is primary", async () => {
    const s = await chat([]);
    await push(s, [
      conn("error", { error: "callerRefused", message: "x", daemon: null }),
    ]);
    const card = screen.getByRole("dialog", {
      name: "Can't connect to svapna",
    });
    expect(variants(named("Try again", card))).toEqual(["primary"]);
    expect(accentLabels()).toEqual([]);
  });
});

describe("U2: the Delete card (X1, T4, Q22)", () => {
  test("T-UI-U2-11 Cancel comes first and is ghost; Delete is danger", async () => {
    await chat([], { others: [info("c2")] });
    await openDelete(1);
    const labels = allButtons(deleteCard()).map((b) => b.textContent.trim());
    expect(labels).toEqual(["Cancel", "Delete"]);
    expect(variants(named("Cancel", deleteCard()))).toEqual(["ghost"]);
    expect(variants(named("Delete", deleteCard()))).toEqual(["danger"]);
    expect(accentLabels()).toEqual([]);
  });

  test("T-UI-U2-12 a freshly opened card has focus on Cancel", async () => {
    await chat([], { others: [info("c2")] });
    await openDelete(1);
    expect(document.activeElement).toBe(named("Cancel", deleteCard()));
  });

  test("T-UI-U2-13 Enter on a freshly opened card cancels and sends nothing", async () => {
    const s = await chat([], { others: [info("c2")] });
    await openDelete(1);
    await pressEnter();
    expect(screen.queryByRole("dialog", { name: "Delete chat" })).toBeNull();
    expect(s.fr.requests("chat.delete")).toEqual([]);
  });

  test("T-UI-U2-14 Esc closes the card and sends nothing", async () => {
    const s = await chat([], { others: [info("c2")] });
    await openDelete(1);
    fireEvent.keyDown(document.activeElement ?? document.body, {
      key: "Escape",
    });
    await settle();
    expect(screen.queryByRole("dialog", { name: "Delete chat" })).toBeNull();
    expect(s.fr.requests("chat.delete")).toEqual([]);
  });

  test("T-UI-U2-15 clicking Delete sends one chat.delete for that chat", async () => {
    const s = await chat([], { others: [info("c2")] });
    s.fr.on("chat.delete", () => ({ cloneDeleted: true }));
    await openDelete(1);
    await click(named("Delete", deleteCard()));
    expect(s.fr.requests("chat.delete")).toEqual([{ chatId: "c2" }]);
  });

  test("T-UI-U2-16 disconnected: Delete is disabled, Cancel is not, and reconnecting sends nothing", async () => {
    const s = await chat([], { others: [info("c2")] });
    await openDelete(1);
    await push(s, [conn("reconnecting")]);
    const del = named("Delete", deleteCard());
    expect(del.disabled).toBe(true);
    expect(variants(del)).toEqual(["danger"]);
    expect(named("Cancel", deleteCard()).disabled).toBe(false);
    await click(del);
    await push(s, [CONNECTED]);
    expect(s.fr.requests("chat.delete")).toEqual([]);
    expect(deleteCard()).not.toBeNull();
  });
});

describe("U2: task actions and the Discard confirmation (T3, T4, Q22)", () => {
  test("T-UI-U2-17 the Discard confirmation: Discard is danger, Cancel is ghost", async () => {
    await chat(TASK, { info: { openTask: true } });
    await click(named("Discard"));
    const dialog = discardConfirm();
    expect(variants(named("Discard", dialog))).toEqual(["danger"]);
    expect(variants(named("Cancel", dialog))).toEqual(["ghost"]);
    expect(accentLabels()).toEqual([]);
  });

  test("T-UI-U2-18 disconnected: the confirmation's Discard is disabled and stays danger", async () => {
    const s = await chat(TASK, { info: { openTask: true } });
    await click(named("Discard"));
    await push(s, [conn("reconnecting")]);
    const confirm = named("Discard", discardConfirm());
    expect(confirm.disabled).toBe(true);
    expect(variants(confirm)).toEqual(["danger"]);
  });

  test("T-UI-U2-20 Mark done, Close task and Discard carry no accent", async () => {
    await chat(TASK, { info: { openTask: true } });
    for (const label of ["Mark done", "Close task", "Discard"]) {
      expect(named(label).classList.contains("accent"), label).toBe(false);
    }
    expect(accentLabels()).toEqual([]);
  });
});

describe("U2: queued messages", () => {
  test("T-UI-U2-19 a queued message's Edit and Remove are ghost", async () => {
    const s = await chat([], { info: { state: "running" } });
    await push(s, [
      queueChanged(
        "c1",
        [{ queueId: "q1", spans: [{ text: "later", origin: "typed" }] }],
        [],
      ),
    ]);
    const item = must(document.querySelector<HTMLElement>(".queued li"));
    expect(variants(named("Edit", item))).toEqual(["ghost"]);
    expect(variants(named("Remove", item))).toEqual(["ghost"]);
  });
});

// Vitest's CSS handling empties a stylesheet's ?raw import, so the files are read from disk.
async function source(file: string): Promise<string> {
  const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as {
    readFileSync: (path: URL, encoding: "utf8") => string;
  };
  return fs.readFileSync(new URL(file, import.meta.url), "utf8");
}

interface Rule {
  selector: string;
  body: string;
}

function rules(css: string): Rule[] {
  const out: Rule[] = [];
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of clean.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    out.push({ selector: (m[1] ?? "").trim(), body: m[2] ?? "" });
  }
  return out;
}

function px(value: string, tokens: string): number {
  const v = value.trim();
  const ref = /^var\((--[\w-]+)\)$/.exec(v);
  if (ref?.[1] !== undefined) {
    const def = new RegExp(`${ref[1]}:\\s*([^;]+);`).exec(tokens);
    return px(must(def?.[1]), tokens);
  }
  const n = /^(\d+(?:\.\d+)?)px$/.exec(v);
  if (n?.[1] === undefined) {
    throw new Error(`not a px length: ${v}`);
  }
  return Number(n[1]);
}

describe("U2: styles", () => {
  let tokens = "";
  let all: Rule[] = [];

  beforeAll(async () => {
    tokens = await source("../tokens.css");
    all = rules(await source("../styles.css"));
  });

  test("T-UI-U2-21 buttons have a hit area of at least 28 px, and no button rule sets a smaller height", () => {
    const base = must(all.find((r) => r.selector === "button"));
    const min = must(/min-height:\s*([^;]+);/.exec(base.body)?.[1]);
    expect(px(min, tokens)).toBeGreaterThanOrEqual(28);
    for (const r of all.filter((x) => /\bbutton\b/.test(x.selector))) {
      for (const d of r.body.matchAll(
        /(?:^|[;\s])(min-height|height):\s*([^;]+);/g,
      )) {
        expect(px(must(d[2]), tokens), r.selector).toBeGreaterThanOrEqual(28);
      }
    }
  });

  test("T-UI-U2-22 buttons have hover, pressed and disabled rules, and each variant has its own hover", () => {
    const selectors = all.map((r) => r.selector);
    const has = (re: RegExp) => selectors.some((s) => re.test(s));
    expect(has(/(^|,\s*)button:hover/)).toBe(true);
    expect(has(/(^|,\s*)button:active/)).toBe(true);
    expect(has(/(^|,\s*)button:disabled/)).toBe(true);
    for (const v of VARIANTS) {
      expect(has(new RegExp(`button\\.${v}:hover`)), v).toBe(true);
    }
  });
});
