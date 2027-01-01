// @vitest-environment jsdom
// B2 SE: the search over all chats (b2-finding-things-tests.md T-B2-11, T-B2-20 for the page, T-B2-46 to 50); how the page looks is in ui-checks.mjs's search states.
import { act, fireEvent, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatSearchResult } from "../generated/ChatSearchResult";
import type { FoundChat } from "../generated/FoundChat";
import type { FoundLine } from "../generated/FoundLine";
import { placesOf } from "../model/finds";
import { SEARCH_COPY } from "../model/search";
import { click, must, useA4Env } from "./a4-fixtures";
import {
  VIEW,
  chatOf,
  field as paletteField,
  focusBox,
  named,
  openPalette,
  out,
  press,
  searchRow,
  sentSince,
  typeIn,
  useLayout,
  win,
} from "./b2-fixtures";
import {
  type Setup,
  composer,
  conn,
  ev,
  note,
  openChat,
  push,
  rpcError,
  settle,
  type,
} from "./harness";
import { HS, esc1 } from "./m5-fixtures";
import { answer, said } from "./ui2-fixtures";

useA4Env();
const marks = useLayout();

const page = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".search-page");
const box = (): HTMLInputElement => must(page()?.querySelector("input"));
const items = (): HTMLElement[] =>
  Array.from(must(page()).querySelectorAll<HTMLElement>(".search-found > li"));
const words = (el: Element): string =>
  el.textContent.replace(/\s+/g, " ").trim();
const head = (): string => words(must(page()?.querySelector(".search-top")));
const wrong = (): string =>
  page()?.querySelector('[role="alert"]')?.textContent ?? "";

function line(
  seq: number,
  text: string,
  query: string,
  byUser = false,
): FoundLine {
  return {
    seq,
    line: text,
    ranges: placesOf(text, query).map((start) => ({
      start,
      end: start + query.length,
    })),
    byUser,
  };
}
const found = (
  chatId: string,
  hits: FoundLine[] = [],
  more = false,
): FoundChat => ({ chatId, hits, more });
const result = (
  chats: FoundChat[],
  patch: Partial<ChatSearchResult> = {},
): ChatSearchResult => ({
  chats,
  cut: false,
  unread: 0,
  stopped: false,
  ...patch,
});
const many = (n: number): FoundChat[] =>
  Array.from({ length: n }, (_, i) =>
    found(`c${String(i + 1)}`, [line(1, "retry it", "retry")]),
  );

// `n` chats c1, c2, ... with c1 open, and the search answering with `answers`.
async function open(
  answers: ChatSearchResult | null = result(many(12)),
  chats?: ChatInfo[],
): Promise<Setup> {
  const n = Math.max(answers?.chats.length ?? 0, 2);
  const s = await win({
    chats:
      chats ??
      Array.from({ length: n }, (_, i) => chatOf(`c${String(i + 1)}`, 99 - i)),
  });
  s.fr.on("chat.search", () => answers ?? result([]));
  s.fr.on("chat.stopSearch", () => ({}));
  s.fr.on("chat.find", () => ({ hits: [], cut: false }));
  return s;
}
async function go(s: Setup, text = ""): Promise<void> {
  act(() => {
    s.store.openSearch(text);
  });
  await settle();
}
async function write(text: string): Promise<void> {
  act(() => {
    fireEvent.change(box(), { target: { value: text } });
  });
  await settle();
}
async function enter(): Promise<void> {
  act(() => {
    fireEvent.submit(must(box().form));
  });
  await settle();
}
const asked = (s: Setup): unknown[] =>
  s.fr.requests("chat.search").map((p) => p.query);

describe("T-B2-11 from the palette (PA4, PA5)", () => {
  test("two characters bring the last row, which Ctrl+Enter chooses from any row", async () => {
    const s = await open();
    await openPalette();
    await typeIn("r");
    expect(searchRow()).toBeNull();
    await typeIn("retry");
    expect(must(searchRow()).textContent).toContain(
      "Search all chats for \u201cretry\u201d",
    );
    await press("Enter", { ctrlKey: true });
    expect(page()).not.toBeNull();
    expect(box().value).toBe("retry");
    expect(asked(s)).toEqual(["retry"]);
  });

  test("Ctrl+Enter with one character does nothing", async () => {
    const s = await open();
    await openPalette();
    await typeIn("r");
    await press("Enter", { ctrlKey: true });
    expect(page()).toBeNull();
    expect(paletteField().value).toBe("r");
    expect(asked(s)).toEqual([]);
  });

  test("it is the marked row only when nothing else matches", async () => {
    const s = await open();
    await openPalette();
    await typeIn("title c2");
    expect(must(searchRow()).getAttribute("aria-selected")).toBe("false");
    await typeIn("nowhere at all");
    expect(must(searchRow()).getAttribute("aria-selected")).toBe("true");
    await press("Enter");
    expect(asked(s)).toEqual(["nowhere at all"]);
  });
});

