// @vitest-environment jsdom
// UI-1 PL1, PL3, PL4: the line for a waiting card out of view (ui1-app-fixes-tests.md U1-38 to U1-41); U1-42's measurements are in scripts/tests/ui-shots.mjs.
import { act, fireEvent } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatState } from "../generated/ChatState";
import { composer, push, settle, type } from "./harness";
import { must } from "./a4-fixtures";
import {
  COPY,
  START,
  type Setup9,
  cfgStatus,
  chatPane,
  chatRow,
  key,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openC3,
  sent,
  setupCard,
  tell,
  text,
  turns,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting"]);

const PL = {
  ask: "svapna is waiting for your permission. Show it",
  gate: "The checks still fail and wait for your answer. Show them",
  review: "A review is waiting for you. Show it",
  init: "svapna is asking to initialise git here. Show it",
};

type Kind = keyof typeof PL;

const EVENT: Record<Kind, ChatEvent> = {
  ask: {
    type: "permissionAsked",
    askId: "a1",
    callId: "k1",
    tool: "run_shell",
    summary: "npm test",
    reasons: ["defaultAsk"],
    alwaysAllow: null,
    offers: ["allowOnce", "deny"],
  },
  gate: {
    type: "gateCard",
    taskId: "t1",
    cardId: "g1",
    failedRuns: 2,
    allowance: 2,
  },
  review: {
    type: "reviewCard",
    cardId: "rv1",
    taskIds: ["t0"],
    headCommit: "c".repeat(40),
    mode: "ask",
    level: "approve",
    reasons: [],
    tasks: [{ taskId: "t0", level: "approve" }],
    sections: [],
  },
  init: {
    type: "initGitOffered",
    askId: "a1",
    callId: "k1",
    folder: "C:\\work\\beta",
  },
};

const RUNNING: Partial<Record<Kind, boolean>> = { ask: true, init: true };

let place: Record<Kind, { top: number; bottom: number }>;
let scrolled: Element[] = [];
const OUT = { top: -300, bottom: -100 };
const IN = { top: 100, bottom: 300 };

function kindOf(card: Element): Kind {
  const t: string = card.textContent;
  return card.hasAttribute("data-ask-live")
    ? t.includes("Initialise git")
      ? "init"
      : "ask"
    : t.includes("Let it try again")
      ? "gate"
      : "review";
}

beforeEach(() => {
  place = { ask: OUT, gate: OUT, review: OUT, init: OUT };
  scrolled = [];
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const r = this.classList.contains("rows")
        ? { top: 0, bottom: 600 }
        : this.hasAttribute("data-card")
          ? place[kindOf(this)]
          : { top: 0, bottom: 0 };
      return new DOMRect(0, r.top, 800, r.bottom - r.top);
    },
  );
  Element.prototype.scrollTo = function (this: Element) {
    scrolled.push(this);
  };
});

async function move(...to: [Kind, typeof IN][]): Promise<void> {
  for (const [kind, r] of to) {
    place[kind] = r;
  }
  act(() => {
    fireEvent.scroll(must(chatPane().querySelector(".rows")));
  });
  await settle();
}

function line(): HTMLButtonElement | null {
  const all = Array.from(document.querySelectorAll("button")).filter((b) =>
    Object.values(PL).includes(text(b)),
  );
  expect(all.length).toBeLessThan(2);
  return all[0] ?? null;
}

function shown(): string | null {
  const b = line();
  return b === null ? null : text(b);
}

function waiting(
  kind: Kind,
  state: ChatState = RUNNING[kind] === true ? "running" : "idle",
  info: Partial<ChatInfo> = {},
): Promise<Setup9> {
  return openC3([...START, EVENT[kind]], state, {}, info);
}

function card(kind: Kind): HTMLElement {
  return must(
    Array.from(chatPane().querySelectorAll<HTMLElement>("[data-card]")).find(
      (c) => kindOf(c) === kind,
    ),
  );
}

const KINDS: Kind[] = ["ask", "gate", "review", "init"];

