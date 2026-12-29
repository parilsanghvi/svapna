// @vitest-environment jsdom
// UI-4 SP7: telling, copying and drawing less changes nothing that a person sees, hears or finds (ui4-speed-tests.md U4-103 to U4-116).
import { act, fireEvent } from "@testing-library/react";
import { type ComponentProps, createElement } from "react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { type ChatView, applyEvent, emptyView } from "../model/chat";
import { AppStore } from "../model/store";
import { ALLOWED_METHODS, type BatchItem } from "../relay/types";
import type * as ButtonFile from "../ui/parts/Button";
import { must } from "./a4-fixtures";
import {
  FakeRelay,
  HELLO,
  type Setup,
  chatInfo,
  conn,
  ev,
  note,
  openChat,
  push,
  settle,
  setup,
  stateChanged,
  useComponentEnv,
} from "./harness";
import { finishedG } from "./o9-fixtures";
import {
  ASK,
  CALL,
  REVIEW,
  SAYS_WAITING,
  answer,
  ctrlJ,
  failedRun,
  gateCard,
  said,
} from "./ui2-fixtures";

// A group draws its folding button each time it is drawn, and that button's title is the project's path.
const drawn = vi.hoisted(() => [] as string[]);
vi.mock("../ui/parts/Button", async (load) => {
  const real = await load<typeof ButtonFile>();
  return {
    ...real,
    Button: (props: ComponentProps<typeof real.Button>) => {
      if (props.className === "group-toggle") {
        drawn.push(String(props.title));
      }
      return createElement(real.Button, props);
    },
  };
});

useComponentEnv();

const UP = conn("connected", { daemon: HELLO, notice: null });

interface Told {
  fr: FakeRelay;
  store: AppStore;
  told: () => number;
}

// A store without a page, with c1 open; `told` counts what its one listener heard from here on.
async function alone(lastSeq = 0): Promise<Told> {
  const fr = new FakeRelay();
  fr.chats = [chatInfo("c1", "running", lastSeq), chatInfo("c2")];
  const store = new AppStore(fr);
  await store.start();
  await settle();
  store.openChat("c1");
  await settle();
  let count = 0;
  store.subscribe(() => {
    count += 1;
  });
  return { fr, store, told: () => count };
}

const viewOf = (store: AppStore, chatId = "c1"): ChatView =>
  must(store.getSnapshot().views[chatId]);
const users = (from: number, count: number): ChatEvent[] =>
  Array.from({ length: count }, (_, i) => said(`u${String(from + i)}`));
const numbered = (events: ChatEvent[], from = 1, chatId = "c1"): BatchItem[] =>
  events.map((e, i) => ev(chatId, from + i, e));
// A message the store can't read, so that it throws.
const BROKEN = note("chat.stateChanged", null);

describe("U4-103 one batch, one telling", () => {
  test.each([1, 2, 500])("a batch of %i", async (count) => {
    const { fr, store, told } = await alone();
    const seen: number[] = [];
    store.subscribe(() => {
      seen.push(viewOf(store).lastSeq);
    });
    fr.push(numbered(users(0, count)));
    expect(told()).toBe(1);
    expect(seen).toEqual([count]);
    expect(viewOf(store).rows).toHaveLength(count);
  });

  test("notes for two chats", async () => {
    const { fr, store, told } = await alone();
    fr.push([stateChanged("c1", "idle", 3), stateChanged("c2", "running", 4)]);
    expect(told()).toBe(1);
    expect([store.chatState("c1"), store.chatState("c2")]).toEqual([
      "idle",
      "running",
    ]);
  });

  test("two batches", async () => {
    const { fr, told } = await alone();
    fr.push(numbered(users(0, 5)));
    fr.push(numbered(users(5, 5), 6));
    expect(told()).toBe(2);
  });
});

test("U4-104 a batch that changes nothing", async () => {
  const { fr, store, told } = await alone();
  fr.push(numbered(users(0, 5)));
  const before = store.getSnapshot();
  const was = told();
  fr.push([]);
  fr.push(numbered(users(0, 5)));
  fr.push(numbered(users(0, 5), 1, "c2"));
  fr.push([note("something.new", {})]);
  expect(told()).toBe(was);
  expect(store.getSnapshot()).toBe(before);
});

