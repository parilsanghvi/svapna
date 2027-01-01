// @vitest-environment jsdom
/// <reference types="vite/client" />
// UI fix round: U2 button variants, U3 native dialogs, U7 task footer, U5 sidebar rows, U4 notices and the key card, U6 live regions and the working line (ui-fix-round-tests.md T-UI-U2-01 to 22, T-UI-U3-01 to 28, T-UI-U7-01 to 10, T-UI-U5-01 to 12, T-UI-U4-01 to 11, T-UI-U6-01 to 15); U6-08 and 09 with tool folds as tool-fold-tests.md "Tests to update".
import {
  act,
  cleanup,
  fireEvent,
  screen,
  within,
} from "@testing-library/react";
import { beforeAll, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { connectErrorCopy } from "../model/copy";
import {
  HELLO,
  type Setup,
  appTimerCount,
  chatInfo,
  composer,
  conn,
  ev,
  faceOf,
  foldLines,
  note,
  openChat,
  openFolds,
  push,
  queueChanged,
  rpcError,
  settle,
  setup,
  type as typeText,
  useComponentEnv,
  stateChanged,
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
    offers: ["allowOnce", "alwaysAllow", "deny"],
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
  test("T-UI-U2-01 a live shell card: Allow once is accent; Allow and remember and Deny are secondary", async () => {
    await chat(SHELL_ASK, { info: { state: "running", pendingAsk: true } });
    const card = liveCard();
    expect(variants(named(/^Allow once/, card))).toEqual(["accent"]);
    expect(variants(named(/^Allow and remember/, card))).toEqual([]);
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
    expect(variants(named("New chat Ctrl+N", empty))).toEqual(["primary"]);
    expect(accentLabels()).toEqual([]);
  });

  test("T-UI-U2-07 Save key on the key card is primary; Not now is secondary", async () => {
    await setup((fr) => {
      fr.hasKey = false;
    });
    const card = screen.getByRole("dialog", { name: "Your API key" });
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
    const card = screen.getByRole("dialog", { name: "Gemini API key" });
    const field =
      within(card).getByLabelText<HTMLInputElement>("Gemini API key");
    act(() => {
      field.value = "test-key-u2";
    });
    await click(named("Save key", card));
    const saved = screen.getByRole("dialog", { name: "Gemini API key" });
    expect(variants(named("Continue", saved))).toEqual(["primary"]);
  });

  test("T-UI-U2-09 Restart on the daemon-stopped card is primary; Open the log is secondary", async () => {
    const s = await chat([]);
    await push(s, [conn("died")]);
    const card = dialogNamed(DIED_TITLE);
    expect(variants(named("Restart", card))).toEqual(["primary"]);
    expect(variants(named("Open the log", card))).toEqual([]);
    expect(accentLabels()).toEqual([]);
  });

  test("T-UI-U2-10 Try again on the connection error card is primary", async () => {
    const s = await chat([]);
    await push(s, [
      conn("error", { error: "callerRefused", message: "x", daemon: null }),
    ]);
    const card = dialogNamed(ERROR_TITLE);
    expect(variants(named("Try again", card))).toEqual(["primary"]);
    expect(accentLabels()).toEqual([]);
  });
});

