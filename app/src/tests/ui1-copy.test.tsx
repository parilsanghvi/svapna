// @vitest-environment jsdom
// UI-1 CB1 to CB3: Copy on code blocks and under finished answers (ui1-app-fixes-tests.md U1-34 to U1-37); hover and the still text are in scripts/tests/ui-shots.mjs.
import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { HarnessNoteKind } from "../generated/HarnessNoteKind";
import { must } from "./a4-fixtures";
import { settle } from "./harness";
import {
  ASKED,
  HS,
  type Setup9,
  buttons,
  chatPane,
  click,
  finishedG,
  key,
  next,
  openC3,
  tell,
  turns,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting"]);

let writes: string[] = [];
let refuses = false;

beforeEach(() => {
  writes = [];
  refuses = false;
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: {
      writeText: (t: string) => {
        if (refuses) {
          return Promise.reject(new Error("denied"));
        }
        writes.push(t);
        return Promise.resolve();
      },
    },
  });
});

function user(id: string, text = id): ChatEvent {
  return {
    type: "userMessage",
    messageId: id,
    spans: [{ text, origin: "typed" }],
  };
}

function says(id: string, markdown: string): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: id, role: "model" },
    { type: "textDelta", messageId: id, partIndex: 0, text: markdown },
    { type: "partEnd", messageId: id, partIndex: 0 },
    { type: "messageEnded", messageId: id, finishReason: "STOP" },
  ];
}

function reads(callId: string): ChatEvent[] {
  return [
    {
      type: "toolCall",
      messageId: "m1",
      partIndex: 1,
      callId,
      name: "read_file",
      args: { path: "README.md" },
    },
    {
      type: "toolResult",
      callId,
      name: "read_file",
      outcome: "ok",
      display: "read README.md (3 lines)",
    },
  ];
}

const FIRST =
  "## Plan\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nSee [docs](https://example.com).";
const SECOND = "Second *answer*.";

// Whether each model message on screen has its own Copy, by the start of its text.
function offers(): Record<string, boolean> {
  return Object.fromEntries(
    Array.from(chatPane().querySelectorAll(".row.model")).map((m) => [
      must(m.textContent.split(/[ .]/)[0]),
      buttons(must(m.parentElement), "Copy").some((b) => !m.contains(b)),
    ]),
  );
}

function answerCopy(start: string): HTMLButtonElement {
  const m = must(
    Array.from(chatPane().querySelectorAll(".row.model")).find((x) =>
      x.textContent.startsWith(start),
    ),
  );
  return must(
    buttons(must(m.parentElement), "Copy").find((b) => !m.contains(b)),
  );
}

describe("U1-34 a code block, exactly (CB1)", () => {
  test.each([
    ["```\n  x\n\ty\n\n```", "  x\n\ty\n"],
    ["```html\na<b>&\n```", "a<b>&"],
    [`\`\`\`\n${HS}\n\`\`\``, HS],
  ])("%j", async (markdown, copied) => {
    await openC3([ASKED, ...says("m1", `Before\n\n${markdown}\n\nAfter`)]);
    const pre = must(chatPane().querySelector("pre"));
    await click(must(buttons(must(pre.parentElement), "Copy")[0]));
    expect(writes).toEqual([copied]);
  });

  test("each of two blocks copies its own", async () => {
    await openC3([
      ASKED,
      ...says("m1", "```\none\n```\n\nthen\n\n```\ntwo\n```"),
    ]);
    for (const pre of chatPane().querySelectorAll("pre")) {
      await click(must(buttons(must(pre.parentElement), "Copy")[0]));
    }
    expect(writes).toEqual(["one", "two"]);
  });
});

