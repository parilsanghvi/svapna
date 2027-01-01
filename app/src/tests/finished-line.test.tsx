// @vitest-environment jsdom
// P2.6 T1a: a settled task is one folded line, and nothing the user must see is behind it (p2.6-finished-line-tests.md T-FL-01 to T-FL-34).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatEvent } from "../generated/ChatEvent";
import type { CompletionVerdict } from "../generated/CompletionVerdict";
import type { GateCause } from "../generated/GateCause";
import type { GateChange } from "../generated/GateChange";
import type { GateLayer } from "../generated/GateLayer";
import type { TaskGate } from "../generated/TaskGate";
import { before, must } from "./a4-fixtures";
import { composer, edit, faceOf, rpcError } from "./harness";
import {
  COPY,
  HS,
  HS_SHOWN,
  LC_F,
  LJ,
  LT_P,
  START,
  type Setup9,
  button,
  buttons,
  byUser,
  checked,
  finishedG,
  gateOf,
  openC3,
  plainText,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";
import { divider, openAt, said, usePc } from "./ui2-fixtures";

useO9Env(["notify_waiting"]);

type Finished = Partial<Extract<ChatEvent, { type: "taskFinished" }>>;

const NOW = "Bring back now";
const HELPED = "The agent says these memories helped:";
const FILES: GateChange[] = [
  { path: "src/a.ts", status: "added" },
  { path: "src/b.ts", status: "modified" },
  { path: "src/c.ts", status: "deleted" },
  { path: "src/d", status: "typeChanged" },
];
const LC_P: GateLayer = {
  layer: "constraints",
  state: "passed",
  checks: [checked("types")],
};
const DONE = LJ("passed", { result: "done" });
const USAGE = {
  agent: {
    calls: 11,
    inputTokens: 138_000,
    cachedInputTokens: 57_500,
    outputTokens: 25_600,
  },
  judge: {
    calls: 2,
    inputTokens: 1000,
    cachedInputTokens: 0,
    outputTokens: 100,
    escalations: 1,
  },
  completionJudge: {
    calls: 1,
    inputTokens: 2000,
    cachedInputTokens: 0,
    outputTokens: 200,
  },
};
const USAGE_LINES = [
  /Agent: 11 calls · 138k in \(57\.5k cached\) · 25\.6k out/,
  /Judge: 2 calls · 1k in \(0 cached\) · 100 out · 1 sent to the second check/,
  /Completion judge: 1 call · 2k in \(0 cached\) · 200 out/,
];

const end = (o: Finished = {}, gate: Partial<TaskGate> = {}): ChatEvent =>
  finishedG({
    filesChanged: 7,
    commit: "abcdef1234567",
    gate: gateOf({ layers: [LT_P, LC_P, DONE], ...gate }),
    ...o,
  });
const NONE_RAN: Finished = { checks: "noneRan", gate: null };
const NO_CHANGES: Finished = { filesChanged: 0, commit: null };
const brought = (...taskIds: string[]): ChatEvent => ({
  type: "taskBroughtBack",
  taskIds: taskIds.length > 0 ? taskIds : ["t1"],
  paths: ["src/a.ts"],
  branch: "dev",
});
const BROUGHT = brought();
const held = (
  reason: BringBackHeldReason = "changedSince",
  taskIds = ["t1"],
): ChatEvent => ({
  type: "taskBringBackHeld",
  taskIds,
  reason,
  paths: ["src/held.ts"],
});
const CARD: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t1"],
  headCommit: "c".repeat(40),
  mode: "auto",
  level: "approve",
  reasons: [],
  tasks: [{ taskId: "t1", level: "approve" }],
  sections: [],
};
const answered = (answer: "bringBack" | "keep"): ChatEvent => ({
  type: "reviewCardAnswered",
  cardId: "rv1",
  answer,
});
const runs = (taskId: string): ChatEvent => ({
  type: "taskState",
  taskId,
  state: "running",
});

