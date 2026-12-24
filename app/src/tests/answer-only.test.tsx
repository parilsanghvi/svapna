// @vitest-environment jsdom
// P2.5 AO4: a task that only answered ends with no line, and a finish never shows nothing (p2.5-answer-only-tests.md T-AO-40 to T-AO-47).
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { TaskMemory } from "../generated/TaskMemory";
import { must } from "./a4-fixtures";
import { rowTexts } from "./harness";
import {
  LT_P,
  drafted,
  finishedG,
  gateOf,
  next,
  o1Info,
  open9,
  openC3,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  type Timed,
  answer,
  openAt,
  said,
  tellAt,
  usePc,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);

type Finished = Partial<Extract<ChatEvent, { type: "taskFinished" }>>;

const ASKED = "What is a crate?";
const ANSWER = "A crate is a unit of compilation.";
const SUMMARY = "Explained crates.";
const HELPED = "The agent says these memories helped:";
const MEMORIES: TaskMemory[] = [
  { id: "9c3t6fyz", scope: "user", title: "Run the e2e first" },
  { id: "2b7n4kwe", scope: "project", title: "Ports are fixed" },
];

const runs = (taskId = "t1"): ChatEvent => ({
  type: "taskState",
  taskId,
  state: "running",
});
const over = (taskId = "t1"): ChatEvent => ({
  type: "taskState",
  taskId,
  state: "finished",
});
const OPENING = [said("u1", ASKED), runs()];

const closes = (o: Finished = {}): ChatEvent[] => [
  finishedG({ by: "harness", checks: "noneRan", filesChanged: 0, ...o }),
  over(o.taskId),
];

const opens = (id: string): ChatEvent => ({
  type: "messageStarted",
  messageId: id,
  role: "model",
});
const ends = (id: string): ChatEvent => ({
  type: "messageEnded",
  messageId: id,
  finishReason: "STOP",
});
const words = (id: string, partIndex: number, spoken: string): ChatEvent[] => [
  { type: "textDelta", messageId: id, partIndex, text: spoken },
  { type: "partEnd", messageId: id, partIndex },
];
const calls = (
  id: string,
  partIndex: number,
  name = "finish_task",
  args: Record<string, string> = { summary: SUMMARY },
): ChatEvent => ({
  type: "toolCall",
  messageId: id,
  partIndex,
  callId: `${id}-${String(partIndex)}`,
  name,
  args,
});
const result = (
  id: string,
  partIndex: number,
  name = "finish_task",
  display = "finished the task (no changes)",
): ChatEvent => ({
  type: "toolResult",
  callId: `${id}-${String(partIndex)}`,
  name,
  outcome: "ok",
  display,
});
const reads = (id: string): ChatEvent[] => [
  opens(id),
  calls(id, 0, "read_file", { path: "a.rs" }),
  ends(id),
  result(id, 0, "read_file", "read a.rs (3 lines)"),
];

// C1's order: `taskFinished` first, then the call's result, then the state.
const byAgent = (id: string, partIndex: number, o: Finished = {}) => [
  finishedG({ checks: "noneRan", filesChanged: 0, ...o }),
  result(id, partIndex),
  over(),
];
const alone = (id = "m9", o: Finished = {}): ChatEvent[] => [
  opens(id),
  calls(id, 0),
  ends(id),
  ...byAgent(id, 0, o),
];

const dividers = () =>
  Array.from(document.querySelectorAll<HTMLElement>(".task-divider"));

function nothingAfter(...rows: string[]): void {
  expect(rowTexts()).toEqual(rows);
  expect(dividers()).toEqual([]);
  expect(document.querySelectorAll(".rows h2")).toHaveLength(0);
}

const line = () =>
  text(must(dividers().at(-1)).querySelector("h2 button[aria-expanded]"));

// The rows a history draws, and that the same events draw one by one.
async function bothWays(events: ChatEvent[]): Promise<string[]> {
  const s = await openC3(events.slice(0, 2));
  for (const e of events.slice(2)) {
    await tell(s, e);
  }
  const live = rowTexts();
  next();
  await openC3(events);
  expect(rowTexts()).toEqual(live);
  return live;
}

test("T-AO-40 svapna closed it: the question, the whole answer, and nothing after", async () => {
  await bothWays([...OPENING, ...answer("m1", ANSWER), ...closes()]);
  nothingAfter(ASKED, ANSWER);
  expect(document.querySelector(".task-actions button")).toBeNull();
});

test("T-AO-40, 47 no end shows even for a moment", async () => {
  const s = await openC3([...OPENING, ...answer("m1", ANSWER)]);
  for (const e of closes()) {
    await tell(s, e);
    nothingAfter(ASKED, ANSWER);
  }
});

const TOOLS = ["[chevron-right] Read 1 file"];