describe("U1-35 where there is no block button (CB1)", () => {
  test("inline code", async () => {
    const s = await openC3([ASKED], "running");
    await tell(s, ...says("m1", "Run `npm test` now."));
    expect(buttons(chatPane(), "Copy")).toEqual([]);
  });

  test("a card's command, a diff on a card and a gate card", async () => {
    const ask = (tool: string, args: Record<string, string>): ChatEvent[] => [
      ASKED,
      { type: "messageStarted", messageId: "m1", role: "model" },
      {
        type: "toolCall",
        messageId: "m1",
        partIndex: 0,
        callId: "k1",
        name: tool,
        args,
      },
      { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
      {
        type: "permissionAsked",
        askId: "a1",
        callId: "k1",
        tool,
        summary: args.command ?? "a.txt",
        reasons: ["defaultAsk"],
        alwaysAllow: null,
        offers: ["allowOnce", "deny"],
      },
    ];
    const chats: ChatEvent[][] = [
      ask("run_shell", { command: "npm test", description: "runs the tests" }),
      ask("edit_file", { path: "a.txt", oldString: "a", newString: "b" }),
      [
        ASKED,
        { type: "taskState", taskId: "t1", state: "running" },
        {
          type: "gateCard",
          taskId: "t1",
          cardId: "k1",
          failedRuns: 2,
          allowance: 2,
        },
      ],
    ];
    for (const events of chats) {
      await openC3(events, "running", {}, { pendingAsk: true });
      const card = must(chatPane().querySelector<HTMLElement>("[data-card]"));
      expect(within(card).queryByRole("button", { name: "Copy" })).toBeNull();
      next();
    }
  });
});

describe("U1-36 a whole answer (CB2)", () => {
  const run = [
    user("u1"),
    ...says("m1", FIRST),
    ...reads("r1"),
    ...says("m2", SECOND),
  ];

  test("none while it runs; one under each once it finishes; each copies its own Markdown", async () => {
    const s = await openC3(run, "running");
    expect(Object.values(offers())).toEqual([false, false]);
    await turns(s, "idle");
    expect(Object.values(offers())).toEqual([true, true]);
    await click(answerCopy("Plan"));
    await click(answerCopy("Second"));
    expect(writes).toEqual([FIRST, SECOND]);
  });

  test.each(["userStopped", "transient"] as const)("after %s", async (kind) => {
    const s = await openC3(run, "running");
    await tell(s, { type: "error", kind, message: "Stopped." });
    await turns(s, "stopped");
    expect(Object.values(offers())).toEqual([true, true]);
  });

  test("none under a user's message", async () => {
    await openC3(run);
    const bubble = must(chatPane().querySelector(".row.user"));
    expect(buttons(must(bubble.parentElement), "Copy")).toEqual([]);
  });

  test("an earlier run keeps its own while a new one goes", async () => {
    await openC3(
      [...run, user("u2"), ...says("m3", "Third."), ...reads("r2")],
      "running",
    );
    expect(Object.values(offers())).toEqual([true, true, false]);
  });

  test.each([1, 2])(
    "%i queued message(s) joining the run leave its answers without one",
    async (n) => {
      const joined = ["q1", "q2"].slice(0, n).map((id) => user(id));
      await openC3(
        [user("u1"), ...says("m1", "One."), ...reads("r1"), ...joined],
        "running",
      );
      expect(offers()).toEqual({ One: false });
    },
  );

  const noted = (kind: HarnessNoteKind): ChatEvent => ({
    type: "harnessNote",
    taskId: "t1",
    text: "[svapna harness note, not from the user] x",
    kind,
  });
  const gate: ChatEvent = {
    type: "gateCard",
    taskId: "t1",
    cardId: "k1",
    failedRuns: 2,
    allowance: 2,
  };

  test.each<[string, ChatEvent[]]>([
    [
      "Close task",
      [
        finishedG({ by: "user", closedAs: "abandoned", checks: "noneRan" }),
        noted("closed"),
        user("u2"),
      ],
    ],
    [
      "Discard",
      [
        { type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] },
        noted("discarded"),
        user("u2"),
      ],
    ],
    [
      "Keep working on a gate card",
      [
        gate,
        { type: "gateCardAnswered", cardId: "k1", answer: "keepWorking" },
        user("u2"),
      ],
    ],
    [
      "Let it try again on a gate card",
      [
        gate,
        { type: "gateCardAnswered", cardId: "k1", answer: "tryAgain" },
        noted("gateRetry"),
      ],
    ],
  ])(
    "the ended run keeps its own once a new one starts after %s",
    async (_, between) => {
      const task: ChatEvent = {
        type: "taskState",
        taskId: "t1",
        state: "running",
      };
      const first = [user("u1"), task, ...says("m1", "One."), ...reads("r1")];
      const s = await openC3([...first, ...between.slice(0, -1)]);
      expect(offers()).toEqual({ One: true });
      await tell(s, must(between.at(-1)), ...says("m3", "Third."));
      await turns(s, "running");
      expect(offers()).toEqual({ One: true, Third: false });
    },
  );
});

describe("U1-37 reach, words and failure (CB3)", () => {
  const both = async (): Promise<[Setup9, HTMLButtonElement[]]> => {
    const s = await openC3([ASKED, ...says("m1", "One.\n\n```\nx\n```")]);
    const all = buttons(chatPane(), "Copy");
    expect(all).toHaveLength(2);
    return [s, all];
  };
  const polite = () => must(document.querySelector('[aria-live="polite"]'));

  test("both are named Copy and reachable by Tab", async () => {
    const [, all] = await both();
    for (const b of all) {
      expect(b.tabIndex).toBe(0);
      expect(b.closest("[inert], [hidden], [aria-hidden=true]")).toBeNull();
    }
    expect(screen.getAllByRole("button", { name: "Copy" })).toHaveLength(2);
  });

  test("a success reads Copied and is said politely once", async () => {
    const [, all] = await both();
    for (const b of all) {
      await click(b);
      expect(b.textContent).toBe("Copied");
      expect(polite().textContent.trim()).toBe("Copied");
      expect(document.querySelectorAll('[aria-live="polite"]')).toHaveLength(1);
    }
    expect(writes).toHaveLength(2);
  });

  test("a refusal reads Couldn't copy for 1.5 s, says so politely, and never says Copied", async () => {
    const [, all] = await both();
    refuses = true;
    for (const b of all) {
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      fireEvent.click(b);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(0);
      });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1490);
      });
      expect(b.textContent).toBe("Couldn't copy");
      expect(polite().textContent.trim()).toBe("Couldn't copy");
      expect(document.body.textContent).not.toContain("Copied");
      await act(async () => {
        await vi.advanceTimersByTimeAsync(20);
      });
      expect(b.textContent).toBe("Copy");
      vi.useRealTimers();
    }
    expect(writes).toEqual([]);
  });

  test("a letter key on it answers nothing and copies nothing", async () => {
    const [, all] = await both();
    act(() => {
      must(all[0]).focus();
    });
    await key("a");
    fireEvent.keyUp(must(all[0]), { key: "a" });
    await settle();
    expect(writes).toEqual([]);
  });
});
