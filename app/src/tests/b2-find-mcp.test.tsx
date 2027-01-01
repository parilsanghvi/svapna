// @vitest-environment jsdom
// B2 CB10 to CB13: find in a chat that uses MCP tools (b2-finding-things-tests.md T-B2-83 to 95); the daemon's half is crates/daemon/tests/b2/e_mcp.rs, on the same examples.
import { act, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatToolResultResult } from "../generated/ChatToolResultResult";
import type { OutsideHow } from "../generated/OutsideHow";
import { must, useA4Env } from "./a4-fixtures";
import {
  chatOf,
  findCount as count,
  ctrlF,
  findField,
  findNow,
  findWords as find,
  named,
  pause,
  press,
  showsFinds as shows,
  tools,
  useLayout,
  win,
} from "./b2-fixtures";
import DATA from "./fixtures/b2-mcp-uses.json";
import { type Setup, rpcError, settle } from "./harness";
import { line, openLine, result, toolLines, used } from "./mcp5-chat-fixtures";
import {
  enter,
  openAdd,
  press as pressed,
  put,
  question,
  t,
} from "./mcp5-fixtures";
import { click, useO9Env } from "./o9-fixtures";
import { answer, said } from "./ui2-fixtures";

interface Use {
  name: string;
  how: string | null;
  isEmpty?: boolean;
  input?: Record<string, unknown>;
  fault?: string;
  serverText?: string;
  answer?: string;
  // What the agent got.
  given: string;
  finds: (string | number)[][];
}

const LOOKS: readonly (string | null)[] = ["lookup", "search", "read"];

// A use in the chat: its line, and what the daemon answers once it is opened.
function useOf(id: string, use: Use): [ChatEvent[], ChatToolResultResult] {
  const name = LOOKS.includes(use.how) ? "find_tool" : "call_tool";
  const shown =
    use.how === null
      ? null
      : line({ how: use.how as OutsideHow, isEmpty: use.isEmpty === true });
  const { input = null, fault = null, serverText = null } = use;
  return [
    [used(id, name), result(shown, id, name)],
    {
      modelCopy: { output: use.given },
      ...(use.how !== null && {
        outside: {
          input,
          fault,
          serverText,
          kept: use.how === "done" ? (use.answer ?? null) : null,
        },
      }),
    },
  ];
}

const shell = (
  id: string,
  text: string,
): [ChatEvent[], ChatToolResultResult] => [
  tools(`m-${id}`, [id, "a"]),
  { modelCopy: { output: text } },
];

interface Chat {
  s: Setup;
  seqOf: (callId: string) => number;
}

// A chat whose daemon knows these results and counts `hits` in them.
async function chat(
  events: ChatEvent[],
  results: Record<string, ChatToolResultResult>,
  hits: Record<string, number>,
): Promise<Chat> {
  const seqOf = (callId: string): number =>
    events.findIndex((e) => e.type === "toolResult" && e.callId === callId) + 1;
  const s = await win({ chats: [chatOf("c1", 9), chatOf("c2", 8)], events });
  const known = new Map(
    Object.entries(results).map(([id, one]) => [seqOf(id), one]),
  );
  s.fr.on("chat.toolResult", (p) => {
    const { outside, ...rest } = must(known.get(p.seq as number));
    if (outside == null) {
      return rest;
    }
    const others = { ...outside, kept: null };
    return { ...rest, outside: p.withKept === true ? outside : others };
  });
  s.fr.on("chat.find", () => ({
    hits: Object.entries(hits)
      .filter(([, n]) => n > 0)
      .map(([id, n]) => ({ seq: seqOf(id), count: n })),
    cut: false,
  }));
  return { s, seqOf };
}

const marks = useLayout();
const soon = (look: () => void): Promise<void> =>
  waitFor(look, { timeout: 4000 });
const rangesOf = (name: string): Range[] => marks.get(name)?.ranges ?? [];
const all = (): Range[] => [...rangesOf("find"), ...rangesOf("find-now")];

// The part of a result that the current find stands in.
const partNow = (): string | null | undefined =>
  rangesOf("find-now")[0]?.startContainer.parentElement?.closest(
    "[data-tool-result]",
  )?.textContent;
