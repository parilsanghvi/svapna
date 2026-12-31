// @vitest-environment jsdom
// B2 K, FC: find in a chat (b2-finding-things-tests.md T-B2-02 for Ctrl+F and F3, T-B2-31 to 40); the bar's place, real scrolling and the marks' looks are in ui-checks.mjs's find states.
import { act, fireEvent, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { FoundResult } from "../generated/FoundResult";
import { escapedText } from "../model/escape";
import { countIn, placesOf } from "../model/finds";
import { must, paa, useA4Env } from "./a4-fixtures";
import {
  ROW,
  VIEW,
  chatOf,
  focusBox,
  out,
  press,
  typeIn,
  useLayout,
  win,
} from "./b2-fixtures";
import DATA from "./fixtures/b2-pairs.json";
import {
  Deferred,
  type Setup,
  caret,
  composer,
  conn,
  edit,
  ev,
  openChat,
  push,
  rpcError,
  settle,
  type,
} from "./harness";
import { answer, said } from "./ui2-fixtures";

useA4Env();

const marks = useLayout();

const bar = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".find-bar");
const field = (): HTMLInputElement => must(bar()?.querySelector("input"));
const count = (): string =>
  bar()?.querySelector(".find-count")?.textContent ?? "";
const button = (name: RegExp): HTMLButtonElement =>
  must(
    Array.from(bar()?.querySelectorAll("button") ?? []).find((b) =>
      name.test(b.getAttribute("aria-label") ?? ""),
    ),
  );
const rowsBox = (): HTMLElement =>
  must(document.querySelector<HTMLElement>(".rows"));
const slots = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".row-slot"));

// The current find: its words and the text of its row.
function now(): { words: string; row: string } | null {
  const range = marks.get("find-now")?.ranges[0];
  const row = range?.startContainer.parentElement?.closest(".row-slot");
  return range === undefined || row == null
    ? null
    : { words: range.toString(), row: row.textContent };
}
const ctrlF = (target?: Element): Promise<boolean> =>
  press("f", { ctrlKey: true }, target);
async function write(words: string): Promise<void> {
  act(() => {
    fireEvent.change(field(), { target: { value: words } });
  });
  await settle();
}
const shows = (words: string): Promise<void> =>
  waitFor(
    () => {
      expect(count()).toBe(words);
    },
    { timeout: 4000 },
  );
async function find(words: string, wanted: string): Promise<void> {
  if (bar() === null) {
    await ctrlF();
  }
  await write(words);
  await shows(wanted);
}
const at = (row: string): Promise<void> =>
  waitFor(
    () => {
      expect(now()?.row).toContain(row);
    },
    { timeout: 4000 },
  );
const pause = (ms: number): Promise<void> => {
  const end = performance.now() + ms;
  return waitFor(
    () => {
      expect(performance.now()).toBeGreaterThan(end);
    },
    { timeout: ms + 2000 },
  );
};

// A turn that calls tools, each with its result; without words of its own.
function tools(
  id: string,
  ...calls: [callId: string, command: string][]
): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: id, role: "model" },
    ...calls.map(([callId, command], i): ChatEvent => ({
      type: "toolCall",
      messageId: id,
      partIndex: i,
      callId,
      name: "run_shell",
      args: { command },
    })),
    { type: "messageEnded", messageId: id, finishReason: "STOP" },
    ...calls.map(([callId, command]): ChatEvent => ({
      type: "toolResult",
      callId,
      name: "run_shell",
      outcome: "ok",
      display: `Ran ${command}`,
    })),
  ];
}

interface Chat {
  s: Setup;
  // The `seq` of a tool's result.
  seqOf: (callId: string) => number;
}