describe("T-B2-20 /search (PA9)", () => {
  async function command(text: string): Promise<Setup> {
    const s = await open();
    focusBox();
    type(composer(), text);
    await press("Enter");
    return s;
  }

  test("with words: the page opens and searches, and nothing goes to the chat", async () => {
    const s = await command("/search retry   header ");
    expect(asked(s)).toEqual(["retry header"]);
    expect(box().value).toBe("retry header");
    expect(s.fr.requests("chat.send")).toEqual([]);
    await press("Escape");
    expect(composer().value).toBe("");
  });

  test("with none: a line says how, and the text stays", async () => {
    const s = await command("/search ");
    expect(page()).toBeNull();
    expect(document.body.textContent).toContain(
      "add the words to look for, as in /search retry header.",
    );
    expect(composer().value).toBe("/search ");
    expect([asked(s), s.fr.requests("chat.send")]).toEqual([[], []]);
  });

  test("text that only looks like it is a message", async () => {
    const s = await command("/searches retry");
    expect(asked(s)).toEqual([]);
    expect(s.fr.requests("chat.send")).toHaveLength(1);
  });
});

describe("T-B2-46 the page and its results (SE1, CB2, CB3)", () => {
  const LONG = `${"é😀 ".repeat(40)}retry${" z".repeat(20)}`.slice(0, 200);
  const chats = Array.from({ length: 12 }, (_, i) =>
    chatOf(
      `c${String(i + 1)}`,
      99 - i,
      i === 2 ? { title: HS, folder: `C:\\\u202ex` } : {},
    ),
  );
  const answers = result([
    found(
      "c1",
      [
        line(3, "Retry the RETRY", "retry", true),
        line(5, "no retry", "retry"),
        line(9, "retry", "retry"),
      ],
      true,
    ),
    found("c2"),
    found("c3", [line(1, `${HS} retry`, "retry")]),
    found("c4", [line(1, LONG, "retry")]),
    ...many(12).slice(4),
  ]);

  test("titles, folders, lines and marks", async () => {
    const s = await open(answers, chats);
    await go(s, "retry");
    expect(must(page()).querySelector("h1")?.textContent).toBe(
      "Search all chats",
    );
    expect(
      must(page()).querySelector('.search-top [role="status"]')?.textContent,
    ).toBe("12 chats");
    expect(items()).toHaveLength(12);
    expect(items().map((li) => li.querySelector("h2")?.textContent)).toEqual(
      chats.map((c) => (c.chatId === "c3" ? esc1(HS) : c.title)),
    );
    const first = must(items()[0]);
    expect(Array.from(first.querySelectorAll(".search-line"), words)).toEqual([
      "You: Retry the RETRY",
      "svapna: no retry",
      "svapna: retry",
    ]);
    expect(Array.from(first.querySelectorAll("mark"), words)).toEqual([
      "Retry",
      "RETRY",
      "retry",
      "retry",
    ]);
    expect(words(first)).toContain("c1-folder");
    expect(words(must(page())).split("More in this chat")).toHaveLength(2);
    expect(words(first)).toContain("More in this chat");
    expect(must(items()[1]).querySelectorAll(".search-line")).toHaveLength(0);
    expect(must(page()).textContent).toContain(SEARCH_COPY.tools);
  });

  test("strange characters are escaped, and marks stand after emoji where the words are", async () => {
    const s = await open(answers, chats);
    await go(s, "retry");
    const third = must(items()[2]);
    expect(third.textContent).toContain(esc1(HS));
    expect(third.textContent).not.toMatch(/[\u202e\u200b]/);
    expect(third.querySelectorAll("b, a, img")).toHaveLength(0);
    expect(
      Array.from(must(items()[3]).querySelectorAll("mark"), words),
    ).toEqual(LONG.includes("retry") ? ["retry"] : []);
  });

  test("one Tab stop, and the arrow keys go from line to line", async () => {
    const s = await open(answers, chats);
    await go(s, "retry");
    const buttons = Array.from(
      must(page()).querySelectorAll<HTMLElement>(".search-found button"),
    );
    expect(buttons.filter((b) => b.tabIndex === 0)).toEqual([buttons[0]]);
    act(() => {
      buttons[0]?.focus();
    });
    await press("ArrowDown");
    expect(document.activeElement).toBe(buttons[1]);
    await press("ArrowUp");
    expect(document.activeElement).toBe(buttons[0]);
  });
});