const heading = (at = 0): HTMLElement =>
  must(divider(at).querySelector<HTMLElement>("h2"));

const toggle = (at = 0): HTMLButtonElement =>
  must(heading(at).querySelector("button"));

const isOpen = (at = 0): string | null =>
  toggle(at).getAttribute("aria-expanded");

// The task is one closed line and shows nothing else but its time and the memories.
function folded(words: string, at = 0): void {
  expect(text(toggle(at))).toBe(words);
  expect(isOpen(at)).toBe("false");
  const rest = divider(at).cloneNode(true) as Element;
  rest.querySelectorAll("time").forEach((el) => {
    el.remove();
  });
  expect(text(rest)).toBe(words);
  expect(faceOf(divider(at))).not.toContain("[check]");
}

function inFull(title: string, ticked = false, at = 0): void {
  expect(heading(at).querySelector("button")).toBeNull();
  expect(faceOf(heading(at))).toBe(`${ticked ? "[check] " : ""}${title}`);
  expect(text(divider(at))).not.toMatch(/files? changed in /);
}

const KEYS = ["Enter", " ", "click"] as const;

// A press as a browser makes it: the button has the focus, and a key ends in a click.
async function press(
  el: HTMLButtonElement,
  how: (typeof KEYS)[number] = "click",
): Promise<void> {
  act(() => {
    el.focus();
  });
  await byUser(() => {
    if (how === "click") {
      el.click();
    } else if (fireEvent.keyDown(el, { key: how })) {
      fireEvent.keyUp(el, { key: how });
      el.click();
    }
  });
}

describe("T-FL-01 the line's words", () => {
  test.each<[string, ChatEvent[], string]>([
    ["7 files", [end(), BROUGHT], "Finished · 7 files changed in beta"],
    [
      "1 file",
      [end({ filesChanged: 1 }), BROUGHT],
      "Finished · 1 file changed in beta",
    ],
    [
      "7 files, no checks",
      [end(NONE_RAN), BROUGHT],
      "Finished · 7 files changed in beta · No checks ran",
    ],
    [
      "no changes, no checks",
      [end({ ...NONE_RAN, ...NO_CHANGES })],
      "Finished",
    ],
    ["no changes, checks passed", [end(NO_CHANGES)], "Finished"],
    [
      "closed by the user, 7 files",
      [end({ by: "user" }), BROUGHT],
      "Marked done · 7 files changed in beta",
    ],
    [
      "closed by the user, 7 files, no checks",
      [end({ ...NONE_RAN, by: "user" }), BROUGHT],
      "Marked done · 7 files changed in beta · No checks ran",
    ],
    [
      "closed by the user, no changes",
      [end({ ...NONE_RAN, ...NO_CHANGES, by: "user" })],
      "Marked done",
    ],
    [
      "passed after 2 failed runs",
      [end({}, { failedRuns: 2 }), BROUGHT],
      "Finished · 7 files changed in beta",
    ],
  ])("%s", async (_, events, words) => {
    await openC3([...START, ...events]);
    folded(words);
  });
});

test("T-FL-02 the toggle is all of the heading, and says whether it is open", async () => {
  await openC3([...START, end({ files: FILES }), BROUGHT]);
  expect(heading().querySelectorAll("button")).toHaveLength(1);
  expect(text(heading())).toBe(text(toggle()));
  expect(isOpen()).toBe("false");
  await press(toggle());
  expect(isOpen()).toBe("true");
  expect(heading().querySelectorAll("button")).toHaveLength(1);
  expect(text(heading())).toBe("Finished · 7 files changed in beta");
  await press(toggle());
  folded("Finished · 7 files changed in beta");
});