async function chat(
  events: ChatEvent[],
  results: Record<string, string> = {},
  patch: Parameters<typeof chatOf>[2] = {},
): Promise<Chat> {
  const seqOf = (callId: string): number =>
    events.findIndex((e) => e.type === "toolResult" && e.callId === callId) + 1;
  const s = await win({
    chats: [chatOf("c1", 9, patch), chatOf("c2", 8)],
    events,
  });
  const texts = new Map(
    Object.entries(results).map(([callId, text]) => [seqOf(callId), text]),
  );
  s.fr.on("chat.toolResult", (p) => ({
    modelCopy: { output: texts.get(p.seq as number) ?? "" },
  }));
  s.fr.on("chat.find", (p) => ({
    hits: Array.from(texts, ([seq, text]): FoundResult => ({
      seq,
      count: countIn([escapedText(text)], p.query as string),
    })).filter((hit) => hit.count > 0),
    cut: false,
  }));
  return { s, seqOf };
}

// Ten turns whose questions hold "needle 1" to "needle 10".
const long = (): ChatEvent[] =>
  Array.from({ length: 10 }, (_, i) => [
    said(`u${String(i)}`, `needle ${String(i + 1)}`),
    ...answer(`m${String(i)}`, `Answer ${String(i + 1)}.`),
  ]).flat();

describe("T-B2-37 one list of examples, the window's half (FC2, SE2, PA4)", () => {
  test.each(DATA.pairs)("$name", ({ text, query, at: places }) => {
    const shown = escapedText(text);
    expect(placesOf(shown, query)).toEqual(places);
    expect(shown.split("\n").flatMap((l) => placesOf(l, query))).toHaveLength(
      places.length,
    );
  });

  test("300 random texts", () => {
    for (const { query, counts } of DATA.queries) {
      const found = DATA.texts.map(
        (text) => placesOf(escapedText(text), query).length,
      );
      const wanted = DATA.texts.map(
        (_, i) => (counts as Record<string, number>)[String(i)] ?? 0,
      );
      expect(found, query).toEqual(wanted);
    }
  });
});

test("T-B2-72 the hidden characters are those the daemon leaves file names out for (CB6)", () => {
  const found: number[][] = [];
  for (let code = 0; code <= 0x10ffff; code += 1) {
    if (code === 0xd800) {
      code = 0xe000;
    }
    const letter = String.fromCodePoint(code);
    if (escapedText(letter) === letter) {
      continue;
    }
    const last = found.at(-1);
    if (last?.[1] === code - 1) {
      last[1] = code;
    } else {
      found.push([code, code]);
    }
  }
  expect(found).toEqual(DATA.escaped);
});

describe("T-B2-02 where Ctrl+F and F3 work (K2, K3)", () => {
  test("while typing, and the unsent words stay", async () => {
    const { s } = await chat(long());
    focusBox();
    type(composer(), "half a thought");
    const from = out(s).length;
    expect(await press("F3")).toBe(false);
    expect(await press("F3", { shiftKey: true })).toBe(false);
    expect(bar()).toBeNull();
    expect(await ctrlF()).toBe(false);
    expect(document.activeElement).toBe(field());
    expect(composer().value).toBe("half a thought");
    expect(out(s)).toHaveLength(from);
  });

  test.each<[string, (s: Setup) => void]>([
    [
      "Settings",
      (s) => {
        s.store.openSettings("p-c1");
      },
    ],
    [
      "Memory",
      (s) => {
        s.store.openMemory({ kind: "user" });
      },
    ],
    [
      "the search page",
      (s) => {
        s.store.openSearch("");
      },
    ],
  ])("not on %s", async (_, go) => {
    const { s } = await chat(long());
    act(() => {
      go(s);
    });
    expect(await ctrlF()).toBe(false);
    expect(await press("F3")).toBe(false);
    expect(bar()).toBeNull();
    expect(s.store.getSnapshot().finding).toBeNull();
  });

  test("not over a dialog, and the palette opens over the bar", async () => {
    await chat(long());
    await press("F1");
    expect(await ctrlF()).toBe(false);
    expect(bar()).toBeNull();
    await press("Escape");
    await ctrlF();
    await press("k", { ctrlKey: true });
    expect(document.querySelector(".palette")).not.toBeNull();
    await press("Escape");
    expect(document.querySelector(".palette")).toBeNull();
    expect(bar()).not.toBeNull();
  });

  test("a waiting card isn't answered, by letters or by Enter", async () => {
    const { s } = await chat(paa(), {}, { state: "running", pendingAsk: true });
    await ctrlF();
    for (const key of ["y", "a", "n", "Enter"]) {
      await press(key);
    }
    expect(s.fr.requests("permission.answer")).toEqual([]);
  });
});