describe("T-B2-47 the counts in words (SE1, SE5)", () => {
  test.each<[string, ChatSearchResult, string[], string[]]>([
    ["one", result(many(1)), ["1 chat"], ["1 chats"]],
    [
      "none",
      result([]),
      ["No chat has all of these words in one message.", SEARCH_COPY.tools],
      ["0 chats", "Nothing matches"],
    ],
    ["cut", result(many(50), { cut: true }), ["More than 50 chats"], []],
    [
      "one unread",
      result(many(2), { unread: 1 }),
      ["2 chats", "1 chat couldn't be read."],
      [],
    ],
    [
      "three unread",
      result(many(2), { unread: 3 }),
      ["3 chats couldn't be read."],
      [],
    ],
    [
      "none, one unread",
      result([], { unread: 1 }),
      [
        "No chat has all of these words in one message.",
        "1 chat couldn't be read.",
      ],
      [],
    ],
    [
      "stopped",
      result(many(3), { stopped: true }),
      ["Stopped. 3 chats so far"],
      [],
    ],
    [
      "stopped with none",
      result([], { stopped: true }),
      ["Stopped. 0 chats so far"],
      ["No chat has"],
    ],
  ])("%s", async (_, answers, wanted, unwanted) => {
    const s = await open(answers);
    await go(s, "retry");
    for (const text of wanted) {
      expect(must(page()).textContent).toContain(text);
    }
    for (const text of unwanted) {
      expect(must(page()).textContent).not.toContain(text);
    }
  });

  test("an error keeps the words, and Enter tries again", async () => {
    const s = await open();
    s.fr.on("chat.search", () => {
      throw rpcError(-32603);
    });
    await go(s, "retry");
    expect(wrong()).not.toBe("");
    expect(box().value).toBe("retry");
    s.fr.on("chat.search", () => result(many(2)));
    await enter();
    expect(wrong()).toBe("");
    expect(head()).toContain("2 chats");
  });

  test("not connected: said in words, and Enter works once it is back", async () => {
    const s = await open();
    await push(s, [conn("reconnecting")]);
    await go(s, "retry");
    expect(wrong()).toBe("Not connected");
    expect(asked(s)).toEqual([]);
    await push(s, [conn("connected", s.fr.status.connection.detail)]);
    expect(asked(s)).toEqual([]);
    await enter();
    expect(asked(s)).toEqual(["retry"]);
    expect(head()).toContain("12 chats");
  });
});