describe("U2: the Delete card (X1, T4, Q22)", () => {
  test("T-UI-U2-11 Cancel comes first and is secondary; Delete is danger", async () => {
    await chat([], { others: [info("c2")] });
    await openDelete(1);
    const labels = allButtons(deleteCard()).map((b) => b.textContent.trim());
    expect(labels).toEqual(["Cancel", "Delete"]);
    expect(variants(named("Cancel", deleteCard()))).toEqual([]);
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
    expect(s.fr.requests("chat.delete")).toEqual([
      { chatId: "c2", memories: [], items: [] },
    ]);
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

const DIED_TITLE = "svapna's daemon stopped";
const ERROR_TITLE = "Can't connect to svapna";
const PROJECT_TITLE = "Which project is this folder?";

function openDialogs(): HTMLDialogElement[] {
  return Array.from(
    document.querySelectorAll<HTMLDialogElement>("dialog[open]"),
  );
}

// The died and connection cards' names run on into their message (U6), so a title matches the start of the name.
function dialogNamed(name: string): HTMLElement {
  return screen.getByRole("dialog", {
    name: (n) => n === name || n.startsWith(`${name} `),
  });
}

function rowOf(chatId: string): HTMLElement {
  return must(
    Array.from(document.querySelectorAll<HTMLElement>(".chat-row")).find((r) =>
      r.textContent.includes(`${chatId}-folder`),
    ),
  );
}

function blur(): void {
  act(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
}

async function escape(target: Element = document.body): Promise<void> {
  fireEvent.keyDown(target, { key: "Escape" });
  fireEvent.keyUp(target, { key: "Escape" });
  await settle();
}

async function press(
  k: string,
  target: Element = document.body,
): Promise<void> {
  fireEvent.keyDown(target, { key: k });
  fireEvent.keyUp(target, { key: k });
  await settle();
}

// The live card is in view (jsdom has no layout), so Y, A and N would act on it when nothing else stops them.
function cardInView(): void {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const r = this.classList.contains("rows")
        ? { top: 0, bottom: 600 }
        : this.hasAttribute("data-ask-live")
          ? { top: 100, bottom: 200 }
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
}

// The row menu's Delete chat takes focus on click, as Chromium does, and is gone once the card opens.
async function openDeleteFromMenu(chatId: string): Promise<void> {
  fireEvent.contextMenu(rowOf(chatId));
  await settle();
  const item = named("Delete chat");
  act(() => {
    item.focus();
  });
  await click(item);
}

async function openProjectCard(s: Setup): Promise<void> {
  s.fr.on("chat.create", () => {
    throw rpcError(-32602, "projectAskPending", { askId: "k1" });
  });
  await click(
    named(/^New chat/, screen.getByRole("navigation", { name: "Chats" })),
  );
  await push(s, [
    note("project.ask", {
      askId: "k1",
      folder: "C:\\work\\picked",
      candidates: [{ projectId: "p2", lastKnownPath: "D:\\repo" }],
    }),
  ]);
}

async function running(others: ChatInfo[] = [info("c2")]): Promise<Setup> {
  return chat([], { info: { state: "running" }, others });
}

const AUTH_STOP = [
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
];

interface Opened {
  s: Setup;
  dialog: HTMLElement;
  first: () => HTMLElement;
}

const OPENERS: [string, () => Promise<Opened>][] = [
  [
    "the key card",
    async () => {
      const s = await setup((fr) => {
        fr.hasKey = false;
      });
      const dialog = dialogNamed("Your API key");
      return {
        s,
        dialog,
        first: () => within(dialog).getByLabelText("Gemini API key"),
      };
    },
  ],
  [
    "the died card",
    async () => {
      const s = await running();
      await push(s, [conn("died")]);
      const dialog = dialogNamed(DIED_TITLE);
      return { s, dialog, first: () => named("Restart", dialog) };
    },
  ],
  [
    "the connection error card",
    async () => {
      const s = await running();
      await push(s, [
        conn("error", { error: "callerRefused", message: "x", daemon: null }),
      ]);
      const dialog = dialogNamed(ERROR_TITLE);
      return { s, dialog, first: () => named("Try again", dialog) };
    },
  ],
  [
    "the project card",
    async () => {
      const s = await running();
      await openProjectCard(s);
      const dialog = dialogNamed(PROJECT_TITLE);
      return { s, dialog, first: () => named(/D:\\repo/, dialog) };
    },
  ],
  [
    "the Delete card",
    async () => {
      const s = await running();
      await openDeleteFromMenu("c2");
      const dialog = dialogNamed("Delete chat");
      return { s, dialog, first: () => named("Cancel", dialog) };
    },
  ],
];

describe("U3: the cards are native modal dialogs", () => {
  test("T-UI-U3-01 the key card is an open <dialog> shown through showModal, with its role and label", async () => {
    const shown = vi.spyOn(HTMLDialogElement.prototype, "showModal");
    await setup((fr) => {
      fr.hasKey = false;
    });
    const dialog = dialogNamed("Your API key");
    expect(dialog.tagName).toBe("DIALOG");
    expect(dialog.hasAttribute("open")).toBe(true);
    expect(dialog.getAttribute("role")).toBe("dialog");
    expect(shown.mock.contexts).toContain(dialog);
  });

  test("T-UI-U3-02 the died card: open, no close, and its name is its title then its message", async () => {
    const s = await running();
    await push(s, [conn("died")]);
    const dialog = screen.getByRole("dialog", {
      name: `${DIED_TITLE} The background service that runs your chats isn't running any more.`,
    });
    expect(dialog.tagName).toBe("DIALOG");
    expect(dialog.hasAttribute("open")).toBe(true);
    expect(dialog.getAttribute("closedby")).toBe("none");
    expect(dialog.hasAttribute("aria-describedby")).toBe(false);
  });

  test("T-UI-U3-03 the connection error card: open, no close, and its name is its title then its error copy", async () => {
    const s = await running();
    await push(s, [
      conn("error", { error: "callerRefused", message: "x", daemon: null }),
    ]);
    const dialog = screen.getByRole("dialog", {
      name: `${ERROR_TITLE} ${connectErrorCopy("callerRefused")}`,
    });
    expect(dialog.tagName).toBe("DIALOG");
    expect(dialog.hasAttribute("open")).toBe(true);
    expect(dialog.getAttribute("closedby")).toBe("none");
    expect(dialog.hasAttribute("aria-describedby")).toBe(false);
  });

  test("T-UI-U3-04 the project card is an open <dialog> with its label", async () => {
    const s = await running();
    await openProjectCard(s);
    const dialog = dialogNamed(PROJECT_TITLE);
    expect(dialog.tagName).toBe("DIALOG");
    expect(dialog.hasAttribute("open")).toBe(true);
  });

  test("T-UI-U3-05 the Delete card is an open <dialog> with its label", async () => {
    await running();
    await openDeleteFromMenu("c2");
    const dialog = dialogNamed("Delete chat");
    expect(dialog.tagName).toBe("DIALOG");
    expect(dialog.hasAttribute("open")).toBe(true);
  });

  test("T-UI-U3-06 closing a card's state unmounts it and leaves no open dialog", async () => {
    await setup((fr) => {
      fr.hasKey = false;
    });
    await click(named("Not now", dialogNamed("Your API key")));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(openDialogs()).toEqual([]);
    cleanup();
    await running();
    await openDeleteFromMenu("c2");
    await click(named("Cancel", dialogNamed("Delete chat")));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(openDialogs()).toEqual([]);
  });
});

describe("U3: focus", () => {
  test.each(OPENERS)(
    "T-UI-U3-07 %s takes focus when it opens",
    async (_name, open) => {
      const { dialog, first } = await open();
      expect(document.activeElement).toBe(first());
      expect(dialog.contains(document.activeElement)).toBe(true);
    },
  );

  test("T-P2.6-103 Esc on the first-run key card, which nothing opened, gives focus to the page's heading", async () => {
    await setup((fr) => {
      fr.hasKey = false;
    });
    expect(dialogNamed("Your API key").contains(document.activeElement)).toBe(
      true,
    );
    fireEvent.keyDown(must(document.activeElement), { key: "Escape" });
    await settle();
    expect(openDialogs()).toEqual([]);
    expect(document.activeElement).toBe(
      screen.getByRole("heading", { level: 1, name: "Start with a folder" }),
    );
  });

  test("T-UI-U3-08 the key card gives focus back to the control that had it", async () => {
    const s = await chat([], {
      info: { state: "stopped" },
      others: [info("c2")],
    });
    const row = rowOf("c2");
    act(() => {
      row.focus();
    });
    await push(s, AUTH_STOP);
    await click(named("Not now", dialogNamed("Gemini API key")));
    expect(document.activeElement).toBe(row);
  });

  test("T-UI-U3-09 the Delete card's opener is gone with its deleted row: focus goes to the row beside it (B2 TB5)", async () => {
    const s = await chat([], { others: [info("c2")] });
    s.fr.on("chat.delete", () => ({ cloneDeleted: true }));
    blur();
    await openDeleteFromMenu("c2");
    await click(named("Delete", dialogNamed("Delete chat")));
    expect(s.fr.requests("chat.delete")).toEqual([
      { chatId: "c2", memories: [], items: [] },
    ]);
    expect(document.querySelector('.chat-item[data-chat="c2"]')).toBeNull();
    expect(document.activeElement).toBe(rowOf("c1"));
  });

  test("T-UI-U3-10 the Delete card's opener is gone with its deleted row and a permission card waits: focus goes to the open chat's row", async () => {
    const s = await chat(SHELL_ASK, {
      info: { state: "running", pendingAsk: true },
      others: [info("c2")],
    });
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    s.fr.on("chat.delete", () => ({ cloneDeleted: true }));
    blur();
    await openDeleteFromMenu("c2");
    await click(named("Delete", dialogNamed("Delete chat")));
    expect(document.querySelector('.chat-item[data-chat="c2"]')).toBeNull();
    expect(document.activeElement).toBe(
      document.querySelector(".chat-row.open"),
    );
    expect(document.activeElement).not.toBe(composer());
  });
});

describe("U3: Esc and stray closes (S6, Q22)", () => {
  test("T-UI-U3-11 Esc closes the key card over a running chat and stops nothing", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
      fr.chats = [info("c1", { state: "running" })];
    });
    await openChat(s, "c1");
    await escape();
    expect(screen.queryByRole("dialog", { name: "Your API key" })).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
  });

  test("T-UI-U3-12 Esc closes the project card, answers nothing and stops nothing", async () => {
    const s = await running();
    await openProjectCard(s);
    await escape();
    expect(screen.queryByRole("dialog", { name: PROJECT_TITLE })).toBeNull();
    expect(s.fr.requests("project.answer")).toEqual([]);
    expect(s.fr.requests("chat.cancel")).toEqual([]);
  });

  test("T-UI-U3-13 Esc closes the Delete card over a running chat, deletes nothing and stops nothing", async () => {
    const s = await running();
    await openDeleteFromMenu("c2");
    await escape(document.activeElement ?? document.body);
    expect(screen.queryByRole("dialog", { name: "Delete chat" })).toBeNull();
    expect(s.fr.requests("chat.delete")).toEqual([]);
    expect(s.fr.requests("chat.cancel")).toEqual([]);
  });

  test("T-UI-U3-14 Esc does nothing to the died card over a running chat", async () => {
    const s = await running();
    await push(s, [conn("died")]);
    await escape();
    expect(dialogNamed(DIED_TITLE).hasAttribute("open")).toBe(true);
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    expect(s.fr.commands("daemon_restart")).toEqual([]);
  });

  test("T-UI-U3-15 Esc does nothing to the connection error card over a running chat", async () => {
    const s = await running();
    await push(s, [
      conn("error", { error: "callerRefused", message: "x", daemon: null }),
    ]);
    await escape();
    expect(dialogNamed(ERROR_TITLE).hasAttribute("open")).toBe(true);
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    expect(s.fr.commands("daemon_restart")).toEqual([]);
  });

  test.each(OPENERS)(
    "T-UI-U3-16 %s prevents the browser's cancel",
    async (_name, open) => {
      const { dialog } = await open();
      const cancel = new Event("cancel", { cancelable: true });
      act(() => {
        dialog.dispatchEvent(cancel);
      });
      expect(cancel.defaultPrevented).toBe(true);
      expect(dialog.hasAttribute("open")).toBe(true);
    },
  );

  test.each([
    ["T-UI-U3-17", "the died card", conn("died"), DIED_TITLE],
    [
      "T-UI-U3-18",
      "the connection error card",
      conn("error", { error: "callerRefused", message: "x", daemon: null }),
      ERROR_TITLE,
    ],
  ] as const)(
    "%s %s reopens after a stray close",
    async (_id, _name, item, title) => {
      const s = await running();
      await push(s, [item]);
      const dialog = dialogNamed(title) as HTMLDialogElement;
      act(() => {
        dialog.close();
      });
      await settle();
      expect(dialog.isConnected).toBe(true);
      expect(dialog.hasAttribute("open")).toBe(true);
    },
  );

  test("T-UI-U3-19 the died card stacks above an open Delete card; Esc closes neither and sends nothing", async () => {
    const shown = vi.spyOn(HTMLDialogElement.prototype, "showModal");
    const s = await running();
    await openDeleteFromMenu("c2");
    await push(s, [conn("reconnecting")]);
    await push(s, [conn("died")]);
    const del = dialogNamed("Delete chat");
    const died = dialogNamed(DIED_TITLE);
    expect(openDialogs()).toHaveLength(2);
    const order = shown.mock.contexts;
    expect(order.lastIndexOf(died)).toBeGreaterThan(order.lastIndexOf(del));
    await escape();
    expect(del.hasAttribute("open")).toBe(true);
    expect(died.hasAttribute("open")).toBe(true);
    expect(s.fr.requests("chat.delete")).toEqual([]);
    expect(s.fr.requests("chat.cancel")).toEqual([]);
  });
});

describe("U3: card keys stand down under an open dialog (P3, N4)", () => {
  test("T-UI-U3-20 Y, A and N answer nothing while the Delete card is open", async () => {
    cardInView();
    const s = await chat(SHELL_ASK, {
      info: { state: "running", pendingAsk: true },
      others: [info("c2")],
    });
    await openDeleteFromMenu("c2");
    for (const k of ["y", "a", "n"]) {
      await press(k);
    }
    expect(s.fr.requests("permission.answer")).toEqual([]);
  });

  test("T-UI-U3-21 Y, A and N answer nothing while the key card is open; Y answers once it closes", async () => {
    cardInView();
    const s = await setup((fr) => {
      fr.hasKey = false;
      fr.chats = [
        info("c1", { state: "running", pendingAsk: true, lastSeq: 6 }),
      ];
      fr.on("chat.subscribe", (p) => ({
        lastSeq: p.afterSeq === 0 ? 6 : (p.afterSeq as number),
      }));
    });
    await openChat(s, "c1");
    await push(
      s,
      SHELL_ASK.map((e, i) => ev("c1", i + 1, e)),
    );
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    for (const k of ["y", "a", "n"]) {
      await press(k);
    }
    expect(s.fr.requests("permission.answer")).toEqual([]);
    await click(named("Not now", dialogNamed("Your API key")));
    blur();
    await press("y");
    expect(s.fr.requests("permission.answer")).toEqual([
      { chatId: "c1", askId: "a1", answer: "allowOnce" },
    ]);
  });
});

describe("U3: the Discard confirmation's focus (T4)", () => {
  async function openDiscard(): Promise<{
    s: Setup;
    footer: HTMLButtonElement;
  }> {
    const s = await chat(TASK, { info: { openTask: true } });
    const footer = named("Discard");
    act(() => {
      footer.focus();
    });
    await click(footer);
    return { s, footer };
  }

  test("T-UI-U3-22 opening it moves focus to its Cancel", async () => {
    await openDiscard();
    expect(document.activeElement).toBe(named("Cancel", discardConfirm()));
  });

  test("T-UI-U3-23 closing it by Cancel or Esc gives focus back to the footer's Discard", async () => {
    const { footer } = await openDiscard();
    await click(named("Cancel", discardConfirm()));
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    expect(document.activeElement).toBe(footer);
    await click(footer);
    await escape(document.activeElement ?? document.body);
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    expect(document.activeElement).toBe(footer);
  });

  test("T-UI-U3-24 Enter on a freshly opened confirmation cancels and discards nothing", async () => {
    const { s } = await openDiscard();
    await pressEnter();
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    expect(s.fr.requests("task.discard")).toEqual([]);
  });
});

describe("U3: the composer's focus on chat open (N4)", () => {
  test("T-UI-U3-25 opening a chat with no card waiting focuses the composer", async () => {
    const s = await setup((fr) => {
      fr.chats = [info("c1")];
    });
    blur();
    await openChat(s, "c1");
    expect(document.activeElement).toBe(composer());
  });

  test("T-UI-U3-26 opening a chat listed with pendingAsk leaves the composer unfocused", async () => {
    const s = await setup((fr) => {
      fr.chats = [info("c1", { state: "running", pendingAsk: true })];
    });
    blur();
    await openChat(s, "c1");
    expect(document.activeElement).not.toBe(composer());
  });

  test("T-UI-U3-27 reopening a chat whose live card is already shown leaves the composer unfocused", async () => {
    const s = await setup((fr) => {
      fr.chats = [info("c1", { state: "running", lastSeq: 6 }), info("c2")];
      fr.on("chat.subscribe", (p) =>
        p.chatId === "c1" && p.afterSeq === 0
          ? { lastSeq: 6 }
          : { lastSeq: p.afterSeq as number },
      );
    });
    await openChat(s, "c1");
    await push(
      s,
      SHELL_ASK.map((e, i) => ev("c1", i + 1, e)),
    );
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    await openChat(s, "c2");
    blur();
    await openChat(s, "c1");
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    expect(document.activeElement).not.toBe(composer());
  });

  test("T-UI-U3-28 opening a chat while the key card is open keeps focus in the card", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
      fr.chats = [info("c1")];
    });
    const field = within(dialogNamed("Your API key")).getByLabelText(
      "Gemini API key",
    );
    act(() => {
      field.focus();
    });
    await openChat(s, "c1");
    expect(document.activeElement).toBe(field);
  });
});

