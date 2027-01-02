// @vitest-environment jsdom
// "Try again" on a stop line (pol1-try-again-tests.md T-POL1-10 to 18).
import { act, fireEvent, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { StopReason } from "../generated/StopReason";
import { must } from "./a4-fixtures";
import {
  composer,
  conn,
  disconnected,
  ev,
  openChat,
  push,
  rowTexts,
  rpcError,
  settle,
  type,
} from "./harness";
import {
  type Setup9,
  byUser,
  chatPane,
  chatRow,
  click,
  next,
  noteEv,
  o1Info,
  openPage,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  type Id,
  LINE,
  MARK,
  asked,
  drop,
  enter,
  failure,
  fourChats,
  hear,
  openFour,
  reconnect,
  usePol2Env,
} from "./pol2-fixtures";
import { ASK, CALL, answer, stateNote, taskActions } from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePol2Env();
beforeEach(() => {
  Element.prototype.scrollTo = () => undefined;
  Element.prototype.scrollIntoView = () => undefined;
});

const TW1 =
  "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.";
const TW2 =
  "Gemini is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message.";
const OLD1 =
  "Gemini had a problem or the connection dropped. Finished steps are kept. Send a message to continue.";
const OLD2 =
  "Gemini is rate-limiting this key. Finished steps are kept. Wait a minute, then send a message to continue.";
const LOST = "svapna's daemon isn't connected. Try again once it reconnects.";

const running = (taskId = "t1"): ChatEvent => ({
  type: "taskState",
  taskId,
  state: "running",
});
const said = (id = "u1"): ChatEvent => ({
  type: "userMessage",
  messageId: id,
  spans: [{ text: `ask ${id}`, origin: "typed" }],
});
const stopped = (
  reason: StopReason = "transient",
  message = TW1,
  taskId = "t1",
): ChatEvent[] => [
  { type: "error", kind: reason, message },
  { type: "taskState", taskId, state: "stopped", reason },
];
const resumed = (): ChatEvent => ({
  type: "resumed",
  taskId: "t1",
  cause: "providerError",
});
const START = [said(), running()];
const OUTAGE = [...START, ...stopped()];

// Chat A with these events stored, and stopped unless told otherwise.
const openStopped = (
  events: ChatEvent[] = OUTAGE,
  info: Partial<ChatInfo> = {},
  o: Parameters<typeof openFour>[1] = {},
): Promise<Setup9> =>
  openFour(
    {
      A: {
        state: "stopped",
        openTask: true,
        lastSeq: events.length,
        ...info,
      },
    },
    { stored: { A: events }, ...o },
  );

const lastSeq = (s: Setup9, id: Id = "A"): number =>
  s.store.getSnapshot().views[id]?.lastSeq ?? 0;

// New events of A in one batch, and the state it is in after them.
async function tell(
  s: Setup9,
  events: ChatEvent[],
  state: ChatInfo["state"],
): Promise<void> {
  const from = lastSeq(s);
  await push(s, [
    ...events.map((e, i) => ev("A", from + 1 + i, e)),
    stateNote("A", state, from + events.length),
  ]);
}

const all = (): HTMLButtonElement[] =>
  Array.from(document.querySelectorAll("button")).filter(
    (b) => (b.getAttribute("aria-label") ?? text(b)) === "Try again",
  );
const maybe = (): HTMLButtonElement | null => {
  expect(all().length).toBeLessThan(2);
  return all()[0] ?? null;
};
const BUTTON = (): HTMLButtonElement => must(maybe());
const isOff = (): boolean => {
  expect(BUTTON().disabled).toBe(false);
  return BUTTON().getAttribute("aria-disabled") === "true";
};
const stopLines = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".row.stop"));

function focus(el: Element): void {
  act(() => {
    (el as HTMLElement).focus();
  });
}
const at = (): Element | null => document.activeElement;

