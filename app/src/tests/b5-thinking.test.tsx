// @vitest-environment jsdom
// The chat's thinking level: its list, the button, /thinking and the palette (b5-long-chats-tests.md T-B5-06 to 08), written by the test agent.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { names, openPalette, useScrolls } from "./b2-fixtures";
import { c } from "./claude5-copy";
import {
  HELIUM,
  OPUS,
  type Opts,
  SONNET,
  START,
  type Win,
  be,
  click,
  drop,
  expectBox,
  failure,
  fillBox,
  focused,
  groupOf,
  infoOf,
  key,
  line,
  linesOf,
  menu,
  modelButton,
  modelShown,
  must,
  notesOf,
  openMenu,
  reconnect,
  table,
  tell,
  win,
} from "./claude5-fixtures";
import DATA from "./fixtures/thinking-levels.json";
import {
  composer,
  openChat,
  paste,
  push,
  rpcError,
  settle,
  shownText,
  type,
  useComponentEnv,
} from "./harness";

useComponentEnv();
useScrolls();

const CHAT = c("menu.chat");
const UNLISTED = "gemini-9-unlisted";
const NOTE =
  "Higher thinks longer and costs more. After a change, the next answer costs more too, because the model reads the whole chat anew.";
const NEXT = "The next step thinks at the new level.";
const SET = "chat.setThinkingLevel";

const picked = (level: string | null): ChatEvent => ({
  type: "thinkingLevelChanged",
  level,
});

// A daemon that knows the levels, stores a pick at once and tells it.
async function wide(level: string | null = null, o: Opts = {}): Promise<Win> {
  const s = await win({
    ...o,
    info: { ...(level !== null && { thinkingPick: level }), ...o.info },
    configure: (fr) => {
      fr.thinking = DATA.real;
    },
  });
  s.fr.on(SET, (p) => {
    const chatId = p.chatId as string;
    const model = s.dae.modelOf(chatId);
    const usual = DATA.real.find((one) => one.model === model)?.defaultLevel;
    const now = p.level === usual ? null : (p.level as string);
    s.dae.patch(chatId, { thinkingPick: now });
    s.fr.push(s.dae.events(chatId, [picked(now)]));
    return {};
  });
  return s;
}

async function openList(): Promise<void> {
  await openMenu();
  await click(line("Thinking").el);
}

const ticked = (): string[] =>
  linesOf()
    .filter((l) => l.isOn === true)
    .map((l) => l.name);

describe("T-B5-06 the list in the menu (TL4)", () => {
  test.each<[string, string | null, string]>([
    [HELIUM, null, "high"],
    [HELIUM, "low", "low"],
    [OPUS, "max", "max"],
    [OPUS, "xhigh", "extra high"],
  ])("%s with %s: the line says %s", async (model, level, hint) => {
    await wide(level, { model });
    await openMenu();
    const last = table(groupOf(CHAT)).at(-1);
    expect(last).toEqual(["Thinking", hint]);
  });

  test("the levels in the model's order, one ticked, one marked default, and the text under them", async () => {
    await wide("low");
    await openList();
    expect(table()).toEqual([
      ["minimal", null, false],
      ["low", null, true],
      ["medium", null, false],
      ["high", "default", false],
      ["extra high", null, false],
    ]);
    expect(notesOf()).toEqual([NOTE]);
  });

  test("while a task runs, the list says when a pick counts", async () => {
    const s = await wide("max", { model: OPUS, events: START });
    await be(s, "running");
    await openList();
    expect(ticked()).toEqual(["max"]);
    expect(notesOf()).toEqual([NOTE, NEXT]);
  });

  test("one click is one request, and the message box keeps what it has", async () => {
    const s = await wide();
    const was = fillBox(s);
    await openList();
    await click(line("low").el);
    expect(s.fr.requests(SET)).toEqual([{ chatId: "c1", level: "low" }]);
    expect(menu()).toBeNull();
    expect(modelShown()).toBe("Helium, low");
    expect(focused()).toBe(composer());
    expectBox(s, was);
    await openList();
    await click(line("high").el);
    expect(s.fr.requests(SET)[1]).toEqual({ chatId: "c1", level: "high" });
    expect(modelShown()).toBe("Helium");
    await openList();
    await click(line("high").el);
    expect(s.fr.requests(SET)).toHaveLength(2);
  });

  test("the tick follows the event, not the click", async () => {
    const s = await wide();
    const answer = s.fr.hold(SET);
    await openList();
    await click(line("low").el);
    expect(modelShown()).toBe("Helium, low\u2026");
    expect(modelButton().getAttribute("aria-busy")).toBe("true");
    await act(async () => {
      answer.reject(rpcError(-32603));
      await Promise.resolve();
    });
    await settle();
    expect(modelShown()).toBe("Helium");
    expect(failure()).toBe("The thinking level couldn't be changed.");
    await openList();
    expect(ticked()).toEqual(["high"]);
  });

  test("another window's picks move the tick and the list", async () => {
    const s = await wide();
    await openList();
    await tell(s, [picked("minimal")]);
    expect(ticked()).toEqual(["minimal"]);
    await push(s, [s.dae.move("c1", OPUS)]);
    expect(linesOf().map((l) => l.name)).toEqual([
      "low",
      "medium",
      "high",
      "extra high",
      "max",
    ]);
    expect(ticked()).toEqual(["medium"]);
    await push(s, [s.dae.move("c1", UNLISTED)]);
    expect(linesOf(groupOf(CHAT)).map((l) => l.name)).not.toContain("Thinking");
    expect(s.fr.requests(SET)).toEqual([]);
  });

  test("an unlisted model and an older svapna have no line", async () => {
    await wide(null, { model: UNLISTED });
    await openMenu();
    const shown = () => linesOf(groupOf(CHAT)).map((l) => l.name);
    expect(shown()).not.toContain("Thinking");
  });

  test("disconnected, nothing is sent, also not later", async () => {
    const s = await wide();
    await openList();
    const { el } = line("low");
    await drop(s);
    await click(el);
    await openList();
    for (const one of linesOf()) {
      await click(one.el);
    }
    await reconnect(s);
    expect(s.fr.requests(SET)).toEqual([]);
    expect(modelShown()).toBe("Helium");
  });

  test("Escape goes back one level, to the line it came from, then to the message box", async () => {
    const s = await wide();
    const was = fillBox(s);
    await openList();
    await key("Escape");
    expect(focused()).toBe(line("Thinking").el);
    await key("Escape");
    expect(menu()).toBeNull();
    expectBox(s, was);
  });
});

