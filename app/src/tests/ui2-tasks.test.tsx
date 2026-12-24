// @vitest-environment jsdom
// UI-2 US and FL: a finished task's usage and its files (ui2-stage1-daemon-tests.md U2-34, U2-35, U2-40 to U2-43); U2-44 is a browser check.
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { GateChange } from "../generated/GateChange";
import type { RoleUsage } from "../generated/RoleUsage";
import type { TaskUsage } from "../generated/TaskUsage";
import { before, must } from "./a4-fixtures";
import {
  COPY,
  HS,
  HS_SHOWN,
  LJ,
  LT_P,
  START,
  button,
  buttons,
  chatPane,
  click,
  finishedG,
  gateOf,
  next,
  openC3,
  plainText,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  COPY2,
  LS,
  REVIEW,
  WAITING,
  divider,
  nothingAnswered,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);

const role = (
  calls: number,
  inputTokens: number | null,
  cachedInputTokens: number | null,
  outputTokens: number | null,
  unknownCalls?: number,
): RoleUsage => ({
  calls,
  inputTokens,
  cachedInputTokens,
  outputTokens,
  ...(unknownCalls === undefined ? {} : { unknownCalls }),
});

const usage = (
  agent: RoleUsage,
  judge = role(0, 0, 0, 0),
  completionJudge = role(0, 0, 0, 0),
): TaskUsage => ({
  agent,
  judge: { ...judge, escalations: 1 },
  completionJudge,
});

async function usageLines(of: TaskUsage): Promise<string[]> {
  const s = await openC3([...START, finishedG({ usage: of }), WAITING]);
  await click(button(divider(), "Usage"));
  nothingAnswered(s);
  return Array.from(
    must(divider().querySelector(".task-usage")).querySelectorAll("div"),
  ).map((el) => text(el));
}

describe("U2-34 the usage lines (US3)", () => {
  test.each<[string, RoleUsage, string]>([
    [
      "one unknown call",
      role(11, 138_000, 57_500, 25_600, 1),
      `Agent: 11 calls · 138k in (57.5k cached) · 25.6k out · ${must(COPY2.US1[0])}`,
    ],
    [
      "two",
      role(11, 138_000, 57_500, 25_600, 2),
      `Agent: 11 calls · 138k in (57.5k cached) · 25.6k out · ${must(COPY2.US1[1])}`,
    ],
    [
      "no count known at all",
      role(2, null, null, null, 2),
      "Agent: 2 calls · ? in (? cached) · ? out · 2 calls without counts",
    ],
    [
      "only the cached count unknown",
      role(2, 138_000, null, 25_600, 2),
      "Agent: 2 calls · 138k in (? cached) · 25.6k out · 2 calls without counts",
    ],
    [
      "every call counted",
      role(11, 138_000, 57_500, 25_600),
      "Agent: 11 calls · 138k in (57.5k cached) · 25.6k out",
    ],
  ])("%s", async (_, agent, line) => {
    expect(await usageLines(usage(agent))).toEqual([line]);
  });

  test("each judge says it on its own line only", async () => {
    const known = role(3, 1000, 0, 100);
    const one = role(3, 1000, 0, 100, 1);
    const two = role(3, 1000, 0, 100, 2);
    const ends = async (of: TaskUsage) => {
      const lines = await usageLines(of);
      next();
      return lines.map((l) => /\d+ calls? without counts$/.exec(l)?.[0] ?? "");
    };
    const [first, second] = COPY2.US1;
    expect(await ends(usage(known, one, known))).toEqual(["", first, ""]);
    expect(await ends(usage(known, known, two))).toEqual(["", "", second]);
    expect(await ends(usage(two, known, one))).toEqual([second, "", first]);
  });
});

test("U2-35 a task from before keeps its question marks and says nothing of calls without counts (US4)", async () => {
  expect(await usageLines(usage(role(4, null, null, null)))).toEqual([
    "Agent: 4 calls · ? in (? cached) · ? out",
  ]);
});

const FILES: GateChange[] = [
  { path: "src/a.ts", status: "added" },
  { path: "src/b.ts", status: "modified" },
  { path: "src/c.ts", status: "deleted" },
  { path: "src/d", status: "typeChanged" },
  { path: "src/e.ts", status: "copied" as GateChange["status"] },
  { path: "src/f.ts", status: "modified" },
  { path: "src/g.ts", status: "added" },
];

type Finished = Partial<Extract<ChatEvent, { type: "taskFinished" }>>;

const done = (o: Finished) =>
  openC3([...START, finishedG({ checks: "noneRan", ...o }), WAITING]);

const toggle = (n = 7) =>
  button(divider(), `${String(n)} ${n === 1 ? "file" : "files"} changed`);

function files(): string[] | null {
  const list = divider().querySelector("ul");
  return list === null ? null : Array.from(list.children).map((li) => text(li));
}

