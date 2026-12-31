// A chat that uses MCP tools (docs/specs/mcp5-screens-tests.md, parts 5c and 5d): its events, its card and its lines.
import { act, cleanup, fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import type { OutsideAsk } from "../generated/OutsideAsk";
import type { OutsideLine } from "../generated/OutsideLine";
import type { OutsideResult } from "../generated/OutsideResult";
import type { OutsideStage } from "../generated/OutsideStage";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { ServerKey } from "../model/serverCopy";
import { must } from "./a4-fixtures";
import { ev, openFolds, push, settle, stateChanged } from "./harness";
import {
  type Daemon,
  SITE,
  type Setup5,
  openWindow,
  t,
  words,
} from "./mcp5-fixtures";
import { type Opts, chatPane, click, o9Info, sent } from "./o9-fixtures";

export type Call = Extract<OutsideAsk, { kind: "call" }>;
export type Start = Extract<OutsideAsk, { kind: "start" }>;

const CHAT = "c2";

// What the agent wrote for the call; the window gets it and never draws it (D4).
const RAW = {
  server: "RAW-server",
  tool: "RAW-tool",
  query: "RAW-query",
  input: { RAWname: "RAW-value" },
};

export const noRaw = (): void => {
  expect(document.documentElement.outerHTML).not.toContain("RAW");
};

export const TASK: ChatEvent[] = [
  {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "look at issue 139", origin: "typed" }],
  },
  { type: "taskState", taskId: "t1", state: "running" },
];

export const used = (callId = "k1", name = "call_tool"): ChatEvent => ({
  type: "toolCall",
  messageId: `m-${callId}`,
  partIndex: 0,
  callId,
  name,
  args: RAW,
});

export const call = (patch: Partial<Call> = {}): Call => ({
  kind: "call",
  server: "Tracker",
  place: SITE,
  isProgram: false,
  tool: "create_comment",
  title: null,
  description: null,
  onlyReads: null,
  input: { issue: 139 },
  paths: [],
  changed: null,
  mayHaveRun: false,
  why: [],
  isAllowed: false,
  ...patch,
});

export const start = (patch: Partial<Start> = {}): Start => ({
  kind: "start",
  server: "Files",
  command: "node tools/server.mjs",
  files: [{ path: "tools/server.mjs", content: "serve();", lines: 1 }],
  ...patch,
});

export const TWO: PermissionAnswer[] = ["allowOnce", "deny"];
export const THREE: PermissionAnswer[] = ["allowOnce", "alwaysAllow", "deny"];

export const asks = (
  outside: OutsideAsk,
  offers = TWO,
  callId = "k1",
): ChatEvent => ({
  type: "permissionAsked",
  askId: `ask-${callId}`,
  callId,
  tool: "call_tool",
  summary: "RAW-summary",
  reasons: ["defaultAsk"],
  alwaysAllow: null,
  offers,
  outside,
});

export const answered = (
  answer: PermissionAnswer,
  patch: object = {},
  callId = "k1",
): ChatEvent => ({
  type: "permissionAnswered",
  askId: `ask-${callId}`,
  answer,
  ...patch,
});

export const stage = (
  now: OutsideStage,
  tool: string | null = null,
  callId = "k1",
  server = "Tracker",
): ChatEvent => ({
  type: "toolProgress",
  callId,
  stage: now,
  server,
  ...(tool !== null && { tool }),
});

export const line = (patch: Partial<OutsideLine> = {}): OutsideLine => ({
  how: "done",
  server: "Tracker",
  tool: "create_comment",
  sent: true,
  byRule: false,
  isEmpty: false,
  ...patch,
});

export const result = (
  outside: OutsideLine | null,
  callId = "k1",
  name = "call_tool",
): ChatEvent => ({
  type: "toolResult",
  callId,
  name,
  outcome:
    outside === null || ["done", "lookup"].includes(outside.how)
      ? "ok"
      : "error",
  display: name,
  ...(outside !== null && { outside }),
});

export interface ChatOpts extends Opts {
  state?: ChatState;
  info?: Partial<ChatInfo>;
  daemon?: Partial<Daemon>;
  // Leaves the app's groups of tool lines as they come; else they are opened, so that a case sees its line.
  keepsGroups?: boolean;
}

export async function openChat5(
  events: ChatEvent[],
  {
    state = "running",
    info = {},
    daemon = {},
    keepsGroups = false,
    ...o
  }: ChatOpts = {},
): Promise<Setup5> {
  const s = await openWindow(daemon, {
    chats: [
      o9Info("c1"),
      o9Info(CHAT, {
        state,
        openTask: true,
        lastSeq: events.length,
        ...info,
      }),
      o9Info("c3"),
    ],
    stored: { [CHAT]: events },
    open: CHAT,
    ...o,
  });
  if (!keepsGroups) {
    await openFolds();
  }
  return s;
}

export const openCard = (
  outside: OutsideAsk,
  offers = TWO,
  o: ChatOpts = {},
): Promise<Setup5> => openChat5([...TASK, used(), asks(outside, offers)], o);

