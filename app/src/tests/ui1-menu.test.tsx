// @vitest-environment jsdom
// UI-1 LY5: the one menu's keys, how it closes, and card keys while it is open (ui1-app-fixes-tests.md U1-07 to U1-09, U1-28).
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { Menu, type MenuItem } from "../ui/parts/Menu";
import {
  CONNECTED,
  FULL,
  a4Info,
  askedA,
  card,
  click,
  ind,
  key,
  modes,
  must,
  neutral,
  paHead,
  sent,
  useA4Env,
  win,
} from "./a4-fixtures";
import {
  type Setup,
  composer,
  conn,
  push,
  settle,
  stateChanged,
} from "./harness";

useA4Env();

const RENAME = "Rename F2";

const ASKED: ChatEvent = {
  type: "userMessage",
  messageId: "u1",
  spans: [{ text: "fix it", origin: "typed" }],
};

const [NEW_HERE, DELETE] = ["New chat in this folder", "Delete chat"];

function row(id: string): HTMLButtonElement {
  return must(
    document.querySelector<HTMLButtonElement>(`[data-chat="${id}"] .chat-row`),
  );
}

function more(id: string): HTMLButtonElement {
  return must(
    document.querySelector<HTMLButtonElement>(`[data-chat="${id}"] .row-more`),
  );
}

function menu(): HTMLElement | null {
  return document.querySelector<HTMLElement>('[role="menu"]');
}

function items(): HTMLButtonElement[] {
  return Array.from(
    must(menu()).querySelectorAll<HTMLButtonElement>('[role^="menuitem"]'),
  );
}

function focused(): string | null {
  return document.activeElement?.textContent ?? null;
}

type Way = "button" | "row" | "mode";

// The menu of chat `id`, opened the way a mouse does, and what must get focus back.
async function openMenu(id: string, way: Way = "button"): Promise<HTMLElement> {
  const from = way === "button" ? more(id) : way === "row" ? row(id) : ind();
  act(() => {
    from.focus();
  });
  if (way !== "row") {
    await click(from);
  } else {
    fireEvent.contextMenu(from);
    await settle();
  }
  expect(menu()).not.toBeNull();
  return from;
}

// A key as the browser delivers it: Enter and Space also press the focused button unless the page took the key.
async function press(k: string, init: KeyboardEventInit = {}): Promise<void> {
  const target = document.activeElement ?? document.body;
  const free = fireEvent.keyDown(target, { key: k, ...init });
  if (
    free &&
    (k === "Enter" || k === " ") &&
    target instanceof HTMLButtonElement &&
    !target.disabled
  ) {
    act(() => {
      target.click();
    });
  }
  fireEvent.keyUp(document.activeElement ?? document.body, { key: k, ...init });
  await settle();
}

// A mouse press as the browser delivers it: focus moves to what takes it, or to nothing.
async function mouse(el: HTMLElement): Promise<void> {
  if (fireEvent.mouseDown(el)) {
    act(() => {
      const taker = el.closest<HTMLElement>(
        "button:enabled, textarea, input, [tabindex]",
      );
      if (taker === null) {
        (document.activeElement as HTMLElement | null)?.blur();
      } else {
        taker.focus();
      }
    });
  }
  fireEvent.mouseUp(el);
  await click(el);
  await act(async () => {
    await new Promise((done) => setTimeout(done, 5));
  });
}

function twoChats(): Promise<Setup> {
  return win({ chats: [a4Info("c1"), a4Info("c2")], open: "c2" });
}

async function running(): Promise<Setup> {
  const s = await win({
    chats: [a4Info("c1"), a4Info("c2", { state: "running", openTask: true })],
    open: "c2",
  });
  await push(s, [stateChanged("c2", "running", 0)]);
  return s;
}