describe("T-AO-41 finish_task closed it and the answer is in the chat", () => {
  const both = (first: ChatEvent[], second: ChatEvent[]) => [
    opens("m1"),
    ...first,
    ...second,
    ends("m1"),
  ];
  test.each<[string, ChatEvent[], string[]]>([
    [
      "the answer, then the call, in one message",
      [...both(words("m1", 0, ANSWER), [calls("m1", 1)]), ...byAgent("m1", 1)],
      [],
    ],
    ["the call in the next message", [...answer("m1", ANSWER), ...alone()], []],
    [
      "the call, then the answer, in one message",
      [...both([calls("m1", 0)], words("m1", 1, ANSWER)), ...byAgent("m1", 0)],
      [],
    ],
    [
      "reads, the answer, the call",
      [...reads("m0"), ...answer("m1", ANSWER), ...alone()],
      TOOLS,
    ],
  ])("%s", async (_, events, before) => {
    const rows = await bothWays([...OPENING, ...events]);
    expect(dividers()).toEqual([]);
    expect(rows.slice(0, 1 + before.length)).toEqual([ASKED, ...before]);
    expect(rows.filter((r) => r === ANSWER)).toHaveLength(1);
    expect(rows).not.toContain(SUMMARY);
    expect(rows.join("\n")).not.toMatch(/\bFinished\b|Task finished/);
  });
});

describe("T-AO-42 the answer isn't in the chat: the summary and the line show", () => {
  test.each<[string, ChatEvent[]]>([
    ["finish_task alone, as in Paril's old chat", alone()],
    [
      "words before a read don't count",
      [...answer("m1", "I'll look."), ...reads("m2"), ...alone()],
    ],
    [
      "a blank text beside the call",
      [
        opens("m1"),
        ...words("m1", 0, "\n\n"),
        calls("m1", 1),
        ends("m1"),
        ...byAgent("m1", 1),
      ],
    ],
  ])("%s", async (_, events) => {
    const rows = await bothWays([...OPENING, ...events]);
    expect(rows.slice(-2)).toEqual([SUMMARY, "[chevron-right] Finished"]);
    expect(line()).toBe("Finished");
  });

  const noSummary = (summary: string): ChatEvent[] =>
    alone().map((e) =>
      e.type === "toolCall" ? { ...e, args: { summary } } : e,
    );
  test.each<[string, ChatEvent[]]>([
    ["an empty one", noSummary("")],
    ["a blank one", noSummary("  ")],
    ["svapna closed it", closes()],
  ])(
    "T-AO-42b words before the last read and no summary: %s",
    async (_, end) => {
      const rows = await bothWays([
        ...OPENING,
        ...answer("m1", "I'll look."),
        ...reads("m2"),
        ...end,
      ]);
      expect(rows.at(-1)).toBe("[chevron-right] Finished");
      expect(line()).toBe("Finished");
    },
  );

  test.each([
    ["with words before its call", answer("m1", "I'll read the scripts.")],
    ["with none", []],
  ])("a setup run that proposed keeps its line, %s", async (_, before) => {
    const list = drafted();
    const events: ChatEvent[] = [
      ...list.slice(0, 2),
      ...before,
      opens("m2"),
      {
        type: "toolCall",
        messageId: "m2",
        partIndex: 0,
        callId: "ko",
        name: "propose_project_config",
        args: {},
      },
      ends("m2"),
      {
        type: "toolResult",
        callId: "ko",
        name: "propose_project_config",
        outcome: "ok",
        display: "proposed the settings",
      },
      ...list.slice(3),
    ];
    await open9({
      chats: [o1Info({ lastSeq: events.length })],
      stored: { o1: events },
      open: "o1",
    });
    expect(line()).toBe("Finished");
  });
});

describe("T-AO-43 the end still shows, with the answer in the chat", () => {
  const BROUGHT: ChatEvent = {
    type: "taskBroughtBack",
    taskIds: ["t1"],
    paths: ["a.rs"],
    branch: "dev",
  };
  test.each<[string, Finished, ChatEvent[], string]>([
    [
      "files changed and brought back",
      { filesChanged: 2, commit: "abcdef1234567" },
      [BROUGHT],
      "Finished · 2 files changed in beta · No checks ran",
    ],
    [
      "files changed, no word yet",
      { filesChanged: 2, commit: "abcdef1234567" },
      [],
      "Task finished",
    ],
    [
      "checks ran",
      { checks: "ran", gate: gateOf({ layers: [LT_P] }) },
      [],
      "Finished",
    ],
    ["a flag", { flags: ["agentCommitsFolded"] }, [], "Task finished"],
    [
      "a flag, closed by svapna",
      { by: "harness", flags: ["agentCommitsFolded"] },
      [],
      "Task finished",
    ],
    ["Mark done", { by: "user" }, [], "Marked done"],
    [
      "Close task",
      { by: "user", closedAs: "abandoned" },
      [],
      "Closed as abandoned",
    ],
  ])("%s", async (_, o, after, title) => {
    await openC3([
      ...OPENING,
      ...answer("m1", ANSWER),
      ...closes({ by: "agent", ...o }),
      ...after,
    ]);
    expect(dividers()).toHaveLength(1);
    expect(text(must(dividers()[0]).querySelector("h2"))).toMatch(
      new RegExp(`^${title}$`),
    );
  });

  test("discarded", async () => {
    await openC3([
      ...OPENING,
      ...answer("m1", ANSWER),
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 0, flags: [] },
    ]);
    expect(text(must(dividers()[0]).querySelector("h2"))).toContain(
      "Changes discarded",
    );
  });
});