describe("T-B2-31 the bar opens and closes (FC1)", () => {
  function mark(from: Node, to: Node = from): void {
    const range = document.createRange();
    range.setStart(from, 0);
    range.setEnd(to, to.textContent?.length ?? 0);
    const selection = must(window.getSelection());
    selection.removeAllRanges();
    selection.addRange(range);
  }
  const words = (text: string): Text => {
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n !== null; n = walk.nextNode()) {
      if (n.textContent?.includes(text) === true) {
        return n as Text;
      }
    }
    throw new Error(`no text ${text}`);
  };

  test("its parts, Ctrl+F again, and Esc", async () => {
    const { s } = await chat(long(), {}, { state: "running" });
    focusBox();
    type(composer(), "hello");
    caret(composer(), 2);
    await find("needle", "10 of 10");
    button(/previous/i);
    button(/next/i);
    button(/close/i);
    focusBox();
    await ctrlF();
    expect(document.activeElement).toBe(field());
    expect([field().selectionStart, field().selectionEnd]).toEqual([0, 6]);
    await press("Escape");
    expect(bar()).toBeNull();
    expect(marks.size).toBe(0);
    expect(document.querySelectorAll(".find-boxes")).toHaveLength(0);
    expect(document.activeElement).toBe(composer());
    expect(composer().value).toBe("hello");
    expect(composer().selectionStart).toBe(2);
    expect(s.fr.requests("chat.cancel")).toEqual([]);
  });

  test("text marked in the chat is filled in: its first line, 200 characters at most", async () => {
    await chat([
      said("u1", "marked words"),
      ...answer(
        "m1",
        `\`\`\`\nfirst line\nsecond line\n\`\`\`\n\n${"x".repeat(300)}`,
      ),
    ]);
    for (const [text, wanted] of [
      ["marked words", "marked words"],
      ["first line", "first line"],
      ["xxx", "x".repeat(200)],
    ] as const) {
      mark(words(text));
      await ctrlF();
      expect(field().value).toBe(wanted);
      await press("Escape");
    }
  });

  test("text marked outside the chat isn't taken", async () => {
    await chat(long());
    mark(words("Title c2"));
    await ctrlF();
    expect(field().value).toBe("");
  });

  test("another chat or page closes it", async () => {
    const { s } = await chat(long());
    await ctrlF();
    await openChat(s, "c2");
    expect(bar()).toBeNull();
    await ctrlF();
    act(() => {
      s.store.openMemory({ kind: "user" });
    });
    await settle();
    await openChat(s, "c2");
    expect(bar()).toBeNull();
  });
});