// A press as a mouse or a key gives it: the button has the focus first.
async function pressIt(times = 1): Promise<void> {
  await byUser(() => {
    BUTTON().focus();
    for (let i = 0; i < times; i += 1) {
      BUTTON().click();
    }
  });
}

describe("T-POL1-10 which stops have it (TB1, TB8, TW3)", () => {
  // What a declined request offers is Claude C5 C3's (claude5-ways.test.tsx).
  const HAS: Record<Exclude<StopReason, "declined">, boolean> = {
    transient: true,
    rateLimited: true,
    quotaExhausted: false,
    requestTooLarge: false,
    authFailed: false,
    modelNotFound: false,
    blocked: false,
    invalidRequest: false,
    layer1RetriesExhausted: false,
    contextLimit: false,
    repeatedToolFailure: false,
    userStopped: false,
    interruptedByRestart: false,
    commitFailed: false,
    onboardingLimit: false,
    dailyLimit: false,
    limitUnreadable: false,
  };
  const reasons = Object.entries(HAS) as [StopReason, boolean][];
  const shows = (has: boolean, message: string, reason?: StopReason): void => {
    const line = must(stopLines().at(-1));
    const resume = reason === "interruptedByRestart" ? "Resume" : "";
    expect(text(line)).toBe(message + (has ? "Try again" : resume));
    expect(all()).toHaveLength(has ? 1 : 0);
    if (has) {
      expect(line.lastElementChild).toBe(BUTTON());
      expect(isOff()).toBe(false);
    }
  };

  test.each(reasons)("%s, stored: %s", async (reason, has) => {
    const s = await openStopped([...START, ...stopped(reason, "Its words.")]);
    shows(has, "Its words.", reason);
    asked(s, {});
  });

  test.each(reasons)("%s, live: %s", async (reason, has) => {
    const s = await openStopped(START, { state: "running" });
    await tell(s, stopped(reason, "Its words."), "stopped");
    shows(has, "Its words.", reason);
    asked(s, {});
  });

  test.each([
    ["transient", TW1],
    ["rateLimited", TW2],
    ["transient", OLD1],
    ["rateLimited", OLD2],
  ] as const)("%s with the text %s", async (reason, words) => {
    await openStopped([...START, ...stopped(reason, words)]);
    shows(true, words);
  });

  test("the reason decides, not the words", async () => {
    await openStopped([...START, ...stopped("quotaExhausted", TW1)]);
    shows(false, TW1);
  });

  test("after an answer that broke off: its text, the stop line, the button", async () => {
    await openStopped([
      ...START,
      { type: "messageStarted", messageId: "m1", role: "model" },
      { type: "textDelta", messageId: "m1", partIndex: 0, text: "Hel" },
      ...stopped(),
    ]);
    expect(rowTexts().slice(-2)).toEqual(["Hel", `${TW1}Try again`]);
  });

  test.each(["transient", "rateLimited"] as const)(
    "a setup chat has none after %s",
    async (reason) => {
      const events: ChatEvent[] = [
        noteEv("onboardingListing", "src/main.rs"),
        running("to"),
        ...stopped(reason, "The setup run stopped.", "to"),
      ];
      const s = await openFour(
        {},
        {
          chats: [
            ...fourChats(),
            o1Info({ state: "stopped", lastSeq: events.length }),
          ],
          stored: { o1: events },
          open: "o1",
        },
      );
      expect(document.body.textContent).toContain("The setup run stopped.");
      expect(all()).toEqual([]);
      asked(s, {});
    },
  );
});