function footer(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".task-actions");
}

function footerLabels(): string[] {
  const f = footer();
  return f === null
    ? []
    : allButtons(f).map((b) => b.textContent.replace(/\s+/g, " ").trim());
}

// A task that left a commit is one Bring back now can still bring back (P2.8 A1).
const COMMIT = `9f8e7d6c${"0".repeat(32)}`;

function finishedEvent(
  by: "agent" | "user",
  closedAs: "done" | "abandoned",
  commit: string | null = null,
): ChatEvent {
  return {
    type: "taskFinished",
    taskId: "t1",
    by,
    closedAs,
    commit,
    filesChanged: 2,
    checks: "noneRan",
    flags: [],
  };
}

// TASK with n model messages inside the task, so the chat has more rows than the viewport mounts.
function longTask(n: number): ChatEvent[] {
  const body: ChatEvent[] = [];
  for (let i = 0; i < n; i += 1) {
    const id = `mm${String(i)}`;
    body.push(
      { type: "messageStarted", messageId: id, role: "model" },
      {
        type: "textDelta",
        messageId: id,
        partIndex: 0,
        text: `line ${String(i)}`,
      },
      { type: "partEnd", messageId: id, partIndex: 0 },
      { type: "messageEnded", messageId: id, finishReason: "STOP" },
    );
  }
  return [...TASK.slice(0, 2), ...body, ...TASK.slice(2)];
}

