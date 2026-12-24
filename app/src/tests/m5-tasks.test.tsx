// @vitest-environment jsdom
// What a chat says of memory at its tasks (m5-memory-view-tests.md T-M5-29, 30, 153 to 158).
import { act, cleanup, render } from "@testing-library/react";
import { describe, expect, test, onTestFinished } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { MemoryChatNotice } from "../generated/MemoryChatNotice";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { TaskMemory } from "../generated/TaskMemory";
import { AppStore } from "../model/store";
import { App } from "../ui/App";
import { USG } from "./a4-fixtures";
import { RelayFailure, ev, push, type } from "./harness";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  ASSERT,
  C2,
  HELD,
  HELD0,
  HL,
  type Opts5,
  P1,
  REASONS,
  type S5,
  START,
  U1,
  UNAV,
  USER,
  OK,
  btn,
  describedBy,
  drop,
  esc1,
  failing,
  focus,
  graph,
  h1,
  hides,
  hold,
  inOrder,
  item,
  maybe,
  memory,
  memoryCalls,
  must,
  named,
  nameOf,
  open5,
  press,
  reconnect,
  refuse,
  rest,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import {
  LC_F,
  LJ,
  LT_P,
  chatRow,
  finishedG,
  gateOf,
  o1Info,
  o9Info,
} from "./o9-fixtures";

useM5Env();

const helped = (
  id: string,
  title: string | null = titleOf(id),
): TaskMemory => ({
  id,
  scope: id === U1 ? "user" : "project",
  ...(title === null ? {} : { title }),
});

const said = (messageId: string, words: string): ChatEvent => ({
  type: "userMessage",
  messageId,
  spans: [{ text: words, origin: "typed" }],
});
const runs = (taskId: string): ChatEvent => ({
  type: "taskState",
  taskId,
  state: "running",
});
type Finished = Parameters<typeof finishedG>[0];
const FIN = (
  taskId: string,
  memories?: TaskMemory[],
  o: Finished = {},
): ChatEvent =>
  finishedG({ taskId, ...(memories === undefined ? {} : { memories }), ...o });

const TWO: ChatEvent[] = [
  said("m1", "First job"),
  runs("t1"),
  FIN("t1"),
  said("m2", "Second job"),
  runs("t2"),
  FIN("t2"),
];
const ONE = (memories?: TaskMemory[], o: Finished = {}): ChatEvent[] => [
  said("m1", "First job"),
  runs("t1"),
  FIN("t1", memories, o),
];

const c2 = (events: ChatEvent[], o: Opts5 = {}): Promise<S5> =>
  open5({
    chats: [
      o9Info("c1"),
      o9Info("c2", { lastSeq: events.length }),
      o9Info("c3", { lastSeq: 0 }),
    ],
    stored: { c2: events },
    open: "c2",
    ...o,
  });

const told = (...all: [string, string, string?][]) =>
  new Map([
    [
      "c2",
      all.map(
        ([taskId, state, reasonKind]) =>
          ({
            taskId,
            state,
            ...(reasonKind === undefined ? {} : { reasonKind }),
          }) as MemoryChatNotice,
      ),
    ],
  ]);

const chatText = (): string => text(document.querySelector(".rows"));
const count = (words: string): number => chatText().split(words).length - 1;
const lines = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".task-helped"));
const line = (n = 0): HTMLElement => must(lines()[n]);
const linksAt = (n = 0): HTMLButtonElement[] =>
  Array.from(line(n).querySelectorAll("button"));
const quoted = (title: string): string => `"${title}"`;
const bare = (b: Element): string => {
  const copy = b.cloneNode(true) as Element;
  copy.querySelectorAll('[aria-hidden="true"]').forEach((e) => {
    e.remove();
  });
  return text(copy);
};
const back = (): Promise<void> => tap(btn(c("PG-7")));
// Back draws the row, then looks for its link frame by frame.
const landed = async (): Promise<void> => {
  await act(async () => {
    await new Promise((done) => setTimeout(done, 250));
  });
  await rest();
};
const add = (s: S5, ...events: ChatEvent[]): Promise<void> => {
  const { lastSeq } = must(s.store.getSnapshot().views.c2);
  return push(
    s,
    events.map((e, i) => ev("c2", lastSeq + 1 + i, e)),
  ).then(rest);
};