describe("T-B5-07 the button (TL5, TL7)", () => {
  test.each<[string, string | null, string, string | null]>([
    [HELIUM, null, "Helium", "Helium, thinking: high"],
    [HELIUM, "low", "Helium, low", "Helium, thinking: low"],
    [HELIUM, "max", "Helium, extra high", "Helium, thinking: extra high"],
    [OPUS, "max", "Opus 5.6, max", "Opus 5.6, thinking: max"],
    [SONNET, "medium", "Sonnet 5.6", "Sonnet 5.6, thinking: medium"],
    [UNLISTED, "low", UNLISTED, null],
  ])("%s with %s", async (model, level, shown, tip) => {
    await wide(level, { model });
    expect(modelShown()).toBe(shown);
    expect(modelButton().getAttribute("title")).toBe(tip);
  });

  test("a change of model changes the level at once, without a new list", async () => {
    const s = await wide("max");
    const lists = s.fr.requests("chat.list").length;
    await push(s, [s.dae.move("c1", OPUS)]);
    expect(modelShown()).toBe("Opus 5.6, max");
    await tell(s, [picked("medium")]);
    expect(modelShown()).toBe("Opus 5.6");
    await push(s, [s.dae.move("c1", HELIUM)]);
    expect(modelShown()).toBe("Helium, medium");
    expect(s.fr.requests("chat.list")).toHaveLength(lists);
  });
});

describe("T-B5-08 /thinking, the palette, and nothing by itself (TL6)", () => {
  async function command(words: string): Promise<void> {
    act(() => {
      composer().focus();
    });
    type(composer(), words);
    await key("Enter");
  }

  test.each(["idle", "running"] as const)(
    "both open the list, %s",
    async (state) => {
      const s = await wide(null, { events: START });
      await be(s, state);
      await command("/thinking");
      expect(ticked()).toEqual(["high"]);
      expect(composer().value).toBe("");
      await key("Escape");
      await key("Escape");
      await openPalette();
      expect(names()).toContain("Thinking level");
      const rows = [...document.querySelectorAll(".palette-row")];
      const row = rows.find((el) => el.textContent.includes("Thinking level"));
      await click(must(row));
      expect(ticked()).toEqual(["high"]);
      for (const method of ["chat.send", "chat.queue", SET]) {
        expect(s.fr.requests(method)).toEqual([]);
      }
    },
  );

  test("a model without levels: no action, and a sentence", async () => {
    const s = await wide(null, { model: UNLISTED });
    await command("/thinking");
    expect(shownText()).toContain(
      "/thinking: this model has no thinking levels.",
    );
    expect(menu()).toBeNull();
    expect(s.fr.requests("chat.send")).toEqual([]);
    await openPalette();
    expect(names()).not.toContain("Thinking level");
  });

  test("pasted, it is a message", async () => {
    const s = await wide();
    act(() => {
      composer().focus();
    });
    paste(composer(), "/thinking");
    await key("Enter");
    expect(menu()).toBeNull();
    expect(s.fr.requests("chat.send")).toHaveLength(1);
  });

  test("no pick is ever sent by itself", async () => {
    const levels = ["low", "xhigh", null, "max", "minimal"];
    const s = await wide("low", {
      others: [infoOf("c2", OPUS, { thinkingPick: "max" })],
      events: [...levels, ...levels].map(picked),
    });
    s.dae.patch("c1", { thinkingPick: "minimal" });
    await drop(s);
    await reconnect(s);
    await openChat(s, "c2");
    expect(modelShown()).toBe("Opus 5.6, max");
    await push(s, [s.dae.move("c2", SONNET)]);
    await openChat(s, "c1");
    expect(modelShown()).toBe("Helium, minimal");
    expect(s.fr.requests(SET)).toEqual([]);
  });
});