describe("U1-07 menu keys (LY5)", () => {
  test("it opens on the first item; Up, Down, Home and End move and stay at the ends", async () => {
    await twoChats();
    await openMenu("c1");
    expect(items().map((b) => b.textContent)).toEqual([
      RENAME,
      NEW_HERE,
      DELETE,
    ]);
    expect(focused()).toBe(RENAME);
    for (const [k, to] of [
      ["ArrowUp", RENAME],
      ["ArrowDown", NEW_HERE],
      ["ArrowDown", DELETE],
      ["ArrowDown", DELETE],
      ["ArrowUp", NEW_HERE],
      ["End", DELETE],
      ["Home", RENAME],
    ] as const) {
      await press(k);
      expect(focused(), k).toBe(to);
    }
  });

  test.each(["Enter", " "])(
    "%j on an item does it once and closes the menu",
    async (k) => {
      const s = await twoChats();
      await openMenu("c1");
      await press("ArrowDown");
      await press(k);
      expect(menu()).toBeNull();
      expect(sent(s.fr, "chat.create")).toHaveLength(1);
      await openMenu("c1");
      await press("End");
      await press(k);
      expect(menu()).toBeNull();
      expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1);
      expect(sent(s.fr, "chat.delete")).toEqual([]);
    },
  );

  test("with every item disabled, focus is on the menu itself, and keys do nothing", async () => {
    const s = await twoChats();
    await push(s, [conn("reconnecting")]);
    await openMenu("c1");
    expect(items().every((b) => b.disabled)).toBe(true);
    expect(document.activeElement).toBe(menu());
    const before = s.fr.calls.length;
    for (const k of ["Enter", " ", "ArrowDown", "ArrowUp", "Home", "End"]) {
      await press(k);
      expect(document.activeElement, k).toBe(menu());
    }
    expect(s.fr.calls).toHaveLength(before);
  });

  test("it opens on the checked item and moves past disabled ones", async () => {
    const chosen = vi.fn();
    const item = (id: string, o: Partial<MenuItem> = {}): MenuItem => ({
      id,
      label: id,
      onChoose: () => {
        chosen(id);
      },
      ...o,
    });
    const show = (list: MenuItem[]) => {
      cleanup();
      render(
        <Menu
          label="m"
          items={list}
          opener={() => null}
          onClose={() => undefined}
        />,
      );
    };
    show([
      item("a", { checked: false, disabled: true }),
      item("b", { checked: false }),
      item("c", { checked: false, disabled: true }),
      item("d", { checked: true }),
      item("e", { checked: false, disabled: true }),
    ]);
    expect(focused()).toBe("d");
    for (const [k, to] of [
      ["ArrowDown", "d"],
      ["ArrowUp", "b"],
      ["ArrowUp", "b"],
      ["End", "d"],
      ["Home", "b"],
      ["ArrowDown", "d"],
    ] as const) {
      await press(k);
      expect(focused(), k).toBe(to);
    }
    await press("Enter");
    expect(chosen.mock.calls).toEqual([["d"]]);
    show([
      item("a", { checked: true, disabled: true }),
      item("b", { checked: false }),
    ]);
    expect(focused()).toBe("b");
  });
});

describe("U1-28 the mode menu's keys (MO4, LY5)", () => {
  const all = ["Plan", "Ask", "Accept edits", "Auto"];
  const at = () => all.findIndex((m) => focused()?.startsWith(`${m}:`));

  test("it opens on the current mode; Up, Down, Home and End move and stay at the ends", async () => {
    await twoChats();
    await openMenu("c2", "mode");
    expect(items()).toHaveLength(4);
    expect(at()).toBe(2);
    for (const [k, to] of [
      ["ArrowDown", 3],
      ["ArrowDown", 3],
      ["ArrowUp", 2],
      ["Home", 0],
      ["ArrowUp", 0],
      ["End", 3],
    ] as const) {
      await press(k);
      expect(at(), k).toBe(to);
    }
  });

  test.each(["Enter", " "])("%j on an item chooses it once", async (k) => {
    const s = await twoChats();
    await openMenu("c2", "mode");
    await press("Home");
    await press(k);
    expect(menu()).toBeNull();
    expect(modes(s.fr)).toEqual(["plan"]);
  });

  test("while disconnected focus is on the menu itself, and keys send nothing, then or after a reconnect", async () => {
    const s = await twoChats();
    await push(s, [conn("reconnecting")]);
    await openMenu("c2", "mode");
    expect(items().every((b) => b.disabled)).toBe(true);
    expect(document.activeElement).toBe(menu());
    for (const k of ["Enter", " ", "ArrowDown", "Home"]) {
      await press(k);
      expect(document.activeElement, k).toBe(menu());
    }
    await push(s, [CONNECTED]);
    expect(modes(s.fr)).toEqual([]);
  });
});