describe("T-M5-29 when task notices are asked for (SN5)", () => {
  test("opening a chat asks once, for that chat", async () => {
    const s = await open5({ open: null });
    await tap(chatRow("c2"));
    expect(sent(s, "memory.chatNotices")).toEqual([{ chatId: "c2" }]);
  });

  test("a new task asks when its row has the task's id, not on Send", async () => {
    const s = await open5({ open: "c1" });
    const from = sent(s, "memory.chatNotices").length;
    const asked = () => sent(s, "memory.chatNotices").length - from;
    const h = hold(s, "chat.send");
    type(must(document.querySelector("textarea")), "Do it");
    await tap(btn("Send", document));
    expect(sent(s, "chat.send")).toHaveLength(1);
    expect(asked()).toBe(0);
    await h.release({ seq: 1, taskId: "t1" });
    expect(asked()).toBe(0);
    await push(s, [ev("c1", 1, said("m1", "Do it"))]);
    await rest();
    expect(asked()).toBe(0);
    await push(s, [ev("c1", 2, runs("t1"))]);
    await rest();
    expect(asked()).toBe(1);
    expect(sent(s, "memory.chatNotices").at(-1)).toEqual({ chatId: "c1" });
    await push(s, [
      ev("c1", 3, said("m2", "And this")),
      ev("c1", 4, runs("t1")),
    ]);
    await rest();
    expect(asked()).toBe(1);
    await push(s, [
      ev("c1", 5, FIN("t1")),
      ev("c1", 6, said("m3", "Next")),
      ev("c1", 7, runs("t2")),
    ]);
    await rest();
    expect(asked()).toBe(2);
  });

  test("a task that starts while an answer is on its way is asked for too", async () => {
    const s = await c2(ONE());
    s.fr.calls.length = 0;
    const h = hold(s, "memory.chatNotices");
    await add(s, said("m2", "Second"), runs("t2"));
    expect(sent(s, "memory.chatNotices")).toHaveLength(1);
    s.w.notices = told(["t2", "held"], ["t3", "held"]);
    await add(s, FIN("t2"), said("m3", "Third"), runs("t3"));
    await h.release({ notices: [], more: 0 });
    expect(count(c("SN-7"))).toBe(2);
  });

  test("a reconnect asks again, for the open chat only", async () => {
    const s = await c2(TWO);
    await tap(chatRow("c3"));
    await tap(chatRow("c2"));
    await drop(s);
    s.fr.calls.length = 0;
    await reconnect(s);
    expect(sent(s, "memory.chatNotices")).toEqual([{ chatId: "c2" }]);
  });

  test("a reconnect asks again when the first answer never came", async () => {
    const s = await c2(ONE());
    const h = hold(s, "memory.chatNotices");
    await add(s, said("m2", "Second"), runs("t2"));
    s.w.notices = told(["t2", "held"]);
    await drop(s);
    await h.fail(new RelayFailure(-32000, "gone"));
    await reconnect(s);
    expect(count(c("SN-7"))).toBe(1);
  });

  test("a late answer for one chat draws nothing in another", async () => {
    const s = await open5({
      chats: [
        o9Info("c1"),
        o9Info("c2", { lastSeq: 6 }),
        o9Info("c3", { lastSeq: 6 }),
      ],
      stored: { c2: TWO, c3: TWO },
      open: null,
      world: { notices: told(["t1", "held"], ["t2", "unavailable"]) },
    });
    const h = hold(s, "memory.chatNotices");
    await tap(chatRow("c2"));
    await tap(chatRow("c3"));
    await h.release(s.answer("memory.chatNotices", { chatId: "c2" }));
    hides(document.body, c("SN-7"), c("SN-8"));
    await tap(chatRow("c2"));
    expect(count(c("SN-7"))).toBe(1);
  });

  test("an onboarding chat never asks", async () => {
    const s = await open5({ chats: [o9Info("c1"), o1Info()], open: "o1" });
    expect(sent(s, "memory.chatNotices")).toEqual([]);
    await drop(s);
    await reconnect(s);
    expect(sent(s, "memory.chatNotices")).toEqual([]);
  });
});