describe("T-B2-32 the count (FC1, FC1a, FC3)", () => {
  const THREE = [
    said("u1", "word word"),
    ...tools("m1", ["k1", "a"], ["k2", "b"]),
    ...answer("m2", "word word word"),
  ];

  test("the window's own at once, the daemon's when they come, and the mark stays", async () => {
    const { s, seqOf } = await chat(THREE);
    const held = s.fr.hold("chat.find");
    await find("word", "5 of 5");
    const before = now();
    held.resolve({
      hits: [
        { seq: seqOf("k1"), count: 7 },
        { seq: seqOf("k2"), count: 5 },
      ],
      cut: false,
    });
    await shows("17 of 17");
    expect(now()).toEqual(before);
    expect(s.fr.requests("chat.find")).toEqual([
      { chatId: "c1", query: "word" },
    ]);
  });

  test.each<[string, (held: Deferred<unknown>, seq: number) => void, string]>([
    [
      "cut",
      (held, seq) => {
        held.resolve({ hits: [{ seq, count: 995 }], cut: true });
      },
      "1,000 of 1,000+",
    ],
    [
      "failed",
      (held) => {
        held.reject(rpcError(-32603));
      },
      "5 of 5+",
    ],
    [
      "nothing",
      (held) => {
        held.resolve({ hits: [], cut: false });
      },
      "5 of 5",
    ],
  ])("the answer: %s", async (_, end, wanted) => {
    const { s, seqOf } = await chat(THREE);
    const held = s.fr.hold("chat.find");
    await find("word", "5 of 5");
    end(held, seqOf("k1"));
    await shows(wanted);
  });

  test("nothing found, then found again", async () => {
    await chat(THREE);
    await find("wordy", "0 of 0");
    expect(now()).toBeNull();
    await find("word", "5 of 5");
    await write("");
    await waitFor(() => {
      expect(count()).toBe("");
    });
    expect(marks.get("find")?.ranges ?? []).toEqual([]);
    expect(now()).toBeNull();
  });

  test("asked 150 ms after the last letter, once", async () => {
    const { s } = await chat(THREE);
    await ctrlF();
    for (const text of ["w", "wo", "wor", "word"]) {
      await write(text);
      await pause(40);
    }
    expect(s.fr.requests("chat.find")).toEqual([]);
    await shows("5 of 5");
    expect(s.fr.requests("chat.find")).toHaveLength(1);
    expect(field().maxLength).toBe(200);
  });

  test("late answers to older words change nothing", async () => {
    const { s, seqOf } = await chat(THREE);
    const first = s.fr.hold("chat.find");
    await find("wor", "5 of 5");
    await write("word");
    await waitFor(() => {
      expect(s.fr.requests("chat.find")).toHaveLength(2);
    });
    first.reject(rpcError(-32602, "superseded"));
    await pause(50);
    expect(count()).toBe("5 of 5");
    expect(s.fr.requests("chat.find").map((p) => p.query)).toEqual([
      "wor",
      "word",
    ]);
    expect(seqOf("k1")).toBeGreaterThan(0);
  });

  test("the same words again while their first question is still replaced", async () => {
    const { s, seqOf } = await chat(THREE);
    s.fr.on("chat.find", () => ({
      hits: [{ seq: seqOf("k1"), count: 7 }],
      cut: false,
    }));
    const held = [0, 1, 2].map(() => s.fr.hold("chat.find"));
    await find("word", "5 of 5");
    await find("wor", "5 of 5");
    await waitFor(() => {
      expect(s.fr.requests("chat.find")).toHaveLength(2);
    });
    await write("word");
    await waitFor(() => {
      expect(s.fr.requests("chat.find")).toHaveLength(3);
    });
    held[0]?.reject(rpcError(-32602, "superseded"));
    held[1]?.reject(rpcError(-32602, "superseded"));
    await pause(20);
    held[2]?.resolve({ hits: [{ seq: seqOf("k1"), count: 7 }], cut: false });
    await shows("12 of 12");
  });

  test("not connected: the window's own with a plus, and all once it is back", async () => {
    const { s, seqOf } = await chat(THREE);
    s.fr.on("chat.find", () => {
      throw rpcError(-32603);
    });
    await push(s, [conn("reconnecting")]);
    await find("word", "5 of 5+");
    s.fr.on("chat.find", () => ({
      hits: [{ seq: seqOf("k1"), count: 7 }],
      cut: false,
    }));
    await push(s, [conn("connected", s.fr.status.connection.detail)]);
    await shows("12 of 12");
  });
});

