// @vitest-environment jsdom
// UI-1 MO3 to MO6: the composer's order, the mode menu's items and choices, Auto's notice, and Shift+Tab (ui1-app-fixes-tests.md U1-27, U1-28 to U1-33, U1-77); keys and closing are in ui1-menu.test.tsx, the layout in scripts/tests/ui-shots.mjs.
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatMode } from "../generated/ChatMode";
import {
  CONNECTED,
  V,
  a4Info,
  before,
  clear,
  click,
  ind,
  indText,
  key,
  modeItems,
  modes,
  must,
  notice,
  noticeButton,
  nothingSent,
  pickMode,
  sent,
  stab,
  useA4Env,
  win,
} from "./a4-fixtures";
import {
  type Setup,
  composer,
  conn,
  ev,
  push,
  settle,
  stateChanged,
} from "./harness";

useA4Env();

const PLAN =
  "Plan: reads and proposes a plan first. Refuses file edits, and asks before every command.";
const MO1 =
  "Ask: asks before it changes files or runs a command, unless a rule of yours allows it.";
const MO2 =
  "Accept edits: changes files in its own copy without asking. Still asks before commands.";
const MO3 =
  "Auto: a second model checks each action and asks you when it needs your answer.";
const MO4 = "The notice changed. Choose this to read it.";
const MO5 = "Click here and choose Auto to read and accept the new notice.";
const CHANGED: Partial<ChatInfo> = { autoDegraded: ["noticeChanged"] };

function one(
  mode: ChatMode,
  patch: Partial<ChatInfo> = {},
  availability: string | undefined = "on",
): Promise<Setup> {
  return win({
    chats: [a4Info("c1", { mode, autoNoticeVersion: V, ...patch })],
    availability,
  });
}

async function changed(s: Setup, seq: number, mode: ChatMode): Promise<void> {
  await push(s, [ev("c1", seq, { type: "modeChanged", mode })]);
}

function item(label: string): HTMLButtonElement {
  return must(modeItems().find((b) => b.textContent.startsWith(`${label}:`)));
}

function checkedItems(): string[] {
  return modeItems()
    .filter((b) => b.getAttribute("aria-checked") === "true")
    .map((b) => must(b.textContent.split(":")[0]));
}

function send(name: "Send" | "Stop"): HTMLButtonElement {
  return must(
    Array.from(
      document.querySelectorAll<HTMLButtonElement>(".composer button"),
    ).find((b) => b.textContent === name),
  );
}

describe("U1-27 inside the box (MO3)", () => {
  test("text, mode, then Send, or Stop in its place while running", async () => {
    const s = await one("ask");
    const order = (name: "Send" | "Stop") => {
      expect(before(composer(), ind())).toBe(true);
      expect(before(ind(), send(name))).toBe(true);
      const box = must(composer().closest(".composer-box"));
      expect(box.contains(ind()) && box.contains(send(name))).toBe(true);
    };
    order("Send");
    await push(s, [stateChanged("c1", "running", 0)]);
    order("Stop");
    expect(() => send("Send")).toThrow();
  });

  test("Shift+Tab changes the mode in the text box only; on the buttons the browser's own move is left alone", async () => {
    const s = await one("ask");
    await stab();
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
    await changed(s, 1, "acceptEdits");
    await push(s, [stateChanged("c1", "running", 1)]);
    for (const el of [send("Stop"), ind()]) {
      act(() => {
        el.focus();
      });
      expect(fireEvent.keyDown(el, { key: "Tab", shiftKey: true })).toBe(true);
      await settle();
    }
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
  });
});

describe("U1-28 the mode menu's items (MO4)", () => {
  test.each<[string | undefined, boolean]>([
    ["on", true],
    ["dev", true],
    ["off", false],
    [undefined, false],
    ["beta", false],
  ])("availability %s", async (availability, auto) => {
    for (const [mode, label] of [
      ["ask", "Ask"],
      ["acceptEdits", "Accept edits"],
    ] as const) {
      const s = await win({
        chats: [a4Info("c1", { mode, autoNoticeVersion: V })],
        availability,
      });
      await click(ind());
      nothingSent(s.fr);
      expect(modeItems().map((b) => b.textContent)).toEqual(
        auto ? [PLAN, MO1, MO2, MO3] : [PLAN, MO1, MO2],
      );
      expect(checkedItems()).toEqual([label]);
      expect(document.activeElement).toBe(item(label));
      clear();
    }
  });
});