describe("T-POL1-11 when it is there (TB2)", () => {
  test("only on the newest stop", async () => {
    await openStopped([
      ...OUTAGE,
      resumed(),
      running(),
      ...stopped("rateLimited", TW2),
    ]);
    expect(stopLines()).toHaveLength(2);
    expect(must(stopLines()[1]).contains(BUTTON())).toBe(true);
  });

  test("gone when the task runs, here or in another window", async () => {
    const s = await openStopped();
    await tell(s, [resumed(), running()], "running");
    expect(maybe()).toBeNull();
    asked(s, {});
  });

  test("a message that is sent: gone once the chat runs", async () => {
    const s = await openStopped();
    type(composer(), "go on");
    await enter();
    await tell(s, [said("u2"), running()], "running");
    expect(maybe()).toBeNull();
    asked(s, { "chat.send": 1 });
  });

  test("a message that couldn't be sent: there", async () => {
    const s = await openStopped();
    s.fr.on("chat.send", () => {
      throw failure("not today");
    });
    type(composer(), "go on");
    await enter();
    expect(LINE()).toBe("not today");
    expect(isOff()).toBe(false);
    asked(s, { "chat.send": 1 });
  });

  const ends: [string, "task.markDone" | "task.close", ChatEvent][] = [
    [
      "Mark done",
      "task.markDone",
      {
        type: "taskFinished",
        taskId: "t1",
        by: "user",
        closedAs: "done",
        filesChanged: 0,
        checks: "noneRan",
        flags: [],
      },
    ],
    [
      "Close task",
      "task.close",
      {
        type: "taskFinished",
        taskId: "t1",
        by: "user",
        closedAs: "abandoned",
        filesChanged: 0,
        checks: "noneRan",
        flags: [],
      },
    ],
  ];
  test.each(ends)("%s: gone", async (name, method, event) => {
    const s = await openStopped();
    expect(maybe()).not.toBeNull();
    await click(must(taskActions().find((b) => text(b) === name)));
    await tell(s, [event], "idle");
    expect(maybe()).toBeNull();
    asked(s, { [method]: 1 });
  });

  test("Discard, in another window: gone", async () => {
    const s = await openStopped();
    await tell(
      s,
      [{ type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] }],
      "idle",
    );
    expect(maybe()).toBeNull();
    asked(s, {});
  });

  test("there after another chat and back, a new window, and a restart of the daemon", async () => {
    const s = await openStopped();
    await openChat(s, "B");
    expect(maybe()).toBeNull();
    await openChat(s, "A");
    expect(isOff()).toBe(false);
    await drop(s);
    await reconnect(s);
    expect(isOff()).toBe(false);
    next();
    const t = await openStopped();
    expect(isOff()).toBe(false);
    asked(s, {});
    asked(t, {});
  });

  test("gone when a stop of another kind follows", async () => {
    const s = await openStopped();
    await tell(s, stopped("authFailed", "No key."), "stopped");
    expect(maybe()).toBeNull();
    asked(s, {});
  });

  test.each<[string, ChatEvent]>([
    [
      "a bring-back",
      { type: "taskBroughtBack", taskIds: ["t0"], paths: ["a.rs"] },
    ],
    [
      "a noted memory",
      {
        type: "remembered",
        itemId: "i1",
        spans: [{ text: "Use tabs.", origin: "typed" }],
      },
    ],
  ])("there when %s comes after the stop line", async (_, event) => {
    const s = await openStopped();
    await tell(s, [event], "stopped");
    expect(isOff()).toBe(false);
    asked(s, {});
  });
});