describe("U7: the task footer (T1, T3)", () => {
  test("T-UI-U7-01 Mark done, Close task and Discard sit in one footer after every row, outside the virtualised rows", async () => {
    await chat(TASK, { info: { openTask: true } });
    const f = must(footer());
    expect(footerLabels()).toEqual(["Mark done", "Close task", "Discard"]);
    expect(f.closest(".rows-inner, .row-slot")).toBeNull();
    for (const slot of Array.from(document.querySelectorAll(".row-slot"))) {
      expect(
        slot.compareDocumentPosition(f) & Node.DOCUMENT_POSITION_FOLLOWING,
      ).toBeTruthy();
    }
    for (const label of ["Mark done", "Close task"]) {
      expect(f.contains(named(label))).toBe(true);
    }
  });

  test("T-UI-U7-02 the footer's rule uses the content column width", async () => {
    const all = rules(await source("../styles.css"));
    const rule = must(all.find((r) => r.selector === ".task-actions"));
    expect(rule.body).toMatch(/max-width:\s*var\(--content-width\)/);
  });

  test("T-UI-U7-03 the Discard confirmation shows inside the footer, outside the virtualised rows", async () => {
    await chat(TASK, { info: { openTask: true } });
    await click(named("Discard", must(footer())));
    const confirm = discardConfirm();
    expect(must(footer()).contains(confirm)).toBe(true);
    expect(confirm.closest(".rows-inner, .row-slot")).toBeNull();
  });

  test("T-UI-U7-04 with the last rows scrolled out of the mounted window, the footer still shows", async () => {
    const s = await chat(longTask(100), { info: { openTask: true } });
    const scroller = must(document.querySelector<HTMLElement>(".rows"));
    act(() => {
      scroller.scrollTop = 0;
      scroller.dispatchEvent(new Event("scroll"));
    });
    await settle();
    const rowCount = s.store.getSnapshot().views.c1?.rows.length ?? 0;
    expect(document.querySelectorAll(".row-slot").length).toBeLessThan(
      rowCount,
    );
    expect(footerLabels()).toEqual(["Mark done", "Close task", "Discard"]);
  });

  test("T-UI-U7-05 no footer buttons while running or interrupted; no Discard in a read-only chat", async () => {
    await chat(TASK, { info: { openTask: true, state: "running" } });
    expect(footerLabels()).toEqual([]);
    cleanup();
    await chat(TASK, { info: { openTask: true, state: "interrupted" } });
    expect(footerLabels()).toEqual([]);
    cleanup();
    const s = await chat(TASK, { info: { openTask: true } });
    await push(s, [
      note("chat.workspace", {
        chatId: "c1",
        state: "readOnly",
        kind: "readOnly",
        reason: "midOperation",
        path: "C:\\u\\svwt\\c1",
        branch: "svapna/c1ab",
        sourceBranch: "main",
        baseCommit: `a1b2c3d4e5f6${"1".repeat(28)}`,
        startFolder: "",
        report: { copied: 3, deleted: 0, bytes: 1200000, skipped: [] },
      }),
    ]);
    expect(footerLabels()).toEqual(["Mark done", "Close task"]);
  });

  test("T-UI-U7-06 the footer's buttons send their methods", async () => {
    for (const [label, method] of [
      ["Mark done", "task.markDone"],
      ["Close task", "task.close"],
    ] as const) {
      const s = await chat(TASK, { info: { openTask: true } });
      await click(named(label, must(footer())));
      expect(s.fr.requests(method)).toEqual([{ chatId: "c1" }]);
      cleanup();
    }
    const s = await chat(TASK, { info: { openTask: true } });
    await click(named("Discard", must(footer())));
    await click(named("Discard", discardConfirm()));
    expect(s.fr.requests("task.discard")).toEqual([{ chatId: "c1" }]);
  });

  test.each([
    [
      "agent",
      "done",
      "Task finished",
      "[chevron-right] Finished · 2 files changed in c1-folder · No checks ran",
    ],
    [
      "user",
      "done",
      "Marked done",
      "[chevron-right] Marked done · 2 files changed in c1-folder · No checks ran",
    ],
    [
      "user",
      "abandoned",
      "Closed, edits kept in the private copy",
      "Closed as abandoned",
    ],
  ] as const)(
    "T-UI-U7-07 a %s %s task end: the footer goes, and one divider becomes a folded line once its changes are back, never when abandoned",
    async (by, closedAs, title, settled) => {
      const s = await chat(TASK, { info: { openTask: true } });
      expect(footerLabels()).toHaveLength(3);
      await push(s, [
        ev("c1", 8, finishedEvent(by, closedAs, "9f3c2a1b7e")),
        ev("c1", 9, { type: "taskState", taskId: "t1", state: "finished" }),
      ]);
      expect(footerLabels()).toEqual([]);
      const dividers = document.querySelectorAll(".task-divider");
      expect(dividers).toHaveLength(1);
      const shown = () =>
        faceOf(must(document.querySelector(".task-divider .task-title")));
      expect(shown()).toBe(title);
      await push(s, [
        ev("c1", 10, {
          type: "taskBroughtBack",
          taskIds: ["t1"],
          paths: ["src/a.ts"],
        }),
      ]);
      expect(shown()).toBe(settled);
      expect(document.querySelectorAll(".task-divider")).toHaveLength(1);
    },
  );

  test("T-UI-U7-08 a task end has one divider line and a task start one thin divider", async () => {
    await chat([
      ...TASK,
      finishedEvent("agent", "done"),
      { type: "taskState", taskId: "t1", state: "finished" },
    ]);
    const end = must(document.querySelector(".task-divider"));
    expect(end.querySelectorAll("hr")).toHaveLength(0);
    expect(document.querySelectorAll("hr.task-start")).toHaveLength(1);
    const all = rules(await source("../styles.css"));
    const divider = all.filter((r) => /\.task-divider\b/.test(r.selector));
    const borders = divider.flatMap((r) =>
      Array.from(r.body.matchAll(/(border(?:-top|-bottom)?):\s*([^;]+);/g)).map(
        (m) => `${m[1] ?? ""}: ${(m[2] ?? "").trim()}`,
      ),
    );
    expect(borders.filter((b) => !/:\s*(none|0)$/.test(b))).toHaveLength(1);
  });

  test("T-UI-U7-09 Bring back now on a not-brought-back task is primary and sends task.bringBack", async () => {
    const s = await chat([
      ...TASK,
      finishedEvent("user", "abandoned", COMMIT),
      { type: "taskState", taskId: "t1", state: "finished" },
    ]);
    const b = named("Bring back now");
    expect(variants(b)).toEqual(["primary"]);
    await click(b);
    expect(s.fr.requests("task.bringBack")).toEqual([{ chatId: "c1" }]);
  });

  test("T-UI-U7-10 a discarded task: one divider with its count, and no footer", async () => {
    await chat([
      ...TASK,
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 4, flags: [] },
      { type: "taskState", taskId: "t1", state: "discarded" },
    ]);
    const dividers = document.querySelectorAll(".task-divider");
    expect(dividers).toHaveLength(1);
    expect(must(dividers[0]).textContent).toContain(
      "Changes discarded (4 files)",
    );
    expect(footerLabels()).toEqual([]);
  });
});