describe("T-FL-03 the time", () => {
  usePc();

  test("stands after the heading, closed and open, with the full date in its tooltip", async () => {
    const at = "2026-12-23T08:35:00Z";
    await openAt([
      ...START.map((e) => [e, at] as const),
      [end(), at],
      [BROUGHT, at],
    ]);
    const shows = () => {
      const time = must(divider().querySelector("time"));
      expect(text(time)).toBe("14:05");
      expect(time.title).toMatch(/2026.*14:05/);
      expect(time.closest("button")).toBeNull();
      expect(before(heading(), time)).toBe(true);
      expect(divider().querySelectorAll("time")).toHaveLength(1);
    };
    shows();
    await press(toggle());
    shows();
  });

  test("a record without one shows none", async () => {
    await openC3([...START, end(), BROUGHT]);
    expect(divider().querySelector("time")).toBeNull();
    expect(text(divider())).not.toContain("Invalid");
  });
});

test.each(KEYS)(
  "T-FL-04 %s opens and closes it, keeps the focus and sends nothing",
  async (how) => {
    const s = await openC3([...START, end(), BROUGHT]);
    const calls = s.fr.calls.length;
    for (const now of ["true", "false"]) {
      await press(toggle(), how);
      expect(isOpen()).toBe(now);
      expect(document.activeElement).toBe(toggle());
    }
    expect(s.fr.calls).toHaveLength(calls);
  },
);

test("T-FL-05 open, it holds the files, the commit, the checks, the place and the usage", async () => {
  const s = await openC3([
    ...START,
    end({ files: FILES, filesMore: 3, usage: USAGE }),
    BROUGHT,
  ]);
  const folder = must(s.store.getSnapshot().sidebar.c3).info.folder;
  await press(toggle());
  const list = must(divider().querySelector("ul"));
  expect(Array.from(list.children).map(text)).toEqual([
    "src/a.ts · added",
    "src/b.ts · changed",
    "src/c.ts · deleted",
    "src/d · type changed",
    "and 3 more",
  ]);
  const all = text(divider());
  expect(all).toMatch(/\babcdef1\b/);
  for (const words of [
    COPY.G9.testsPassed,
    COPY.G9.constraintsPassed,
    COPY.G9.done,
    `In ${folder} as uncommitted changes on dev`,
  ]) {
    expect(all).toContain(words);
  }
  for (const line of USAGE_LINES) {
    expect(all).toMatch(line);
  }
  expect(buttons(divider(), "Usage")).toEqual([]);
  expect(buttons(divider(), "7 files changed")).toEqual([]);
});

describe("T-FL-06 the checks keep their own toggle", () => {
  const REASON = "ZqReason";
  const story = [
    ...START,
    end(
      {
        files: FILES,
        usage: USAGE,
        memories: [{ id: "9c3t6fyz", scope: "user", title: "ZqMemory" }],
      },
      { layers: [LT_P, LJ("passed", { result: "done", reasons: REASON })] },
    ),
    BROUGHT,
  ];
  const strips = () =>
    Array.from(divider().querySelectorAll("button")).filter((b) =>
      text(b).includes(COPY.G9.testsPassed),
    );
  const strip = () => must(strips()[0]);

  test("closed inside the opened line; a press shows each check; closing the line hides it all", async () => {
    await openC3(story);
    await press(toggle());
    expect(strip().getAttribute("aria-expanded")).toBe("false");
    expect(text(divider())).not.toContain("e2e");
    expect(text(divider())).not.toContain(REASON);
    await press(strip());
    expect(strip().getAttribute("aria-expanded")).toBe("true");
    expect(isOpen()).toBe("true");
    expect(text(divider())).toContain("e2e");
    expect(text(divider())).toContain(REASON);
    await press(toggle());
    expect(isOpen()).toBe("false");
    expect(strips()).toEqual([]);
    expect(text(divider())).not.toContain("e2e");
    expect(text(divider())).not.toContain(REASON);
  });

  test("the judge's reason stands below every line of svapna's (O9 G11, E2)", async () => {
    await openC3(story);
    await press(toggle());
    await press(strip());
    const all = text(divider());
    const reason = all.indexOf(REASON);
    for (const own of [
      "src/d",
      "abcdef1",
      COPY.G9.testsPassed,
      "e2e",
      "as uncommitted changes on dev",
      "Agent: 11 calls",
      "Completion judge: 1 call",
      HELPED,
      "ZqMemory",
    ]) {
      expect(all.indexOf(own), own).toBeGreaterThan(0);
      expect(all.lastIndexOf(own), own).toBeLessThan(reason);
    }
  });
});