describe("T-POL1-12 one press (TB3, TB4, TB9)", () => {
  const WAYS: [string, (s: Setup9) => Promise<void>][] = [
    ["a click", () => pressIt()],
    ["a double click", () => pressIt(2)],
    ["Enter held down", () => pressIt(8)],
    [
      "Space, then a click",
      async () => {
        await pressIt();
        await pressIt();
      },
    ],
    [
      "a press, then Enter in the empty message box",
      async () => {
        await pressIt();
        await enter();
      },
    ],
    [
      "a press, then another chat and back, then a press",
      async (s) => {
        await pressIt();
        await openChat(s, "B");
        await openChat(s, "A");
        await pressIt();
      },
    ],
  ];
  test.each(WAYS)("%s: one request", async (_, does) => {
    const s = await openStopped();
    const held = s.fr.hold("chat.resume");
    await does(s);
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "A" }]);
    expect(isOff()).toBe(true);
    focus(BUTTON());
    await act(async () => {
      held.resolve({ taskId: "t1" });
      await Promise.resolve();
    });
    await settle();
    expect(isOff()).toBe(true);
    expect(at()).toBe(BUTTON());
    await pressIt();
    await tell(s, [resumed(), running()], "running");
    expect(maybe()).toBeNull();
    asked(s, { "chat.resume": 1 });
  });

  test("the press keeps the focus on the button", async () => {
    const s = await openStopped();
    s.fr.hold("chat.resume");
    await pressIt();
    expect(isOff()).toBe(true);
    expect(at()).toBe(BUTTON());
  });

  test("with no press nothing is sent", async () => {
    vi.useFakeTimers();
    const s = await openStopped();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10 * 60_000);
    });
    await drop(s);
    await reconnect(s);
    await enter();
    asked(s, {});
  });
});

describe("T-POL1-13 a fast second stop (TB4)", () => {
  const again = (s: Setup9): Promise<void> =>
    tell(s, [resumed(), running(), ...stopped()], "stopped");

  test("after the answer: the new stop's button is on", async () => {
    const s = await openStopped();
    await pressIt();
    expect(isOff()).toBe(true);
    await again(s);
    expect(stopLines()).toHaveLength(2);
    expect(must(stopLines()[1]).contains(BUTTON())).toBe(true);
    expect(isOff()).toBe(false);
    asked(s, { "chat.resume": 1 });
  });

  test("before the answer: the late answer changes nothing", async () => {
    const s = await openStopped();
    const held = s.fr.hold("chat.resume");
    await pressIt();
    await again(s);
    expect(isOff()).toBe(false);
    held.resolve({ taskId: "t1" });
    await settle();
    expect(must(stopLines()[1]).contains(BUTTON())).toBe(true);
    expect(isOff()).toBe(false);
    asked(s, { "chat.resume": 1 });
  });

  test.each(["works", "fails"])(
    "the new button pressed before the old answer, which %s",
    async (how) => {
      const s = await openStopped();
      const first = s.fr.hold("chat.resume");
      s.fr.hold("chat.resume");
      await pressIt();
      await again(s);
      await pressIt();
      asked(s, { "chat.resume": 2 });
      expect(isOff()).toBe(true);
      if (how === "works") {
        first.resolve({ taskId: "t1" });
      } else {
        first.reject(rpcError(-32602, "notResumable"));
      }
      await settle();
      expect(isOff()).toBe(true);
      asked(s, { "chat.resume": 2 });
    },
  );
});

describe("T-POL1-14 a press that is refused (TB5)", () => {
  const refused = async (s: Setup9, e: Error): Promise<void> => {
    const held = s.fr.hold("chat.resume");
    await pressIt();
    held.reject(e);
    await settle();
  };

  test("an error: the chat's line, and the button on again with the focus", async () => {
    const s = await openStopped();
    await refused(s, failure("no way"));
    expect(LINE()).toBe("no way");
    expect(isOff()).toBe(false);
    expect(at()).toBe(BUTTON());
    await pressIt();
    expect(LINE()).toBeNull();
    asked(s, { "chat.resume": 2 });
  });

  test("notResumable, still stopped here: no error, on again", async () => {
    const s = await openStopped();
    const heard = hear();
    await refused(s, rpcError(-32602, "notResumable"));
    expect(LINE()).toBeNull();
    expect(heard.assertive()).toEqual([]);
    expect(isOff()).toBe(false);
    asked(s, { "chat.resume": 1 });
  });

  test("notResumable, it runs in another window: gone when the state comes", async () => {
    const s = await openStopped();
    await refused(s, rpcError(-32602, "notResumable"));
    await tell(s, [resumed(), running()], "running");
    expect(LINE()).toBeNull();
    expect(maybe()).toBeNull();
  });

  test("an error after you opened another chat: in the first chat only, with no mark", async () => {
    const s = await openStopped();
    const held = s.fr.hold("chat.resume");
    await pressIt();
    await openChat(s, "B");
    held.reject(failure("no way"));
    await settle();
    expect(LINE()).toBeNull();
    expect(MARK("A")).toBe("stopped");
    await openChat(s, "A");
    expect(LINE()).toBe("no way");
    expect(isOff()).toBe(false);
    asked(s, { "chat.resume": 1 });
  });
});