describe("U1-08 closing a menu (LY5)", () => {
  test.each<Way>(["button", "mode"])(
    "opened from the %s with Discard's confirmation open: Esc closes the menu and goes no further",
    async (way) => {
      const s = await win({
        chats: [a4Info("c1"), a4Info("c2", { openTask: true })],
        open: "c2",
        events: [ASKED, { type: "taskState", taskId: "t1", state: "running" }],
      });
      await push(s, [stateChanged("c2", "idle", 2)]);
      await click(
        must(
          Array.from(document.querySelectorAll(".task-actions button")).find(
            (b) => b.textContent === "Discard",
          ),
        ),
      );
      expect(document.querySelector('[role="alertdialog"]')).not.toBeNull();
      const from = await openMenu("c2", way);
      await press("Escape");
      expect(menu()).toBeNull();
      expect(document.activeElement).toBe(from);
      expect(document.querySelector('[role="alertdialog"]')).not.toBeNull();
    },
  );

  test.each<Way>(["button", "row", "mode"])(
    "opened from the %s: Esc closes it, gives focus back and stops nothing; the next Esc stops the answer",
    async (way) => {
      const s = await running();
      const from = await openMenu("c2", way);
      await press("Escape");
      expect(menu()).toBeNull();
      expect(document.activeElement).toBe(from);
      expect(sent(s.fr, "chat.cancel")).toEqual([]);
      await press("Escape");
      expect(sent(s.fr, "chat.cancel")).toEqual([{ chatId: "c2" }]);
    },
  );

  test.each<[Way, boolean]>([
    ["button", false],
    ["button", true],
    ["row", false],
    ["row", true],
    ["mode", false],
    ["mode", true],
  ])(
    "opened from the %s: Tab (shift %s) closes it, gives focus back and changes no mode",
    async (way, shiftKey) => {
      const s = await running();
      const from = await openMenu("c2", way);
      await press("Tab", { shiftKey });
      expect(menu()).toBeNull();
      expect(document.activeElement).toBe(from);
      expect(modes(s.fr)).toEqual([]);
    },
  );

  test.each<Way>(["button", "row", "mode"])(
    "opened from the %s: a click on the composer moves focus there, one on plain text gives it back",
    async (way) => {
      const s = await running();
      await openMenu("c2", way);
      await mouse(composer());
      expect(menu()).toBeNull();
      expect(document.activeElement).toBe(composer());
      const from = await openMenu("c2", way);
      await mouse(must(document.querySelector("footer.statusbar .conn")));
      expect(menu()).toBeNull();
      expect(document.activeElement).toBe(from);
      expect(sent(s.fr, "chat.cancel")).toEqual([]);
    },
  );
});

describe("U1-09 card keys stand down while a menu is open (LY5, N1)", () => {
  test.each<Way>(["button", "mode"])(
    "Y, A, N and T answer nothing until it closes (%s)",
    async (way) => {
      const s = await win({
        chats: [
          a4Info("c1"),
          a4Info("c2", { state: "running", openTask: true, pendingAsk: true }),
        ],
        open: "c2",
        events: [...paHead(), askedA({ offers: FULL })],
      });
      const shown = must(card()).textContent;
      await openMenu(way === "mode" ? "c2" : "c1", way);
      for (const k of ["y", "a", "n", "t"]) {
        await key(k);
        expect(sent(s.fr, "permission.answer"), k).toEqual([]);
        expect(must(card()).textContent).toBe(shown);
      }
      await press("Escape");
      neutral();
      await key("y");
      expect(sent(s.fr, "permission.answer")).toEqual([
        { chatId: "c2", askId: "a1", answer: "allowOnce" },
      ]);
    },
  );
});