describe("U4-105 a batch with an event that fails", () => {
  test("the third of five", async () => {
    const { fr, store, told } = await alone();
    const items = numbered(users(0, 4));
    items.splice(2, 0, BROKEN);
    expect(() => fr.push(items)).toThrow(TypeError);
    expect(told()).toBe(1);
    expect(viewOf(store).rows).toHaveLength(2);
    fr.push([stateChanged("c1", "idle", 2)]);
    expect(told()).toBe(2);
    store.openChat("c2");
    expect(told()).toBeGreaterThan(2);
    expect(store.getSnapshot().openChatId).toBe("c2");
  });

  test("the first of three", async () => {
    const { fr, store, told } = await alone();
    expect(() => fr.push([BROKEN, ...numbered(users(0, 2))])).toThrow(
      TypeError,
    );
    expect(told()).toBe(0);
    fr.push(numbered(users(0, 1)));
    expect(told()).toBe(1);
    expect(viewOf(store).rows).toHaveLength(1);
  });
});

describe("U4-106 one batch or many, the same end", () => {
  beforeEach(() => {
    vi.spyOn(performance, "now").mockReturnValue(1000);
    vi.spyOn(Date, "now").mockReturnValue(Date.UTC(2026, 11, 24));
  });

  const CALLS = ["ok", "error"].flatMap((outcome, i): ChatEvent[] => [
    { type: "messageStarted", messageId: `t${String(i)}`, role: "model" },
    {
      type: "toolCall",
      messageId: `t${String(i)}`,
      partIndex: 0,
      callId: `x${String(i)}`,
      name: "list",
      args: {},
    },
    {
      type: "toolResult",
      callId: `x${String(i)}`,
      name: "list",
      outcome: outcome as "ok",
      display: outcome,
    },
  ]);
  const MIDDLE: ChatEvent[] = [
    { type: "taskState", taskId: "t1", state: "running" },
    ...CALLS,
    {
      type: "retrying",
      attempt: 1,
      waitSeconds: 4,
      reason: "transient",
    },
    CALL,
    ASK,
    {
      type: "permissionAnswered",
      askId: "a1",
      answer: "allowOnce",
    },
    { ...ASK, askId: "a2" } as ChatEvent,
    { type: "permissionCancelled", askId: "a2" },
    { type: "modeChanged", mode: "auto" },
    ...users(500, 70),
    failedRun(),
    gateCard(),
  ];
  const END: ChatEvent[] = [finishedG(), REVIEW, ...answer("last", "Bye.")];
  const STORY = numbered([
    said("first"),
    ...answer("a", "One."),
    ...users(0, 70),
    ...MIDDLE,
    ...users(100, 70),
    ...END,
  ]);
  const WITH_NOTES: BatchItem[] = [
    ...STORY.slice(0, 40),
    stateChanged("c2", "running", 4),
    ...STORY.slice(40, 120),
    stateChanged("c2", "idle", 5),
    ...STORY.slice(120),
    stateChanged("c1", "idle", STORY.length),
  ];

  let seed = Date.UTC(2026, 11, 24) % 2 ** 31;
  const random = (below: number): number => {
    seed = (seed * 48271) % (2 ** 31 - 1);
    return seed % below;
  };
  const cut = (items: BatchItem[], count: number): BatchItem[][] => {
    const at = Array.from({ length: count }, () => random(items.length)).sort(
      (a, b) => a - b,
    );
    return [0, ...at].map((from, i) => items.slice(from, at[i]));
  };

  async function end(batches: BatchItem[][], lastSeq: number) {
    const { fr, store } = await alone(lastSeq);
    for (const b of batches) {
      fr.push(b);
    }
    await settle();
    return {
      state: store.getSnapshot(),
      calls: fr.calls.filter((c) => c.cmd !== "ack_events"),
    };
  }

  const gap = [...STORY.slice(0, 50), ...STORY.slice(52)];
  const deleted = [
    ...STORY.slice(0, 90),
    note("chat.deleted", { chatId: "c1" }),
    ...STORY.slice(90),
  ];
  const dropped = [
    ...STORY.slice(0, 90),
    conn("reconnecting"),
    UP,
    ...STORY.slice(90),
  ];

  test.each([
    ["the whole story", WITH_NOTES],
    ["a gap in the numbers", gap],
    ["the chat deleted half way", deleted],
    ["the connection lost and back", dropped],
  ])("%s", async (_, items) => {
    const one = await end([items], STORY.length);
    const each = await end(
      items.map((i) => [i]),
      STORY.length,
    );
    expect(each).toEqual(one);
    const from = seed;
    for (let i = 0; i < 5; i += 1) {
      expect(
        await end(cut(items, 20), STORY.length),
        `seed ${String(from)}`,
      ).toEqual(one);
    }
  });

  test("the story is long enough, and its gap makes the store ask again", async () => {
    const whole = await end([WITH_NOTES], STORY.length);
    expect(whole.state.views.c1?.rows.length).toBeGreaterThan(200);
    const asks = (r: typeof whole) =>
      r.calls.filter((c) => c.method === "chat.subscribe").length;
    expect(asks(await end([gap], STORY.length))).toBe(asks(whole) + 1);
  });
});