describe("T-POL1-15 the connection (TB4)", () => {
  test("gone before the press: off, and the press is never sent", async () => {
    const s = await openStopped();
    await drop(s);
    expect(isOff()).toBe(true);
    await pressIt();
    await reconnect(s);
    expect(isOff()).toBe(false);
    asked(s, {});
  });

  test("it drops during the press, and the daemon never got it", async () => {
    const s = await openStopped();
    const held = s.fr.hold("chat.resume");
    await pressIt();
    await drop(s);
    held.reject(disconnected());
    await settle();
    expect(LINE()).toBe(LOST);
    expect(isOff()).toBe(true);
    await reconnect(s);
    expect(isOff()).toBe(false);
    asked(s, { "chat.resume": 1 });
    await pressIt();
    asked(s, { "chat.resume": 2 });
  });

  test("it drops after the answer, and the chat never ran: on after the reconnect", async () => {
    const s = await openStopped();
    await pressIt();
    expect(isOff()).toBe(true);
    await drop(s);
    await reconnect(s);
    expect(isOff()).toBe(false);
    asked(s, { "chat.resume": 1 });
  });

  test("it drops during the press, and the daemon got it: it runs after the reconnect", async () => {
    const events = [...OUTAGE];
    const s = await openStopped(events);
    const held = s.fr.hold("chat.resume");
    await pressIt();
    await drop(s);
    held.reject(disconnected());
    await settle();
    events.push(resumed(), running());
    s.fr.chats = fourChats({
      A: { state: "running", openTask: true, lastSeq: events.length },
    });
    await reconnect(s);
    expect(maybe()).toBeNull();
    expect(LINE()).toBeNull();
    asked(s, { "chat.resume": 1 });
  });

  test("the daemon stays away: off behind the card with Restart", async () => {
    const s = await openStopped();
    await push(s, [conn("died")]);
    expect(text(document.querySelector("dialog[open]"))).toContain("Restart");
    expect(isOff()).toBe(true);
    asked(s, {});
  });
});

describe("T-POL1-16 focus and what is said (TB7)", () => {
  const finished: ChatEvent = {
    type: "taskFinished",
    taskId: "t1",
    by: "user",
    closedAs: "abandoned",
    filesChanged: 0,
    checks: "noneRan",
    flags: [],
  };

  test.each<[string, (s: Setup9) => Promise<void>]>([
    ["the chat runs", (s) => tell(s, [resumed(), running()], "running")],
    ["the task is closed elsewhere", (s) => tell(s, [finished], "idle")],
  ])("with the focus on it, %s: the message box has it", async (_, does) => {
    const s = await openStopped();
    focus(BUTTON());
    await does(s);
    expect(maybe()).toBeNull();
    expect(at()).toBe(composer());
  });

  test.each<[string, () => Element]>([
    ["the message box", () => composer()],
    ["the sidebar", () => chatRow("B")],
    ["the mode button", () => must(document.querySelector("button.mode"))],
  ])("with the focus on %s it isn't moved", async (_, where) => {
    const s = await openStopped();
    const el = where();
    focus(el);
    await tell(s, [resumed(), running()], "running");
    expect(maybe()).toBeNull();
    expect(at()).toBe(el);
  });

  test("a press, then another chat or a page: the focus isn't pulled back", async () => {
    const s = await openStopped();
    await pressIt();
    await openChat(s, "B");
    focus(chatRow("C"));
    await push(s, [stateNote("A", "running", 9)]);
    expect(at()).toBe(chatRow("C"));
    next();
    const t = await openStopped();
    await pressIt();
    await openPage("beta");
    const on = at();
    await push(t, [stateNote("A", "running", 9)]);
    expect(at()).toBe(on);
  });

  test("its name, and what is said", async () => {
    const s = await openStopped(START, { state: "running" });
    const heard = hear();
    await tell(s, stopped(), "stopped");
    expect(
      within(document.body).getAllByRole("button", { name: "Try again" }),
    ).toEqual([BUTTON()]);
    expect(heard.assertive()).toEqual([TW1]);
    await pressIt();
    await tell(s, [resumed(), running(), ...stopped()], "stopped");
    expect(heard.assertive()).toEqual([TW1, TW1]);
    expect([...heard.assertive(), ...heard.polite()]).not.toContain(
      "Try again",
    );
  });
});

