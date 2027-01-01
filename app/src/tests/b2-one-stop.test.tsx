// @vitest-environment jsdom
// B2 TB: the sidebar and Memory's long lists as one Tab stop each (b2-finding-things-tests.md T-B2-24 to 28); real Tab presses are in ui-checks.mjs (T-B2-29).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import { CONNECTED, click, must, paa, useA4Env } from "./a4-fixtures";
import { active, button, chatOf, press, useScrolls, win } from "./b2-fixtures";
import {
  type Setup,
  composer,
  conn,
  note,
  push,
  settle,
  setup,
} from "./harness";
import { useM5Env } from "./m5-fixtures";
import { openB, toDeleted } from "./m5b-fixtures";

const LINE =
  "Up and Down move through the rows, Right and Left through a row's buttons.";

// Group A holds a1 and a2, group B b1, group C c1, in this order.
const chats = (): ChatInfo[] => [
  chatOf("a1", 9, { projectId: "pa", projectPath: "C:\\work\\alpha" }),
  chatOf("a2", 8, { projectId: "pa", projectPath: "C:\\work\\alpha" }),
  chatOf("b1", 7, { projectId: "pb", projectPath: "C:\\work\\beta" }),
  chatOf("c1", 6, { projectId: "pc", projectPath: "C:\\work\\gamma" }),
];
const row = (id: string): HTMLElement =>
  button(`[data-chat="${id}"] .chat-row`);
const more = (id: string): HTMLElement =>
  button(`[data-chat="${id}"] .row-more`);
const head = (id: string): HTMLElement =>
  button(`[data-project="${id}"] .group-toggle`);
const list = (): HTMLElement =>
  must(document.querySelector<HTMLElement>("nav.sidebar ul[aria-description]"));
const stops = (ul: Element): Element[] =>
  Array.from(ul.querySelectorAll<HTMLElement>("button, a[href], input")).filter(
    (el) => el.tabIndex >= 0 && !el.matches(":disabled"),
  );
const here = (): string => {
  const el = document.activeElement;
  const chat = el?.closest("[data-chat]")?.getAttribute("data-chat");
  const part = el?.className.replace(/ghost|open|\s/g, "") ?? "";
  return chat != null
    ? `${chat} ${part}`
    : `${el?.closest("[data-project]")?.getAttribute("data-project") ?? "?"} ${part}`;
};
function focus(el: HTMLElement): void {
  act(() => {
    el.focus();
  });
}
const gone = (...ids: string[]) =>
  ids.map((chatId) => note("chat.deleted", { chatId }));