const lastSeq = (s: Setup5): number =>
  must(s.store.getSnapshot().views[CHAT]).lastSeq;

export async function told(s: Setup5, ...events: ChatEvent[]): Promise<void> {
  const from = lastSeq(s) + 1;
  await push(
    s,
    events.map((e, i) => ev(CHAT, from + i, e)),
  );
  await openFolds();
}

export const turned = (s: Setup5, state: ChatState): Promise<number> =>
  push(s, [stateChanged(CHAT, state, lastSeq(s))]);

export const cardOf = (): HTMLElement | null =>
  document.querySelector<HTMLElement>("[data-ask-live]");
export const card = (): HTMLElement => must(cardOf());

export const reasons = (): string[] =>
  Array.from(card().querySelectorAll(".ask-reason:not(.out-cover-low)"), (el) =>
    words(el),
  );

export const buttonsOf = (): string[] =>
  Array.from(card().querySelectorAll(".actions button"), (el) =>
    words(el).replace(/ [YAN]$/, ""),
  );

export const filled = (): string[] =>
  Array.from(card().querySelectorAll(".actions .accent"), (el) => words(el));

export const showAll = (at = 0, root: ParentNode = card()): Promise<void> =>
  click(
    must(
      Array.from(root.querySelectorAll("button")).filter(
        (one) => one.textContent === t("card.showAll"),
      )[at],
    ),
  );

// The inputs in view, each name with the element of its value.
export const inputs = (): Map<string, HTMLElement> =>
  new Map(
    Array.from(card().querySelectorAll(".out-in dt"), (el) => [
      words(el),
      must(el.nextElementSibling as HTMLElement | null),
    ]),
  );

export const inputOf = (name: string): HTMLElement =>
  must(inputs().get(name) ?? null);

// The text of an input as it stands, without svapna's own words about the cut.
export function shownOf(name: string): string {
  const copy = must(inputOf(name).querySelector("pre")).cloneNode(
    true,
  ) as Element;
  copy.querySelectorAll(".out-gone").forEach((el) => {
    el.remove();
  });
  return copy.textContent;
}

export const goneOf = (root: Element): string | null =>
  root.querySelector(".out-gone")?.textContent ?? null;

// The two numbers of a sentence such as "… 1 of 601 characters are hidden."
export function hiddenOf(root: Element): { rest: number; n: number } {
  const [rest, n] = must(goneOf(root)?.match(/[\d.,\u202f\u00a0]*\d/g)).map(
    (one) => Number(one.replace(/\D/g, "")),
  );
  return { rest: must(rest), n: must(n) };
}

export const says = (key: ServerKey, filling = {}): boolean =>
  words(card()).includes(t(key, filling));

export const pairs = (): { what: string; before: string; now: string }[] =>
  Array.from(card().querySelectorAll(".ts-pair"), (el) => {
    const [before, now] = Array.from(el.querySelectorAll(".box"), (one) =>
      words(one),
    );
    return {
      what: words(el.querySelector(".what")),
      before: must(before),
      now: must(now),
    };
  });

export const answers = (s: Setup5): Record<string, unknown>[] =>
  sent(s, "permission.answer");

export async function hit(
  key: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<void> {
  act(() => {
    fireEvent.keyDown(target, { key, ...init });
  });
  await settle();
}

// The lines of the MCP tools in the chat, in order.
export const toolLines = (): HTMLElement[] =>
  Array.from(chatPane().querySelectorAll<HTMLElement>(".row.tool"));

export const linesNow = (): string[] =>
  toolLines().map((el) =>
    words(el.querySelector(".out-line") ?? el.querySelector(".fold") ?? el),
  );

export const openLine = (at = 0): Promise<void> =>
  click(must(must(toolLines()[at]).querySelector(".fold")));

export const detail = (at = 0): string =>
  words(must(toolLines()[at]).querySelector(".tool-detail"));

// What the daemon knows of a call that is opened.
export function knows(
  s: Setup5,
  outside: OutsideResult | null,
  output = "AGENT-GOT",
): void {
  s.fr.on("chat.toolResult", () => ({
    modelCopy: { output },
    ...(outside !== null && { outside }),
  }));
}

export const ask = (): HTMLElement | null =>
  within(document.body).queryByRole("alertdialog");

let clock = 0;

export const later = (ms: number): void => {
  clock += ms;
};

// A clock that stands still, and a card that is in view; jsdom has no layout. No case may leave the agent's own arguments on the screen.
export function useCardEnv(): void {
  afterEach(() => {
    try {
      noRaw();
    } catch (e) {
      cleanup();
      throw e;
    }
  });
  beforeEach(() => {
    Element.prototype.scrollIntoView = () => undefined;
    clock = 10_000;
    vi.spyOn(performance, "now").mockImplementation(() => clock);
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
      function (this: Element) {
        const isCard = this.hasAttribute("data-ask-live");
        const isRows = this.classList.contains("rows");
        return new DOMRect(
          0,
          isCard ? 100 : 0,
          800,
          isRows ? 600 : isCard ? 200 : 0,
        );
      },
    );
  });
}
