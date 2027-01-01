// @vitest-environment jsdom
// "Jump to newest" (pol3-6-endings-keys-rename-tests.md T-POL3-39 to 46).
import { act, fireEvent } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { must } from "./a4-fixtures";
import { composer, ev, openChat, push, settle } from "./harness";
import {
  START,
  type Setup9,
  buttons,
  byUser,
  chatRow,
  click,
  useO9Env,
} from "./o9-fixtures";
import { hear, openFour, usePol2Env } from "./pol2-fixtures";
import { ASK, CALL, answer, rowsBox, said, stateNote } from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePol2Env();

const VIEW = 600;
let tall = 0;
let card = { top: 100, bottom: 300 };

beforeEach(() => {
  tall = 10_000;
  card = { top: 100, bottom: 300 };
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(
    () => tall,
  );
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const r = this.hasAttribute("data-card")
        ? card
        : { top: 0, bottom: this.classList.contains("rows") ? VIEW : 0 };
      return new DOMRect(0, r.top, 800, r.bottom - r.top);
    },
  );
  Element.prototype.scrollTo = function (this: Element, o?: unknown) {
    this.scrollTop = (o as ScrollToOptions).top ?? 0;
  };
  Element.prototype.scrollIntoView = () => undefined;
});

const OPEN_ANSWER: ChatEvent[] = [
  { type: "messageStarted", messageId: "live", role: "model" },
  { type: "textDelta", messageId: "live", partIndex: 0, text: "First" },
];
const MORE: ChatEvent = {
  type: "textDelta",
  messageId: "live",
  partIndex: 0,
  text: " and more.",
};
const LISTED: ChatEvent[] = [
  {
    type: "toolCall",
    messageId: "m0",
    partIndex: 0,
    callId: "k0",
    name: "list",
    args: {},
  },
  {
    type: "toolResult",
    callId: "k0",
    name: "list",
    outcome: "ok",
    display: "two files",
  },
];
const STORED = [...START, ...LISTED, ...OPEN_ANSWER];

const open = (
  events: ChatEvent[] = STORED,
  info: Partial<ChatInfo> = {},
): Promise<Setup9> =>
  openFour(
    {
      A: {
        state: "running",
        openTask: true,
        lastSeq: events.length,
        ...info,
      },
    },
    { stored: { A: events } },
  );

async function grow(s: Setup9, events: ChatEvent[], by = 100): Promise<void> {
  tall += by;
  const from = s.store.getSnapshot().views.A?.lastSeq ?? 0;
  await push(
    s,
    events.map((e, i) => ev("A", from + 1 + i, e)),
  );
}

async function scrollTo(top: number): Promise<void> {
  act(() => {
    rowsBox().scrollTop = top;
    fireEvent.scroll(rowsBox());
  });
  await settle();
}
const toEnd = (): Promise<void> => scrollTo(tall - VIEW);

const all = (): HTMLButtonElement[] => buttons(document.body, "Jump to newest");
const JUMP = (): HTMLButtonElement => {
  expect(all()).toHaveLength(1);
  return must(all()[0]);
};
const cardLine = (): Element | null => document.querySelector(".waiting-line");