describe("T-FL-07 parts that aren't there", () => {
  test("an older record has no list, and still its commit and place", async () => {
    await openC3([...START, end({ filesChanged: 3 }), BROUGHT]);
    await press(toggle());
    expect(divider().querySelector("ul")).toBeNull();
    expect(text(divider())).toMatch(/\babcdef1\b/);
    expect(text(divider())).toContain("as uncommitted changes on dev");
  });

  test("no usage, no figures", async () => {
    await openC3([...START, end(), BROUGHT]);
    await press(toggle());
    expect(text(divider())).not.toMatch(/Agent:|judge:|\bcalls?\b/);
  });

  test("no changes: the usage, and no list, commit or place", async () => {
    await openC3([
      ...START,
      end({ ...NONE_RAN, ...NO_CHANGES, files: [], usage: USAGE }),
    ]);
    await press(toggle());
    expect(text(divider())).toMatch(must(USAGE_LINES[0]));
    expect(divider().querySelector("ul")).toBeNull();
    expect(divider().querySelector("code")).toBeNull();
    expect(text(divider())).not.toContain("uncommitted");
  });
});

test("T-FL-08 a path is escaped", async () => {
  await openC3([
    ...START,
    end({ files: [{ path: HS, status: "added" }] }),
    BROUGHT,
  ]);
  await press(toggle());
  expect(text(divider())).toContain(HS_SHOWN);
  expect(divider().textContent).not.toMatch(/[\u202E\u200B]/);
  plainText(divider());
});

test("T-FL-09 the memories that helped stay outside the fold", async () => {
  await openC3([
    ...START,
    end({
      memories: [
        { id: "9c3t6fyz", scope: "user", title: "Run the e2e first" },
        { id: "2b7n4kwe", scope: "project", title: "Ports are fixed" },
      ],
    }),
    BROUGHT,
  ]);
  const shows = () => {
    const all = text(divider());
    for (const words of [HELPED, "Run the e2e first", "Ports are fixed"]) {
      expect(all.split(words)).toHaveLength(2);
    }
  };
  expect(isOpen()).toBe("false");
  shows();
  const closed = text(divider());
  await press(toggle());
  shows();
  await press(toggle());
  expect(text(divider())).toBe(closed);
});

test("T-FL-10 each task has its own line, and a new message closes none", async () => {
  const s = await openC3([
    ...START,
    end(),
    BROUGHT,
    said("u2"),
    runs("t2"),
    end({ taskId: "t2", filesChanged: 2 }),
    brought("t2"),
  ]);
  await press(toggle(0));
  expect([isOpen(0), isOpen(1)]).toEqual(["true", "false"]);
  await tell(s, said("u3"), runs("t3"));
  expect([isOpen(0), isOpen(1)]).toEqual(["true", "false"]);
  expect(text(toggle(1))).toBe("Finished · 2 files changed in beta");
});

const KEPT_A = ["src/a.ts"];
const backWith = (
  o: Partial<Extract<ChatEvent, { type: "taskBroughtBack" }>>,
): ChatEvent => ({ ...BROUGHT, ...o }) as ChatEvent;