describe("T-M5-30 the notice at its task (SN5, SN7)", () => {
  const met = { notices: told(["t1", "held"], ["t2", "unavailable"]) };
  const drawn = () => {
    expect(count(c("SN-7"))).toBe(1);
    expect(count(c("SN-8"))).toBe(1);
    inOrder(must(document.querySelector(".rows")), [
      "First job",
      c("SN-7"),
      "Second job",
      c("SN-8"),
    ]);
  };

  test("under the message that started each task, one each", async () => {
    await c2(TWO, { world: met });
    drawn();
    for (const b of named(document, c("SN-7", {}, 1))) {
      const quiet = must(b.closest(".row"));
      expect(quiet.classList.contains("quiet")).toBe(true);
      expect(text(quiet)).not.toContain("job");
      expect(quiet.closest(".user-message, .user, .bubble")).toBeNull();
      expect(quiet.querySelectorAll("button")).toHaveLength(1);
    }
  });

  test("they stay: another status, a reconnect, the history replayed", async () => {
    const s = await c2(TWO, { world: met });
    await stat(s, OK(C2));
    drawn();
    await drop(s);
    await reconnect(s);
    drawn();
    cleanup();
    const again = new AppStore(s.fr);
    render(<App store={again} />);
    await rest();
    act(() => {
      again.openChat("c2");
    });
    await rest();
    drawn();
  });

  test("more draws nothing, nor does a task with no row", async () => {
    await c2(TWO, {
      world: { notices: told(["t9", "held"]), noticesMore: 12 },
    });
    hides(document.body, c("SN-7"), c("SN-8"));
    expect(chatText()).not.toContain("12");
  });

  test.each([refuse("busy"), new RelayFailure(-32603, "LEAK")])(
    "a failed read says nothing",
    async (error) => {
      await c2(TWO);
      const before = chatText();
      cleanup();
      await c2(TWO, {
        more: () => ({
          "memory.chatNotices": () => {
            throw error;
          },
        }),
      });
      expect(chatText()).toBe(before);
      expect(ASSERT()).toEqual([]);
      expect(text(document.body)).not.toContain("LEAK");
    },
  );

  test("Open Memory opens the user page, and Back returns to it", async () => {
    await c2(TWO, { world: met });
    await tap(btn(c("SN-8", {}, 1), document, 1));
    expect(text(h1())).toBe(c("PG-3"));
    shows(memory(), c("PG-5"));
    await back();
    await landed();
    expect(document.activeElement).toBe(btn(c("SN-8", {}, 1), document, 1));
  });

  test.each(["readFailed", "somethingNew"])("%s has no name", async (why) => {
    await c2(TWO, { world: { notices: told(["t1", "unavailable", why]) } });
    expect(count(c("SN-8"))).toBe(1);
    expect(chatText()).not.toContain(why);
  });

  test.each(["gitMissing", "gitTooOld"])(
    "%s has no notice (SN6)",
    async (why) => {
      await c2(TWO, { world: { notices: told(["t1", "unavailable", why]) } });
      hides(document.body, c("SN-7"), c("SN-8"));
    },
  );
});