function rowsInOrder(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(".chat-row"));
}

function itemOf(chatId: string): HTMLElement {
  return must(
    document.querySelector<HTMLElement>(`.chat-item[data-chat="${chatId}"]`),
  );
}

function moreOf(chatId: string): HTMLButtonElement {
  return must(itemOf(chatId).querySelector<HTMLButtonElement>(".row-more"));
}

async function threeChats(open = "c2"): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [
      info("c1", { createdAt: "2026-12-01T10:00:00Z" }),
      info("c2", { createdAt: "2026-12-02T10:00:00Z" }),
      info("c3", { createdAt: "2026-12-03T10:00:00Z", state: "running" }),
    ];
  });
  await openChat(s, open);
  return s;
}

function cssRule(all: Rule[], selector: string): Rule {
  return must(all.find((r) => r.selector.replace(/\s+/g, " ") === selector));
}

describe("U5: sidebar rows (S2, X1)", () => {
  test("T-UI-U5-01 only the open row has aria-current, and it follows the open chat", async () => {
    const s = await threeChats("c2");
    const current = () =>
      rowsInOrder()
        .filter((r) => r.hasAttribute("aria-current"))
        .map((r) => r.closest(".chat-item")?.getAttribute("data-chat"));
    expect(current()).toEqual(["c2"]);
    await openChat(s, "c3");
    expect(current()).toEqual(["c3"]);
  });

  test("T-UI-U5-02 ArrowDown and ArrowUp move focus between rows, a group's name among them, without opening a chat (B2 TB2)", async () => {
    const s = await threeChats("c2");
    const [first, second] = rowsInOrder();
    const name = must(second)
      .closest(".chat-group")
      ?.querySelector(".group-toggle");
    act(() => {
      must(first).focus();
    });
    for (const [key, to] of [
      ["ArrowDown", name],
      ["ArrowDown", second],
      ["ArrowUp", name],
      ["ArrowUp", first],
    ] as const) {
      fireEvent.keyDown(must(document.activeElement), { key });
      await settle();
      expect(document.activeElement).toBe(to);
    }
    expect(s.store.getSnapshot().openChatId).toBe("c2");
  });

  test("T-UI-U5-03 at the ends of the list, a chat below and a group's name above, focus stays (B2 TB2)", async () => {
    await threeChats("c2");
    const rows = rowsInOrder();
    const last = must(rows[rows.length - 1]);
    act(() => {
      last.focus();
    });
    fireEvent.keyDown(last, { key: "ArrowDown" });
    await settle();
    expect(document.activeElement).toBe(last);
    const first = must(
      document.querySelector<HTMLElement>(".sidebar .group-toggle"),
    );
    act(() => {
      first.focus();
    });
    fireEvent.keyDown(first, { key: "ArrowUp" });
    await settle();
    expect(document.activeElement).toBe(first);
  });

  test("T-UI-U5-04 arrow keys in the composer keep focus in the composer", async () => {
    await threeChats("c2");
    const c = composer();
    act(() => {
      c.focus();
    });
    fireEvent.keyDown(c, { key: "ArrowUp" });
    fireEvent.keyDown(c, { key: "ArrowDown" });
    await settle();
    expect(document.activeElement).toBe(c);
  });

  test("T-UI-U5-05 each row's ⋯ opens the row menu, whose Delete chat deletes that row's chat", async () => {
    const s = await threeChats("c2");
    s.fr.on("chat.delete", () => ({ cloneDeleted: true }));
    for (const id of ["c1", "c2", "c3"]) {
      const label = moreOf(id).getAttribute("aria-label") ?? "";
      expect(label.trim()).not.toBe("");
      expect(faceOf(moreOf(id))).toBe("[ellipsis]");
    }
    await click(moreOf("c1"));
    const menu = within(itemOf("c1")).getByRole("menu");
    await click(named("Delete chat", menu));
    await click(named("Delete", dialogNamed("Delete chat")));
    expect(s.fr.requests("chat.delete")).toEqual([
      { chatId: "c1", memories: [], items: [] },
    ]);
  });

  test("T-UI-U5-06 Esc closes the menu opened from ⋯ and sends nothing", async () => {
    const s = await threeChats("c2");
    await click(moreOf("c1"));
    expect(document.querySelector('[role="menu"]')).not.toBeNull();
    await escape(document.activeElement ?? document.body);
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(s.fr.requests("chat.delete")).toEqual([]);
  });

  test("T-UI-U5-07 right-click on a row still opens its menu", async () => {
    await threeChats("c2");
    fireEvent.contextMenu(must(itemOf("c1").querySelector(".chat-row")));
    await settle();
    expect(
      named("Delete chat", within(itemOf("c1")).getByRole("menu")),
    ).toBeTruthy();
  });

  test("T-UI-U5-08 every row has its ⋯ in the page (the + is on the group header since sidebar T5), shown on hover, focus within and the open row, hidden without leaving the tab order", async () => {
    await threeChats("c2");
    for (const id of ["c1", "c2", "c3"]) {
      expect(
        within(itemOf(id)).getByRole("button", { name: /^More for / }),
      ).toBeTruthy();
      expect(itemOf(id).querySelector(".new-here")).toBeNull();
      const group = must(itemOf(id).closest<HTMLElement>(".chat-group"));
      expect(
        within(group).getByRole("button", { name: `New chat in ${id}-folder` }),
      ).toBeTruthy();
    }
    const all = rules(await source("../styles.css"));
    const hidden = cssRule(all, ".row-actions");
    expect(hidden.body).toMatch(/opacity:\s*0\s*;/);
    const renaming = ".chat-item:has(.chat-rename) .row-actions";
    for (const r of all.filter(
      (x) => /\.row-actions\b/.test(x.selector) && x.selector !== renaming,
    )) {
      expect(r.body, r.selector).not.toMatch(/display:\s*none/);
      expect(r.body, r.selector).not.toMatch(/visibility:\s*hidden/);
    }
    const shown = all.filter((r) => /opacity:\s*1\s*;/.test(r.body));
    const selectors = shown.flatMap((r) =>
      r.selector.split(",").map((x) => x.replace(/\s+/g, " ").trim()),
    );
    for (const want of [
      ".chat-item:hover .row-actions",
      ".chat-item:focus-within .row-actions",
      ".chat-item.open .row-actions",
    ]) {
      expect(selectors).toContain(want);
    }
  });

  test("T-UI-U5-09 the name line and the date line each stay on one line with an ellipsis, and the pill never wraps", async () => {
    const all = rules(await source("../styles.css"));
    for (const sel of [".chat-folder", ".chat-created"]) {
      const body = all
        .filter((r) => r.selector === sel)
        .map((r) => r.body)
        .join(";");
      expect(body, sel).toMatch(/white-space:\s*nowrap/);
      expect(body, sel).toMatch(/overflow:\s*hidden/);
      expect(body, sel).toMatch(/text-overflow:\s*ellipsis/);
    }
    expect(cssRule(all, ".chat-meta .state").body).toMatch(
      /white-space:\s*nowrap/,
    );
  });

  test("T-UI-U5-10 a running chat's row shows its state as a pill with text", async () => {
    await threeChats("c2");
    const pill = must(itemOf("c3").querySelector(".chat-meta .state"));
    expect(pill.classList.contains("running")).toBe(true);
    expect(pill.textContent.trim()).not.toBe("");
  });

  test("T-UI-U5-11 rows are newest first (createdAt without lastActivityAt, sidebar T2), and a state change without lastActivityAt does not reorder them", async () => {
    const s = await threeChats("c2");
    const order = () =>
      Array.from(document.querySelectorAll(".chat-item")).map((li) =>
        li.getAttribute("data-chat"),
      );
    expect(order()).toEqual(["c3", "c2", "c1"]);
    await push(s, [
      {
        kind: "notification",
        method: "chat.stateChanged",
        params: {
          chatId: "c1",
          state: "running",
          lastSeq: 1,
          pendingAsk: false,
        },
      },
    ]);
    expect(order()).toEqual(["c3", "c2", "c1"]);
  });

  test("T-UI-U5-12 Cancel on a Delete card opened from ⋯ gives focus back to that ⋯", async () => {
    await threeChats("c2");
    const more = moreOf("c1");
    act(() => {
      more.focus();
    });
    await click(more);
    await click(named("Delete chat", within(itemOf("c1")).getByRole("menu")));
    await click(named("Cancel", dialogNamed("Delete chat")));
    expect(document.activeElement).toBe(moreOf("c1"));
  });
});

