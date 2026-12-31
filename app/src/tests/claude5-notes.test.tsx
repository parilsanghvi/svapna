// @vitest-environment jsdom
// Claude's notes and remarks among the tool lines (claude5-window-tests.md T-C5-20, pick A), written by the test agent.
import { act } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { applyEvent, emptyView } from "../model/chat";
import { displayRows } from "../model/fold";
import { c } from "./claude5-copy";
import {
  HELIUM,
  OPUS,
  START,
  type Part,
  type Win,
  be,
  button,
  changed,
  click,
  message,
  must,
  reload,
  rowsShown,
  tell,
  text,
  win,
} from "./claude5-fixtures";
import {
  foldLines,
  mockLayout,
  openFolds,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const NOTE =
  "The redirect target is read after the session was cleared. Before I change the order I want to see who else calls logout().";
const SAY = "Let me see who else calls logout().";
const ANSWER = "I now read the target first and added a test.";
const END: ChatEvent = { type: "taskState", taskId: "t1", state: "waiting" };
const READ: Part = { call: "read_file" };

const small = (): string[] =>
  [...document.querySelectorAll(".agent-note .long-text")].map(text);
const answers = (): string[] =>
  [...document.querySelectorAll(".answer .row.model")].map(text);
const all = (parts: Part[]): ChatEvent[] => parts.flatMap((p) => message(p));
const run = (parts: Part[]): ChatEvent[] => [...START, ...all(parts)];

// Each word once, wherever it stands, with the folds open.
async function once(words: string[]): Promise<void> {
  await openFolds();
  const shown = [...small(), ...answers()];
  for (const w of words) {
    expect(
      shown.filter((x) => x === w),
      w,
    ).toHaveLength(1);
  }
}

describe("T-C5-20 notes and remarks (C2, V4)", () => {
  test.each([1, 3, 30])(
    "%i long notes: folded with the tool lines, in their order, never the answer",
    async (n) => {
      mockLayout(40, 4000);
      const notes = Array.from(
        { length: n },
        (_, i) => `${String(i)}. ${NOTE}`,
      );
      const events = [
        ...run(notes.map((note) => ({ note, call: "search" }))),
        ...message({ text: ANSWER }),
        END,
      ];
      const s = await win({ model: OPUS, events });
      const look = async () => {
        expect(small()).toEqual([]);
        expect(foldLines()).toHaveLength(1);
        expect(answers()).toEqual([ANSWER]);
        expect(rowsShown()).toHaveLength(3);
        await openFolds();
        expect(small()).toEqual(notes);
        expect(answers()).toEqual([ANSWER]);
      };
      await look();
      await reload(s, events);
      await look();
    },
  );

  test.each([1, 3, 30])(
    "%i short remarks look the same, and nothing tells the two kinds apart",
    async (n) => {
      mockLayout(40, 4000);
      const says = Array.from({ length: n }, (_, i) => `${SAY} (${String(i)})`);
      const s = await win({
        model: OPUS,
        events: [
          ...run(says.map((words) => ({ text: words, call: "search" }))),
          ...message({ note: NOTE, call: "search" }),
          ...message({ text: ANSWER }),
          END,
        ],
      });
      expect(s.fr.requests("chat.send")).toEqual([]);
      expect(small()).toEqual([]);
      expect(answers()).toEqual([ANSWER]);
      await openFolds();
      expect(small()).toEqual([...says, NOTE]);
      const kinds = [...document.querySelectorAll(".agent-note")].map(
        (el) => el.className,
      );
      expect(new Set(kinds).size).toBe(1);
      expect(answers()).toEqual([ANSWER]);
    },
  );

  const note = (messageId: string, partIndex: number, words: string) =>
    ({ type: "agentNote", messageId, partIndex, text: words }) as const;
  const say = (messageId: string, partIndex: number, words: string) =>
    ({ type: "textDelta", messageId, partIndex, text: words }) as const;
  const call = (messageId: string, partIndex: number, name = "search") =>
    ({
      type: "toolCall",
      messageId,
      partIndex,
      callId: `${messageId}-${String(partIndex)}`,
      name,
      args: {},
    }) as const;
  const started = (messageId: string): ChatEvent => ({
    type: "messageStarted",
    messageId,
    role: "model",
  });

  // The parts of one message as they stand in it; the notes are stored after all others.
  test.each<[string, string[]]>([
    ["a note, a remark, a call", ["note", "say", "call"]],
    ["a remark, a note, a call", ["say", "note", "call"]],
    ["a note between two calls", ["call", "note", "call"]],
    ["a remark between two calls", ["call", "say", "call"]],
    ["a note after the last call", ["call", "note"]],
    ["a remark after the last call", ["call", "say"]],
    ["two notes and two remarks", ["note", "say", "note", "say", "call"]],
    ["everything", ["say", "call", "note", "call", "say", "note"]],
  ])(
    "%s: the order of the message, live and after a reload",
    async (_, parts) => {
      const id = "m-parts";
      const words = parts.map((kind, i) =>
        kind === "call" ? "" : `${kind} ${String(i)}`,
      );
      const made = parts.map((kind, i): ChatEvent =>
        kind === "call"
          ? call(id, i)
          : kind === "note"
            ? note(id, i, must(words[i]))
            : say(id, i, must(words[i])),
      );
      const events: ChatEvent[] = [
        ...START,
        started(id),
        ...made.filter((e) => e.type !== "agentNote"),
        ...made.filter((e) => e.type === "agentNote"),
        { type: "messageEnded", messageId: id, finishReason: "STOP" },
        ...made
          .filter((e) => e.type === "toolCall")
          .map((e): ChatEvent => ({
            type: "toolResult",
            callId: e.callId,
            name: e.name,
            outcome: "ok",
            display: `did ${e.callId}`,
          })),
        END,
      ];
      const want = parts.map((kind, i) =>
        kind === "call" ? `did ${id}-${String(i)}` : must(words[i]),
      );
      const s = await win({ model: OPUS });
      for (const event of events) {
        await tell(s, [event]);
      }
      const look = async () => {
        await openFolds();
        const lines = rowsShown().slice(2);
        expect(lines).toHaveLength(want.length);
        lines.forEach((line, i) => {
          expect(line).toContain(must(want[i]));
        });
      };
      await look();
      await reload(s, events);
      await look();
    },
  );

  test("a remark looks like an answer until its call comes, and is shown once throughout", async () => {
    const id = "m-live";
    const s = await win({ model: OPUS, events: run([READ]) });
    await be(s, "running");
    await tell(s, [started(id), say(id, 0, SAY.slice(0, 10))]);
    expect(answers()).toEqual([SAY.slice(0, 10)]);
    expect(small()).toEqual([]);
    await tell(s, [say(id, 0, SAY.slice(10))]);
    expect(answers()).toEqual([SAY]);
    await tell(s, [call(id, 1)]);
    expect(answers()).toEqual([]);
    expect(small()).toEqual([SAY]);
  });

  test("while Claude works the newest one stays in view; when the task ends only the answer does", async () => {
    const s = await win({ model: OPUS, events: run([READ]) });
    await be(s, "running");
    await tell(s, message({ text: "first", call: "search" }));
    expect(small()).toEqual(["first"]);
    await tell(s, message({ note: "second", call: "search" }));
    expect(small()).toEqual(["second"]);
    expect(foldLines()).toHaveLength(1);
    await tell(
      s,
      message({ text: "third", call: "run_shell", isEnded: false }),
    );
    expect(small()).toEqual(["third"]);
    await tell(s, [...message({ text: ANSWER }), END]);
    await be(s, "idle");
    expect(small()).toEqual([]);
    expect(answers()).toEqual([ANSWER]);
    await once(["first", "second", "third", ANSWER]);
  });

  test("Markdown, HTML and a link stay plain text", async () => {
    const hostile =
      "**bold** <img src=x onerror=alert(1)> [a](https://example.com) ![p](https://example.com/p.png)";
    await win({
      model: OPUS,
      events: [
        ...run([
          { note: hostile, call: "search" },
          { text: `${hostile}!`, call: "search" },
        ]),
        END,
      ],
    });
    await openFolds();
    expect(small()).toEqual([hostile, `${hostile}!`]);
    expect(
      document.querySelector(
        ".agent-note :is(a, img, strong, [role=link], [onerror])",
      ),
    ).toBeNull();
  });

  test("a long one is cut at three lines, and a click shows the rest", async () => {
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe = () => undefined;
        unobserve = () => undefined;
        disconnect = () => undefined;
      },
    );
    const tall = vi
      .spyOn(Element.prototype, "scrollHeight", "get")
      .mockImplementation(function (this: Element) {
        return this.classList.contains("long-text") ? 90 : 0;
      });
    const long = "word ".repeat(400).trim();
    expect(long.length).toBeGreaterThan(1990);
    await win({
      model: OPUS,
      events: [...run([{ note: long, call: "search" }]), END],
    });
    await openFolds();
    const span = () => must(document.querySelector<HTMLElement>(".long-text"));
    expect(span().classList.contains("is-cut")).toBe(true);
    expect(span().style.webkitLineClamp).toBe("3");
    expect(small()).toEqual([long]);
    await click(button(c("chat.more")));
    expect(span().classList.contains("is-cut")).toBe(false);
    await click(button(c("chat.less")));
    expect(span().classList.contains("is-cut")).toBe(true);
    tall.mockRestore();
    vi.unstubAllGlobals();
  });

  test("a text with no call after it is the answer, also when one before it had a call", async () => {
    const events = [
      ...run([{ text: SAY, call: "search" }]),
      ...message({ text: ANSWER }),
    ];
    const s = await win({ model: OPUS, events });
    expect(answers()).toEqual([ANSWER]);
    await reload(s, events);
    expect(answers()).toEqual([ANSWER]);
  });

  // The answer beside the call that ends the task, with a tool line before it so that the run folds.
  const finished = (filesChanged: number): ChatEvent[] => [
    ...run([READ]),
    ...message({
      text: ANSWER,
      call: "finish_task",
      args: { summary: "The target is read first now." },
    }),
    {
      type: "taskFinished",
      taskId: "t1",
      by: "agent",
      closedAs: "done",
      ...(filesChanged > 0 && { commit: "c".repeat(40) }),
      filesChanged,
      checks: "noneRan",
      flags: [],
    },
    END,
  ];

  test.each([
    [HELIUM, 0],
    [HELIUM, 1],
    [OPUS, 0],
    [OPUS, 1],
  ])(
    "%s, %i files changed: the answer beside finish_task is in view when the task ends",
    async (model, files) => {
      await win({ model, events: finished(files) });
      const shown = rowsShown().slice(1).join("\n");
      expect(shown).toMatch(/added a test|read first now/);
    },
  );
});