describe("T-POL1-17 Tab (TB7b, P2.6 P3)", () => {
  // Whether the press was left to the browser, which would move the focus on.
  const tab = async (from: Element, shiftKey = false): Promise<boolean> => {
    let goesOn = false;
    await byUser(() => {
      goesOn = fireEvent.keyDown(from, { key: "Tab", shiftKey });
    });
    return goesOn;
  };
  const inBox = (): HTMLTextAreaElement => {
    focus(composer());
    return composer();
  };

  // The browser's own Tab from Try again, in the page's order, up to the message box.
  const roundToBox = async (): Promise<void> => {
    for (const name of ["Try again", "Mark done", "Close task", "Discard"]) {
      expect(text(at())).toBe(name);
      expect(await tab(must(at()))).toBe(true);
      const stops = Array.from(
        chatPane().querySelectorAll<HTMLElement>(
          ".rows button:enabled, .composer textarea",
        ),
      );
      focus(must(stops[stops.indexOf(at() as HTMLElement) + 1]));
    }
    expect(at()).toBe(composer());
  };

  test("from the box to the button, over the task's buttons to the box, then on", async () => {
    const s = await openStopped();
    expect(await tab(inBox())).toBe(false);
    expect(at()).toBe(BUTTON());
    await roundToBox();
    expect(await tab(composer())).toBe(true);
    expect(at()).toBe(composer());
    asked(s, {});
  });

  test.each<[string, () => void]>([
    ["a letter", () => void fireEvent.keyDown(composer(), { key: "x" })],
    ["a click in the box", () => void fireEvent.click(composer())],
  ])("%s after that, and Tab reaches the button again", async (_, does) => {
    await openStopped();
    await tab(inBox());
    await roundToBox();
    does();
    expect(await tab(composer())).toBe(false);
    expect(at()).toBe(BUTTON());
  });

  test("a waiting card comes first, then the button", async () => {
    await openStopped([...START, ...stopped(), CALL, ASK], {
      pendingAsk: true,
    });
    const card = must(document.querySelector("[data-ask-live]"));
    expect(maybe()).not.toBeNull();
    await tab(inBox());
    expect(card.contains(at())).toBe(true);
    const last = must(
      Array.from(card.querySelectorAll<HTMLElement>("button:enabled")).at(-1),
    );
    focus(last);
    focus(composer());
    expect(await tab(composer())).toBe(false);
    expect(at()).toBe(BUTTON());
    expect(await tab(BUTTON())).toBe(true);
    focus(must(taskActions().at(-1)));
    focus(composer());
    expect(await tab(composer())).toBe(true);
  });

  test("off after a press it is reached, and keeps the focus", async () => {
    const s = await openStopped();
    s.fr.hold("chat.resume");
    await pressIt();
    fireEvent.click(inBox());
    expect(await tab(composer())).toBe(false);
    expect(at()).toBe(BUTTON());
    expect(isOff()).toBe(true);
    asked(s, { "chat.resume": 1 });
  });

  // A row is 40 px high and the view 600 px; far away the stop line isn't drawn.
  test.each([
    ["just", 18],
    ["far", 60],
  ])("scrolled %s out of view: the button", async (_, count) => {
    Element.prototype.scrollTo = function (this: Element, to?: unknown) {
      this.scrollTop = (to as ScrollToOptions).top ?? 0;
      this.dispatchEvent(new Event("scroll"));
    };
    // jsdom has no heights, so the list couldn't scroll any further than 0.
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(
      100_000,
    );
    const long = Array.from({ length: count }, (_, i) =>
      answer(`m${String(i)}`, `Answer ${String(i)}.`),
    ).flat();
    await openStopped([...START, ...long, ...stopped()]);
    const rows = must(document.querySelector<HTMLElement>(".rows"));
    act(() => {
      rows.scrollTop = 0;
      rows.dispatchEvent(new Event("scroll"));
    });
    await settle();
    expect(rowTexts()[0]).toBe("ask u1");
    expect(maybe() === null).toBe(count === 60);
    expect(await tab(inBox())).toBe(false);
    await waitFor(() => {
      expect(at()).toBe(BUTTON());
    });
  });

  test("with the list of commands open, Tab fills in the command", async () => {
    await openStopped(OUTAGE, {}, { dreams: true });
    inBox();
    type(composer(), "/rem");
    await settle();
    fireEvent.keyDown(composer(), { key: "ArrowDown" });
    await settle();
    await tab(composer());
    expect(composer().value).toMatch(/^\/remember/);
    expect(at()).toBe(composer());
  });

  test("without a button Tab goes on, and Shift+Tab changes the mode in place", async () => {
    const s = await openStopped([
      ...START,
      ...stopped("userStopped", "You stopped this answer."),
    ]);
    expect(await tab(inBox())).toBe(true);
    next();
    const t = await openStopped();
    await tab(inBox(), true);
    expect(at()).toBe(composer());
    asked(t, { "chat.setMode": 1 });
    asked(s, {});
  });
});