test("U4-107 a change made while the page is told", async () => {
  const { fr, store, told } = await alone();
  const open: (string | null)[] = [];
  store.subscribe(() => {
    open.push(store.getSnapshot().openChatId);
    if (open.length === 1) {
      store.openChat("c2");
    }
  });
  fr.push(numbered(users(0, 3)));
  expect(open[0]).toBe("c1");
  expect(open.at(-1)).toBe("c2");
  expect(told()).toBe(open.length);
  expect(open.length).toBeLessThan(6);
  expect(viewOf(store).rows).toHaveLength(3);
});

describe("U4-108 what a screen reader hears", () => {
  const region = (live: string): string =>
    must(document.querySelector(`[aria-live="${live}"]`)).textContent.trim();

  // An error is put in the state by hand: no message of the daemon's makes one come and go by itself.
  async function page(): Promise<[Setup, (text: string | null) => BatchItem]> {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "running")];
    });
    await openChat(s, "c1");
    const inner = s.store as unknown as {
      set: (patch: object) => void;
      onNotification: (method: string, params: unknown) => void;
    };
    const real = inner.onNotification.bind(s.store);
    inner.onNotification = (method, params) => {
      if (method === "test.error") {
        inner.set({ banner: params });
      } else {
        real(method, params);
      }
    };
    return [s, (text) => note("test.error", text)];
  }

  test("an error that comes and goes in one batch isn't spoken; one that stays is, once", async () => {
    const [s, error] = await page();
    await push(s, [error("It broke."), error(null)]);
    expect(region("assertive")).toBe("");
    await push(s, [error("First."), error(null), error("Second.")]);
    expect(region("assertive")).toBe("Second.");
    await push(s, [error("Second."), error("Second.")]);
    expect(
      must(document.querySelector('[aria-live="assertive"]')).textContent,
    ).toBe("Second.");
  });

  test("the same one by one speaks as it comes", async () => {
    const [s, error] = await page();
    await push(s, [error("It broke.")]);
    expect(region("assertive")).toBe("It broke.");
  });

  test("a permission that waits is said; one asked and answered at once isn't", async () => {
    const [s] = await page();
    await push(s, [
      ...numbered([CALL, ASK]),
      stateChanged("c1", "running", 2, true),
      stateChanged("c1", "running", 3, false),
    ]);
    expect(region("polite")).toBe("");
    await push(s, [
      stateChanged("c1", "running", 4),
      stateChanged("c1", "running", 5, true),
    ]);
    expect(region("polite").toLowerCase()).toContain(SAYS_WAITING);
    expect(region("assertive")).toBe("");
  });
});

const call = (id: string): ChatEvent => ({ ...CALL, callId: id }) as ChatEvent;
const result = (id: string, display = `did ${id}`): ChatEvent => ({
  type: "toolResult",
  callId: id,
  name: "run_shell",
  outcome: "ok",
  display,
});
const more = (view: ChatView, events: ChatEvent[]): ChatView =>
  events.reduce((v, e) => applyEvent(v, v.lastSeq + 1, e, 0), view);
const shown = (view: ChatView): unknown[] =>
  view.rows.map((r) => (r.kind === "tool" ? r.display : r.kind));