describe("T-M5-153 the line (TL1)", () => {
  test("the agent's label, then the titles in order, each a link", async () => {
    await c2(ONE([helped(A1), helped(U1)]));
    expect(lines()).toHaveLength(1);
    expect(linksAt().map(bare)).toEqual([
      quoted(titleOf(A1)),
      quoted(titleOf(U1)),
    ]);
    inOrder(line(), [c("TL-1"), quoted(titleOf(A1)), quoted(titleOf(U1))]);
    hides(line(), c("TL-2", { n: 0 }));
  });

  test("one memory, one title", async () => {
    await c2(ONE([helped(A1)]));
    expect(text(line())).toBe(`${c("TL-1")} ${quoted(titleOf(A1))}`);
  });

  test("svapna's own lines all stand above it, folded and open", async () => {
    await c2(
      ONE([helped(A1)], { gate: gateOf({ layers: [LT_P, LC_F] }), usage: USG }),
    );
    const divider = must(line().closest(".task-divider"));
    const last = () => {
      expect(text(divider).endsWith(quoted(titleOf(A1)))).toBe(true);
    };
    last();
    const folds = Array.from(
      divider.querySelectorAll<HTMLButtonElement>("button[aria-expanded]"),
    );
    expect(folds).toHaveLength(2);
    for (const fold of folds) {
      expect(fold.getAttribute("aria-expanded")).toBe("false");
      const folded = text(divider);
      await tap(fold);
      expect(fold.getAttribute("aria-expanded")).toBe("true");
      expect(text(divider).length).toBeGreaterThan(folded.length);
      last();
    }
    shows(divider, "unit", "types");
  });

  test("with a judge's reasons open, both stand under svapna's lines", async () => {
    await c2(
      ONE([helped(A1)], {
        gate: gateOf({
          layers: [LT_P, LJ("passed", { reasons: "Looks right" })],
        }),
        usage: USG,
      }),
    );
    const divider = must(line().closest(".task-divider"));
    for (const fold of divider.querySelectorAll("button[aria-expanded]")) {
      await tap(fold);
    }
    const all = text(divider);
    const lowest = Math.max(
      all.indexOf("e2e"),
      all.indexOf(text(divider.querySelector(".task-usage"))),
    );
    expect(lowest).toBeGreaterThan(0);
    expect(all.indexOf(c("TL-1"))).toBeGreaterThan(lowest);
    expect(all.indexOf("Looks right")).toBeGreaterThan(lowest);
  });

  test("a title that looks like svapna's words keeps its marks", async () => {
    const like = c("TL-2", { n: 12 });
    await c2(ONE([helped(A1, like), helped(A2, null)], { memoriesMore: 12 }));
    expect(bare(must(linksAt()[0]))).toBe(quoted(like));
    expect(text(line()).split(quoted(like))).toHaveLength(2);
    expect(text(line()).endsWith(like)).toBe(true);
    expect(text(line())).not.toContain(quoted(c("TL-3")));
    shows(line(), c("TL-3"));
  });

  test("no field, and an empty one, say nothing", async () => {
    await c2([...ONE(), said("m2", "b"), runs("t2"), FIN("t2", [])]);
    expect(lines()).toEqual([]);
    hides(document.body, c("TL-1"));
  });

  test("50 and 7 more", async () => {
    const all = Array.from({ length: 50 }, (_, i) =>
      helped(A1, `Memory ${String(i)}`),
    );
    await c2(ONE(all, { memoriesMore: 7 }));
    expect(linksAt().map(bare)).toEqual(all.map((m) => quoted(m.title ?? "")));
    expect(text(line()).endsWith(c("TL-2", { n: 7 }))).toBe(true);
  });

  test("the same memory in two tasks: a line each", async () => {
    await c2([
      ...ONE([helped(A1)]),
      said("m2", "b"),
      runs("t2"),
      FIN("t2", [helped(A1)]),
    ]);
    expect(lines().map(text)).toEqual([text(line()), text(line())]);
  });

  test("live and replayed are the same", async () => {
    const s = await c2(ONE([helped(A1), helped(U1)]));
    const replayed = text(line());
    await add(
      s,
      said("m2", "b"),
      runs("t2"),
      FIN("t2", [helped(A1), helped(U1)]),
    );
    expect(text(line(1))).toBe(replayed);
  });
});

describe("T-M5-154 the title the task saw (TL2)", () => {
  test("the divider keeps the event's; the page has the new one", async () => {
    const s = await c2(ONE([helped(A1)]));
    s.setGraph(
      graph(P1, [{ to: A1, rel: "open" }], [item(A1, "Renamed since")]),
    );
    await stat(s, OK(C2));
    expect(bare(must(linksAt()[0]))).toBe(quoted(titleOf(A1)));
    await tap(must(linksAt()[0]));
    expect(text(h1())).toContain("Renamed since");
    await back();
    expect(bare(must(linksAt()[0]))).toBe(quoted(titleOf(A1)));
  });

  test("with none: a stand-in, muted, and the id is the link", async () => {
    await c2(ONE([helped(A1, null)]));
    const [link] = linksAt();
    expect(bare(must(link))).toBe(A1);
    expect(linksAt()).toHaveLength(1);
    shows(line(), `${c("TL-3")} ${A1}`);
    expect(text(line().querySelector(".stand-in"))).toBe(c("TL-3"));
    expect(must(link).classList.contains("helped-id")).toBe(true);
    await tap(must(link));
    expect(text(h1())).toContain(titleOf(A1));
  });

  test("an id not in its closed form is text, never a link", async () => {
    const odd = "../x\u202E";
    await c2(ONE([helped(odd, null)]));
    expect(linksAt()).toEqual([]);
    shows(line(), esc1(odd));
    expect(line().querySelector("code")).not.toBeNull();
  });

  test("a hostile title is escaped on one line, in the text, name and tooltip", async () => {
    await c2(ONE([helped(A1, HL)], { memoriesMore: 2 }));
    const link = must(linksAt()[0]);
    expect(bare(link)).toBe(text(link));
    expect(text(link)).toBe(quoted(text(link).slice(1, -1)));
    for (const seen of [line().textContent, nameOf(link), link.title]) {
      expect(seen).not.toMatch(/[\n\t\u202E\u200B\u{E0041}]/u);
    }
    expect(line().querySelector("br")).toBeNull();
    shows(line(), "<U+202E>", "<U+200B>", c("TL-2", { n: 2 }));
  });
});