describe("T-B2-33 everything that is searched (FC2)", () => {
  const PASTE = Array.from(
    { length: 14 },
    (_, i) => `pasted ${String(i)}`,
  ).join("\n");
  const events: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [
        { text: "alpha1 ", origin: "typed" },
        { text: `${PASTE}\nalpha2`, origin: "pasted" },
      ],
    },
    ...answer(
      "m1",
      "alp**ha3** and `alpha4`\n\n```js\nlet alpha5 = 1;\n```\n\n[alpha6](https://alpha7.example)\n\nalpha\n\n8nine",
    ),
    {
      type: "harnessNote",
      taskId: "t1",
      text: "[svapna harness note, not from the user] x",
      kind: "handoff",
    },
    ...tools("m2", ["k1", "echo alpha9"]),
  ];

  test.each([
    ["alpha1", 1],
    ["alpha2", 1],
    ["alpha3", 1],
    ["alpha4", 1],
    ["alpha5", 1],
    ["alpha6", 1],
    ["alpha7", 0],
    ["**", 0],
    ["alpha8", 0],
    ["Title c2", 0],
    ["unsent", 0],
  ])("%s: %d", async (words, n) => {
    await chat(events);
    focusBox();
    type(composer(), "unsent");
    await find(words, n === 0 ? "0 of 0" : `1 of 1`);
  });

  test("a command, in its line and in its detail, though the group is closed", async () => {
    await chat(events);
    await ctrlF();
    await write("alpha9");
    await waitFor(() => {
      expect(count()).toMatch(/^\d of [12]$/);
    });
  });

  test("a waiting card and a finished task's words", async () => {
    await chat(paa(), {}, { state: "running", pendingAsk: true });
    await ctrlF();
    await write("git push origin main");
    await waitFor(() => {
      expect(count()).toMatch(/^\d of [1-9]$/);
    });
  });
});

describe("T-B2-34 results already open aren't counted twice (FC3)", () => {
  test("closed, open and closed again: nine all the time", async () => {
    const { s, seqOf } = await chat(
      [said("u1", "go"), ...tools("m1", ["k1", "a"], ["k2", "b"], ["k3", "c"])],
      { k1: "zed zed", k2: "zed zed zed", k3: "zed zed zed zed" },
    );
    await act(() => s.store.fetchToolResult("c1", seqOf("k2")));
    await find("zed", "5 of 9");
    await act(() => s.store.fetchToolResult("c1", seqOf("k1")));
    await pause(50);
    expect(count()).toBe("5 of 9");
  });

  test("a loaded text that says otherwise than the daemon stands", async () => {
    const { s, seqOf } = await chat(
      [said("u1", "go"), ...tools("m1", ["k1", "a"])],
      { k1: "zed zed" },
    );
    s.fr.on("chat.find", () => ({
      hits: [{ seq: seqOf("k1"), count: 5 }],
      cut: false,
    }));
    await find("zed", "5 of 5");
    await act(() => s.store.fetchToolResult("c1", seqOf("k1")));
    await waitFor(() => {
      expect(count()).toMatch(/of 2$/);
    });
  });
});