describe("U4-109 every row is found, at each side of the border", () => {
  test.each([0, 1, 63, 64, 65, 128, 129, 200])("%i rows", (count) => {
    const ids = Array.from({ length: count }, (_, i) => `r${String(i)}`);
    const view = more(emptyView("c1"), ids.map(call));
    expect(view.rows).toHaveLength(count);
    expect(new Set(view.rows.map((r) => r.id)).size).toBe(count);
    ids.forEach((id, i) => {
      const next = more(view, [result(id)]);
      expect(next.rows).toHaveLength(count);
      expect(shown(next).map((d) => d !== null)).toEqual(
        ids.map((_, at) => at === i),
      );
    });
    expect(more(view, [result("new")]).rows).toHaveLength(count + 1);
  });
});

test("U4-110 a row far back", () => {
  const start = more(emptyView("c1"), [
    { type: "messageStarted", messageId: "m9", role: "model" },
    { type: "textDelta", messageId: "m9", partIndex: 0, text: "Still " },
    call("far"),
    ...users(0, 100),
  ]);
  const next = more(start, [
    { type: "textDelta", messageId: "m9", partIndex: 0, text: "here." },
    result("far"),
  ]);
  expect(next.rows).toHaveLength(102);
  expect(next.rows[0]).toMatchObject({ kind: "text", text: "Still here." });
  expect(next.rows[1]).toMatchObject({ kind: "tool", display: "did far" });
  next.rows.slice(2).forEach((row, i) => {
    expect(row).toBe(start.rows[i + 2]);
  });
});

describe("U4-111 a task's end is found across the border", () => {
  test.each([1, 62, 63, 64, 65])("%i rows before it, 70 after", (before) => {
    const view = more(emptyView("c1"), [
      ...users(0, before),
      finishedG({ closedAs: "abandoned", commit: "9f3c2a1" }),
      ...users(1000, 70),
      {
        type: "taskBroughtBack",
        taskIds: ["t1"],
        branch: "main",
        paths: ["a.ts"],
      } as unknown as ChatEvent,
    ]);
    const ends = view.rows.filter((r) => r.kind === "taskEnd");
    expect(ends).toHaveLength(1);
    expect(view.rows[before]).toBe(ends[0]);
    expect(ends[0]).toMatchObject({ bringBack: { state: "brought" } });
  });

  test("a review far below its task reads that task's checks", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "idle")];
    });
    await openChat(s, "c1");
    const reviewed = (rows: number, failedRuns: number): BatchItem[] =>
      numbered([
        ...users(0, 60),
        finishedG({
          gate: {
            layers: [],
            failedRuns,
            changedByChecks: [],
            surface: null,
          },
        } as unknown as Parameters<typeof finishedG>[0]),
        ...Array.from({ length: rows }, (_, i) =>
          answer(`z${String(i)}`, "On."),
        ).flat(),
        {
          ...REVIEW,
          taskIds: ["t1"],
          tasks: [{ taskId: "t1", level: "approve" }],
          reasons: [{ row: "failedRuns", level: "approve" }],
        } as unknown as ChatEvent,
      ]);
    await push(s, reviewed(70, 7));
    act(() => {
      const box = must(document.querySelector(".rows"));
      box.scrollTop = 1e6;
      box.dispatchEvent(new Event("scroll"));
    });
    await settle();
    expect(document.querySelector(".review-card")?.textContent).toContain("7");
  });
});

test("U4-112 an earlier view stays as it was", () => {
  const ids = Array.from({ length: 200 }, (_, i) => `r${String(i)}`);
  const kept: [ChatView, ChatView, number][] = [];
  let view = emptyView("c1");
  ids.forEach((id, i) => {
    view = more(view, [call(id)]);
    if ([10, 64, 130].includes(i + 1)) {
      kept.push([view, structuredClone(view), i + 1]);
    }
  });
  view = more(
    view,
    ids.map((id) => result(id)),
  );
  expect(shown(view)).toEqual(ids.map((id) => `did ${id}`));
  for (const [then, copy, count] of kept) {
    expect(then).toEqual(copy);
    expect(more(then, [result(`r${String(count - 1)}`)]).rows).toHaveLength(
      count,
    );
    expect(more(then, [result("r0")]).rows).toHaveLength(count);
    expect(more(then, [result(`r${String(count)}`)]).rows).toHaveLength(
      count + 1,
    );
  }
});

const PATHS = ["one", "two", "three", "four", "five"].map(
  (n) => `C:\\work\\${n}`,
);
const NOW = Date.UTC(2026, 11, 24, 12);