describe("T-M5-155 opening and coming back (TL3)", () => {
  test.each([
    [A1, 0, P1],
    [U1, 1, USER],
  ] as const)("%s", async (id, at, scope) => {
    const s = await c2(ONE([helped(A1), helped(U1)]));
    const from = s.fr.calls.length;
    await tap(must(linksAt()[at]));
    expect(memoryCalls(s, from)).toContain("memory.node");
    expect(sent(s, "memory.node")).toEqual([
      expect.objectContaining({ id, scope }),
    ]);
    expect(text(h1())).toContain(titleOf(id));
    await back();
    expect(maybe()).toBeNull();
    await landed();
    expect(document.activeElement).toBe(linksAt()[at]);
  });

  test("the second task's link gets its own focus back", async () => {
    await c2([
      ...ONE([helped(A1)]),
      said("m2", "b"),
      runs("t2"),
      FIN("t2", [helped(A1)]),
    ]);
    await tap(must(linksAt(1)[0]));
    await back();
    await landed();
    expect(document.activeElement).toBe(linksAt(1)[0]);
  });

  test("a task that only answered has just this line, and its link gets the focus back (P2.5 AO4)", async () => {
    await c2([
      ...ONE().slice(0, 2),
      { type: "messageStarted", messageId: "r1", role: "model" },
      { type: "textDelta", messageId: "r1", partIndex: 0, text: "Like this." },
      { type: "partEnd", messageId: "r1", partIndex: 0 },
      { type: "messageEnded", messageId: "r1", finishReason: "STOP" },
      FIN("t1", [helped(A1), helped(U1)], {
        by: "harness",
        checks: "noneRan",
        filesChanged: 0,
      }),
    ]);
    expect(document.querySelector(".task-divider h2")).toBeNull();
    await tap(must(linksAt()[1]));
    expect(text(h1())).toContain(titleOf(U1));
    await back();
    await landed();
    expect(document.activeElement).toBe(linksAt()[1]);
  });

  test("an answer's line far above the end of a long chat is scrolled to (P2.5 AO4)", async () => {
    const box = () => must(document.querySelector<HTMLElement>(".rows"));
    const scrollTo = (top: number) => {
      box().scrollTop = top;
      box().dispatchEvent(new Event("scroll"));
    };
    Element.prototype.scrollTo = function (this: Element, to?: unknown) {
      this.scrollTop = (to as ScrollToOptions).top ?? 0;
      this.dispatchEvent(new Event("scroll"));
    };
    onTestFinished(() => {
      Reflect.deleteProperty(Element.prototype, "scrollTo");
    });
    const talk = (n: number): ChatEvent[] => {
      const messageId = `r${String(n)}`;
      return [
        { type: "messageStarted", messageId, role: "model" },
        { type: "textDelta", messageId, partIndex: 0, text: messageId },
        { type: "partEnd", messageId, partIndex: 0 },
        { type: "messageEnded", messageId, finishReason: "STOP" },
      ];
    };
    const later = Array.from({ length: 200 }, (_, i) => talk(i + 2)).flat();
    await c2([
      ...ONE().slice(0, 2),
      ...talk(1),
      FIN("t1", [helped(A1), helped(U1)], {
        by: "harness",
        checks: "noneRan",
        filesChanged: 0,
      }),
      said("m2", "More"),
      runs("t2"),
      ...later,
    ]);
    act(() => {
      scrollTo(100_000);
    });
    expect(lines()).toHaveLength(0);
    act(() => {
      scrollTo(0);
    });
    await tap(must(linksAt()[1]));
    expect(text(h1())).toContain(titleOf(U1));
    await back();
    await landed();
    await landed();
    expect(document.activeElement).toBe(linksAt()[1]);
    act(() => {
      box().dispatchEvent(new Event("scroll"));
    });
    expect(lines()).toHaveLength(1);
  });

  test("Enter on the link opens it", async () => {
    await c2(ONE([helped(A1)]));
    const link = must(linksAt()[0]);
    focus(link);
    await press("Enter");
    expect(text(h1())).toContain(titleOf(A1));
  });

  test("after Back, the next message takes no focus back to the link", async () => {
    const s = await c2(ONE([helped(A1)]));
    await tap(must(linksAt()[0]));
    await back();
    await landed();
    const box = must(document.querySelector("textarea"));
    focus(box);
    await add(s, said("m2", "b"), runs("t2"));
    await landed();
    expect(document.activeElement).toBe(box);
  });
});

