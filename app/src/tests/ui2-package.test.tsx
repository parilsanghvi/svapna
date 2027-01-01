// @vitest-environment jsdom
// UI-2 over the whole package: old and new records in one chat, nothing sent, the exact words (ui2-stage1-daemon-tests.md U2-85, U2-87, U2-88); U2-89 is a browser check.
import { act } from "@testing-library/react";
import { expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { TaskUsage } from "../generated/TaskUsage";
import { must } from "./a4-fixtures";
import {
  conn,
  expectOnlyKnownCommands,
  openFolds,
  push,
  settle,
} from "./harness";
import {
  COPY,
  LJ,
  LT_P,
  START,
  type Setup9,
  UP,
  button,
  chatPane,
  chatRow,
  click,
  exact,
  finishedG,
  gStarted,
  gateOf,
  o9Info,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  COPY2,
  ID,
  type Timed,
  WAITING,
  answer,
  ctrlJ,
  divider,
  failedRun,
  gate,
  gateCard,
  nothingAnswered,
  openAt,
  openId,
  press,
  said,
  stateNote,
  tellAt,
  usePc,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePc();

const AT = "2026-12-23T08:35:00Z";

const usage = (unknownCalls?: number): TaskUsage => {
  const role = {
    calls: 2,
    inputTokens: unknownCalls === undefined ? null : 1000,
    cachedInputTokens: unknownCalls === undefined ? null : 0,
    outputTokens: unknownCalls === undefined ? null : 100,
    ...(unknownCalls === undefined ? {} : { unknownCalls }),
  };
  return {
    agent: role,
    judge: { ...role, calls: 0, escalations: 0 },
    completionJudge: { ...role, calls: 0 },
  };
};

// One task: a message, an answer, a finished call, a failed gate, its card answered, and its divider.
function task(id: string, fresh: boolean): ChatEvent[] {
  return [
    said(`u-${id}`, `ask ${id}`),
    { type: "taskState", taskId: id, state: "running" },
    ...answer(`m-${id}`, `answer ${id}`),
    {
      type: "toolCall",
      messageId: `m-${id}`,
      partIndex: 1,
      callId: `k-${id}`,
      name: "edit_file",
      args: { path: "src/a.ts" },
      ...(fresh ? { label: "Editing src/a.ts…" } : {}),
    },
    {
      type: "toolResult",
      callId: `k-${id}`,
      name: "edit_file",
      outcome: "ok",
      display: `edited ${id}`,
    },
    failedRun("lint", {
      taskId: id,
      ...(fresh ? { failedOutput: { text: `out ${id}`, cut: true } } : {}),
    }),
    gateCard({ taskId: id, cardId: `g-${id}` }),
    { type: "gateCardAnswered", cardId: `g-${id}`, answer: "tryAgain" },
    gStarted(2, id),
    finishedG({
      taskId: id,
      filesChanged: 1,
      usage: usage(fresh ? 1 : undefined),
      gate: gateOf({
        layers: [LT_P, LJ("passed", { result: "done", reasons: "Fine." })],
      }),
      ...(fresh ? { files: [{ path: "src/a.ts", status: "modified" }] } : {}),
    }),
  ];
}

const old = task("old", false).map((e): Timed => [e]);
const fresh = task("new", true).map((e): Timed =>
  e.type === "textDelta" ? [e] : [e, AT],
);

test("U2-85 old records are drawn as before, new ones with every addition", async () => {
  const s = await openAt(
    [
      ...old,
      ...fresh,
      [said("u-3", "ask 3"), AT],
      [{ type: "taskState", taskId: "t3", state: "running" }, AT],
      [failedRun("types", { taskId: "t3" }), AT],
      [gateCard({ taskId: "t3" }), AT],
      [WAITING, AT],
    ],
    "idle",
    {},
    { pendingGateCardId: ID },
  );
  await openFolds();
  for (const at of [0, 1]) {
    await click(button(divider(at), "Usage"));
  }
  const slots = Array.from(document.querySelectorAll<HTMLElement>(".row-slot"));
  const split = slots.findIndex((el) => text(el).includes("ask new"));
  expect(split).toBeGreaterThan(0);
  for (const el of slots.slice(0, split)) {
    expect(el.querySelector("time"), text(el)).toBeNull();
  }
  expect(must(slots[split]).querySelectorAll("time")).toHaveLength(2);
  expect(divider(0).querySelectorAll("time")).toHaveLength(0);
  expect(divider(1).querySelectorAll("time")).toHaveLength(1);
  expect(text(divider(0))).toContain("1 file changed");
  expect(text(divider(0))).toContain(
    "Agent: 2 calls · ? in (? cached) · ? out",
  );
  expect(text(divider(0))).not.toContain("without counts");
  expect(text(divider(1))).toContain(must(COPY2.US1[0]));
  await click(button(divider(1), "1 file changed"));
  expect(text(divider(1))).toContain("src/a.ts");
  expect(text(gate())).toBe(
    `${COPY.G3("3")}types · failed (exit code 1) · 12 s${COPY.G4.join("")}`,
  );
  expect(text(chatPane())).not.toMatch(/undefined|null|NaN|Invalid/);
  nothingAnswered(s);
});

const READS = [
  "chat.list",
  "chat.get",
  "chat.subscribe",
  "chat.unsubscribe",
  "chat.toolResult",
  "provider.hasKey",
  "projectConfig.get",
  "rules.list",
  "memory.chatNotices",
  "toolServers.list",
];

function onlyReads(s: Setup9): void {
  for (const c of s.fr.calls) {
    if (c.cmd !== "daemon_request" || READS.includes(c.method ?? "")) {
      continue;
    }
    expect([c.method, c.params]).toEqual([
      "chat.delete",
      { chatId: "c1", ifUnused: true },
    ]);
  }
  expectOnlyKnownCommands(s.fr);
}

test("U2-87 replay, switching, reconnects, other windows, Ctrl+J and every toggle send only reads and the unused delete (UC6)", async () => {
  const s = await openAt(
    [
      ...old,
      ...fresh,
      [failedRun("lint", { failedOutput: { text: "out", cut: true } }), AT],
      [gateCard(), AT],
    ],
    "idle",
    { chats: [o9Info("c2"), o9Info("c3"), o9Info("c1")] },
    { pendingGateCardId: ID },
  );
  const toggles = () =>
    Array.from(
      chatPane().querySelectorAll<HTMLElement>(".rows [aria-expanded]"),
    );
  await openFolds();
  expect(toggles().length).toBeGreaterThan(5);
  for (const el of toggles()) {
    for (const k of ["Enter", " "]) {
      act(() => {
        el.focus();
      });
      await press(k, {}, el);
      await click(el);
    }
  }
  await push(s, [stateNote("c3", "idle", 60, { pendingGateCardId: ID })]);
  await ctrlJ(document.body);
  await click(chatRow("c2"));
  await ctrlJ(document.body);
  expect(openId(s)).toBe("c3");
  await push(s, [conn("reconnecting")]);
  await push(s, [UP]);
  await tellAt(s, [
    { type: "gateCardAnswered", cardId: ID, answer: "keepWorking" },
    AT,
  ]);
  await push(s, [stateNote("c3", "idle", 61)]);
  await click(chatRow("c1"));
  await click(chatRow("c2"));
  await settle();
  onlyReads(s);
  nothingAnswered(s);
});

test("U2-88 the words, exactly", async () => {
  await openAt([
    ...START.map((e): Timed => [e]),
    [
      finishedG({
        taskId: "t0",
        filesChanged: 21,
        files: [{ path: "src/a.ts", status: "added" }],
        filesMore: 20,
        usage: usage(2),
      }),
    ],
    [failedRun("lint", { failedOutput: { text: "out", cut: true } })],
    [gateCard()],
  ]);
  expect(exact(gate(), COPY2.GC1)).not.toBeNull();
  expect(exact(gate(), COPY2.GC2)).not.toBeNull();
  await click(button(divider(), "21 files changed"));
  expect(exact(divider(), COPY2.FL1).tagName).toBe("LI");
  await click(button(divider(), "Usage"));
  expect(text(divider())).toContain(` · ${must(COPY2.US1[1])}`);
});