describe("T-B2-35 going from find to find (FC4)", () => {
  test("starts at the last one above the end of the view, and goes round both ways", async () => {
    await chat(long());
    act(() => {
      rowsBox().scrollTop = 0;
    });
    await find("needle", "8 of 10");
    await at("needle 8");
    for (const [key, init, wanted] of [
      ["Enter", {}, 9],
      ["F3", {}, 10],
      ["F3", {}, 1],
      ["Enter", { shiftKey: true }, 10],
      ["F3", { shiftKey: true }, 9],
    ] as const) {
      await press(key, init);
      await shows(`${String(wanted)} of 10`);
      await at(`needle ${String(wanted)}`);
    }
    await act(async () => {
      button(/next/i).click();
      await Promise.resolve();
    });
    await shows("10 of 10");
    expect(document.activeElement).toBe(field());
  });

  test("a find is brought into the middle, and F3 works from the message box", async () => {
    await chat(Array.from({ length: 6 }, long).flat());
    focusBox();
    await find("needle 1", "12 of 12");
    focusBox();
    for (let i = 0; i < 5; i += 1) {
      await press("F3", { shiftKey: true });
    }
    await shows("7 of 12");
    await waitFor(() => {
      const range = must(marks.get("find-now")?.ranges[0]);
      const rect = must(Array.from(range.getClientRects())[0]);
      expect(Math.abs((rect.top + rect.bottom) / 2 - VIEW / 2)).toBeLessThan(
        ROW,
      );
    });
    expect(document.activeElement).toBe(composer());
  });

  test("one find: the next one is itself", async () => {
    await chat(long());
    await find("needle 10", "1 of 1");
    await press("Enter");
    await shows("1 of 1");
    await at("needle 10");
  });

  test("a result in a closed detail of a closed group: opened, loaded once, and the last press wins", async () => {
    const { s, seqOf } = await chat(
      [
        said("u1", "zed one"),
        ...tools("m1", ["k1", "a"], ["k2", "b"]),
        ...answer("m2", "zed two"),
      ],
      { k1: "first\nzed inside", k2: "nothing" },
    );
    const held = s.fr.hold("chat.toolResult");
    await find("zed", "3 of 3");
    await press("Enter", { shiftKey: true });
    await shows("2 of 3");
    await waitFor(() => {
      expect(s.fr.requests("chat.toolResult")).toEqual([
        { chatId: "c1", seq: seqOf("k1") },
      ]);
    });
    held.resolve({ modelCopy: { output: "first\nzed inside" } });
    await at("zed inside");
    await press("Enter");
    await at("zed two");
    await press("Enter");
    await press("Enter");
    await at("zed inside");
    expect(s.fr.requests("chat.toolResult")).toHaveLength(1);
    await press("Enter");
    await press("Enter");
    await at("zed one");
    await shows("1 of 3");
  });

  test("a result that can't be loaded is passed over", async () => {
    const { s } = await chat(
      [
        said("u1", "zed one"),
        ...tools("m1", ["k1", "a"]),
        ...answer("m2", "zed two"),
      ],
      { k1: "zed inside" },
    );
    s.fr.on("chat.toolResult", () => {
      throw rpcError(-32603);
    });
    await find("zed", "3 of 3");
    await press("Enter", { shiftKey: true });
    await at("zed one");
  });
});

describe("T-B2-36 details that find opened (FC4)", () => {
  const EVENTS = [
    said("u1", "zed one"),
    ...tools("m1", ["k1", "a"]),
    ...answer("m2", "between"),
    ...tools("m3", ["k2", "b"]),
    ...answer("m4", "zed two"),
  ];
  const RESULTS = { k1: "zed in first zed", k2: "zed in second" };
  const isOpen = (text: string): boolean =>
    Array.from(document.querySelectorAll("[data-tool-result]")).some((el) =>
      el.textContent.includes(text),
    );
  async function toSecond(): Promise<Chat> {
    const c = await chat(EVENTS, RESULTS);
    await find("zed", "5 of 5");
    await press("Enter", { shiftKey: true });
    await at("zed in second");
    return c;
  }

  test("it closes when find goes on, with its group", async () => {
    await toSecond();
    await press("Enter", { shiftKey: true });
    await at("zed in first");
    expect(isOpen("in second")).toBe(false);
    expect(
      document.querySelectorAll('.tool-group .fold[aria-expanded="true"]'),
    ).toHaveLength(1);
    await press("Enter", { shiftKey: true });
    await shows("2 of 5");
    expect(isOpen("in first")).toBe(true);
    await press("Enter");
    await press("Enter");
    await at("zed in second");
    expect(isOpen("in first")).toBe(false);
  });

  test("one the user clicked in stays", async () => {
    await toSecond();
    const detail = must(document.querySelector("[data-tool-result]"));
    act(() => {
      fireEvent.pointerDown(detail);
    });
    await press("Enter");
    await at("zed two");
    expect(isOpen("in second")).toBe(true);
  });

  test("one that was open before stays, and closing the bar leaves the current one", async () => {
    const { s } = await chat(EVENTS, RESULTS);
    const row = must(
      must(s.store.getSnapshot().views.c1).rows.find((r) => r.kind === "tool"),
    );
    for (const fold of document.querySelectorAll<HTMLElement>(
      ".tool-group .fold",
    )) {
      act(() => {
        fold.click();
      });
    }
    act(() => {
      s.store.toggleToolLine("c1", row.id);
    });
    await settle();
    await find("zed", "5 of 5");
    await press("Enter", { shiftKey: true });
    await at("zed in second");
    await press("Enter", { shiftKey: true });
    await at("zed in first");
    await press("Enter", { shiftKey: true });
    await press("Enter", { shiftKey: true });
    await at("zed one");
    expect(isOpen("in first")).toBe(true);
    await press("Enter", { shiftKey: true });
    await press("Enter", { shiftKey: true });
    await at("zed in second");
    await press("Escape");
    expect(isOpen("in second")).toBe(true);
  });
});