describe("U1-29 choosing a mode (MO4)", () => {
  const press = async (how: string, el: HTMLButtonElement) => {
    if (how === "click") {
      await click(el);
      return;
    }
    act(() => {
      el.focus();
    });
    if (fireEvent.keyDown(el, { key: how }) && !el.disabled) {
      await click(el);
    }
  };

  test.each(["click", "Enter", " "])(
    "the other one by %j: one setMode; the label waits for modeChanged",
    async (how) => {
      for (const [from, to, label, shown] of [
        ["ask", "acceptEdits", "Accept edits", "Ask"],
        ["acceptEdits", "ask", "Ask", "Accept edits"],
      ] as const) {
        const s = await one(from);
        await click(ind());
        await press(how, item(label));
        expect(sent(s.fr, "chat.setMode")).toEqual([
          { chatId: "c1", mode: to },
        ]);
        expect(indText()).toBe(shown);
        await changed(s, 1, to);
        expect(indText()).toBe(label);
        clear();
      }
    },
  );

  test("the current one sends nothing and closes the menu", async () => {
    for (const [mode, label] of [
      ["ask", "Ask"],
      ["acceptEdits", "Accept edits"],
      ["auto", "Auto"],
    ] as const) {
      const s = await one(mode);
      await pickMode(label);
      expect(modeItems()).toEqual([]);
      expect(notice()).toBeNull();
      nothingSent(s.fr);
      clear();
    }
  });

  test("while a change is in flight every item is disabled", async () => {
    const s = await one("ask");
    const held = s.fr.hold("chat.setMode");
    await pickMode("Accept edits");
    await click(ind());
    const menu = must(document.querySelector('[role="menu"]'));
    expect(modeItems().every((b) => b.disabled)).toBe(true);
    expect(document.activeElement).toBe(menu);
    await click(item("Auto"));
    await key("Enter");
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
    held.resolve({});
    await settle();
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
  });

  test("the connection drops with the menu open: its items go off, and nothing is sent after a reconnect", async () => {
    const s = await one("ask");
    await click(ind());
    await push(s, [conn("reconnecting")]);
    expect(modeItems().map((b) => b.disabled)).toEqual([
      true,
      true,
      true,
      true,
    ]);
    await click(item("Accept edits"));
    await click(item("Auto"));
    await push(s, [CONNECTED]);
    nothingSent(s.fr);
    expect(notice()).toBeNull();
  });
});

describe("U1-30 the notice comes first (MO5, N4)", () => {
  describe.each(["ask", "acceptEdits"] as const)("from %s", (mode) => {
    const label = mode === "ask" ? "Ask" : "Accept edits";

    test("accepted: setMode auto only", async () => {
      const s = await one(mode);
      await pickMode("Auto");
      expect(notice()).toBeNull();
      expect(modes(s.fr)).toEqual(["auto"]);
      expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([]);
    });

    test.each([null, V - 1])(
      "accepted version %s: the notice opens and nothing is sent",
      async (autoNoticeVersion) => {
        const s = await one(mode, { autoNoticeVersion });
        await pickMode("Auto");
        expect(notice()).not.toBeNull();
        nothingSent(s.fr);
      },
    );

    test("Turn on Auto acknowledges, then sets Auto", async () => {
      const s = await one(mode, { autoNoticeVersion: null });
      const ack = s.fr.hold("autoNotice.acknowledge");
      await pickMode("Auto");
      await click(noticeButton("Turn on Auto"));
      expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([
        { projectId: "p1", version: V },
      ]);
      expect(modes(s.fr)).toEqual([]);
      ack.resolve({});
      await settle();
      expect(modes(s.fr)).toEqual(["auto"]);
    });

    test("a failed acknowledge sets no mode", async () => {
      const s = await one(mode, { autoNoticeVersion: null });
      const ack = s.fr.hold("autoNotice.acknowledge");
      await pickMode("Auto");
      await click(noticeButton("Turn on Auto"));
      ack.reject(new Error("no"));
      await settle();
      expect(modes(s.fr)).toEqual([]);
      expect(indText()).toBe(label);
    });

    test.each(["Not now", "Esc"])(
      "%s changes nothing, and Auto opens it again",
      async (how) => {
        const s = await one(mode, { autoNoticeVersion: null });
        for (let i = 0; i < 2; i += 1) {
          await pickMode("Auto");
          expect(notice()).not.toBeNull();
          if (how === "Esc") {
            await key("Escape");
          } else {
            await click(noticeButton("Not now"));
          }
          expect(notice()).toBeNull();
          nothingSent(s.fr);
          expect(indText()).toBe(label);
        }
      },
    );
  });
});