const inPart = (text: string): Promise<void> =>
  soon(() => {
    expect(partNow()).toContain(text);
  });
const isOpen = (text: string): boolean =>
  Array.from(document.querySelectorAll("[data-tool-result]")).some((el) =>
    el.textContent.includes(text),
  );
const back = (): Promise<boolean> => press("F3", { shiftKey: true });
const on = (): Promise<boolean> => press("F3");

describe("find in a chat with MCP tools", () => {
  useA4Env();

  describe.each([...DATA.uses, ...DATA.spelled] as Use[])(
    "T-B2-83 to 87 $name",
    (use) => {
      test.each(use.finds as [string, number][])(
        "%j: %d, closed and opened",
        async (query, n) => {
          const [events, known] = useOf("k1", use);
          const { s, seqOf } = await chat(
            [said("u1", "go"), ...events],
            { k1: known },
            { k1: n },
          );
          const wanted = n === 0 ? "0 of 0" : `${String(n)} of ${String(n)}`;
          const held = s.fr.hold("chat.toolResult");
          await find(query, wanted);
          if (n === 0) {
            await openLine();
          }
          await soon(() => {
            expect(s.fr.requests("chat.toolResult")).toEqual([
              { chatId: "c1", seq: seqOf("k1"), withKept: true },
            ]);
          });
          expect(count()).toBe(wanted);
          held.resolve(known);
          await settle();
          await soon(() => {
            expect(all()).toHaveLength(n);
            expect(document.body.textContent).not.toContain("Loading");
          });
          expect(count()).toBe(wanted);
          for (const range of all()) {
            expect(range.toString().toLowerCase()).toBe(query.toLowerCase());
            expect(
              range.startContainer.parentElement?.closest("[data-tool-result]"),
            ).not.toBeNull();
          }
        },
      );
    },
  );

  describe("T-B2-89 from an ordinary result into an MCP one and on", () => {
    const USE: Use = {
      name: "",
      how: "done",
      input: { text: "zed-input" },
      fault: "zed-fault",
      serverText: "zed-theirs",
      answer: "zed-answer",
      given: "",
      finds: [],
    };
    const PARTS = ["zed-fault", "zed-theirs", "zed-input", "zed-answer"];
    const start = (): Promise<Chat> => {
      const [[a, first], [b, mcp], [c, last]] = [
        shell("k1", "zed-first"),
        useOf("k2", USE),
        shell("k3", "zed-last"),
      ];
      return chat(
        [said("u1", "go"), ...a, ...b, ...c, ...answer("m9", "zed-end")],
        { k1: first, k2: mcp, k3: last },
        { k1: 1, k2: 4, k3: 1 },
      );
    };

    test("each find once, in the order it is drawn, back, on and round; what find opened closes", async () => {
      const { s, seqOf } = await start();
      await find("zed", "7 of 7");
      await back();
      await inPart("zed-last");
      for (const [i, part] of PARTS.toReversed().entries()) {
        await back();
        await shows(`${String(5 - i)} of 7`);
        await inPart(part);
        expect(isOpen("zed-last")).toBe(false);
      }
      await back();
      await shows("1 of 7");
      await inPart("zed-first");
      expect(isOpen("zed-answer")).toBe(false);
      for (const [i, part] of [...PARTS, "zed-last"].entries()) {
        await on();
        await shows(`${String(i + 2)} of 7`);
        await inPart(part);
      }
      expect(isOpen("zed-answer")).toBe(false);
      await on();
      await on();
      await shows("1 of 7");
      await inPart("zed-first");
      expect(s.fr.requests("chat.toolResult")).toEqual([
        { chatId: "c1", seq: seqOf("k3") },
        { chatId: "c1", seq: seqOf("k2"), withKept: true },
        { chatId: "c1", seq: seqOf("k1") },
      ]);
    });

    test("one that the user opened before stays open", async () => {
      await start();
      await openLine();
      await find("zed", "7 of 7");
      await back();
      await inPart("zed-last");
      await back();
      await inPart("zed-answer");
      await on();
      await inPart("zed-last");
      expect(isOpen("zed-answer")).toBe(true);
    });

    test("one that find opened and the user clicked in stays open", async () => {
      await start();
      await find("zed", "7 of 7");
      await back();
      await inPart("zed-last");
      await back();
      await inPart("zed-answer");
      act(() => {
        fireEvent.pointerDown(
          must(document.querySelector("[data-tool-result]")),
        );
      });
      await on();
      await inPart("zed-last");
      expect(isOpen("zed-answer")).toBe(true);
    });
  });

  describe("T-B2-90 long answers, both opened by the user (CB11)", () => {
    const long = (name: string): Use => ({
      name,
      how: "done",
      input: {},
      answer: `zed ${name} ${"x".repeat(25_000)} zed end-${name}`,
      given: "",
      finds: [],
    });
    const wholeIs = (...wanted: boolean[]): Promise<void> =>
      soon(() => {
        expect(
          ["end-one", "end-two"].map((end, i) =>
            must(toolLines()[i]).textContent.includes(end),
          ),
        ).toEqual(wanted);
      });
    beforeEach(async () => {
      const [[a, first], [b, second]] = [
        useOf("k1", long("one")),
        useOf("k2", long("two")),
      ];
      await chat(
        [said("u1", "go"), ...a, ...b, ...answer("m9", "zed tail")],
        { k1: first, k2: second },
        { k1: 2, k2: 2 },
      );
      await openLine(0);
      await openLine(1);
      await wholeIs(false, false);
    });

    test("only the one find stands in is whole, the number never changes, and closing leaves it", async () => {
      await ctrlF();
      await pause(200);
      await wholeIs(false, false);
      await find("zed", "5 of 5");
      await wholeIs(false, false);
      for (const [number, one, two] of [
        [4, false, true],
        [3, false, true],
        [2, true, false],
      ] as const) {
        await back();
        await shows(`${String(number)} of 5`);
        await wholeIs(one, two);
        await soon(() => {
          expect(rangesOf("find-now")[0]?.toString()).toBe("zed");
        });
      }
      const now = must(rangesOf("find-now")[0]);
      const before = document.createRange();
      before.setStart(
        must(now.startContainer.parentElement?.closest("pre")),
        0,
      );
      before.setEnd(now.startContainer, now.startOffset);
      expect(before.toString().length).toBeGreaterThan(20_000);
      await press("Escape");
      await pause(50);
      await wholeIs(true, false);
    });

    test("one the user made whole stays so; one only scrolled in is cut again, and open", async () => {
      await click(
        must(
          Array.from(must(toolLines()[0]).querySelectorAll("button")).find(
            (b) => b.textContent === t("card.showAll"),
          ),
        ),
      );
      await wholeIs(true, false);
      await find("zed", "5 of 5");
      await back();
      await wholeIs(true, true);
      act(() => {
        fireEvent.scroll(
          must(must(toolLines()[1]).querySelector("[data-tool-result]")),
        );
        fireEvent.pointerDown(
          must(must(toolLines()[1]).querySelector("[data-tool-result]")),
        );
      });
      await on();
      await shows("5 of 5");
      await wholeIs(true, false);
      expect(toolLines()[1]?.querySelector(".tool-detail")).not.toBeNull();
    });
  });

  test("T-B2-89 an opened MCP line is the last row on screen: find starts at its last find (FC4)", async () => {
    const [events, known] = useOf("k1", must((DATA.uses as Use[])[2]));
    await chat([said("u1", "okapi one"), ...events], { k1: known }, { k1: 2 });
    await openLine();
    await soon(() => {
      expect(isOpen("okapi, Okapi")).toBe(true);
    });
    await find("okapi", "3 of 3");
  });

  test("T-B2-94 a text that can't be loaded is passed over, and its finds leave the count once", async () => {
    const [events, known] = useOf("k1", must((DATA.uses as Use[])[2]));
    const { s } = await chat(
      [said("u1", "okapi one"), ...events, ...answer("m2", "okapi two")],
      { k1: known },
      { k1: 2 },
    );
    s.fr.on("chat.toolResult", () => {
      throw rpcError(-32603);
    });
    await find("okapi", "4 of 4");
    await back();
    await soon(() => {
      expect(findNow(marks)?.row).toContain("okapi one");
    });
    await shows("1 of 2");
    await on();
    await shows("2 of 2");
    expect(findNow(marks)?.row).toContain("okapi two");
  });

  describe("T-B2-93 Ctrl+O and coming back (CB12)", () => {
    const START = (): Use => must((DATA.uses as Use[])[3]);

    test("Ctrl+O closes the lines of MCP tools too", async () => {
      const [[a, first], [b, second]] = [
        useOf("k1", START()),
        useOf("k2", START()),
      ];
      await chat([said("u1", "go"), ...a, ...b], { k1: first, k2: second }, {});
      await openLine(0);
      await openLine(1);
      await soon(() => {
        expect(document.querySelectorAll("[data-tool-result]")).toHaveLength(2);
      });
      await press("o", { ctrlKey: true });
      expect(document.querySelectorAll(".tool-detail")).toHaveLength(0);
    });

    test.each([false, true])(
      "an opened one is open when it comes back, with the find bar: %s",
      async (isFinding) => {
        const [events, known] = useOf("k1", START());
        const turns = Array.from({ length: 60 }, (_, i) =>
          answer(`m${String(i)}`, `Answer ${String(i)}.`),
        ).flat();
        await chat(
          [said("u1", "go"), ...events, ...turns],
          { k1: known },
          { k1: 1 },
        );
        const scroll = async (to: number): Promise<void> => {
          act(() => {
            must(document.querySelector(".rows")).scrollTop = to;
          });
          await settle();
        };
        await scroll(0);
        await soon(() => {
          expect(toolLines()).toHaveLength(1);
        });
        await openLine();
        if (isFinding) {
          await find("okapi", "1 of 1");
          await pause(400);
        }
        await scroll(1_800);
        await soon(() => {
          expect(toolLines()).toHaveLength(0);
        });
        await scroll(0);
        await soon(() => {
          expect(isOpen("okapi")).toBe(true);
        });
        expect(count()).toBe(isFinding ? "1 of 1" : "");
      },
    );
  });

  test("T-B2-95 from the MCP servers page to a found chat, back to the search and back to that page (CB13)", async () => {
    const { s } = await chat([said("u1", "okapi one")], {}, {});
    s.fr.on("chat.search", () => ({
      chats: [
        {
          chatId: "c1",
          hits: [
            {
              seq: 1,
              line: "okapi one",
              ranges: [{ start: 0, end: 5 }],
              byUser: true,
            },
          ],
          more: false,
        },
      ],
      cut: false,
      unread: 0,
      stopped: false,
    }));
    act(() => {
      s.store.openServers("p-c1");
    });
    await settle();
    const before = s.store.getSnapshot().mainView;
    act(() => {
      s.store.openSearch("okapi");
    });
    await settle();
    await click(must(document.querySelector(".search-line")));
    expect(s.store.getSnapshot().mainView.kind).toBe("chat");
    expect(findField().value).toBe("okapi");
    await click(named("Back to the search"));
    await press("Escape");
    expect(s.store.getSnapshot().mainView).toEqual(before);
  });
});

describe("T-B2-95 a server form with something entered (CB13)", () => {
  useO9Env();
  beforeEach(() => {
    Element.prototype.scrollIntoView = () => undefined;
  });

  test("nothing is searched until the user leaves it, and Stay keeps it", async () => {
    const s = await openAdd("service");
    s.fr.on("chat.search", () => ({
      chats: [],
      cut: false,
      unread: 0,
      stopped: false,
    }));
    await enter("form.name", "n");
    const search = async (): Promise<void> => {
      await press("k", { ctrlKey: true }, document.body);
      const field = document.querySelector<HTMLInputElement>(".palette input");
      await put(must(field), "okapi");
      await press("Enter", { ctrlKey: true });
    };
    await search();
    expect(question()).not.toBeNull();
    expect(s.fr.requests("chat.search")).toEqual([]);
    await click(pressed(t("leave.stay")));
    await pause(200);
    expect(s.store.getSnapshot().mainView.kind).toBe("servers");
    expect(s.fr.requests("chat.search")).toEqual([]);
    await search();
    await click(pressed(t("leave.leave")));
    expect(s.store.getSnapshot().mainView.kind).toBe("search");
    expect(s.fr.requests("chat.search").map((p) => p.query)).toEqual(["okapi"]);
  });
});