describe("JN1 when it shows", () => {
  test.each<[string, ChatEvent[]]>([
    ["text in the open answer", [MORE]],
    ["a new row", answer("m9", "Done.")],
    ["a user's message", [said("u9")]],
  ])("T-POL3-39 scrolled up, then %s", async (_, events) => {
    const s = await open();
    await scrollTo(2000);
    expect(all()).toEqual([]);
    await grow(s, events);
    JUMP();
    expect(rowsBox().scrollTop).toBe(2000);
  });

  test("T-POL3-40 at the end, while text comes: none, and the end is followed", async () => {
    const s = await open();
    await grow(s, [MORE]);
    await grow(s, answer("m9", "Done."));
    expect(all()).toEqual([]);
    expect(rowsBox().scrollTop).toBe(tall);
  });

  test("T-POL3-40 scrolling, a fold, a resize or a state alone: none", async () => {
    const s = await open();
    await scrollTo(2000);
    await scrollTo(3000);
    tall += 400;
    await click(must(rowsBox().querySelector('[aria-expanded="false"]')));
    expect(all()).toEqual([]);
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    await settle();
    await push(s, [stateNote("A", "running", STORED.length)]);
    await scrollTo(1000);
    expect(all()).toEqual([]);
  });

  test("T-POL3-40 a rule taken back further up is nothing new at the end", async () => {
    const asked: ChatEvent[] = [
      CALL,
      ASK,
      {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      },
      {
        type: "toolResult",
        callId: "k1",
        name: "run_shell",
        outcome: "ok",
        display: "npm test",
      },
    ];
    const s = await open([...START, ...asked, ...OPEN_ANSWER]);
    await scrollTo(2000);
    await grow(
      s,
      [{ type: "permissionRuleUndone", askId: "a1", ruleId: "r1" }],
      0,
    );
    expect(all()).toEqual([]);
  });

  test("T-POL3-41 a fold opened at the end, then new text", async () => {
    const s = await open();
    await toEnd();
    tall += 400;
    await click(must(rowsBox().querySelector('[aria-expanded="false"]')));
    expect(all()).toEqual([]);
    await grow(s, [MORE]);
    JUMP();
  });

  test("T-POL3-42 gone at the end, however one gets there", async () => {
    const s = await open();
    await scrollTo(2000);
    await grow(s, [MORE]);
    await toEnd();
    expect(all()).toEqual([]);
    await scrollTo(2000);
    expect(all()).toEqual([]);
    await grow(s, [MORE]);
    await scrollTo(tall - VIEW - 200);
    JUMP();
    await scrollTo(tall - VIEW - 1);
    expect(all()).toEqual([]);
  });

  test("T-POL3-42 gone in another chat, and not back with the first one", async () => {
    const s = await open();
    await scrollTo(2000);
    await grow(s, [MORE]);
    JUMP();
    await openChat(s, "B");
    expect(all()).toEqual([]);
    await openChat(s, "A");
    expect(all()).toEqual([]);
    await scrollTo(2000);
    expect(all()).toEqual([]);
  });
});

describe("JN2 one line at a time", () => {
  test("T-POL3-43 not while the line for a waiting card shows, and after it", async () => {
    const s = await open();
    await scrollTo(2000);
    card = { top: 5000, bottom: 5200 };
    await grow(s, [CALL, ASK]);
    expect(cardLine()).not.toBeNull();
    expect(all()).toEqual([]);
    await grow(s, [
      { type: "permissionAnswered", askId: "a1", answer: "deny" },
    ]);
    expect(cardLine()).toBeNull();
    JUMP();
  });
});

describe("JN3, JN4 a press", () => {
  test("T-POL3-44 to the end, and what comes after is followed", async () => {
    const s = await open();
    await scrollTo(2000);
    await grow(s, [MORE]);
    await click(JUMP());
    expect(rowsBox().scrollTop).toBe(tall);
    expect(all()).toEqual([]);
    await grow(s, [MORE], 500);
    expect(rowsBox().scrollTop).toBe(tall);
    expect(all()).toEqual([]);
  });

  test("T-POL3-44 with a waiting card taller than the view: the card's top", async () => {
    const s = await open([...STORED, CALL, ASK], { pendingAsk: true });
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(
      function (this: HTMLElement) {
        return this.hasAttribute("data-ask-live") ? 900 : 40;
      },
    );
    card = { top: 200, bottom: 1100 };
    await scrollTo(2000);
    await grow(s, [MORE]);
    await click(JUMP());
    expect(rowsBox().scrollTop).toBe(2200);
  });

  test("T-POL3-45 by keyboard the message box gets the focus", async () => {
    const s = await open();
    await scrollTo(2000);
    await grow(s, [MORE]);
    await byUser(() => {
      JUMP().focus();
      JUMP().click();
    });
    expect(document.activeElement).toBe(composer());
  });

  test.each<[string, () => Element]>([
    ["the sidebar", () => chatRow("B")],
    ["the mode button", () => must(document.querySelector("button.mode"))],
  ])("T-POL3-45 a click leaves it on %s", async (_, where) => {
    const s = await open();
    await scrollTo(2000);
    const el = where() as HTMLElement;
    act(() => {
      el.focus();
    });
    await grow(s, [MORE]);
    const button = JUMP();
    let isKept = false;
    await byUser(() => {
      isKept = !fireEvent.mouseDown(button);
      fireEvent.click(button, { detail: 1 });
    });
    expect(isKept).toBe(true);
    expect(all()).toEqual([]);
    expect(document.activeElement).toBe(el);
  });
});

describe("JN5 it stays out of the way", () => {
  test("T-POL3-46 not announced, and the text being read stays", async () => {
    const s = await open();
    await scrollTo(2000);
    const heard = hear();
    await grow(s, [MORE]);
    expect(JUMP().closest("[aria-live], [role=status]")).toBeNull();
    expect(rowsBox().contains(JUMP())).toBe(false);
    expect(rowsBox().scrollTop).toBe(2000);
    expect([...heard.polite(), ...heard.assertive()].join()).not.toContain(
      "Jump to newest",
    );
  });
});