describe("T-FL-29 the folder is named only when every file is in it", () => {
  const REPLACED = {
    replaced: ["src/b.ts"],
    backupDir: "C:\\backup",
    backupUntil: "2027-01-23T00:00:00Z",
  };
  const IN_BETA = "Finished · 7 files changed in beta";
  const PLAIN = "Finished · 7 files changed";

  test.each<[string, ChatEvent[], string]>([
    ["1 replaced", [end(), backWith(REPLACED)], IN_BETA],
    ["only files already the same", [end(), backWith({ paths: [] })], IN_BETA],
    ["1 kept", [end(), backWith({ kept: KEPT_A })], PLAIN],
    [
      "1 kept, 1 replaced",
      [end(), backWith({ ...REPLACED, kept: KEPT_A })],
      PLAIN,
    ],
    [
      "1 kept, no checks",
      [end(NONE_RAN), backWith({ kept: KEPT_A })],
      `${PLAIN} · No checks ran`,
    ],
    [
      "1 kept, closed by the user",
      [end({ by: "user" }), backWith({ kept: KEPT_A })],
      "Marked done · 7 files changed",
    ],
    [
      "all kept, nothing written",
      [
        end(),
        backWith({
          paths: [],
          kept: Array.from({ length: 7 }, (_, i) => `src/${String(i)}.ts`),
          nothingWritten: true,
        }),
      ],
      PLAIN,
    ],
  ])("%s", async (_, events, words) => {
    await openC3([...START, ...events]);
    folded(words);
  });
});

describe("T-FL-31 which part of the path", () => {
  test.each([
    ["C:\\work\\beta\\", "beta"],
    ["C:/work/beta", "beta"],
    ["C:\\work\\my app (2)", "my app (2)"],
    ["\\\\server\\share\\beta", "beta"],
    ["D:\\", "D:"],
  ])("%s", async (path, name) => {
    await openC3(
      [...START, end(), BROUGHT],
      "idle",
      {},
      {
        folder: path,
        projectPath: path,
      },
    );
    folded(`Finished · 7 files changed in ${name}`);
  });
});

test("T-FL-32 a folder's name that could mislead is escaped", async () => {
  const path = "C:\\work\\a\u202Eb\u200Bc &lt;";
  await openC3(
    [...START, end(NONE_RAN), BROUGHT],
    "idle",
    {},
    {
      folder: path,
      projectPath: path,
    },
  );
  folded(
    "Finished · 7 files changed in a<U+202E>b<U+200B>c &lt; · No checks ran",
  );
  expect(toggle().textContent).not.toMatch(/[\u202E\u200B]/);
  expect(toggle().querySelectorAll(".esc")).toHaveLength(2);
  expect(toggle().hasAttribute("aria-label")).toBe(false);
});

test("T-FL-33 a very long folder name is whole, and the time stays outside", async () => {
  const name = "n".repeat(255);
  const path = `C:\\work\\${name}`;
  await openAt(
    [...START, end(NONE_RAN), BROUGHT].map(
      (e) => [e, "2026-12-23T08:35:00Z"] as const,
    ),
    "idle",
    {},
    { folder: path, projectPath: path },
  );
  folded(`Finished · 7 files changed in ${name} · No checks ran`);
  const time = must(divider().querySelector("time"));
  expect(before(heading(), time)).toBe(true);
});

describe("T-FL-34 one press, two tasks that changed the file the user kept", () => {
  test.each([false, true])("nothing written: %s", async (nothingWritten) => {
    const own: Finished = {
      filesChanged: 1,
      files: [{ path: "src/a.ts", status: "modified" }],
    };
    await openC3([
      ...START,
      end(own),
      held(),
      said("u2"),
      runs("t2"),
      end({ ...own, taskId: "t2" }),
      held("earlierNotBroughtBack", ["t2"]),
      backWith({ taskIds: ["t1", "t2"], kept: KEPT_A, nothingWritten }),
    ]);
    folded("Finished · 1 file changed", 0);
    folded("Finished · 1 file changed", 1);
  });
});