describe("U1-31 the menu and Shift+Tab's skip (MO5, MO6, A4 M4)", () => {
  test("the menu sets no skip", async () => {
    const s = await one("acceptEdits", { autoNoticeVersion: null });
    await pickMode("Auto");
    await click(noticeButton("Not now"));
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(s.fr);
  });

  test("the menu neither obeys a skip nor uses it up", async () => {
    const s = await one("acceptEdits", { autoNoticeVersion: null });
    await stab();
    await click(noticeButton("Not now"));
    await pickMode("Auto");
    expect(notice()).not.toBeNull();
    nothingSent(s.fr);
    await click(noticeButton("Not now"));
    await stab();
    expect(notice()).toBeNull();
    expect(modes(s.fr)).toEqual(["ask"]);
  });
});

describe("U1-32 a changed notice (MO5, MO6, A4 I2)", () => {
  test("the tooltip points at the menu, whose Auto opens the notice, which only acknowledges", async () => {
    const s = await one("auto", { ...CHANGED, autoNoticeVersion: V - 1 });
    expect(indText()).toBe("Auto (asks: notice changed)");
    expect(ind().title.endsWith(MO5)).toBe(true);
    expect(ind().title).not.toContain("Click here to read");
    await click(ind());
    expect(notice()).toBeNull();
    expect(checkedItems()).toEqual(["Auto"]);
    expect(item("Auto").textContent).toBe(`${MO3} ${MO4}`);
    await click(item("Auto"));
    expect(notice()).not.toBeNull();
    await click(noticeButton("Turn on Auto"));
    expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([
      { projectId: "p1", version: V },
    ]);
    expect(modes(s.fr)).toEqual([]);
  });

  test("with no cause, or another one, Auto carries no line and sends nothing", async () => {
    for (const causes of [[], ["elevated"]] as ChatInfo["autoDegraded"][]) {
      const s = await one("auto", { autoDegraded: causes });
      await click(ind());
      expect(item("Auto").textContent).toBe(MO3);
      await click(item("Auto"));
      expect(notice()).toBeNull();
      nothingSent(s.fr);
      clear();
    }
  });

  test("a chat in Ask shows no line for it", async () => {
    await one("ask", { autoNoticeVersion: V - 1, ...CHANGED });
    await click(ind());
    expect(document.body.textContent).not.toContain(MO4);
  });
});

describe("U1-77 a chat in Auto while Auto isn't offered (MO4, MO6)", () => {
  test.each<[string, Partial<ChatInfo>, string]>([
    ["no cause", {}, "Auto"],
    ["a changed notice", CHANGED, "Auto (asks: notice changed)"],
  ])("%s", async (_, patch, label) => {
    const s = await one("auto", patch, "off");
    expect(indText()).toBe(label);
    expect(ind().title).not.toContain("Click here");
    await click(ind());
    expect(modeItems().map((b) => b.textContent)).toEqual([PLAN, MO1, MO2]);
    expect(checkedItems()).toEqual([]);
    expect(document.activeElement).toBe(item("Plan"));
    expect(document.body.textContent).not.toContain(MO4);
    await click(item("Ask"));
    expect(modes(s.fr)).toEqual(["ask"]);
  });
});

describe("U1-33 Shift+Tab unchanged (MO6)", () => {
  test.each<[string, ChatMode[]]>([
    ["on", ["acceptEdits", "auto", "ask"]],
    ["off", ["acceptEdits", "ask", "acceptEdits"]],
  ])("availability %s", async (availability, order) => {
    const s = await one("ask", {}, availability);
    for (const [i, mode] of order.entries()) {
      await stab();
      expect(modes(s.fr)).toEqual(order.slice(0, i + 1));
      await changed(s, i + 1, mode);
    }
  });

  test("a repeat, a composition, one in flight and a disconnect send nothing", async () => {
    const s = await one("ask");
    await stab({ repeat: true });
    await stab({ isComposing: true });
    expect(modes(s.fr)).toEqual([]);
    const held = s.fr.hold("chat.setMode");
    await stab();
    await stab();
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
    held.resolve({});
    await settle();
    await push(s, [conn("reconnecting")]);
    await stab();
    await push(s, [CONNECTED]);
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
  });
});