describe("T-C5-20 a chat on Gemini folds exactly as before", () => {
  const parts: Part[] = [
    READ,
    { text: SAY, call: "search" },
    { text: "Nobody does.", call: "edit_file" },
    { text: "  ", call: "run_shell" },
    { text: ANSWER },
  ];
  const events: ChatEvent[] = [...run(parts), END];

  test("each remark is normal text and splits the tool lines", async () => {
    const s = await win({ model: HELIUM, events });
    const look = () => {
      expect(small()).toEqual([]);
      expect(answers()).toEqual([SAY, "Nobody does.", "", ANSWER]);
      expect(foldLines()).toHaveLength(4);
    };
    look();
    await reload(s, events);
    look();
  });

  test("the rows equal those built without a model, running and ended", () => {
    let view = emptyView("c1");
    events.forEach((event, i) => {
      view = applyEvent(view, i + 1, event, 0);
      for (const running of [true, false]) {
        const today = displayRows(view.rows, running, {});
        const on = displayRows(
          view.rows,
          running,
          {},
          {},
          { model: HELIUM, stopId: null, ways: null },
        );
        expect(on).toEqual(today);
        expect(on.some((d) => d.kind === "row" && d.asNote === true)).toBe(
          false,
        );
      }
    });
  });

  test("a chat that moved: the remarks of each time keep their look", async () => {
    const own = [
      ...run([{ text: "on Gemini", call: "search" }]),
      changed(OPUS, HELIUM),
      ...message({ text: "on Claude", call: "search" }),
      changed(HELIUM, OPUS),
      ...message({ text: "on Gemini again", call: "search" }),
      END,
    ];
    const s = await win({ model: HELIUM });
    const look = async (w: Win) => {
      expect(answers()).toEqual(["on Gemini", "on Gemini again"]);
      expect(small()).toEqual([]);
      await openFolds();
      expect(small()).toEqual(["on Claude"]);
      expect(w.fr.requests("chat.setModel")).toEqual([]);
    };
    for (const event of own) {
      await tell(s, [event]);
    }
    await look(s);
    await look(await reload(s, own));
  });
});

test("T-C5-20 the notes are part of no copied answer", async () => {
  const written: string[] = [];
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: {
      writeText: (words: string) => {
        written.push(words);
        return Promise.resolve();
      },
    },
  });
  await win({
    model: OPUS,
    events: [
      ...run([{ note: NOTE, text: SAY, call: "search" }]),
      ...message({ text: ANSWER }),
      END,
    ],
  });
  const copy = must(
    document.querySelector<HTMLElement>(".answer button.copy, .answer .copy"),
  );
  act(() => {
    copy.click();
  });
  await settle();
  expect(written).toEqual([ANSWER]);
});