describe("T-POL1-18 the lines of a resumed chat (TN4)", () => {
  const PN =
    "[svapna harness note, not from the user] The previous request stopped on a provider error. Continue the task from where it stopped.";
  const NOTE = "The previous request stopped on a provider error.";
  const press = (isFirst: boolean): ChatEvent[] => [
    resumed(),
    ...(isFirst
      ? [{ type: "harnessNote", taskId: "t1", text: PN } as ChatEvent]
      : []),
    running(),
  ];
  const events: ChatEvent[] = [
    ...START,
    ...stopped(),
    ...press(true),
    ...stopped(),
    ...press(false),
    ...stopped(),
    ...press(false),
    ...stopped(),
    ...press(false),
    ...answer("m9", "All done."),
    { type: "taskState", taskId: "t1", state: "waiting" },
  ];
  const lines = (): void => {
    const rows = rowTexts();
    const count = (words: string) =>
      rows.filter((r) => r.includes(words)).length;
    expect(count("Continuing after a provider error")).toBe(4);
    expect(count(NOTE)).toBe(1);
    expect(count(TW1)).toBe(4);
    expect(rows.at(-1)).toBe("All done.");
    expect(all()).toEqual([]);
  };

  test("replayed", async () => {
    await openStopped(events, { state: "idle" });
    lines();
  });

  test("live", async () => {
    const s = await openStopped(START, { state: "running" });
    for (const e of events.slice(START.length)) {
      const state =
        e.type === "taskState"
          ? e.state === "stopped"
            ? "stopped"
            : e.state === "waiting"
              ? "idle"
              : "running"
          : undefined;
      if (state === undefined) {
        await push(s, [ev("A", lastSeq(s) + 1, e)]);
      } else {
        await tell(s, [e], state);
      }
    }
    lines();
  });
});