const C1_SENTENCE =
  "svapna checks commands before they run and asks you when it isn't sure. This lowers risk; it is not a security boundary.";

function rulesStatusNote(
  projectId: string,
  state: "ok" | "changedOutside" | "unreadable",
): ReturnType<typeof note> {
  return note("rules.status", {
    projectId,
    state,
    hash: state === "unreadable" ? null : "h1",
    file: `C:\\h\\rules\\${projectId}.toml`,
    changes: [],
    ignoredRuleIds: [],
  });
}

function countIn(text: string, part: string): number {
  return text.split(part).length - 1;
}

function stubClipboard(): string[] {
  const writes: string[] = [];
  Object.defineProperty(navigator, "clipboard", {
    value: {
      writeText: (t: string) => {
        writes.push(t);
        return Promise.resolve();
      },
    },
    configurable: true,
  });
  return writes;
}

describe("U4: the rules notice (R1, C1, Q20)", () => {
  test("T-UI-U4-01 the rules notice sits under the status line, with C1's sentence once", async () => {
    const s = await chat([]);
    await push(s, [rulesStatusNote("p-c1", "changedOutside")]);
    const notice = must(document.querySelector<HTMLElement>(".notice.rules"));
    const line = must(document.querySelector(".status-line"));
    expect(line.contains(notice)).toBe(false);
    expect(
      line.compareDocumentPosition(notice) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(countIn(document.body.textContent, C1_SENTENCE)).toBe(1);
  });

  test("T-UI-U4-02 two rules notices show C1's sentence once", async () => {
    const s = await chat([], { others: [info("c2")] });
    await push(s, [
      rulesStatusNote("p-c1", "changedOutside"),
      rulesStatusNote("p-c2", "unreadable"),
    ]);
    expect(document.querySelectorAll(".notice.rules")).toHaveLength(2);
    expect(countIn(document.body.textContent, C1_SENTENCE)).toBe(1);
  });

  test("T-UI-U4-03 with no rules notice, C1's sentence is nowhere", async () => {
    const s = await chat([]);
    expect(document.body.textContent).not.toContain(C1_SENTENCE);
    await push(s, [rulesStatusNote("p-c1", "changedOutside")]);
    await push(s, [rulesStatusNote("p-c1", "ok")]);
    expect(document.querySelector(".notice.rules")).toBeNull();
    expect(document.body.textContent).not.toContain(C1_SENTENCE);
  });
});

describe("U4: the key card (S8, C22)", () => {
  function keyField(): HTMLInputElement {
    return within(screen.getByRole("dialog")).getByLabelText<HTMLInputElement>(
      "Gemini API key",
    );
  }

  test("T-UI-U4-04 the key field has a visible label", async () => {
    await setup((fr) => {
      fr.hasKey = false;
    });
    const labels = Array.from(keyField().labels ?? []);
    expect(labels.length).toBeGreaterThan(0);
    const label = must(labels[0]);
    expect(label.tagName).toBe("LABEL");
    expect(label.textContent.trim()).toBe("Gemini API key");
    expect(label.hidden).toBe(false);
    expect(label.className).not.toMatch(/sr-only|visually-hidden/);
  });

  test("T-UI-U4-05 Save with an empty or blank field asks for the key and sends nothing", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
    });
    await click(named("Save key", dialogNamed("Your API key")));
    expect(dialogNamed("Your API key").textContent).toContain(
      "Paste your key first",
    );
    act(() => {
      keyField().value = "   ";
    });
    await click(named("Save key", dialogNamed("Your API key")));
    expect(dialogNamed("Your API key").textContent).toContain(
      "Paste your key first",
    );
    expect(s.fr.commands("set_key")).toEqual([]);
  });

  test("T-UI-U4-06 at start with no stopped task, saving closes the card with no Continue", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
      fr.chats = [info("c1")];
    });
    await openChat(s, "c1");
    act(() => {
      keyField().value = "test-key-u4";
    });
    await click(named("Save key", dialogNamed("Your API key")));
    expect(s.fr.commands("set_key")).toHaveLength(1);
    expect(screen.queryByRole("dialog", { name: "Your API key" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
    expect(s.fr.requests("chat.resume")).toEqual([]);
  });

  test("T-UI-U4-07 after an authFailed stop, saving keeps Continue; nothing resumes until it is clicked", async () => {
    const s = await chat([], { info: { state: "stopped" } });
    await push(s, AUTH_STOP);
    act(() => {
      keyField().value = "test-key-u4";
    });
    await click(named("Save key", dialogNamed("Gemini API key")));
    const continueButton = named("Continue", dialogNamed("Gemini API key"));
    expect(s.fr.requests("chat.resume")).toEqual([]);
    await click(continueButton);
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
    expect(screen.queryByRole("dialog", { name: "Gemini API key" })).toBeNull();
  });

  test("T-UI-U4-08 Get a Gemini key opens its https page through open_url only", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
    });
    const link = within(dialogNamed("Your API key")).getByRole("link", {
      name: "Get a Gemini key",
    });
    let unprevented = true;
    act(() => {
      unprevented = fireEvent.click(link);
    });
    await settle();
    expect(unprevented).toBe(false);
    const opened = s.fr.commands("open_url");
    expect(opened).toHaveLength(1);
    expect((opened[0]?.params as { url: string }).url).toMatch(/^https:\/\//);
  });
});