test("T-B2-38 at most 200 marks in one detail, the current one among them (FC4)", async () => {
  await chat([said("u1", "go"), ...tools("m1", ["k1", "a"])], {
    k1: "zed ".repeat(1200),
  });
  await find("zed", "1,200 of 1,200");
  await waitFor(() => {
    expect(now()?.words).toBe("zed");
  });
  const all = (): number =>
    (marks.get("find")?.ranges.length ?? 0) +
    (marks.get("find-now")?.ranges.length ?? 0);
  expect(all()).toBeLessThanOrEqual(200);
  const offset = (): number =>
    must(marks.get("find-now")?.ranges[0]).startOffset;
  expect(offset()).toBe(1199 * 4);
  await press("Enter");
  await shows("1 of 1,200");
  await waitFor(() => {
    expect(offset()).toBe(0);
  });
  expect(all()).toBeLessThanOrEqual(200);
}, 20_000);

describe("T-B2-39 how finds are marked (FC5)", () => {
  test("the rows are the same with and without find", async () => {
    await chat([
      said("u1", "zed <b>zed</b>"),
      ...answer("m1", "a **zed** b `zed`"),
    ]);
    const html = (): string[] => slots().map((el) => el.innerHTML);
    const before = html();
    await find("zed", "4 of 4");
    await waitFor(() => {
      expect(marks.get("find")?.ranges).toHaveLength(3);
    });
    expect(html()).toEqual(before);
    expect(must(marks.get("find-now")).priority).toBeGreaterThan(
      must(marks.get("find")).priority,
    );
    expect(document.querySelectorAll(".find-boxes > div")).toHaveLength(1);
    await press("Escape");
    expect(html()).toEqual(before);
    expect(marks.size).toBe(0);
  });

  test("a find that runs through bold and code is one", async () => {
    await chat([said("u1", "x"), ...answer("m1", "find th**is `one`** now")]);
    await find("this one now", "1 of 1");
    await waitFor(() => {
      expect(now()?.words).toBe("this one now");
    });
  });
});

