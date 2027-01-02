// @vitest-environment jsdom
// Clearer endings (pol3-6-endings-keys-rename-tests.md T-POL3-01 to 38 and 87 to 99, the cases marked [C]).
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { StopReason } from "../generated/StopReason";
import { must } from "./a4-fixtures";
import {
  composer,
  ev,
  faceOf,
  openChat,
  push,
  rpcError,
  settle,
} from "./harness";
import {
  LT_P,
  START,
  type Setup9,
  buttons,
  byUser,
  chatPane,
  finishedG,
  gateOf,
  gStarted,
  noteEv,
  o1Info,
  text,
  useO9Env,
  wsNote,
} from "./o9-fixtures";
import {
  LINE as ERROR,
  asked,
  drop,
  enter,
  failure,
  fourChats,
  openFour,
  reconnect,
  usePol2Env,
} from "./pol2-fixtures";
import {
  ASK,
  CALL,
  REVIEW,
  answer,
  divider,
  failedRun,
  gate,
  gateCard,
  stateNote,
  taskActions,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePol2Env();
beforeEach(() => {
  Element.prototype.scrollTo = () => undefined;
  Element.prototype.scrollIntoView = () => undefined;
});

const IN_COPY = "Edits are in the private copy, not yet in your folder.";
const BRINGS_IN = "Mark done puts the private copy's edits in your folder.";
const TIPS = {
  "Mark done": "Ends the task and brings any edits into your folder.",
  "Close task": "Ends the task; any edits stay in the private copy.",
  Discard: "Deletes any edits from this task, after you confirm.",
};

const used = (
  name: string,
  outcome: "ok" | "error" | "notRun" = "ok",
  id = `k-${name}`,
): ChatEvent[] => [
  {
    type: "toolCall",
    messageId: `m-${id}`,
    partIndex: 0,
    callId: id,
    name,
    args:
      name === "run_shell" ? { command: "node make.js" } : { path: "a.txt" },
  },
  { type: "toolResult", callId: id, name, outcome, display: `${name} done` },
];
const EDIT = used("edit_file");

const stops = (reason: StopReason): ChatEvent[] => [
  { type: "error", kind: reason, message: "Its words." },
  { type: "taskState", taskId: "t1", state: "stopped", reason },
];
const WAITS: ChatEvent = { type: "taskState", taskId: "t1", state: "waiting" };
const RUNS: ChatEvent = { type: "taskState", taskId: "t1", state: "running" };

const openA = (
  events: ChatEvent[],
  state: ChatInfo["state"],
  info: Partial<ChatInfo> = {},
): Promise<Setup9> =>
  openFour(
    { A: { state, openTask: true, lastSeq: events.length, ...info } },
    { stored: { A: events } },
  );

async function tell(
  s: Setup9,
  events: ChatEvent[],
  state: ChatInfo["state"],
  info: Partial<ChatInfo> = {},
): Promise<void> {
  const from = s.store.getSnapshot().views.A?.lastSeq ?? 0;
  await push(s, [
    ...events.map((e, i) => ev("A", from + 1 + i, e)),
    stateNote("A", state, from + events.length, info),
  ]);
}

function lines(): HTMLElement[] {
  return Array.from(chatPane().querySelectorAll<HTMLElement>("p")).filter(
    (p) => text(p) === IN_COPY || text(p) === BRINGS_IN,
  );
}
const lineSaid = (): string | null => {
  const all = lines().map(text);
  expect(all.length).toBeLessThan(2);
  for (const words of [IN_COPY, BRINGS_IN]) {
    expect(chatPane().textContent.split(words)).toHaveLength(
      all.includes(words) ? 2 : 1,
    );
  }
  return all[0] ?? null;
};
const tips = (): Record<string, string> =>
  Object.fromEntries(taskActions().map((b) => [text(b), b.title]));

const ENDINGS: [string, ChatEvent[], ChatInfo["state"], Partial<ChatInfo>][] = [
  ["the user pressed Stop", stops("userStopped"), "stopped", {}],
  ["an outage", stops("transient"), "stopped", {}],
  ["a used-up quota", stops("quotaExhausted"), "stopped", {}],
  ["a second restart", stops("interruptedByRestart"), "stopped", {}],
  [
    "a failed check the agent wrote about",
    [failedRun(), ...answer("m2", "It doesn't pass."), WAITS],
    "idle",
    {},
  ],
];
const CARD = [failedRun(), gateCard(), WAITS];
const HELD = { pendingGateCardId: "g1" };

describe("CE1 where the edited files are", () => {
  test.each(ENDINGS)("T-POL3-01 %s", async (_, end, state, info) => {
    await openA([...START, ...EDIT, ...end], state, info);
    expect(taskActions().map(text)).toEqual(Object.keys(TIPS));
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test.each(ENDINGS)("T-POL3-01 live: %s", async (_, end, state, info) => {
    const s = await openA([...START, ...EDIT], "running");
    expect(lineSaid()).toBeNull();
    await tell(s, end, state, info);
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test("T-POL3-02 write_file alone", async () => {
    await openA(
      [...START, ...used("write_file"), ...stops("userStopped")],
      "stopped",
    );
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test("T-POL3-01 an edit, then a shell command and an edit that failed", async () => {
    await openA(
      [
        ...START,
        ...EDIT,
        ...used("run_shell"),
        ...used("edit_file", "error", "k9"),
        ...stops("userStopped"),
      ],
      "stopped",
    );
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test.each<[string, ChatEvent[]]>([
    ["only a shell command", used("run_shell")],
    ["an edit that failed", used("edit_file", "error")],
    ["an edit that didn't run", used("write_file", "notRun")],
    ["an edit with no result", EDIT.slice(0, 1)],
    ["a read", used("read_file")],
    ["nothing", []],
  ])("T-POL3-03 not said: %s", async (_, events) => {
    await openA([...START, ...events, ...stops("userStopped")], "stopped");
    expect(taskActions()).toHaveLength(3);
    expect(lineSaid()).toBeNull();
  });

  test.each(["failed", "damaged", "readOnly", null] as const)(
    "T-POL3-03 not said without a private copy: %s",
    async (workspaceState) => {
      await openA([...START, ...EDIT, ...stops("userStopped")], "stopped", {
        workspaceState,
      });
      expect(lineSaid()).toBeNull();
    },
  );

  test("T-POL3-04 gone while it runs, and there again at its end", async () => {
    const s = await openA(
      [...START, ...EDIT, ...stops("transient")],
      "stopped",
    );
    await tell(s, [RUNS], "running");
    expect(lineSaid()).toBeNull();
    await tell(s, stops("userStopped"), "stopped");
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test("T-POL3-04 not said while the checks run, though Mark done shows", async () => {
    await openA([...START, ...EDIT, gStarted()], "running");
    expect(taskActions().map(text)).toEqual(["Mark done"]);
    expect(lineSaid()).toBeNull();
  });

  test.each<[string, ChatEvent[]]>([
    ["finished", [finishedG()]],
    ["marked done", [finishedG({ by: "user" })]],
    ["closed", [finishedG({ by: "user", closedAs: "abandoned" })]],
    [
      "discarded",
      [{ type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] }],
    ],
    [
      "waiting for a review",
      [finishedG(), { ...REVIEW, taskIds: ["t1"] } as ChatEvent],
    ],
    [
      "held by a clash",
      [
        finishedG({ commit: "c".repeat(40) }),
        {
          type: "taskBringBackHeld",
          taskIds: ["t1"],
          reason: "clash",
          paths: ["a.txt"],
        },
      ],
    ],
  ])("T-POL3-04 not said for a task that is %s", async (_, end) => {
    await openA([...START, ...EDIT, ...end], "idle", { openTask: false });
    expect(lineSaid()).toBeNull();
  });

  test("T-POL3-04 not said while a permission waits", async () => {
    await openA([...START, ...EDIT, CALL, ASK], "running", {
      pendingAsk: true,
    });
    expect(lineSaid()).toBeNull();
  });

  test("T-POL3-05 an edit of the task before doesn't count", async () => {
    const s = await openA(
      [
        ...START,
        ...EDIT,
        finishedG(),
        {
          type: "userMessage",
          messageId: "u2",
          spans: [{ text: "and now?", origin: "typed" }],
        },
        { type: "taskState", taskId: "t2", state: "running" },
        ...stops("userStopped"),
      ],
      "stopped",
    );
    expect(taskActions()).toHaveLength(3);
    expect(lineSaid()).toBeNull();
    await tell(s, used("edit_file", "ok", "k7"), "stopped");
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test.each<
    [string, string, ChatEvent[], ChatInfo["state"], Partial<ChatInfo>]
  >([
    [BRINGS_IN, "Mark done", stops("userStopped"), "stopped", {}],
    [IN_COPY, "Close task", CARD, "idle", HELD],
  ])(
    "T-POL3-06 %s before %s, in no live region",
    async (words, name, end, state, info) => {
      await openA([...START, ...EDIT, ...end], state, info);
      const line = must(lines()[0]);
      const first = must(taskActions()[0]);
      expect(text(line)).toBe(words);
      expect(text(first)).toBe(name);
      expect(
        line.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING,
      ).toBeTruthy();
      expect(line.closest("[aria-live], [role]")).toBeNull();
      for (const region of document.querySelectorAll("[aria-live]")) {
        expect(region.textContent).not.toContain(words);
      }
    },
  );

  test("T-POL3-07 the same after another chat and back, and after the daemon is back", async () => {
    const s = await openA(
      [...START, ...EDIT, ...stops("userStopped")],
      "stopped",
    );
    await openChat(s, "B");
    expect(lineSaid()).toBeNull();
    await openChat(s, "A");
    expect(lineSaid()).toBe(BRINGS_IN);
    await drop(s);
    await reconnect(s);
    expect(lineSaid()).toBe(BRINGS_IN);
  });

  test("T-POL3-07 the same while a failed check's card waits", async () => {
    const s = await openA([...START, ...EDIT, ...CARD], "idle", HELD);
    await openChat(s, "B");
    expect(lineSaid()).toBeNull();
    await openChat(s, "A");
    expect(lineSaid()).toBe(IN_COPY);
    await drop(s);
    await reconnect(s);
    expect(lineSaid()).toBe(IN_COPY);
  });

  test.each([
    ["stored", true, IN_COPY],
    ["live", false, IN_COPY],
    ["stored, no edit", true, null],
    ["live, no edit", false, null],
  ])("T-POL3-87 a failed check's card waits: %s", async (_, stored, words) => {
    const before = [...START, ...(words === null ? [] : EDIT)];
    if (stored) {
      await openA([...before, ...CARD], "idle", HELD);
    } else {
      await tell(await openA(before, "running"), CARD, "idle", HELD);
    }
    expect(lineSaid()).toBe(words);
    expect(buttons(gate(), "Mark done anyway")).toHaveLength(1);
    expect(taskActions().map(text)).toEqual(["Close task", "Discard"]);
  });

  test.each(["keepWorking", "tryAgain"] as const)(
    "T-POL3-88 the card answered with %s",
    async (answered) => {
      const s = await openA([...START, ...EDIT, ...CARD], "idle", HELD);
      const over = { pendingGateCardId: null };
      await tell(
        s,
        [{ type: "gateCardAnswered", cardId: "g1", answer: answered }, RUNS],
        "running",
        over,
      );
      expect(lineSaid()).toBeNull();
      await tell(s, stops("userStopped"), "stopped", over);
      expect(lineSaid()).toBe(BRINGS_IN);
      expect(taskActions().map(text)).toEqual(Object.keys(TIPS));
    },
  );

  test.each([
    ["an edit", EDIT],
    ["no edit", []],
  ])("T-POL3-89, 90 the buttons' tooltips and names: %s", async (_, edit) => {
    await openA([...START, ...edit, ...stops("userStopped")], "stopped");
    expect(tips()).toEqual(TIPS);
    for (const [name, tip] of Object.entries(TIPS)) {
      expect(screen.getByRole("button", { name }).title).toBe(tip);
    }
  });

  test.each([
    ["an edit", EDIT],
    ["no edit", []],
  ])("T-POL3-89 the two tooltips while a card waits: %s", async (_, edit) => {
    await openA([...START, ...edit, ...CARD], "idle", HELD);
    expect(tips()).toEqual({
      "Close task": TIPS["Close task"],
      Discard: TIPS.Discard,
    });
  });

  test("T-POL3-91 the line is at most 56 characters", async () => {
    await openA([...START, ...EDIT, ...stops("userStopped")], "stopped");
    expect(lineSaid()).toBe(BRINGS_IN);
    expect(must(lines()[0]).textContent.length).toBeLessThanOrEqual(56);
  });
});

describe("CE2 the header", () => {
  const header = (): string =>
    text(document.querySelector(".ws-line > span")).split(" · ")[1] ?? "";
  test.each([
    [0, 0, 0, "no changed files of yours to copy in"],
    [1, 0, 1229, "1 changed file of yours copied in, 1.2 KB"],
    [2, 1, 1229, "3 changed files of yours copied in, 1.2 KB"],
  ])(
    "T-POL3-10, 11 %i copied, %i deleted",
    async (copied, deleted, bytes, words) => {
      const s = await openA([...START, WAITS], "idle");
      await push(s, [
        wsNote("A", {
          sourceBranch: "main",
          baseCommit: "a1b2c3d4",
          report: { copied, deleted, bytes, skipped: [] },
        }),
      ]);
      expect(header()).toBe(words);
      expect(document.body.textContent).not.toContain("nothing to copy in");
    },
  );
});

describe("CE3 a left-out nested repository is named", () => {
  const flags = (): string[] =>
    Array.from(chatPane().querySelectorAll(".task-flags"), text);
  const ended = (o: Parameters<typeof finishedG>[0]): Promise<Setup9> =>
    openA(
      [
        ...START,
        ...EDIT,
        finishedG({
          commit: "c".repeat(40),
          flags: ["nestedRepoSkipped"],
          ...o,
        }),
      ],
      "idle",
      { openTask: false },
    );
  const ONE =
    ", because it is a git repository of its own. It's still in the private copy.";
  const MANY =
    ", because they are git repositories of their own. They're still in the private copy.";

  test.each<[string[], number | undefined, string]>([
    [["vendor/lib"], undefined, `vendor/lib${ONE}`],
    [["a", "b"], undefined, `a and b${MANY}`],
    [["a", "b", "c"], undefined, `a, b and c${MANY}`],
    [["a", "b", "c", "d", "e"], undefined, `a, b, c, d and e${MANY}`],
    [["a", "b", "c", "d", "e"], 3, `a, b, c, d, e and 3 more${MANY}`],
  ])("T-POL3-13 %j and %s more", async (nestedLeftOut, more, words) => {
    await ended({
      nestedLeftOut,
      ...(more === undefined ? {} : { nestedLeftOutMore: more }),
    });
    expect(flags()).toEqual([`svapna didn't bring back ${words}`]);
    expect(
      Array.from(chatPane().querySelectorAll(".task-flags code"), text),
    ).toEqual(nestedLeftOut);
  });

  test("T-POL3-14 an older record keeps today's words", async () => {
    await ended({});
    expect(flags()).toEqual(["svapna left out a nested repository"]);
  });

  test("T-POL3-14 another flag beside it keeps its words", async () => {
    await ended({
      flags: ["nestedRepoSkipped", "branchSwitched"],
      nestedLeftOut: ["a"],
    });
    expect(flags()).toEqual([
      "the agent had switched branches in the private copy",
      `svapna didn't bring back a${ONE}`,
    ]);
  });

  test("T-POL3-14 a discarded task keeps today's words", async () => {
    await openA(
      [
        ...START,
        {
          type: "taskDiscarded",
          taskId: "t1",
          filesDiscarded: 1,
          flags: ["nestedRepoSkipped"],
        },
      ],
      "idle",
      { openTask: false },
    );
    expect(chatPane().textContent).toContain(
      "svapna left out a nested repository",
    );
  });

  test("T-POL3-15 a hostile path is drawn escaped", async () => {
    await ended({ nestedLeftOut: ["a\u202Eb<b>c</b>"] });
    expect(flags()).toEqual([
      `svapna didn't bring back a<U+202E>b<b>c</b>${ONE}`,
    ]);
    expect(chatPane().querySelector(".task-flags b")).toBeNull();
  });
});

const named = (name: string): HTMLButtonElement[] =>
  buttons(document.body, name);
const RESUME = (): HTMLButtonElement => {
  expect(named("Resume")).toHaveLength(1);
  return must(named("Resume")[0]);
};
const isOff = (): boolean => {
  expect(RESUME().disabled).toBe(false);
  return RESUME().getAttribute("aria-disabled") === "true";
};
const TWICE = [...START, ...EDIT, ...stops("interruptedByRestart")];
const RESUMED: ChatEvent[] = [{ type: "resumed", taskId: "t1" }, RUNS];

async function press(times = 1): Promise<void> {
  await byUser(() => {
    RESUME().focus();
    for (let i = 0; i < times; i += 1) {
      RESUME().click();
    }
  });
}

describe("CE4 Resume", () => {
  const LABEL: Record<StopReason, string | null> = {
    transient: "Try again",
    rateLimited: "Try again",
    interruptedByRestart: "Resume",
    quotaExhausted: null,
    requestTooLarge: null,
    authFailed: null,
    modelNotFound: null,
    blocked: null,
    declined: null,
    invalidRequest: null,
    layer1RetriesExhausted: null,
    contextLimit: null,
    repeatedToolFailure: null,
    userStopped: null,
    commitFailed: null,
    onboardingLimit: null,
    dailyLimit: null,
    limitUnreadable: null,
  };
  test.each(Object.entries(LABEL) as [StopReason, string | null][])(
    "T-POL3-17 %s: %s",
    async (reason, label) => {
      await openA([...START, ...stops(reason)], "stopped");
      const line = must(document.querySelector(".row.stop"));
      const has = ["Try again", "Resume"].filter((n) => named(n).length === 1);
      expect(has).toEqual(label === null ? [] : [label]);
      expect(text(line)).toBe(
        reason === "declined"
          ? "Claude declined this request.Write a new message"
          : `Its words.${label ?? ""}`,
      );
      if (label !== null) {
        expect(must(named(label)[0]).classList.contains("primary")).toBe(false);
      }
    },
  );

  test.each([1, 2, 8])(
    "T-POL3-18 %i presses: one request, off with the focus until it runs",
    async (times) => {
      const s = await openA(TWICE, "stopped");
      const held = s.fr.hold("chat.resume");
      await press(times);
      expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "A" }]);
      expect(isOff()).toBe(true);
      expect(document.activeElement).toBe(RESUME());
      held.resolve({ taskId: "t1" });
      await settle();
      expect(isOff()).toBe(true);
      await tell(s, RESUMED, "running");
      expect(named("Resume")).toEqual([]);
      expect(document.activeElement).toBe(composer());
      asked(s, { "chat.resume": 1 });
    },
  );

  test("T-POL3-18 a press, then Enter in the empty message box: one request", async () => {
    const s = await openA(TWICE, "stopped");
    s.fr.hold("chat.resume");
    await press();
    await enter();
    asked(s, { "chat.resume": 1 });
  });

  test("T-POL3-19 refused: the chat's line, on again; notResumable says nothing", async () => {
    const s = await openA(TWICE, "stopped");
    for (const [error, line] of [
      [rpcError(-32602, "notResumable"), null],
      [failure("no way"), "no way"],
    ] as const) {
      const held = s.fr.hold("chat.resume");
      await press();
      held.reject(error);
      await settle();
      expect(ERROR()).toBe(line);
      expect(isOff()).toBe(false);
    }
    asked(s, { "chat.resume": 2 });
  });

  test("T-POL3-19 off while the daemon is away, on after", async () => {
    const s = await openA(TWICE, "stopped");
    await drop(s);
    expect(isOff()).toBe(true);
    await press();
    await reconnect(s);
    expect(isOff()).toBe(false);
    asked(s, {});
  });

  test("T-POL3-20 only on the newest stop, and there after another chat", async () => {
    const s = await openA(
      [...TWICE, ...RESUMED, ...stops("interruptedByRestart")],
      "stopped",
    );
    const all = document.querySelectorAll(".row.stop");
    expect(all).toHaveLength(2);
    expect(must(all[1]).contains(RESUME())).toBe(true);
    await openChat(s, "B");
    expect(named("Resume")).toEqual([]);
    await openChat(s, "A");
    expect(isOff()).toBe(false);
  });

  test.each<[string, ChatEvent]>([
    ["closed", finishedG({ by: "user", closedAs: "abandoned" })],
    ["marked done", finishedG({ by: "user" })],
    [
      "discarded",
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] },
    ],
  ])("T-POL3-20 gone when the task is %s", async (_, event) => {
    const s = await openA(TWICE, "stopped");
    expect(isOff()).toBe(false);
    await tell(s, [event], "idle", { openTask: false });
    expect(named("Resume")).toEqual([]);
  });

  test("T-POL3-21 Enter in the empty message box resumes, and its faint text stays", async () => {
    const s = await openA(TWICE, "stopped");
    expect(composer().placeholder).toBe("Press Enter to resume");
    await enter();
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "A" }]);
    asked(s, { "chat.resume": 1 });
  });

  test("T-POL3-22 Tab in the message box reaches it", async () => {
    await openA(TWICE, "stopped");
    act(() => {
      composer().focus();
    });
    await byUser(() => {
      fireEvent.keyDown(composer(), { key: "Tab" });
    });
    expect(document.activeElement).toBe(RESUME());
  });

  test("T-POL3-23 a setup chat has none", async () => {
    const events: ChatEvent[] = [
      noteEv("onboardingListing", "src/main.rs"),
      { type: "taskState", taskId: "to", state: "running" },
      ...stops("interruptedByRestart"),
    ];
    await openFour(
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
    expect(chatPane().textContent).toContain("Its words.");
    expect(named("Resume")).toEqual([]);
  });
});

describe("CE6 the project's path", () => {
  test.each([
    ["E:\\work\\clientA\\site", "E:", "\\work\\clientA", "\\site"],
    ["C:\\site", "C:", "", "\\site"],
    ["C:\\", "C:", "", "\\"],
    ["\\\\server\\share\\site", "", "\\\\server\\share", "\\site"],
    ["C:/work/site", "C:", "/work", "/site"],
    ["C:\\a b\\с\u202Eд\\x y", "C:", "\\a b\\с<U+202E>д", "\\x y"],
  ])("T-POL3-32, 33 %s", async (folder, drive, middle, end) => {
    await openFour({ A: { folder, projectPath: folder } });
    const path = must(document.querySelector<HTMLElement>(".chat-path"));
    const whole = drive + middle + end;
    expect(path.textContent).toBe(whole);
    expect(path.title).toBe(whole);
    expect(path.querySelector("[aria-hidden]")).toBeNull();
    expect(path.hasAttribute("aria-label")).toBe(false);
    expect(Array.from(path.children, (el) => el.textContent)).toEqual([
      drive,
      middle,
      end,
    ]);
  });
});

describe("CE8 the heading of a task ended with Close task", () => {
  const KEPT = "Closed, edits kept in the private copy";
  const ABANDONED = "Closed as abandoned";

  type Ended = Partial<Extract<ChatEvent, { type: "taskFinished" }>>;
  const ends = (o: Ended = {}): ChatEvent =>
    finishedG({
      by: "user",
      commit: "abcdef1234567",
      gate: gateOf({ layers: [LT_P] }),
      ...o,
    });
  const closes = (o: Ended = {}): ChatEvent =>
    ends({ closedAs: "abandoned", ...o });
  const NO_EDITS: Ended = { filesChanged: 0, commit: null };

  const back = (
    o: Partial<Extract<ChatEvent, { type: "taskBroughtBack" }>> = {},
  ): ChatEvent => ({
    type: "taskBroughtBack",
    taskIds: ["t1"],
    paths: ["a.txt", "b.txt"],
    branch: "dev",
    ...o,
  });
  const holds = (reason: BringBackHeldReason): ChatEvent => ({
    type: "taskBringBackHeld",
    taskIds: ["t1"],
    reason,
    paths: ["a.txt"],
    ...(reason === "clash" && {
      clashes: [{ path: "a.txt", kind: "changed", mine: "1", theirs: "2" }],
      total: 2,
      others: 1,
    }),
    ...(reason === "otherBranch" && {
      folderBranch: { branch: "feature-x", headCommit: "a".repeat(40) },
      chatBranch: { branch: "main", headCommit: "b".repeat(40) },
    }),
  });
  const CARD_WAITS = { ...REVIEW, taskIds: ["t1"] } as ChatEvent;
  const answers = (choice: "bringBack" | "keep"): ChatEvent => ({
    type: "reviewCardAnswered",
    cardId: (REVIEW as Extract<ChatEvent, { type: "reviewCard" }>).cardId,
    answer: choice,
  });
  const EVERY_REASON: Record<BringBackHeldReason, true> = {
    changedSince: true,
    addedExists: true,
    link: true,
    unsupportedChange: true,
    riskyPath: true,
    checkoutNotReady: true,
    applyFailed: true,
    interrupted: true,
    earlierNotBroughtBack: true,
    clash: true,
    pathConflict: true,
    otherBranch: true,
  };

  const IN_THE_COPY: [string, ChatEvent[]][] = [
    ["nothing said yet about the folder", []],
    ...(Object.keys(EVERY_REASON) as BringBackHeldReason[]).map(
      (reason): [string, ChatEvent[]] => [`held, ${reason}`, [holds(reason)]],
    ),
    ["a review card waits", [CARD_WAITS]],
    ["Keep in the private copy", [CARD_WAITS, answers("keep")]],
    ["Bring back, no files yet", [CARD_WAITS, answers("bringBack")]],
    [
      "Bring back, then held",
      [CARD_WAITS, answers("bringBack"), holds("changedSince")],
    ],
  ];
  const IN_THE_FOLDER: [string, ChatEvent[]][] = [
    ["brought back", [back()]],
    ["held, then brought back", [holds("changedSince"), back()]],
    ["a clash, then brought back", [holds("clash"), back()]],
    ["kept, then brought back", [CARD_WAITS, answers("keep"), back()]],
    [
      "the user's version of one file",
      [holds("clash"), back({ paths: ["b.txt"], kept: ["a.txt"] })],
    ],
    [
      "the user's version of every file",
      [
        holds("clash"),
        back({ paths: [], kept: ["a.txt", "b.txt"], nothingWritten: true }),
      ],
    ],
  ];

  const heading = (at = 0): string =>
    faceOf(must(divider(at).querySelector("h2")));
  const count = (words: string): number =>
    document.body.textContent.split(words).length - 1;
  function only(words: string): void {
    expect(heading()).toBe(words);
    expect([count(KEPT), count(ABANDONED)]).toEqual(
      words === KEPT ? [1, 0] : [0, 1],
    );
    expect(faceOf(divider())).not.toContain("[check]");
  }
  const stored = (events: ChatEvent[]) =>
    openA([...START, ...EDIT, ...events], "idle", { openTask: false });

  async function liveThenLoaded(
    events: ChatEvent[],
    words: string,
  ): Promise<void> {
    const s = await openA([...START, ...EDIT], "running");
    for (const e of events) {
      await tell(s, [e], "idle", { openTask: false });
    }
    only(words);
    cleanup();
    await stored(events);
    only(words);
  }

  test.each(IN_THE_COPY)(
    "T-POL3-92, 93, 94, 98, 99 in the private copy: %s",
    async (_, after) => {
      await liveThenLoaded([closes(), ...after], KEPT);
    },
  );

  test("T-POL3-92 not brought back: said under it, with Bring back now", async () => {
    await stored([closes()]);
    expect(text(divider())).toContain("Not brought back");
    expect(buttons(divider(), "Bring back now")).toHaveLength(1);
  });

  test("T-POL3-92, 98, 99 no edits", async () => {
    await liveThenLoaded([closes(NO_EDITS)], ABANDONED);
    expect(buttons(divider(), "Bring back now")).toEqual([]);
  });

  test.each(IN_THE_FOLDER)(
    "T-POL3-95, 98, 99 in the folder: %s",
    async (_, after) => {
      const s = await openA([...START, ...EDIT], "running");
      for (const e of [closes(), ...after.slice(0, -1)]) {
        await tell(s, [e], "idle", { openTask: false });
        only(KEPT);
      }
      await tell(s, after.slice(-1), "idle", { openTask: false });
      only(ABANDONED);
      cleanup();
      await stored([closes(), ...after]);
      only(ABANDONED);
    },
  );

  test("T-POL3-96 two closed tasks, the first one brought back", async () => {
    await stored([
      closes(),
      {
        type: "userMessage",
        messageId: "u2",
        spans: [{ text: "and now?", origin: "typed" }],
      },
      { type: "taskState", taskId: "t2", state: "running" },
      closes({ taskId: "t2" }),
      back(),
    ]);
    expect([heading(0), heading(1)]).toEqual([ABANDONED, KEPT]);
  });

  test.each([...IN_THE_COPY, ...IN_THE_FOLDER])(
    "T-POL3-97 the other endings read as before: %s",
    async (name, after) => {
      for (const [by, full, short] of [
        ["agent", "Task finished", "Finished"],
        ["user", "Marked done", "Marked done"],
      ] as const) {
        await stored([ends({ by }), ...after]);
        const brought = after.at(-1)?.type === "taskBroughtBack";
        const ticked = name === "Keep in the private copy";
        if (brought) {
          expect(heading()).toMatch(
            new RegExp(`^\\[chevron-right\\] ${short} · 2 files changed`),
          );
        } else {
          expect(heading()).toBe(`${ticked ? "[check] " : ""}${full}`);
        }
        expect([count(KEPT), count(ABANDONED)]).toEqual([0, 0]);
        cleanup();
      }
    },
  );

  test("T-POL3-97 a discarded task", async () => {
    await stored([
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 2, flags: [] },
    ]);
    expect(text(divider())).toContain("Changes discarded (2 files)");
    expect([count(KEPT), count(ABANDONED)]).toEqual([0, 0]);
  });
});