describe("U1-38 when the line shows (PL1)", () => {
  test.each(KINDS)(
    "%s: shown out of view only, gone and back with the scroll",
    async (kind) => {
      await waiting(kind);
      expect(shown()).toBe(PL[kind]);
      for (const r of [
        IN,
        { top: 599, bottom: 900 },
        { top: -200, bottom: 1 },
      ]) {
        await move([kind, r]);
        expect(shown(), JSON.stringify(r)).toBeNull();
      }
      for (const r of [{ top: 600, bottom: 800 }, OUT]) {
        await move([kind, r]);
        expect(shown(), JSON.stringify(r)).toBe(PL[kind]);
      }
    },
  );

  test("a review while the chat runs shows none, and shows once it is idle", async () => {
    const s = await waiting("review", "running");
    expect(shown()).toBeNull();
    await turns(s, "idle");
    expect(shown()).toBe(PL.review);
  });

  test.each<[Kind, ChatEvent]>([
    ["ask", { type: "permissionAnswered", askId: "a1", answer: "deny" }],
    ["ask", { type: "permissionCancelled", askId: "a1" }],
    ["init", { type: "permissionAnswered", askId: "a1", answer: "deny" }],
    ["init", { type: "permissionCancelled", askId: "a1" }],
    ["gate", { type: "gateCardAnswered", cardId: "g1", answer: "keepWorking" }],
    ["review", { type: "reviewCardAnswered", cardId: "rv1", answer: "keep" }],
  ])("%s, then %j: none", async (kind, event) => {
    const s = await waiting(kind);
    expect(shown()).toBe(PL[kind]);
    await tell(s, event);
    expect(shown()).toBeNull();
  });

  test("held settings, the setup card and another chat's permission show none", async () => {
    const s = await open9({
      chats: [
        o9Info("c1"),
        o9Info("c3", { state: "running", pendingAsk: true }),
      ],
    });
    expect(setupCard()).not.toBeNull();
    expect(shown()).toBeNull();
    await push(s, [cfgStatus("p1", "changedOutside")]);
    expect(shown()).toBeNull();
  });

  test("in an onboarding chat it sits directly before B-2's line", async () => {
    await open9({
      chats: [
        o9Info("c1"),
        o1Info({
          state: "running",
          pendingAsk: true,
          lastSeq: START.length + 1,
        }),
      ],
      stored: { o1: [...START, EVENT.ask] },
      open: "o1",
    });
    expect(shown()).toBe(PL.ask);
    const all = Array.from(chatPane().querySelectorAll("button, p, div, span"));
    const bar = must(
      all.filter((e) => text(e).startsWith(COPY.B2("alpha"))).at(-1),
    );
    const l = must(line());
    expect(
      l.compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    const between = all.filter(
      (e) =>
        (e.matches("button") || text(e) !== "") &&
        !l.contains(e) &&
        !e.contains(bar) &&
        !bar.contains(e) &&
        (l.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_FOLLOWING) !==
          0 &&
        (e.compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING) !==
          0,
    );
    expect(between).toEqual([]);
  });

  test.each<Kind>(["ask", "init"])(
    "%s: y answers nothing while the line shows, and answers once it is gone",
    async (kind) => {
      const s = await waiting(kind);
      act(() => {
        (document.activeElement as HTMLElement | null)?.blur();
      });
      expect(shown()).toBe(PL[kind]);
      await key("y", document.body);
      expect(sent(s, "permission.answer")).toEqual([]);
      await move([kind, IN]);
      expect(shown()).toBeNull();
      await key("y", document.body);
      expect(sent(s, "permission.answer")).toHaveLength(1);
    },
  );
});

describe("U1-39 which one (PL4)", () => {
  test("the first out of view of permission, gate, review", async () => {
    await openC3([...START, EVENT.review, EVENT.gate, EVENT.ask]);
    expect(chatPane().querySelectorAll("[data-card]")).toHaveLength(3);
    expect(shown()).toBe(PL.ask);
    await move(["ask", IN]);
    expect(shown()).toBe(PL.gate);
    await move(["gate", IN]);
    expect(shown()).toBe(PL.review);
    await move(["review", IN]);
    expect(shown()).toBeNull();
    await move(["gate", OUT]);
    expect(shown()).toBe(PL.gate);
  });
});

// A real pointer press: mousedown moves focus unless it is prevented, and the click carries a count.
async function press(el: HTMLElement): Promise<void> {
  if (fireEvent.mouseDown(el, { detail: 1 })) {
    act(() => {
      el.focus();
    });
  }
  fireEvent.mouseUp(el, { detail: 1 });
  fireEvent.click(el, { detail: 1 });
  await settle();
}

// Enter or Space on a focused button: the click comes with no count unless the key is prevented.
async function keyPress(k: string, repeat = false): Promise<void> {
  const el = must(document.activeElement as HTMLElement | null);
  const go = fireEvent.keyDown(el, { key: k, repeat });
  fireEvent.keyUp(el, { key: k });
  if (go && el instanceof HTMLButtonElement) {
    fireEvent.click(el, { detail: 0 });
  }
  await settle();
}

describe("U1-40 a click (PL3, N1)", () => {
  test.each(KINDS)("%s: from the composer", async (kind) => {
    const s = await waiting(kind);
    const box = composer();
    type(box, "ye");
    act(() => {
      box.focus();
    });
    const before = scrolled.length;
    await press(must(line()));
    expect(scrolled.length).toBeGreaterThan(before);
    expect(scrolled.at(-1)?.classList.contains("rows")).toBe(true);
    expect(document.activeElement).toBe(box);
    await move([kind, IN]);
    expect(shown()).toBeNull();
    await key("a", box);
    type(box, "a");
    expect(box.value).toBe("yea");
    expect(sent(s, "permission.answer")).toEqual([]);
    expect(sent(s, "chat.send")).toEqual([]);
    nothingWritten(s);
    expect(s.store.getSnapshot().openChatId).toBe("c3");
  });

  test("from the sidebar focus stays there", async () => {
    await waiting("ask");
    const at = chatRow("c1") as HTMLElement;
    const el =
      at.tabIndex >= 0 ? at : must(at.querySelector<HTMLElement>("button"));
    act(() => {
      el.focus();
    });
    expect(document.activeElement).toBe(el);
    await press(must(line()));
    expect(document.activeElement).toBe(el);
  });
});

describe("U1-41 a key (PL3, N1)", () => {
  test.each(KINDS.flatMap((k) => [[k, "Enter"] as const, [k, " "] as const]))(
    "%s by %j: the card itself has focus, and a second press sends nothing",
    async (kind, k) => {
      const s = await waiting(kind);
      const l = must(line());
      expect(l.tabIndex).toBe(0);
      act(() => {
        l.focus();
      });
      await keyPress(k);
      expect(document.activeElement).toBe(card(kind));
      await move([kind, IN]);
      await keyPress(k, true);
      await keyPress(k);
      expect(sent(s, "permission.answer")).toEqual([]);
      nothingWritten(s);
      expect(card(kind).isConnected).toBe(true);
    },
  );
});

describe("P2.6 P3 the line and the keyboard", () => {
  const focus = (el: HTMLElement): void => {
    act(() => {
      el.focus();
    });
  };
  const tab = async (from: Element): Promise<boolean> => {
    const goesOn = fireEvent.keyDown(from, { key: "Tab" });
    await settle();
    return goesOn;
  };

  test("T-P2.6-101 Tab goes on from the composer when it came there from the line", async () => {
    await waiting("ask");
    const box = composer();
    focus(must(line()));
    focus(box);
    expect(await tab(box)).toBe(true);
    expect(document.activeElement).toBe(box);
  });

  test("T-P2.6-101 from anywhere else Tab still reaches the card", async () => {
    await waiting("ask");
    const box = composer();
    focus(chatRow("c1") as HTMLElement);
    focus(box);
    expect(await tab(box)).toBe(false);
    expect(document.activeElement?.closest("[data-ask-live]")).not.toBeNull();
  });

  test.each(KINDS)(
    "T-P2.6-102 %s: the line stays while it has the focus, and goes once it hasn't",
    async (kind) => {
      await waiting(kind);
      const at = must(line());
      focus(at);
      await move([kind, IN]);
      expect(shown()).toBe(PL[kind]);
      expect(document.activeElement).toBe(at);
      focus(composer());
      await settle();
      expect(shown()).toBeNull();
      expect(document.activeElement).toBe(composer());
    },
  );
});