const G9 = COPY.G9;
const failing = (
  result: "failed" | "timedOut" | "couldNotStart",
): GateLayer => ({
  layer: "tests",
  state: "failed",
  checks: [checked("e2e", { result })],
});
const denied = (layer: "tests" | "constraints"): GateLayer => ({
  layer,
  state: "notRun",
  reason: "denied",
  checks: [],
});
const NEEDS_A_LOOK: [string, GateLayer, string][] = [
  ["tests failed", failing("failed"), G9.testsFailed("e2e")],
  ["tests timed out", failing("timedOut"), G9.testsFailed("e2e")],
  ["tests couldn't start", failing("couldNotStart"), G9.testsFailed("e2e")],
  ["constraints failed", LC_F, G9.constraintsFailed("types")],
  ["tests declined", denied("tests"), G9.testsNotRun],
  ["constraints declined", denied("constraints"), G9.constraintsNotRun],
  ["not done", LJ("failed", { result: "notDone" }), G9.notDone],
  ["still not done", LJ("disputed", { result: "notDone" }), G9.stillNotDone],
  ["not sure", LJ("passed", { result: "unsure" }), G9.notSure],
  [
    "couldn't run",
    LJ("couldNotRun", { result: "couldNotRun" }),
    G9.couldNotRun,
  ],
  ["stopped", LJ("stopped"), G9.stopped],
  ["an unknown state", { ...LT_P, state: "zzz" as "passed" }, COPY.G9b],
  [
    "an unknown verdict",
    LJ("passed", { result: "zzz" as unknown as CompletionVerdict["result"] }),
    COPY.G9b,
  ],
];

describe.each<[string, Finished, ChatEvent[]]>([
  ["with changes brought back", {}, [BROUGHT]],
  ["without changes", NO_CHANGES, []],
])("T-FL-11 a check that needs a look, %s", (_, o, after) => {
  test.each(NEEDS_A_LOOK)("%s", async (_name, layer, words) => {
    await openC3([...START, end(o, { layers: [LC_P, layer] }), ...after]);
    inFull("Task finished");
    expect(text(divider())).toContain(words);
  });
});

const REASONS: BringBackHeldReason[] = [
  "changedSince",
  "addedExists",
  "link",
  "unsupportedChange",
  "riskyPath",
  "checkoutNotReady",
  "applyFailed",
  "interrupted",
  "earlierNotBroughtBack",
  "pathConflict",
];

describe("T-FL-12 changes that aren't in the folder", () => {
  test.each<[string, ChatEvent[], string, boolean, boolean]>([
    ["no word yet", [], "7 files changed", false, false],
    ["under a review card", [CARD], COPY.V14[0], false, false],
    [
      "answered, no outcome yet",
      [CARD, answered("bringBack")],
      "Not brought back yet",
      false,
      true,
    ],
    ["kept", [CARD, answered("keep")], COPY.V14[1], true, true],
    ...REASONS.map(
      (reason): [string, ChatEvent[], string, boolean, boolean] => [
        `held: ${reason}`,
        [held(reason)],
        "src/held.ts",
        false,
        true,
      ],
    ),
    [
      "held: clash",
      [
        {
          type: "taskBringBackHeld",
          taskIds: ["t1"],
          reason: "clash",
          paths: ["src/held.ts"],
          clashes: [
            { path: "src/held.ts", kind: "changed", mine: "1f", theirs: "2e" },
          ],
          total: 1,
          others: 0,
        },
      ],
      "src/held.ts",
      false,
      true,
    ],
  ])("%s", async (_, events, words, ticked, button9) => {
    await openC3([...START, end(), ...events]);
    inFull("Task finished", ticked);
    expect(text(divider())).toContain(words);
    expect(buttons(divider(), NOW)).toHaveLength(button9 ? 1 : 0);
  });
});