// Five projects of two chats each: g0a and g0b in the first, and so on; g0a is open.
async function groups(
  o: (chatId: string) => Partial<ChatInfo> = () => ({}),
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = PATHS.flatMap((path, g) =>
      ["a", "b"].map((n, i) => {
        const id = `g${String(g)}${n}`;
        const at = new Date(NOW - (g * 2 + i + 1) * 60_000).toISOString();
        return {
          ...chatInfo(id, "idle", 1),
          projectId: `p${String(g)}`,
          projectPath: path,
          folder: path,
          lastActivityAt: at,
          ...o(id),
        };
      }),
    );
  });
  await openChat(s, "g0a");
  drawn.length = 0;
  return s;
}
const row = (id: string): HTMLElement =>
  must(document.querySelector<HTMLElement>(`[data-chat="${id}"]`));
const group = (g: number): HTMLElement =>
  must(document.querySelector<HTMLElement>(`[data-project="p${String(g)}"]`));
async function press(el: Element): Promise<void> {
  fireEvent.click(el);
  await settle();
}
const choose = (id: string) => press(must(row(id).querySelector(".chat-row")));
const redrawn = (): number[] => {
  const all = [...new Set(drawn)].map((p) => PATHS.indexOf(p)).sort();
  drawn.length = 0;
  return all;
};
const opened = (): string[] =>
  Array.from(
    document.querySelectorAll<HTMLElement>('.chat-row[aria-current="page"]'),
  ).map((el) => must(el.closest<HTMLElement>("[data-chat]")?.dataset.chat));

describe("U4-113 a click draws the two groups concerned", () => {
  test("in another group, then in the same one", async () => {
    await groups();
    await choose("g2a");
    expect(redrawn()).toEqual([0, 2]);
    await choose("g2b");
    expect(redrawn()).toEqual([2]);
  });

  test("a chat with its finished dot", async () => {
    const s = await groups();
    await push(s, [stateChanged("g2a", "running", 2)]);
    await push(s, [stateChanged("g2a", "idle", 3)]);
    expect(row("g2a").querySelector(".finished-dot")).not.toBeNull();
    drawn.length = 0;
    await choose("g2a");
    expect(row("g2a").querySelector(".finished-dot")).toBeNull();
    expect(redrawn()).toEqual([0, 2]);
  });

  test("news of one chat draws its own group", async () => {
    const s = await groups();
    await push(s, [stateChanged("g3b", "running", 2)]);
    expect(redrawn()).toEqual([3]);
    await push(s, [stateChanged("g3b", "idle", 3)]);
    expect(redrawn()).toEqual([3]);
  });
});

describe("U4-114 the open mark moves", () => {
  const holds = (): number[] =>
    PATHS.map((_, g) => g).filter((g) =>
      group(g).classList.contains("holds-open"),
    );

  test("by a click elsewhere, in the same group, and by Ctrl+J", async () => {
    const s = await groups();
    expect([opened(), holds()]).toEqual([["g0a"], [0]]);
    await choose("g2a");
    expect([opened(), holds()]).toEqual([["g2a"], [2]]);
    await choose("g2b");
    expect([opened(), holds()]).toEqual([["g2b"], [2]]);
    await push(s, [stateChanged("g4a", "running", 2, true)]);
    await ctrlJ();
    await settle();
    expect([opened(), holds()]).toEqual([["g4a"], [4]]);
  });

  test("a folded group says that it holds the open chat", async () => {
    await groups();
    await press(must(group(0).querySelector(".group-toggle")));
    expect(group(0).querySelector(".chat-row")).toBeNull();
    expect(holds()).toEqual([0]);
    await choose("g1a");
    expect(holds()).toEqual([1]);
  });
});

test("U4-115 one menu at a time", async () => {
  await groups();
  const button = (id: string) =>
    must(row(id).querySelector<HTMLElement>(".row-more"));
  await press(button("g1a"));
  expect(row("g1a").querySelector(".row-menu")).not.toBeNull();
  await press(button("g3b"));
  expect(document.querySelectorAll(".row-menu")).toHaveLength(1);
  expect(row("g3b").querySelector(".row-menu")).not.toBeNull();
  expect(button("g1a").getAttribute("aria-expanded")).toBe("false");
  expect(button("g3b").getAttribute("aria-expanded")).toBe("true");
  fireEvent.keyDown(must(document.activeElement), { key: "Escape" });
  await settle();
  expect(document.querySelector(".row-menu")).toBeNull();
  expect(document.activeElement).toBe(button("g3b"));
});

