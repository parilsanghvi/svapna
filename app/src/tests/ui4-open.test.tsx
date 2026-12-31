// @vitest-environment jsdom
// UI-4: a chat opens at its end, whatever was done in the one before it (ui4-limits-and-checks-tests.md U4-100 to U4-102).
import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { ev, push, settle } from "./harness";
import { must } from "./a4-fixtures";
import {
  START,
  type Setup9,
  chatPane,
  chatRow,
  click,
  o9Info,
  open9,
  text,
  useO9Env,
} from "./o9-fixtures";
import { ASK, CALL, REVIEW, answer, ctrlJ, rowsBox } from "./ui2-fixtures";

useO9Env(["notify_waiting"]);

beforeEach(() => {
  Element.prototype.scrollTo = function (this: Element, o?: unknown) {
    this.scrollTop = (o as ScrollToOptions).top ?? 0;
    this.dispatchEvent(new Event("scroll"));
  };
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(100_000);
});
afterEach(() => {
  Reflect.deleteProperty(Element.prototype, "scrollTo");
});

const TOOL: ChatEvent[] = [
  { type: "messageStarted", messageId: "tool", role: "model" },
  {
    type: "toolCall",
    messageId: "tool",
    partIndex: 0,
    callId: "k9",
    name: "list",
    args: {},
  },
  { type: "messageEnded", messageId: "tool", finishReason: "STOP" },
  {
    type: "toolResult",
    callId: "k9",
    name: "list",
    outcome: "ok",
    display: "two files",
  },
];
const FILES: ChatEvent = {
  ...REVIEW,
  sections: [
    {
      id: "rest",
      kind: "rest",
      flagged: false,
      paths: [{ path: "src/a.ts", status: "modified" }],
      omitted: 0,
    },
  ],
} as ChatEvent;

const long = (name: string): ChatEvent[] => [
  ...START,
  ...Array.from({ length: 150 }, (_, i) =>
    answer(`${name}${String(i)}`, `${name} line ${String(i)}.`),
  ).flat(),
];

// The first chat is open and drawn to its end; the second holds `other`.
async function two(
  first: ChatEvent[],
  other: ChatEvent[],
  info: Partial<ChatInfo> = {},
): Promise<Setup9> {
  const s = await open9({
    chats: [
      o9Info("c2", { lastSeq: first.length }),
      o9Info("c3", { lastSeq: other.length, ...info }),
    ],
    stored: { c2: first, c3: other },
    open: "c2",
    configure: (fr) => {
      fr.on("chat.subscribe", (p) => ({
        lastSeq: p.chatId === "c2" ? first.length : other.length,
      }));
    },
  });
  await push(
    s,
    first.map((e, i) => ev("c2", i + 1, e)),
  );
  await scrolled();
  return s;
}

async function scrolled(): Promise<void> {
  act(() => {
    rowsBox().dispatchEvent(new Event("scroll"));
  });
  await settle();
}

const shows = (words: string): boolean => text(chatPane()).includes(words);

async function fold(within: string): Promise<void> {
  const line = must(
    rowsBox().querySelector<HTMLElement>(`${within} [aria-expanded="false"]`),
  );
  await click(line);
  expect(line.isConnected ? line.getAttribute("aria-expanded") : "true").toBe(
    "true",
  );
}

const BEFORE: [string, ChatEvent[], () => Promise<void>][] = [
  [
    "scrolling up",
    long("first"),
    async () => {
      rowsBox().scrollTop = 0;
      await scrolled();
      expect(shows("first line 149.")).toBe(false);
    },
  ],
  [
    "opening a tool line",
    [...long("first"), ...TOOL, ...answer("end", "The end.")],
    () => fold(".tool-group"),
  ],
  [
    "opening a review section",
    [...long("first"), FILES],
    () => fold("[data-card]"),
  ],
];

// Opens c3 by `how`; its rows arrive after it is shown, and a browser scrolls a list with no rows to 0.
async function goTo(
  s: Setup9,
  other: ChatEvent[],
  how: () => Promise<void> = () => click(chatRow("c3")),
): Promise<void> {
  await how();
  expect(s.store.getSnapshot().openChatId).toBe("c3");
  rowsBox().scrollTop = 0;
  await push(
    s,
    other.map((e, i) => ev("c3", i + 1, e)),
  );
  await scrolled();
}

describe("U4-100 a chat opens at its end", () => {
  test.each(BEFORE)("after %s in the one before", async (_, first, act2) => {
    const other = long("second");
    const s = await two(first, other);
    await act2();
    await goTo(s, other);
    expect(rowsBox().scrollTop).toBe(100_000);
    expect(shows("second line 149.")).toBe(true);
    expect(shows("second line 0.")).toBe(false);
  });

  test("and again when one goes back to the first", async () => {
    const [first, other] = [long("first"), long("second")];
    const s = await two(first, other);
    await goTo(s, other);
    rowsBox().scrollTop = 0;
    await scrolled();
    await click(chatRow("c2"));
    await scrolled();
    expect(rowsBox().scrollTop).toBe(100_000);
    expect(shows("first line 149.")).toBe(true);
  });
});

describe("U4-101 Ctrl+J still goes to the card", () => {
  test.each(BEFORE)("after %s in the one before", async (_, first, act2) => {
    const other = [...long("second"), CALL, ASK];
    const s = await two(first, other, { state: "running", pendingAsk: true });
    await act2();
    await goTo(s, other, () => ctrlJ());
    const card = must(rowsBox().querySelector("[data-ask-live]"));
    const slot = must(card.closest<HTMLElement>(".row-slot"));
    const top = parseFloat(slot.style.top);
    const from = rowsBox().scrollTop;
    expect(top).toBeGreaterThanOrEqual(from);
    expect(top).toBeLessThan(from + 600);
  });
});