describe("T-B2-40 while an answer is written (FC6)", () => {
  test("new finds are counted, the find and the view stay", async () => {
    const { s } = await chat(long(), {}, { state: "running" });
    await find("needle", "10 of 10");
    for (let i = 0; i < 7; i += 1) {
      await press("Enter", { shiftKey: true });
    }
    await shows("3 of 10");
    await at("needle 3");
    await pause(300);
    const was = rowsBox().scrollTop;
    const from = must(s.store.getSnapshot().views.c1).lastSeq;
    const tell = (n: number, event: ChatEvent): Promise<number> =>
      push(s, [ev("c1", from + n, event)]);
    await tell(1, { type: "messageStarted", messageId: "m99", role: "model" });
    await tell(2, {
      type: "textDelta",
      messageId: "m99",
      partIndex: 0,
      text: "a nee",
    });
    await pause(400);
    expect(count()).toBe("3 of 10");
    await tell(3, {
      type: "textDelta",
      messageId: "m99",
      partIndex: 0,
      text: "dle here",
    });
    await shows("3 of 11");
    expect(now()?.row).toContain("needle 3");
    expect(rowsBox().scrollTop).toBe(was);
  });

  test("a new result is asked for once at a time", async () => {
    const { s } = await chat(
      [said("u1", "go"), ...tools("m1", ["k1", "a"])],
      { k1: "zed" },
      { state: "running" },
    );
    await find("zed", "1 of 1");
    const asked = s.fr.requests("chat.find").length;
    const held = s.fr.hold("chat.find");
    const from = must(s.store.getSnapshot().views.c1).lastSeq;
    const more = tools("m2", ["k2", "b"], ["k3", "c"], ["k4", "d"]);
    for (const [i, event] of more.entries()) {
      await push(s, [ev("c1", from + 1 + i, event)]);
    }
    await pause(200);
    expect(s.fr.requests("chat.find")).toHaveLength(asked + 1);
    s.fr.on("chat.find", () => ({
      hits: [
        { seq: 4, count: 1 },
        { seq: from + more.length, count: 3 },
      ],
      cut: false,
    }));
    held.resolve({ hits: [{ seq: 4, count: 1 }], cut: false });
    await waitFor(() => {
      expect(count()).toMatch(/of [45]$/);
    });
  });
});

test.each([
  ["/", ".dream-commands"],
  ["@", ".file-list"],
])(
  "T-B2-31 Esc with the %s list open closes the list, not the find bar (FC1, AT1)",
  async (letter, list) => {
    const { s } = await chat(long());
    s.fr.on("chat.files", () => ({ files: ["src/app.ts"], cut: false }));
    await ctrlF();
    focusBox();
    type(composer(), letter);
    await settle();
    expect(document.querySelector(list)).not.toBeNull();
    await press("Escape");
    expect(document.querySelector(list)).toBeNull();
    expect(bar()).not.toBeNull();
  },
);

test("T-B2-80, 81 nothing of what is looked for is logged or kept, and nothing else is asked (R2, N1, N2)", async () => {
  const told: unknown[] = [];
  for (const way of ["log", "info", "warn", "error", "debug"] as const) {
    vi.spyOn(console, way).mockImplementation((...words: unknown[]) => {
      told.push(words);
    });
  }
  const { s } = await chat(long(), { k: "ZqResult" });
  s.fr.on("chat.files", () => ({ files: ["ZqFile.txt"], cut: false }));
  const from = out(s).length;
  const failing = (
    method: "chat.find" | "chat.search" | "chat.files",
  ): void => {
    s.fr.on(method, () => {
      throw rpcError(-32603);
    });
  };
  for (const isOff of [false, true]) {
    if (isOff) {
      (["chat.find", "chat.search", "chat.files"] as const).forEach(failing);
    }
    await ctrlF();
    await write("ZqFind");
    await shows(isOff ? "0 of 0+" : "0 of 0");
    await press("Escape");
    await press("k", { ctrlKey: true });
    await typeIn("ZqPalette");
    await press("Enter", { ctrlKey: true });
    await press("Escape");
    focusBox();
    type(composer(), "@Zq");
    await settle();
    edit(composer(), "", "deleteContentBackward", [0, 3]);
    await settle();
  }
  expect(JSON.stringify(told)).not.toContain("Zq");
  expect(JSON.stringify(Object.entries(localStorage))).not.toContain("Zq");
  const asked = out(s).slice(from);
  expect(new Set(asked.map((c) => c.method ?? c.cmd))).toEqual(
    new Set(["chat.find", "chat.search", "chat.files"]),
  );
});