describe("U2-40 the files toggle (FL2)", () => {
  test("closed by default; a press lists each path and what happened, another closes it", async () => {
    const s = await done({ filesChanged: 7, files: FILES });
    expect(text(divider())).toMatch(
      /^Task finished ?7 files changed · No checks ran$/i,
    );
    const calls = s.fr.calls.length;
    expect(toggle().getAttribute("aria-expanded")).toBe("false");
    expect(files()).toBeNull();
    await click(toggle());
    expect(toggle().getAttribute("aria-expanded")).toBe("true");
    const words = [
      "added",
      "changed",
      "deleted",
      "type changed",
      "changed",
      "changed",
      "added",
    ];
    expect(files()).toHaveLength(7);
    (files() ?? []).forEach((line, i) => {
      expect(line.startsWith(must(FILES[i]).path)).toBe(true);
      expect(
        line.slice(must(FILES[i]).path.length).replace(/^[\s·:,]+/, ""),
      ).toBe(words[i]);
    });
    await click(toggle());
    expect(toggle().getAttribute("aria-expanded")).toBe("false");
    expect(files()).toBeNull();
    expect(s.fr.calls).toHaveLength(calls);
    nothingAnswered(s);
  });

  test("the files left out are counted on the last line", async () => {
    for (const [more, line] of [
      [20, COPY2.FL1],
      [1, "and 1 more"],
    ] as const) {
      await done({ filesChanged: 7 + more, files: FILES, filesMore: more });
      await click(toggle(7 + more));
      expect(files()).toHaveLength(8);
      expect(files()?.[7]).toBe(line);
      next();
    }
  });

  test("one file", async () => {
    await done({ filesChanged: 1, files: FILES.slice(0, 1) });
    await click(toggle(1));
    expect(files()).toHaveLength(1);
  });
});

test("U2-41 a path is text (N1)", async () => {
  const paths = [HS, LS, "http://x/a.md", "[a](http://x)"];
  const s = await done({
    filesChanged: 4,
    files: paths.map((path) => ({ path, status: "added" })),
  });
  await click(toggle(4));
  const list = must(divider().querySelector("ul"));
  [HS_SHOWN, ...paths.slice(1)].forEach((path, i) => {
    expect(files()?.[i]?.startsWith(path)).toBe(true);
  });
  plainText(list);
  expect(list.querySelectorAll("button, [role], [tabindex]")).toHaveLength(0);
  for (const el of list.querySelectorAll("*")) {
    await click(el);
  }
  expect(s.fr.commands("open_url")).toEqual([]);
  expect(files()).toHaveLength(4);
  nothingAnswered(s);
});

describe("U2-42 no toggle (FL3)", () => {
  test.each<[string, Finished]>([
    ["no file changed", {}],
    ["no file changed, with an empty list", { files: [] }],
  ])("%s: the folded line opens on no list (P2.6 T1a)", async (_, o) => {
    await done({ filesChanged: 0, ...o });
    expect(text(divider())).toBe("Finished");
    await click(button(divider(), "Finished"));
    expect(text(divider())).toContain("0 files changed");
    expect(buttons(divider(), "0 files changed")).toEqual([]);
    expect(divider().querySelector("ul")).toBeNull();
  });

  test.each<[string, ChatEvent, string]>([
    [
      "an older record",
      finishedG({ checks: "noneRan", filesChanged: 3 }),
      "3 files changed",
    ],
    [
      "discarded changes",
      {
        type: "taskDiscarded",
        taskId: "t1",
        filesDiscarded: 4,
        flags: [],
      },
      "Changes discarded (4 files)",
    ],
  ])("%s", async (_, end, words) => {
    await openC3([...START, end, WAITING]);
    expect(text(divider())).toContain(words);
    expect(buttons(divider(), words)).toEqual([]);
    expect(divider().querySelector("ul")).toBeNull();
  });
});

test("U2-43 beside the strip, the usage, the judge's reasons and a review (FL4, O9 E2)", async () => {
  const story = (o: Finished): ChatEvent[] =>
    [
      ...START,
      finishedG({
        filesChanged: 7,
        commit: "abcdef1234567",
        usage: usage(role(2, 1000, 0, 100)),
        gate: gateOf({
          layers: [
            LT_P,
            LJ("passed", { result: "done", reasons: "ZqReasons" }),
          ],
        }),
        ...o,
      }),
      {
        ...REVIEW,
        taskIds: ["t1"],
        tasks: [{ taskId: "t1", level: "approve" }],
      },
    ] as ChatEvent[];
  const waits = { pendingReviewId: "rv1", pendingReviewMode: "ask" } as const;
  const review = () =>
    must(chatPane().querySelector<HTMLElement>("[data-card]")).innerHTML;
  await openC3(story({}), "idle", {}, waits);
  const plain = review();
  next();
  const s = await openC3(story({ files: FILES }), "idle", {}, waits);
  expect(review()).toBe(plain);
  const strip = must(
    Array.from(divider().querySelectorAll("button")).find((b) =>
      text(b).includes(COPY.G9.testsPassed),
    ),
  );
  await click(strip);
  await click(button(divider(), "Usage"));
  await click(toggle());
  const list = must(
    Array.from(divider().querySelectorAll("ul")).find((el) =>
      text(el).includes("src/a.ts"),
    ),
  );
  const reasons = must(
    Array.from(divider().querySelectorAll("*")).find(
      (el) => el.textContent === "ZqReasons",
    ),
  );
  expect(before(list, reasons)).toBe(true);
  expect(text(divider()).endsWith("ZqReasons")).toBe(true);
  expect(divider().querySelectorAll("pre, details")).toHaveLength(0);
  expect(
    Array.from(divider().querySelectorAll("button")).filter((b) =>
      /diff|show|open/i.test(text(b)),
    ),
  ).toEqual([]);
  expect(review()).toBe(plain);
  nothingAnswered(s);
});