describe("U4: Copied, and the minimum window", () => {
  async function workspaceCopy(): Promise<{ s: Setup; writes: string[] }> {
    const writes = stubClipboard();
    const s = await chat([]);
    await push(s, [
      note("chat.workspace", {
        chatId: "c1",
        state: "ready",
        kind: "clone",
        path: "C:\\u\\svwt\\c1",
        branch: "svapna/c1ab",
        sourceBranch: "main",
        baseCommit: `a1b2c3d4e5f6${"1".repeat(28)}`,
        startFolder: "",
        report: { copied: 3, deleted: 0, bytes: 1200000, skipped: [] },
      }),
    ]);
    await click(must(document.querySelector<HTMLButtonElement>(".ws-toggle")));
    return { s, writes };
  }

  function firstCopy(): HTMLButtonElement {
    return must(
      allButtons().find((b) => /^(Copy|Copied)$/.test(b.textContent.trim())),
    );
  }

  test("T-UI-U4-09 Copy says Copied for 1.5 s after the text reaches the clipboard", async () => {
    vi.useFakeTimers({
      toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"],
    });
    const { writes } = await workspaceCopy();
    const b = firstCopy();
    expect(b.textContent.trim()).toBe("Copy");
    await click(b);
    expect(writes).toHaveLength(1);
    expect(firstCopy().textContent.trim()).toBe("Copied");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1490);
    });
    expect(firstCopy().textContent.trim()).toBe("Copied");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(firstCopy().textContent.trim()).toBe("Copy");
  });

  test("T-UI-U4-10 no timer is left once Copied goes back to Copy", async () => {
    vi.useFakeTimers({
      toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"],
    });
    await workspaceCopy();
    await click(firstCopy());
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });
    expect(firstCopy().textContent.trim()).toBe("Copy");
    expect(await appTimerCount()).toBe(0);
  });

  test("T-UI-U4-11 the main window is built with a 720×480 minimum", async () => {
    const lib = await source("../../src-tauri/src/lib.rs");
    const build = lib.slice(
      lib.indexOf("WebviewWindowBuilder::new(app, MAIN_WINDOW"),
    );
    const chain = build.slice(0, build.indexOf(";"));
    expect(chain).toMatch(/\.min_inner_size\(720(\.0)?, 480(\.0)?\)/);
  });
});

const RUN_START = [
  {
    kind: "notification",
    method: "chat.stateChanged",
    params: { chatId: "c1", state: "running", lastSeq: 2, pendingAsk: false },
  },
  ev("c1", 1, {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "hi", origin: "typed" }],
  }),
  ev("c1", 2, { type: "taskState", taskId: "t1", state: "running" }),
] as const;

function workingLine(): HTMLElement | null {
  const line = document.querySelector<HTMLElement>(".rows .row.working");
  return line?.textContent.includes("Working…") === true ? line : null;
}

function seconds(): string | null {
  return /(\d+) ?s\b/.exec(must(workingLine()).textContent)?.[1] ?? null;
}

function setHidden(hidden: boolean): void {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(
    hidden ? "hidden" : "visible",
  );
  vi.spyOn(document, "hidden", "get").mockReturnValue(hidden);
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"));
  });
}

function fakeClock(): void {
  vi.useFakeTimers({
    toFake: [
      "setTimeout",
      "clearTimeout",
      "setInterval",
      "clearInterval",
      "Date",
    ],
  });
}

async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function regions(live: "polite" | "assertive"): Element[] {
  const role = live === "polite" ? "status" : "alert";
  return Array.from(
    document.querySelectorAll(`[aria-live="${live}"], [role="${role}"]`),
  );
}

function accessibleName(el: Element): string {
  const by = el.getAttribute("aria-labelledby");
  if (by !== null) {
    return by
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" ");
  }
  return el.getAttribute("aria-label") ?? "";
}

describe("U6: the working line (S6, P1.6 N4)", () => {
  test("T-UI-U6-01 a run seen from its start shows a dot, the seconds and Esc to stop", async () => {
    fakeClock();
    const s = await chat([]);
    await push(s, [...RUN_START]);
    const line = must(workingLine());
    expect(line.querySelector(".working-dot")).not.toBeNull();
    expect(line.textContent).toContain("Esc to stop");
    expect(seconds()).toBe("0");
    await advance(3000);
    expect(seconds()).toBe("3");
  });

  test("T-UI-U6-02 opening a chat that is already running shows no seconds", async () => {
    fakeClock();
    const s = await chat([], { info: { state: "running" } });
    await push(s, [...RUN_START]);
    await advance(3000);
    const line = must(workingLine());
    expect(line.querySelector(".working-dot")).not.toBeNull();
    expect(line.textContent).toContain("Esc to stop");
    expect(seconds()).toBeNull();
  });

  test("T-UI-U6-03 leaving the chat and coming back while it runs shows no seconds", async () => {
    fakeClock();
    const s = await chat([], { others: [info("c2")] });
    await push(s, [...RUN_START]);
    expect(seconds()).toBe("0");
    await openChat(s, "c2");
    await openChat(s, "c1");
    await advance(2000);
    expect(seconds()).toBeNull();
  });

  test("T-UI-U6-04 a run that starts while the window is hidden shows no seconds once visible", async () => {
    fakeClock();
    const s = await chat([]);
    setHidden(true);
    await push(s, [...RUN_START]);
    setHidden(false);
    await advance(2000);
    expect(workingLine()).not.toBeNull();
    expect(seconds()).toBeNull();
  });

  test("T-UI-U6-05 no app timer runs while the window is hidden", async () => {
    fakeClock();
    const s = await chat([]);
    await push(s, [...RUN_START]);
    await advance(1000);
    setHidden(true);
    expect(await appTimerCount()).toBe(0);
  });

  test("T-UI-U6-06 when the run ends the working line goes and no app timer is left", async () => {
    fakeClock();
    const s = await chat([]);
    await push(s, [...RUN_START]);
    await advance(1000);
    await push(s, [
      ev("c1", 3, { type: "taskState", taskId: "t1", state: "waiting" }),
      {
        kind: "notification",
        method: "chat.stateChanged",
        params: { chatId: "c1", state: "idle", lastSeq: 3, pendingAsk: false },
      },
    ]);
    expect(workingLine()).toBeNull();
    expect(await appTimerCount()).toBe(0);
  });

  test("T-UI-U6-07 Esc with the working line showing sends one chat.cancel", async () => {
    const s = await chat([]);
    await push(s, [...RUN_START]);
    expect(workingLine()).not.toBeNull();
    await escape();
    expect(s.fr.requests("chat.cancel")).toEqual([{ chatId: "c1" }]);
  });
});