describe.each<[string, Finished, ChatEvent[]]>([
  ["with changes brought back", {}, [BROUGHT]],
  ["without changes", NO_CHANGES, []],
])("T-FL-13 things to know, %s", (_, o, after) => {
  test("a flag", async () => {
    await openC3([
      ...START,
      end({ ...o, flags: ["agentCommitsFolded"] }),
      ...after,
    ]);
    inFull("Task finished", true);
    expect(text(divider())).toContain(
      "svapna folded commits the agent made into this one",
    );
  });

  test("the user changed the project's checks", async () => {
    await openC3([
      ...START,
      end(o, { surface: { flag: "weakening", causes: [{ edit: "inApp" }] } }),
      ...after,
    ]);
    inFull("Task finished", true);
    expect(text(divider())).toContain(
      "You changed this project's checks while this task was open.",
    );
  });

  test.each<[string, GateCause[]]>([
    ["no cause", []],
    [
      "a cause of another kind",
      [{ path: "a.test.ts", status: "modified", class: "testFile" }],
    ],
  ])("%s folds", async (_name, causes) => {
    await openC3([
      ...START,
      end(o, { surface: { flag: "weakening", causes } }),
      ...after,
    ]);
    expect(isOpen()).toBe("false");
  });
});

describe("T-FL-14 abandoned and discarded", () => {
  const ABANDONED: Finished = { by: "user", closedAs: "abandoned" };

  test.each<[string, string, ChatEvent[], number]>([
    [
      "no changes",
      "Closed as abandoned",
      [end({ ...ABANDONED, ...NO_CHANGES })],
      0,
    ],
    ["changes", "Closed, edits kept in the private copy", [end(ABANDONED)], 1],
    [
      "changes brought back",
      "Closed as abandoned",
      [end(ABANDONED), BROUGHT],
      0,
    ],
  ])("abandoned, %s", async (_, title, events, nows) => {
    await openC3([...START, ...events]);
    inFull(title);
    expect(buttons(divider(), NOW)).toHaveLength(nows);
    expect(text(divider()).includes("Not brought back")).toBe(nows === 1);
  });

  test("discarded", async () => {
    await openC3([
      ...START,
      { type: "taskDiscarded", taskId: "t1", filesDiscarded: 4, flags: [] },
    ]);
    inFull("Changes discarded (4 files)");
  });
});

describe("T-FL-15 a task that never waited folds closed", () => {
  test("in full until its changes are back", async () => {
    const s = await openC3(START);
    await tell(s, end());
    inFull("Task finished");
    await tell(s, BROUGHT);
    folded("Finished · 7 files changed in beta");
  });

  test("with no changes, folded at once", async () => {
    const s = await openC3(START);
    await tell(s, end({ ...NONE_RAN, ...NO_CHANGES }));
    folded("Finished");
  });
});

const WAITED: [string, ChatEvent[]][] = [
  ["held", [held()]],
  ["kept", [CARD, answered("keep")]],
  ["under a review card", [CARD, answered("bringBack")]],
];

describe("T-FL-16 a task that waited on screen opens in place", () => {
  test.each(WAITED)("%s", async (_, events) => {
    const s = await openC3(START);
    for (const e of [end({ files: FILES }), ...events]) {
      await tell(s, e);
      expect(heading().querySelector("button"), e.type).toBeNull();
    }
    await tell(s, BROUGHT);
    expect(isOpen()).toBe("true");
    for (const words of [
      "src/a.ts",
      "abcdef1",
      "as uncommitted changes on dev",
    ]) {
      expect(text(divider())).toContain(words);
    }
    await press(toggle());
    await tell(s, said("u2"), runs("t2"));
    folded("Finished · 7 files changed in beta");
  });
});

describe("T-FL-17 the same history, read later, is closed", () => {
  test.each(WAITED)("%s", async (_, events) => {
    await openC3([...START, end({ files: FILES }), ...events, BROUGHT]);
    folded("Finished · 7 files changed in beta");
  });
});

const accepts = (s: Setup9, ...taskIds: string[]) => {
  s.fr.on("task.bringBack", () => ({ taskIds, broughtBack: true }));
};