describe("T-AO-44 the memories that helped are all that shows", () => {
  test.each<[string, ChatEvent[]]>([
    [
      "svapna closed it",
      [...answer("m1", ANSWER), ...closes({ memories: MEMORIES })],
    ],
    [
      "finish_task closed it",
      [
        opens("m1"),
        ...words("m1", 0, ANSWER),
        calls("m1", 1),
        ends("m1"),
        ...byAgent("m1", 1, { memories: MEMORIES }),
      ],
    ],
  ])("%s", async (_, events) => {
    await bothWays([...OPENING, ...events]);
    const [end, ...more] = dividers();
    expect(more).toEqual([]);
    expect(text(must(end))).toBe(
      `${HELPED} "Run the e2e first", "Ports are fixed"`,
    );
    expect(must(end).querySelectorAll("button")).toHaveLength(2);
    expect(
      must(end).querySelectorAll("h2, time, [aria-expanded]"),
    ).toHaveLength(0);
  });
});

describe("T-AO-45 dates (TM2)", () => {
  usePc();
  const late = "2026-12-22T18:28:00Z";
  const midnight = "2026-12-22T18:31:00Z";
  const later = "2026-12-22T18:35:00Z";
  const at = (events: ChatEvent[], when: string): Timed[] =>
    events.map((e) => [e, when] as const);
  const dated = () =>
    Array.from(document.querySelectorAll(".row-slot"))
      .filter((slot) => slot.querySelector(".date-line") !== null)
      .map((slot) => [
        text(slot.querySelector(".date-line")),
        text(slot).includes("next one"),
      ]);
  const story = [
    ...at([...OPENING, ...answer("m1", ANSWER)], late),
    ...at(closes(), midnight),
  ];

  test("a hidden end past midnight brings no date of its own", async () => {
    await openAt(story);
    expect(dated()).toEqual([["22 December 2026", false]]);
  });

  test("the new day's date stands once, above the next message", async () => {
    const s = await openAt(story);
    await tellAt(s, [said("u2", "next one"), later], [runs("t2"), later]);
    expect(dated()).toEqual([
      ["22 December 2026", false],
      ["23 December 2026", true],
    ]);
  });
});

test("T-AO-46 several in a row, then a change", async () => {
  const one = (n: number): ChatEvent[] => [
    said(`u${String(n)}`, `question ${String(n)}`),
    runs(`t${String(n)}`),
    ...answer(`m${String(n)}`, `reply ${String(n)}`),
    ...closes({ taskId: `t${String(n)}` }),
  ];
  const rows = await bothWays([
    ...one(1),
    ...one(2),
    ...one(3),
    said("u4", "now change it"),
    runs("t4"),
    ...answer("m4", "Done."),
    ...closes({
      taskId: "t4",
      by: "agent",
      filesChanged: 1,
      commit: "abcdef1234567",
    }),
    { type: "taskBroughtBack", taskIds: ["t4"], paths: ["a.rs"] },
  ]);
  expect(rows).toEqual([
    "question 1",
    "reply 1",
    "question 2",
    "reply 2",
    "question 3",
    "reply 3",
    "now change it",
    "Done.",
    "[chevron-right] Finished · 1 file changed in beta · No checks ran",
  ]);
});

describe("T-AO-48 the thin rule above the next task's first message", () => {
  const FILES: Finished = { filesChanged: 1, commit: "abcdef1234567" };
  test.each<[string, ChatEvent[], number]>([
    ["svapna closed it", closes(), 0],
    ["finish_task closed it", alone(), 0],
    ["only the memories show", closes({ memories: MEMORIES }), 0],
    ["the end shows", closes({ by: "agent", ...FILES }), 1],
  ])("%s", async (_, end, rules) => {
    const s = await openC3([...OPENING, ...answer("m1", ANSWER), ...end]);
    await tell(s, said("u2", "next one"), runs("t2"));
    const last = must(
      Array.from(document.querySelectorAll(".row-slot")).at(-1),
    );
    expect(last.querySelectorAll("hr.task-start")).toHaveLength(rules);
    expect(rowTexts().at(-1)).toBe("next one");
  });

  test("T-AO-48b a discarded task between: the third task has its rule", async () => {
    const s = await openC3([
      ...OPENING,
      ...answer("m1", ANSWER),
      ...closes(),
      said("u2", "try it"),
      runs("t2"),
      ...answer("m2", "Tried."),
      { type: "taskDiscarded", taskId: "t2", filesDiscarded: 1, flags: [] },
    ]);
    await tell(s, said("u3", "and now?"), runs("t3"));
    const above = (words: string) =>
      must(
        Array.from(document.querySelectorAll(".row-slot")).find(
          (r) => text(r) === words,
        ),
      ).querySelectorAll("hr.task-start").length;
    expect(["try it", "and now?"].map(above)).toEqual([0, 1]);
  });
});