describe("T-B2-48 when a search starts and stops (SE3, N1)", () => {
  const stops = (s: Setup): number => s.fr.requests("chat.stopSearch").length;

  test("a: typing alone sends nothing", async () => {
    const s = await open();
    await go(s);
    const from = out(s).length;
    expect(document.activeElement).toBe(box());
    await write("retry");
    await act(() => new Promise((done) => setTimeout(done, 1000)));
    expect(sentSince(s, from)).toEqual([]);
    expect(wrong()).toBe("");
  });

  test("b, c: other words while it runs, and the same words again", async () => {
    const s = await open();
    const first = s.fr.hold("chat.search");
    await go(s, "one");
    expect(head()).toContain("Searching\u2026");
    await write("two");
    await enter();
    expect(asked(s)).toEqual(["one", "two"]);
    expect(head()).toContain("12 chats");
    first.reject(rpcError(-32602, "superseded"));
    await settle();
    expect(wrong()).toBe("");
    expect(head()).toContain("12 chats");
    await enter();
    expect(asked(s)).toEqual(["one", "two", "two"]);
  });

  test("b: a late first answer changes nothing", async () => {
    const s = await open();
    const [first, second] = [
      s.fr.hold("chat.search"),
      s.fr.hold("chat.search"),
    ];
    await go(s, "one");
    await write("two");
    await enter();
    first.resolve(result(many(1)));
    await settle();
    expect(head()).toContain("Searching\u2026");
    second.resolve(result(many(2)));
    await settle();
    expect(head()).toContain("2 chats");
  });

  test.each<[string, () => Promise<unknown>]>([
    ["Esc", () => press("Escape")],
    ["Stop", () => click(named("Stop", must(page())))],
  ])("d: %s while it runs", async (_, stop) => {
    const s = await open();
    const held = s.fr.hold("chat.search");
    await go(s, "retry");
    await stop();
    expect(stops(s)).toBe(1);
    held.resolve(result(many(3), { stopped: true }));
    await settle();
    expect(head()).toContain("Stopped. 3 chats so far");
    expect(items()).toHaveLength(3);
    await press("Escape");
    expect(page()).toBeNull();
    expect(stops(s)).toBe(1);
  });

  test.each(["c1", "Settings", "Memory", "MCP servers"])(
    "e: Esc and Back lead to the page before: %s",
    async (before) => {
      const s = await open();
      act(() => {
        if (before === "Settings") {
          s.store.openSettings("p-c1");
        } else if (before === "Memory") {
          s.store.openMemory({ kind: "user" });
        } else if (before === "MCP servers") {
          s.store.openServers("p-c1");
        }
      });
      await settle();
      const was = s.store.getSnapshot().mainView;
      for (const leave of [
        () => press("Escape"),
        () => click(must(must(page()).querySelector(".back"))),
      ]) {
        await go(s, "retry");
        await leave();
        expect(s.store.getSnapshot().mainView).toEqual(was);
      }
      expect(stops(s)).toBe(0);
    },
  );

  test.each<[string, (s: Setup) => Promise<unknown>]>([
    ["another chat", (s) => openChat(s, "c2")],
    [
      "Memory",
      async (s) => {
        act(() => {
          s.store.openMemory({ kind: "user" });
        });
        await settle();
      },
    ],
    ["Back", () => click(must(must(page()).querySelector(".back")))],
  ])("f: leaving while it runs stops it once: %s", async (_, leave) => {
    const s = await open();
    const held = s.fr.hold("chat.search");
    await go(s, "retry");
    await leave(s);
    expect(page()).toBeNull();
    expect(stops(s)).toBe(1);
    held.resolve(result(many(3), { stopped: true }));
    await settle();
    expect(page()).toBeNull();
  });

  test("g: the connection drops while it runs", async () => {
    const s = await open();
    const held = s.fr.hold("chat.search");
    await go(s, "retry");
    await push(s, [conn("reconnecting")]);
    held.reject(rpcError(-32603));
    await settle();
    expect(wrong()).not.toBe("");
    expect(head()).not.toContain("Searching");
    await push(s, [conn("connected", s.fr.status.connection.detail)]);
    expect(asked(s)).toEqual(["retry"]);
  });

  test.each([
    ["   ", "Type the words to look for."],
    ["a b c d e f g h i j k", "Use at most 10 words."],
    ["x".repeat(201), "Use at most 200 characters."],
  ])("h: %s", async (text, says) => {
    const s = await open();
    await go(s);
    await write(text);
    await enter();
    expect(wrong()).toBe(says);
    expect(asked(s)).toEqual([]);
    expect(box().value).toBe(text);
  });
});