describe("T-FL-18 focus after Bring back now", () => {
  test.each(
    WAITED.slice(0, 2).flatMap(([name, events]) =>
      (["click", "Enter"] as const).map((how) => [name, how, events] as const),
    ),
  )("%s, by %s", async (_, how, events) => {
    const s = await openC3([...START, end(), ...events]);
    accepts(s, "t1");
    await press(button(divider(), NOW), how);
    expect(s.fr.requests("task.bringBack")).toEqual([{ chatId: "c3" }]);
    await tell(s, BROUGHT);
    expect(isOpen()).toBe("true");
    expect(document.activeElement).toBe(toggle());
  });
});

test("T-FL-19 with no press here, the focus and the text stay in the composer", async () => {
  const s = await openC3([...START, end(), held()]);
  act(() => {
    composer().focus();
  });
  edit(composer(), "half a sent", "insertText");
  await tell(s, BROUGHT);
  expect(isOpen()).toBe("true");
  expect(document.activeElement).toBe(composer());
  expect(composer().value).toBe("half a sent");
});

const letGo = () => {
  act(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
  expect(document.activeElement).toBe(document.body);
};

test("T-FL-19 a press, then the composer: the focus stays there when the changes come back", async () => {
  const s = await openC3([...START, end(), held()]);
  accepts(s, "t1");
  await press(button(divider(), NOW));
  act(() => {
    composer().focus();
  });
  edit(composer(), "half a sent", "insertText");
  await tell(s, BROUGHT);
  expect(isOpen()).toBe("true");
  expect(document.activeElement).toBe(composer());
  expect(composer().value).toBe("half a sent");
});

describe("T-FL-27 focus lost with the button goes to the toggle, and is taken from nothing else", () => {
  test("nothing has it", async () => {
    const s = await openC3([...START, end(), held()]);
    accepts(s, "t1");
    await press(button(divider(), NOW));
    letGo();
    await tell(s, BROUGHT);
    expect(document.activeElement).toBe(toggle());
  });

  test("another button has it", async () => {
    const s = await openC3([...START, end(), held()]);
    accepts(s, "t1");
    await press(button(divider(), NOW));
    const other = must(document.querySelector<HTMLElement>(".memory-open"));
    act(() => {
      other.focus();
    });
    await tell(s, BROUGHT);
    expect(document.activeElement).toBe(other);
  });
});

describe("T-FL-28 a press that came to nothing moves no focus later", () => {
  const refuses = (s: Setup9) => {
    s.fr.on("task.bringBack", () => ({
      taskIds: ["t1"],
      broughtBack: false,
      reason: "changedSince",
    }));
  };
  const fails = (s: Setup9) => {
    s.fr.on("task.bringBack", () => {
      throw rpcError(-32602, "chatBusy");
    });
  };

  test.each<[string, (s: Setup9) => void, ChatEvent[]]>([
    ["refused", refuses, []],
    ["refused for a new reason", refuses, [held("addedExists")]],
    ["failed", fails, []],
  ])("%s", async (_, answers, events) => {
    const s = await openC3([...START, end(), held()]);
    answers(s);
    await press(button(divider(), NOW));
    await tell(s, ...events);
    letGo();
    await tell(s, BROUGHT);
    expect(isOpen()).toBe("true");
    expect(document.activeElement).toBe(document.body);
  });

  test("a second press that works gets the focus again", async () => {
    const s = await openC3([...START, end(), held()]);
    refuses(s);
    await press(button(divider(), NOW));
    accepts(s, "t1");
    await press(button(divider(), NOW));
    await tell(s, BROUGHT);
    expect(document.activeElement).toBe(toggle());
  });
});

test("T-FL-20 one press, two tasks: both open, the focus on the pressed one's", async () => {
  const s = await openC3([
    ...START,
    end(),
    held(),
    said("u2"),
    runs("t2"),
    end({ taskId: "t2" }),
    held("earlierNotBroughtBack", ["t2"]),
  ]);
  accepts(s, "t1", "t2");
  await press(button(divider(1), NOW));
  await tell(s, brought("t1", "t2"));
  expect([isOpen(0), isOpen(1)]).toEqual(["true", "true"]);
  expect(document.activeElement).toBe(toggle(1));
});