describe("the sidebar", () => {
  useA4Env();
  useScrolls();

  describe("T-B2-24 one stop, and where it enters (TB1)", () => {
    test("a chat is open: its row, also after another row was used", async () => {
      await win({ chats: chats(), open: "b1" });
      expect(stops(list())).toEqual([row("b1")]);
      focus(row("b1"));
      await press("ArrowUp");
      expect(stops(list())).toEqual([document.activeElement]);
      focus(composer());
      await settle();
      expect(stops(list())).toEqual([row("b1")]);
    });

    test("none open: the first, then the row last used", async () => {
      const s = await setup((fr) => {
        fr.chats = chats();
      });
      act(() => {
        s.store.openMemory({ kind: "user" });
      });
      await settle();
      expect(stops(list())).toEqual([head("pa")]);
      focus(row("a2"));
      focus(button(".memory-open"));
      await settle();
      expect(stops(list())).toEqual([row("a2")]);
      await push(s, gone("a2"));
      expect(stops(list())).toEqual([head("pa")]);
    });

    test("the open chat's group is closed: the group", async () => {
      await win({ chats: chats(), open: "a2" });
      await click(head("pa"));
      focus(composer());
      await settle();
      expect(stops(list())).toEqual([head("pa")]);
    });

    test("with many chats there is still one", async () => {
      await win({
        chats: Array.from({ length: 120 }, (_, i) =>
          chatOf(`c${String(i)}`, 200 - i, { projectId: `p${String(i % 9)}` }),
        ),
        open: "c50",
      });
      expect(stops(list())).toEqual([row("c50")]);
    });
  });

  describe("T-B2-25 the arrow keys (TB2)", () => {
    test("Up and Down pass a closed group's chats, and stop at the ends", async () => {
      const s = await win({ chats: chats() });
      await click(head("pb"));
      focus(head("pa"));
      const seen: string[] = [];
      for (let i = 0; i < 6; i += 1) {
        expect(await press("ArrowDown")).toBe(false);
        seen.push(here());
      }
      expect(seen).toEqual([
        "a1 chat-row",
        "a2 chat-row",
        "pb group-toggle",
        "pc group-toggle",
        "c1 chat-row",
        "c1 chat-row",
      ]);
      await press("Home");
      expect(here()).toBe("pa group-toggle");
      await press("ArrowUp");
      expect(here()).toBe("pa group-toggle");
      await press("End");
      expect(here()).toBe("c1 chat-row");
      expect(s.store.getSnapshot().openChatId).toBe("a1");
    });

    test("Left and Right on a group", async () => {
      await win({ chats: chats() });
      focus(head("pa"));
      await press("ArrowLeft");
      expect(head("pa").getAttribute("aria-expanded")).toBe("false");
      expect(here()).toBe("pa group-toggle");
      await press("ArrowLeft");
      expect(head("pa").getAttribute("aria-expanded")).toBe("false");
      await press("ArrowRight");
      expect(head("pa").getAttribute("aria-expanded")).toBe("true");
      const seen: string[] = [];
      for (let i = 0; i < 4; i += 1) {
        await press("ArrowRight");
        seen.push(here());
      }
      expect(seen).toEqual([
        "pa group-memory",
        "pa group-settings",
        "pa new-here",
        "pa new-here",
      ]);
      for (let i = 0; i < 3; i += 1) {
        await press("ArrowLeft");
      }
      expect(here()).toBe("pa group-toggle");
      expect(head("pa").getAttribute("aria-expanded")).toBe("true");
    });

    test("Right and Left on a chat, and Down from its button", async () => {
      await win({ chats: chats() });
      focus(row("a1"));
      await press("ArrowRight");
      expect(document.activeElement).toBe(more("a1"));
      await press("ArrowRight");
      expect(document.activeElement).toBe(more("a1"));
      await press("ArrowLeft");
      expect(document.activeElement).toBe(row("a1"));
      await press("ArrowLeft");
      expect(document.activeElement).toBe(row("a1"));
      await press("ArrowRight");
      await press("ArrowDown");
      expect(document.activeElement).toBe(row("a2"));
    });

    test("Enter, Space and keys with Ctrl, Alt or Shift are the browser's", async () => {
      await win({ chats: chats() });
      focus(row("a1"));
      expect(await press("Enter")).toBe(true);
      expect(await press(" ")).toBe(true);
      for (const init of [
        { altKey: true },
        { ctrlKey: true },
        { shiftKey: true },
      ]) {
        expect(await press("ArrowDown", init)).toBe(true);
      }
      expect(document.activeElement).toBe(row("a1"));
    });

    test("a card's letter on a row still answers it", async () => {
      const s = await win({
        chats: [
          chatOf("a1", 9, { state: "running", pendingAsk: true }),
          chatOf("a2", 8),
        ],
        events: paa(),
      });
      focus(row("a2"));
      await press("n");
      expect(s.fr.requests("permission.answer")).toHaveLength(1);
    });
  });

  describe("T-B2-26 the row's menu by key (TB4)", () => {
    test.each<[string, (id: string) => HTMLElement]>([
      ["the row", row],
      ["its button", more],
    ])("from %s, and Esc goes back to the row", async (_, from) => {
      await win({ chats: chats() });
      focus(from("a2"));
      act(() => {
        expect(fireEvent.contextMenu(must(document.activeElement))).toBe(false);
      });
      await settle();
      const menu = must(
        document.querySelector('[data-chat="a2"] [role="menu"]'),
      );
      expect(document.activeElement).toBe(menu.querySelector("button:enabled"));
      await press("Escape");
      expect(document.querySelector('[role="menu"]')).toBeNull();
      expect(document.activeElement).toBe(row("a2"));
    });

    test("the menu's own arrow keys stay in it", async () => {
      await win({ chats: chats() });
      focus(row("a1"));
      act(() => {
        fireEvent.contextMenu(row("a1"));
      });
      await settle();
      await press("ArrowDown");
      await press("ArrowDown");
      expect(document.activeElement?.closest('[role="menu"]')).not.toBeNull();
    });
  });

  describe("T-B2-27 when the row with the focus goes (TB5)", () => {
    test.each<[string, (id: string) => HTMLElement]>([
      ["the row", row],
      ["its button", more],
    ])("deleted with the focus on %s: the next row", async (_, from) => {
      const s = await win({ chats: chats(), open: "c1" });
      focus(from("a1"));
      await push(s, gone("a1"));
      expect(document.activeElement).toBe(row("a2"));
      expect(stops(list())).toEqual([row("a2")]);
    });

    test("the last row: the one before", async () => {
      const s = await win({
        chats: chats().map((c) => ({ ...c, projectId: "pa" })),
        open: "a1",
      });
      focus(row("c1"));
      await push(s, gone("c1"));
      expect(document.activeElement).toBe(row("b1"));
    });

    test("the only row: New chat", async () => {
      const s = await win({ chats: [chatOf("a1", 9)] });
      focus(row("a1"));
      await push(s, gone("a1"));
      expect(document.activeElement).toBe(button(".new-chat"));
    });

    test("the whole group: the next one", async () => {
      const s = await win({ chats: chats(), open: "c1" });
      focus(row("b1"));
      await push(s, gone("b1"));
      expect(document.activeElement).toBe(head("pc"));
      focus(row("a1"));
      await push(s, gone("a1", "a2"));
      expect(document.activeElement).toBe(head("pc"));
    });

    test("the group is closed by a click: the group", async () => {
      await win({ chats: chats() });
      focus(row("a2"));
      await click(head("pa"));
      expect(document.activeElement).toBe(head("pa"));
    });

    test.each<[string, (id: string) => HTMLElement]>([
      ["the row", row],
      ["its button", more],
    ])(
      "the chat becomes active, or another does: %s keeps it",
      async (_, from) => {
        const s = await win({ chats: chats() });
        focus(from("c1"));
        await push(s, [active("c1", 50)]);
        expect(list().querySelector(".chat-row")).toBe(row("c1"));
        expect(document.activeElement).toBe(from("c1"));
        await push(s, [active("a2", 60)]);
        expect(document.activeElement).toBe(from("c1"));
      },
    );

    test("the list is read again after a lost connection", async () => {
      const s = await win({ chats: chats() });
      focus(row("b1"));
      await push(s, [conn("reconnecting")]);
      await push(s, [CONNECTED]);
      expect(document.activeElement).toBe(row("b1"));
    });

    test("the message box keeps the focus through all of it", async () => {
      const s = await win({ chats: chats(), open: "b1" });
      focus(row("a1"));
      focus(composer());
      await push(s, gone("a1"));
      await push(s, [active("c1", 50)]);
      await push(s, gone("a2"));
      expect(document.activeElement).toBe(composer());
    });
  });

  test("T-B2-28 what screen readers get (TB3)", async () => {
    await win({ chats: chats(), open: "a2" });
    const ul = list();
    expect(ul.tagName).toBe("UL");
    expect(ul.getAttribute("aria-description")).toBe(LINE);
    expect(ul.querySelectorAll("[aria-description]")).toHaveLength(0);
    expect(
      document.querySelectorAll(
        '.sidebar [role="tree"], .sidebar [role="grid"], .sidebar [role="treeitem"]',
      ),
    ).toHaveLength(0);
    expect(Array.from(ul.querySelectorAll('[aria-current="page"]'))).toEqual([
      row("a2"),
    ]);
    const labels = ["a1", "a2", "b1", "c1"].map((id) =>
      more(id).getAttribute("aria-label"),
    );
    expect(new Set(labels).size).toBe(4);
    expect(labels[0]).toContain("Title a1");
  });
});

describe("T-B2-24 a long list in Memory (TB1, TB2, TB3)", () => {
  useM5Env();

  async function walks(ul: HTMLElement): Promise<void> {
    expect(ul.getAttribute("aria-description")).toBe(LINE);
    const items = Array.from(ul.children);
    expect(items.length).toBeGreaterThan(1);
    const [first, second] = items.map((li) =>
      must(li.querySelector<HTMLElement>("button")),
    );
    expect(stops(ul)).toEqual([first]);
    focus(must(first));
    await press("ArrowDown");
    expect(document.activeElement).toBe(second);
    expect(stops(ul)).toEqual([second]);
    await press("Home");
    expect(document.activeElement).toBe(first);
  }

  test("the deleted memories", async () => {
    await openB();
    await toDeleted();
    await walks(must(document.querySelector<HTMLElement>(".memory-deleted")));
  });

  test("the projects without a chat", async () => {
    const s: Setup = await openB();
    act(() => {
      s.store.openMemory({ kind: "user" });
    });
    await settle();
    await walks(
      must(document.querySelector<HTMLElement>(".memory ul.memory-plain")),
    );
  });
});