describe("U4-116 what must still show without a click", () => {
  const when = (id: string) =>
    must(row(id).querySelector(".chat-created")).textContent;

  describe("the clock", () => {
    beforeEach(() => {
      vi.useFakeTimers({ now: NOW });
    });
    afterEach(() => {
      vi.useRealTimers();
    });
    test("a minute passes in every group", async () => {
      await groups();
      const was = PATHS.map((_, g) => when(`g${String(g)}a`));
      expect(was).toEqual(["1m", "3m", "5m", "7m", "9m"]);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(60_000);
      });
      expect(PATHS.map((_, g) => when(`g${String(g)}a`))).toEqual([
        "2m",
        "4m",
        "6m",
        "8m",
        "10m",
      ]);
    });
  });

  test("a chat elsewhere finishes, or waits for the person", async () => {
    const s = await groups();
    await push(s, [stateChanged("g3a", "running", 2)]);
    expect(row("g3a").querySelector(".state.running")).not.toBeNull();
    await push(s, [stateChanged("g3a", "idle", 3)]);
    expect(row("g3a").querySelector(".finished-dot")).not.toBeNull();
    expect(row("g3a").querySelector(".state")).toBeNull();
    await push(s, [stateChanged("g4a", "running", 2, true)]);
    expect(row("g4a").querySelector(".state.waiting")).not.toBeNull();
  });

  test("the connection is lost, and is back", async () => {
    const s = await groups();
    const off = () =>
      PATHS.map(
        (_, g) =>
          must(group(g).querySelector<HTMLButtonElement>(".new-here")).disabled,
      );
    await push(s, [conn("reconnecting")]);
    expect(off()).toEqual([true, true, true, true, true]);
    await push(s, [UP]);
    expect(off()).toEqual([false, false, false, false, false]);
  });

  test("a chat elsewhere gets a name", async () => {
    const s = await groups();
    await push(s, [
      note("chat.stateChanged", {
        chatId: "g2b",
        state: "idle",
        lastSeq: 2,
        pendingAsk: false,
        title: "Fix the login",
      }),
    ]);
    expect(row("g2b").textContent).toContain("Fix the login");
  });

  test("two groups fold and open, each by itself", async () => {
    await groups();
    const fold = (g: number) =>
      press(must(group(g).querySelector(".group-toggle")));
    const rows = () =>
      PATHS.map((_, g) => group(g).querySelectorAll(".chat-row").length);
    await fold(1);
    await fold(3);
    expect(rows()).toEqual([2, 0, 2, 0, 2]);
    await fold(1);
    expect(rows()).toEqual([2, 2, 2, 0, 2]);
    await fold(3);
    expect(rows()).toEqual([2, 2, 2, 2, 2]);
  });

  test("a chat is added elsewhere, and one is deleted", async () => {
    const s = await groups();
    s.fr.chats = [
      ...s.fr.chats,
      {
        ...must(s.fr.chats[4]),
        chatId: "g2c",
        title: "A third",
        lastSeq: 5,
        lastActivityAt: new Date(NOW - 3_600_000).toISOString(),
      },
    ];
    await push(s, [stateChanged("g2c", "idle", 5)]);
    expect(group(2).querySelectorAll(".chat-row")).toHaveLength(3);
    await push(s, [note("chat.deleted", { chatId: "g3a" })]);
    expect(document.querySelector('[data-chat="g3a"]')).toBeNull();
    expect(group(3).querySelectorAll(".chat-row")).toHaveLength(1);
  });

  test("Settings and Memory of another project are marked", async () => {
    const s = await groups();
    // Neither page gets an answer here: only the sidebar's marks count.
    for (const method of ALLOWED_METHODS) {
      if (/^(memory|rules|projectConfig)\./.test(method)) {
        s.fr.on(method, () => new Promise(() => undefined));
      }
    }
    for (const what of [".group-settings", ".group-memory"]) {
      await press(must(group(3).querySelector(what)));
      expect(
        PATHS.map((_, g) =>
          must(group(g).querySelector(what)).getAttribute("aria-current"),
        ),
        what,
      ).toEqual([null, null, null, "page", null]);
      expect(opened()).toEqual([]);
      await choose("g0a");
    }
  });
});