describe("U6: tool verbs", () => {
  function pendingTool(name: string, args: object): ChatEvent[] {
    return [
      {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "go", origin: "typed" }],
      },
      { type: "taskState", taskId: "t1", state: "running" },
      { type: "messageStarted", messageId: "m1", role: "model" },
      toolCall("c1", name, args),
    ];
  }

  function toolLine(): string {
    return must(document.querySelector(".row.tool .fold")).textContent.trim();
  }

  test.each([
    ["edit_file", { path: "a.txt", oldString: "a", newString: "b" }],
    ["write_file", { path: "a.txt", content: "x" }],
    ["read_file", { path: "a.txt" }],
    ["run_shell", { command: "npm test", description: "tests" }],
  ] as const)(
    "T-UI-U6-08 a pending %s call names a verb, not the tool",
    async (name, args) => {
      await chat(pendingTool(name, args), { info: { state: "running" } });
      const line = toolLine();
      expect(line).not.toContain(name);
      expect(line).toMatch(/…$/);
      if (name === "edit_file") {
        expect(line).toBe("Editing a file…");
      }
      expect(foldLines()).toEqual([]);
    },
  );

  test("T-UI-U6-08 b a pending call after an ok call in the same run shows its verb once, below the fold line", async () => {
    await chat(
      [
        ...pendingTool("read_file", { path: "a.txt" }),
        toolCall("c2", "edit_file", {
          path: "a.txt",
          oldString: "a",
          newString: "b",
        }),
        {
          type: "toolResult",
          callId: "c1",
          name: "read_file",
          outcome: "ok",
          display: "read a.txt (1 line)",
        },
      ],
      { info: { state: "running" } },
    );
    expect(foldLines()).toEqual(["Read 1 file"]);
    const slots = () => Array.from(document.querySelectorAll(".row-slot"));
    expect(faceOf(must(slots().at(-1)))).toBe(
      "[chevron-right] Editing a file…",
    );
    await openFolds();
    const texts = slots().map((x) => x.textContent.trim());
    expect(texts.filter((t) => t.includes("Editing a file…"))).toHaveLength(1);
    expect(
      slots()
        .find((x) => x.textContent.includes("Editing a file…"))
        ?.classList.contains("in-group"),
    ).toBe(false);
    expect(texts.join(" ")).not.toMatch(/read_file|edit_file/);
  });

  test("T-UI-U6-09 the result's display replaces the verb", async () => {
    await chat(
      [
        ...pendingTool("edit_file", {
          path: "a.txt",
          oldString: "a",
          newString: "b",
        }),
        {
          type: "toolResult",
          callId: "c1",
          name: "edit_file",
          outcome: "ok",
          display: "edited a.txt (+1 −1 lines)",
        },
      ],
      { info: { state: "running" } },
    );
    expect(foldLines()).toEqual(["Edited 1 file"]);
    expect(document.querySelector(".row.tool")).toBeNull();
    expect(document.body.textContent).not.toContain("Editing a file…");
    await openFolds();
    expect(toolLine()).toContain("edited a.txt (+1 −1 lines)");
    expect(toolLine()).not.toContain("Editing a file…");
  });
});

describe("U6: live regions and card labels", () => {
  test("T-UI-U6-10 one polite and one assertive region, still one of each after switching chats and opening a card", async () => {
    const s = await chat([], { others: [info("c2")] });
    expect(regions("polite")).toHaveLength(1);
    expect(regions("assertive")).toHaveLength(1);
    await openChat(s, "c2");
    await openDeleteFromMenu("c1");
    expect(regions("polite")).toHaveLength(1);
    expect(regions("assertive")).toHaveLength(1);
  });

  test("T-UI-U6-11 running and then idle change the polite region; the assertive one stays empty", async () => {
    const s = await chat([]);
    const polite = must(regions("polite")[0]);
    const assertive = must(regions("assertive")[0]);
    await push(s, [...RUN_START]);
    const running = polite.textContent.trim();
    expect(running).not.toBe("");
    await push(s, [
      ev("c1", 3, { type: "taskState", taskId: "t1", state: "waiting" }),
      {
        kind: "notification",
        method: "chat.stateChanged",
        params: { chatId: "c1", state: "idle", lastSeq: 3, pendingAsk: false },
      },
    ]);
    expect(polite.textContent.trim()).not.toBe("");
    expect(polite.textContent.trim()).not.toBe(running);
    expect(assertive.textContent.trim()).toBe("");
  });

  test("T-UI-U6-12 a stop with an error is announced in the assertive region", async () => {
    const s = await chat([]);
    await push(s, [...RUN_START]);
    await push(s, [
      ev("c1", 3, {
        type: "error",
        kind: "transient",
        message:
          "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.",
      }),
      ev("c1", 4, {
        type: "taskState",
        taskId: "t1",
        state: "stopped",
        reason: "transient",
      }),
    ]);
    const said = must(regions("assertive")[0]).textContent.trim();
    expect(said).not.toBe("");
    expect(must(document.querySelector(".row.stop")).textContent).toContain(
      said.replace(/\u00a0$/, ""),
    );
    await push(s, [stateChanged("c1", "stopped", 4)]);
    expect(must(regions("assertive")[0]).textContent).not.toBe("");
    await push(s, [
      ev("c1", 5, { type: "taskState", taskId: "t1", state: "running" }),
      stateChanged("c1", "running", 5),
    ]);
    expect(must(regions("assertive")[0]).textContent).toBe("");
  });

  test("T-UI-U6-13 the died and connection error cards carry their message in their accessible name", async () => {
    const s = await running();
    await push(s, [conn("died")]);
    expect(accessibleName(dialogNamed(DIED_TITLE))).toContain(
      "isn't running any more",
    );
    cleanup();
    const t = await running();
    await push(t, [
      conn("error", { error: "callerRefused", message: "x", daemon: null }),
    ]);
    const card = must(document.querySelector('dialog[open][role="dialog"]'));
    expect(accessibleName(card)).toContain(connectErrorCopy("callerRefused"));
  });

  test("T-UI-U6-14 the working line is outside the virtualised rows; motion is opacity or transform only and off under reduced motion", async () => {
    const s = await chat([]);
    await push(s, [...RUN_START]);
    expect(must(workingLine()).closest(".row-slot, .rows-inner")).toBeNull();
    const css = await source("../styles.css");
    for (const m of css.matchAll(
      /@keyframes\s+[\w-]+\s*\{((?:[^{}]*\{[^{}]*\})*)[^{}]*\}/g,
    )) {
      const props = Array.from((m[1] ?? "").matchAll(/([\w-]+)\s*:/g)).map(
        (p) => p[1],
      );
      for (const p of props) {
        expect(["opacity", "transform"]).toContain(p);
      }
    }
    for (const m of css.matchAll(/transition(?:-property)?:\s*([^;]+);/g)) {
      for (const part of (m[1] ?? "").split(",")) {
        expect(["opacity", "transform", "none"]).toContain(
          part.trim().split(/\s+/)[0],
        );
      }
    }
    const animated = rules(css)
      .filter((r) => /animation(?:-name)?:\s*(?!none)/.test(r.body))
      .map((r) => r.selector);
    const reduced =
      /@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{((?:[^{}]*\{[^{}]*\})*)[^{}]*\}/.exec(
        css,
      )?.[1] ?? "";
    const off = rules(reduced)
      .filter((r) => /animation:\s*none/.test(r.body))
      .flatMap((r) => r.selector.split(",").map((x) => x.trim()));
    expect(animated.length).toBeGreaterThan(0);
    for (const sel of animated) {
      for (const one of sel.split(",").map((x) => x.trim())) {
        expect(off).toContain(one);
      }
    }
  });

  test("T-UI-U6-15 a failed send's error is announced in the assertive region", async () => {
    const s = await chat([]);
    s.fr.on("chat.send", () => {
      throw rpcError(-32602, "invalidMessage");
    });
    const c = composer();
    act(() => {
      c.focus();
    });
    typeText(c, "hello");
    fireEvent.keyDown(c, { key: "Enter" });
    await settle();
    expect(document.body.textContent).toContain("That message can't be sent.");
    expect(must(regions("assertive")[0]).textContent).toContain(
      "That message can't be sent.",
    );
    act(() => {
      s.store.draft("c1").clear();
    });
    expect(document.body.textContent).not.toContain(
      "That message can't be sent.",
    );
  });
});