describe("T-B2-49 from a line to the chat and back (SE6, CB4)", () => {
  const EVENTS = Array.from({ length: 40 }, (_, i) => [
    said(`u${String(i)}`, `retry ${String(i)}`),
    ...answer(`m${String(i)}`, `Answer ${String(i)}.`),
  ]).flat();
  const SEQ =
    EVENTS.findIndex((e) => e.type === "userMessage" && e.messageId === "u4") +
    1;

  async function start(
    before: (s: Setup) => void = (s) => {
      s.store.openChat("c2");
    },
  ): Promise<Setup> {
    const s = await win({
      chats: [chatOf("c1", 9), chatOf("c2", 8)],
      events: EVENTS,
    });
    s.fr.on("chat.search", () =>
      result([found("c2"), found("c1", [line(SEQ, "retry 4", "retry", true)])]),
    );
    s.fr.on("chat.find", () => ({ hits: [], cut: false }));
    act(() => {
      before(s);
    });
    await settle();
    await go(s, "RETRY 4");
    return s;
  }
  const chosen = (): HTMLButtonElement =>
    must(must(page()).querySelector<HTMLButtonElement>(".search-line"));
  const nowRow = (): Element | null | undefined =>
    marks
      .get("find-now")
      ?.ranges[0]?.startContainer.parentElement?.closest(".row-slot");

  test.each(["c1", "c2"])(
    "the chat opens at that message with the word in the find bar, from %s",
    async (open) => {
      const s = await start((x) => {
        x.store.openChat(open);
      });
      must(page()).scrollTop = 120;
      await click(chosen());
      expect(s.store.getSnapshot().openChatId).toBe("c1");
      const bar = must(document.querySelector<HTMLElement>(".find-bar"));
      expect(must(bar.querySelector("input")).value).toBe("retry");
      expect(document.activeElement).toBe(bar.querySelector("input"));
      await waitFor(() => {
        expect(nowRow()?.textContent).toContain("retry 4");
        expect(bar.textContent).toContain("5 of 40");
      });
      const top = must(nowRow()).getBoundingClientRect().top;
      expect(top).toBeGreaterThanOrEqual(0);
      expect(top).toBeLessThan(VIEW);
      await press("F3");
      await waitFor(() => {
        expect(nowRow()?.textContent).toContain("retry 5");
      });
      await press("Escape");
      expect(document.querySelector(".find-bar")).toBeNull();

      const n = asked(s).length;
      await click(named("Back to the search"));
      expect(asked(s)).toHaveLength(n);
      expect(box().value).toBe("RETRY 4");
      expect(must(page()).scrollTop).toBe(120);
      expect(document.activeElement).toBe(chosen());
      await press("Escape");
      expect(page()).toBeNull();
    },
  );

  test("with Enter, from Settings, and the unsent words stay", async () => {
    const s = await start((x) => {
      x.store.openSettings("p-c1");
    });
    act(() => {
      chosen().focus();
    });
    await click(must(document.activeElement));
    type(composer(), "half a thought");
    await click(named("Back to the search"));
    await click(chosen());
    expect(composer().value).toBe("half a thought");
    await click(named("Back to the search"));
    await press("Escape");
    expect(s.store.getSnapshot().mainView.kind).toBe("settings");
  });

  test("a title opens the chat without the bar, and another chat ends the way back", async () => {
    const s = await start();
    await click(must(items()[1]?.querySelector("h2 button")));
    expect(s.store.getSnapshot().openChatId).toBe("c1");
    expect(document.querySelector(".find-bar")).toBeNull();
    named("Back to the search");
    await openChat(s, "c2");
    await openChat(s, "c1");
    expect(document.body.textContent).not.toContain("Back to the search");
  });
});

describe("T-B2-50 results that went out of date (SE6)", () => {
  test("a deleted chat's line says so, and the others work", async () => {
    const s = await open(result(many(3)));
    await go(s, "retry");
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    expect(words(must(items()[0]))).toBe("This chat was deleted");
    expect(must(items()[0]).querySelectorAll("button")).toHaveLength(0);
    await click(must(items()[1]?.querySelector(".search-line")));
    expect(s.store.getSnapshot().openChatId).toBe("c2");
  });

  test("new messages since: still the right one", async () => {
    const s = await win({
      chats: [chatOf("c1", 9), chatOf("c2", 8)],
      events: [said("u1", "retry old"), ...answer("m1", "ok")],
    });
    s.fr.on("chat.find", () => ({ hits: [], cut: false }));
    s.fr.on("chat.search", () =>
      result([found("c1", [line(1, "retry old", "retry", true)])]),
    );
    await go(s, "retry");
    await push(
      s,
      Array.from({ length: 100 }, (_, i) =>
        ev("c1", 6 + i, said(`n${String(i)}`, `retry new ${String(i)}`)),
      ),
    );
    await click(must(must(page()).querySelector(".search-line")));
    await waitFor(() => {
      expect(
        marks
          .get("find-now")
          ?.ranges[0]?.startContainer.parentElement?.closest(".row-slot")
          ?.textContent,
      ).toContain("retry old");
    });
  });
});

test("T-B2-81 a search asks for nothing but itself (N1, N2)", async () => {
  const s = await open();
  const from = out(s).length;
  await go(s, "retry");
  await press("Escape");
  expect(new Set(sentSince(s, from))).toEqual(new Set(["chat.search"]));
});