describe("T-M5-156 deleted, or not known any more (TL4)", () => {
  const GONE = "3f5g7h9j";

  test("a deleted memory opens the deleted list at its entry", async () => {
    const s = await c2(ONE([helped(GONE, "An old rule")]));
    failing(s, "memory.node", refuse("deletedMemory"));
    await tap(must(linksAt()[0]));
    expect(text(h1())).toBe(c("DL-1"));
    expect(text(document.activeElement)).toContain("An old rule");
    await back();
    expect(maybe()).toBeNull();
    await landed();
    expect(document.activeElement).toBe(linksAt()[0]);
  });

  test("one memory no longer knows", async () => {
    const s = await c2(ONE([helped(A1)]));
    failing(s, "memory.node", refuse("unknownMemory"));
    await tap(must(linksAt()[0]));
    shows(memory(), c("LD-6"));
    hides(memory(), c("LD-6b"));
    await back();
    expect(maybe()).toBeNull();
  });

  test("a project svapna no longer knows (LD7)", async () => {
    const s = await c2(ONE([helped(A1)]));
    for (const m of [
      "memory.graph",
      "memory.node",
      "memory.history",
    ] as const) {
      failing(s, m, refuse("unknownProject"));
    }
    await tap(must(linksAt()[0]));
    shows(memory(), c("LD-9"));
    hides(memory(), c("LD-5"), c("LD-6"));
    await back();
    await landed();
    expect(document.activeElement).toBe(linksAt()[0]);
  });
});

describe("T-M5-157 while memory isn't working (TL5)", () => {
  test.each([...REASONS])("%s: the links stay and say why", async (why) => {
    const s = await c2(ONE([helped(A1), helped(U1), helped(A2, null)]), {
      status: UNAV(why),
    });
    expect(linksAt()).toHaveLength(3);
    const before = s.fr.calls.length;
    for (const link of linksAt()) {
      expect(link.getAttribute("aria-disabled")).toBe("true");
      expect(link.disabled).toBe(false);
      expect(link.tabIndex).toBe(0);
      expect(describedBy(link)).toBe(c("TL-4"));
      expect(link.title).toBe(c("TL-4"));
      await tap(link);
      focus(link);
      await press("Enter");
    }
    expect(s.fr.calls).toHaveLength(before);
    expect(maybe()).toBeNull();
    shows(line(), quoted(titleOf(A1)), quoted(titleOf(U1)));
    await stat(s, OK(C2));
    const link = must(linksAt()[0]);
    expect(link.getAttribute("aria-disabled")).not.toBe("true");
    expect(link.title).not.toBe(c("TL-4"));
    await tap(link);
    expect(maybe()).not.toBeNull();
  });
});

describe("T-M5-158 while held, starting or disconnected (TL5, LD6)", () => {
  const opened = async (status: MemoryStatus): Promise<S5> => {
    const s = await c2(ONE([helped(A1)]), { status });
    await tap(must(linksAt()[0]));
    return s;
  };

  test("held: as last accepted, under SN-3", async () => {
    await opened(HELD);
    shows(memory(), c("SN-3"));
    expect(text(h1())).toContain(titleOf(A1));
  });

  test("held with nothing accepted: SN-3 alone", async () => {
    const s = await opened(HELD0);
    shows(memory(), c("SN-3"));
    expect(sent(s, "memory.node")).toEqual([]);
  });

  test("starting: LD-2, then the memory", async () => {
    const s = await opened(START);
    shows(memory(), c("LD-2"));
    await stat(s, OK(C2));
    hides(memory(), c("LD-2"));
    expect(sent(s, "memory.node")).toHaveLength(1);
  });

  test("disconnected: the page opens, and asks after the reconnect", async () => {
    const s = await c2(ONE([helped(A1)]));
    await drop(s);
    const from = s.fr.calls.length;
    await tap(must(linksAt()[0]));
    expect(maybe()).not.toBeNull();
    shows(document.body, "Reconnecting");
    expect(s.fr.calls).toHaveLength(from);
    await reconnect(s);
    expect(memoryCalls(s, from)[0]).toBe("memory.getStatus");
    expect(sent(s, "memory.node")).toHaveLength(1);
    expect(text(h1())).toContain(titleOf(A1));
  });
});
