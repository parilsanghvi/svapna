// @vitest-environment jsdom
// The model's name and its menu (claude5-window-tests.md T-C5-01 to 03, 05 to 07, 09, 11, 12), written by the test agent.
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { c } from "./claude5-copy";
import {
  ALL_JOBS,
  BOTH,
  DREAMS_ON,
  HELIUM,
  HYDROGEN,
  LONG_MODEL,
  OPUS,
  SONNET,
  START,
  be,
  button,
  changed,
  click,
  drop,
  expectBox,
  failure,
  fillBox,
  focused,
  groupOf,
  hasButton,
  infoOf,
  jobHintOf,
  key,
  line,
  linesOf,
  menu,
  message,
  modelButton,
  modelShown,
  must,
  notesOf,
  openMenu,
  pick,
  pickJob,
  picksSent,
  reconnect,
  reload,
  rowsShown,
  table,
  tell,
  text,
  win,
} from "./claude5-fixtures";
import {
  composer,
  conn,
  ev,
  openChat,
  push,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const CHAT = c("menu.chat");
const ALL = c("menu.all");
const CHECKS = c("menu.checks");
const END = c("menu.end");
const DREAMS = c("menu.dreams");
const NEEDS = c("menu.needsKey");
const G = c("menu.gemini");
const O = c("menu.opus");
const S = c("menu.sonnet");
const now = (model: string) => c("menu.sameNow", { model });

describe("T-C5-01 the model's name in the message box (W1, V2)", () => {
  test.each([
    [HELIUM, "Helium"],
    [OPUS, "Opus 5.6"],
    [SONNET, "Sonnet 5.6"],
    [HYDROGEN, HYDROGEN],
    ["claude-fable-5-2", "claude-fable-5-2"],
    [null, c("menu.choose")],
  ])("%s", async (model, shown) => {
    await win({ model });
    expect(modelShown()).toBe(shown);
    expect(modelButton().getAttribute("title")).toBeNull();
  });

  test("a name of 200 letters is cut in the middle, whole in its tooltip", async () => {
    expect(LONG_MODEL).toHaveLength(200);
    await win({ model: LONG_MODEL });
    const shown = modelShown();
    const [start = "", end = ""] = shown.split("…");
    expect(shown.length).toBeLessThan(40);
    expect(start.length).toBeGreaterThan(5);
    expect(end.length).toBeGreaterThan(5);
    expect(LONG_MODEL.startsWith(start)).toBe(true);
    expect(LONG_MODEL.endsWith(end)).toBe(true);
    expect(modelButton().title).toBe(LONG_MODEL);
  });

  test("a hostile name shows its hidden letters, and nothing in it is drawn", async () => {
    await win({ model: "gemini-\u202Ex<b>y</b>" });
    expect(modelShown()).toContain("<U+202E>");
    expect(modelShown()).toContain("<b>y</b>");
    expect(modelButton().querySelector("b")).toBeNull();
  });

  test("each chat shows its own", async () => {
    const s = await win({ others: [infoOf("c2", OPUS)] });
    expect(modelShown()).toBe("Helium");
    await openChat(s, "c2");
    expect(modelShown()).toBe("Opus 5.6");
    await openChat(s, "c1");
    expect(modelShown()).toBe("Helium");
  });
});

describe("T-C5-02 what the menu offers (W1 to W4)", () => {
  test("a chat on Sonnet, nothing released on Claude", async () => {
    await win({ model: SONNET, dreams: DREAMS_ON });
    await openMenu();
    expect(table(groupOf(CHAT))).toEqual([
      [G, null, false],
      [O, null, false],
      [S, null, true],
    ]);
    expect(table(groupOf(ALL))).toEqual([
      [CHECKS, c("menu.sameAsks")],
      [END, c("menu.sameSkips")],
      [DREAMS, G],
    ]);
    expect(notesOf()).toEqual([c("menu.dreamsRead")]);
  });

  test("a chat without a model and without a key: no tick, and every line needs a key", async () => {
    await win({ model: null, keys: [], dreams: {} });
    await key("Escape");
    await openMenu();
    const all = linesOf();
    expect(all).toHaveLength(6);
    for (const l of all) {
      expect(l.hint, l.name).toBe(NEEDS);
      expect(l.isOn ?? false, l.name).toBe(false);
    }
  });

  test("a model from config.toml is a further line, ticked, and stays without the tick after another pick and a reload", async () => {
    const s = await win({ model: HYDROGEN, info: { startModel: HYDROGEN } });
    await openMenu();
    expect(table(groupOf(CHAT))).toEqual([
      [G, null, false],
      [O, null, false],
      [S, null, false],
      [HYDROGEN, null, true],
    ]);
    await click(line(O).el);
    const after = [
      [G, null, false],
      [O, null, true],
      [S, null, false],
      [HYDROGEN, null, false],
    ];
    await openMenu();
    expect(table(groupOf(CHAT))).toEqual(after);
    await reload(s, []);
    await openMenu();
    expect(table(groupOf(CHAT))).toEqual(after);
  });

  test("a job's list: no release, a release, and a model typed by hand", async () => {
    const s = await win({ dreams: DREAMS_ON });
    const both = c("menu.checksGemini");
    await openMenu();
    await click(line(CHECKS).el);
    expect(table()).toEqual([
      [c("menu.same"), both, true],
      [c("menu.pickGemini"), both, false],
    ]);
    expect(notesOf()).toEqual([c("menu.notYet")]);
    await push(s, [
      s.dae.set({
        autoChecks: {
          ...s.dae.jobs.autoChecks,
          offered: [HELIUM, SONNET],
          picked: HYDROGEN,
        },
      }),
    ]);
    expect(table()).toEqual([
      [c("menu.same"), both, false],
      [c("menu.pickGemini"), both, false],
      [c("menu.pickClaude"), S, false],
      [HYDROGEN, null, true],
    ]);
    expect(notesOf()).toEqual([]);
  });

  test("dreams: no line for the chat's provider, the sentence beside them, and no Claude before its release", async () => {
    const s = await win({ dreams: DREAMS_ON });
    await openMenu();
    await click(line(DREAMS).el);
    expect(table()).toEqual([[G, null, true]]);
    expect(notesOf()).toEqual([c("menu.notYet"), c("menu.dreamsRead")]);
    await push(s, [
      s.dae.set({
        dreams: { ...s.dae.jobs.dreams, offered: [HELIUM, SONNET] },
      }),
    ]);
    expect(table()).toEqual([
      [G, null, true],
      [S, null, false],
    ]);
    expect(notesOf()).toEqual([c("menu.dreamsRead")]);
  });

  test("only a Claude key: dreams can't run yet, and Gemini needs a key", async () => {
    await win({
      model: SONNET,
      keys: ["claude"],
      picked: { dreams: SONNET },
      dreams: { providers: ["claude"] },
    });
    await openMenu();
    expect(table(groupOf(ALL))).toEqual([
      [CHECKS, c("menu.sameAsks")],
      [END, c("menu.sameSkips")],
      [DREAMS, c("menu.notYet")],
    ]);
    await click(line(DREAMS).el);
    expect(table()).toEqual([[G, NEEDS, false]]);
  });

  test.each([
    ["turned off", { enabled: false, agreed: [] }],
    ["never answered", { enabled: null, agreed: [] }],
  ])("dreams %s: the menu says so", async (_, dreams) => {
    await win({ dreams });
    expect(await jobHintOf(DREAMS)).toBe(c("menu.dreamsOff"));
  });
});

describe("T-C5-03 two clicks change the model (W6, W9)", () => {
  test("one request, pending at once, set with the event", async () => {
    const s = await win();
    const box = fillBox(s);
    s.fr.on("chat.setModel", () => ({}));
    await click(modelButton());
    await click(line(S).el);
    expect(s.fr.requests("chat.setModel")).toEqual([
      { chatId: "c1", model: SONNET },
    ]);
    expect(menu()).toBeNull();
    expect(modelShown()).toBe("Sonnet 5.6…");
    expect(modelButton().getAttribute("aria-busy")).toBe("true");
    await push(s, [s.dae.move("c1", SONNET)]);
    expect(modelShown()).toBe("Sonnet 5.6");
    expect(modelButton().getAttribute("aria-busy")).toBe("false");
    expect(rowsShown()).toEqual([c("chat.now", { model: S })]);
    expectBox(s, box);
  });

  test("after a pick the focus is in the message box", async () => {
    const s = await win();
    fillBox(s);
    await pick(S);
    expect(focused()).toBe(composer());
  });

  test("the current model sends nothing", async () => {
    const s = await win({ dreams: DREAMS_ON });
    await pick(G);
    await pickJob(CHECKS, c("menu.same"));
    await pickJob(DREAMS, G);
    expect(picksSent(s.fr)).toEqual([]);
    expect(modelShown()).toBe("Helium");
  });

  test.each(["the event first", "the answer first"])("%s", async (order) => {
    const s = await win();
    const held = s.fr.hold("chat.setModel");
    await pick(O);
    const event = s.dae.move("c1", OPUS);
    if (order === "the event first") {
      await push(s, [event]);
      expect(modelShown()).toBe("Opus 5.6");
      held.resolve({});
      await settle();
    } else {
      held.resolve({});
      await settle();
      expect(modelShown()).toBe("Opus 5.6…");
      await push(s, [event]);
    }
    expect(modelShown()).toBe("Opus 5.6");
    expect(modelButton().getAttribute("aria-busy")).toBe("false");
    expect(failure()).toBeNull();
    expect(s.fr.requests("chat.setModel")).toHaveLength(1);
  });

  test("while a pick waits, the chat's lines are off and a second one sends nothing", async () => {
    const s = await win();
    s.fr.hold("chat.setModel");
    await pick(O);
    await openMenu();
    expect(linesOf(groupOf(CHAT)).every((l) => l.el.disabled)).toBe(true);
    await click(line(S).el);
    expect(line(END).el.disabled).toBe(false);
    await act(() => s.store.picks.setModel("c1", SONNET));
    expect(s.fr.requests("chat.setModel")).toHaveLength(1);
    await key("Escape");
    await push(s, [s.dae.move("c1", OPUS)]);
    await pick(S);
    expect(s.fr.requests("chat.setModel")).toHaveLength(2);
    expect(modelShown()).toBe("Sonnet 5.6");
  });
});

describe("T-C5-05 a pick made in another window (W6, C4 J5)", () => {
  test("the ticks move in the open menu, which stays, with its lines in place", async () => {
    const s = await win({ released: ["endCheck"], dreams: DREAMS_ON });
    await openMenu();
    const before = linesOf();
    act(() => {
      line(O).el.focus();
    });
    await push(s, [s.dae.move("c1", OPUS), s.dae.setJob("endCheck", SONNET)]);
    const after = linesOf();
    expect(after.map((l) => l.name)).toEqual(before.map((l) => l.name));
    after.forEach((l, i) => {
      expect(l.el).toBe(before[i]?.el);
    });
    expect(line(O).isOn).toBe(true);
    expect(line(G).isOn).toBe(false);
    expect(line(END).hint).toBe(S);
    expect(focused()).toBe(line(O).el);
    expect(modelShown()).toBe("Opus 5.6");
  });

  test("both picked at once: the last event wins, and nothing stays pending", async () => {
    const s = await win();
    s.fr.on("chat.setModel", () => ({}));
    await pick(O);
    await push(s, [s.dae.move("c1", SONNET), s.dae.move("c1", OPUS)]);
    expect(modelShown()).toBe("Opus 5.6");
    await pick(S);
    await push(s, [s.dae.move("c1", SONNET), s.dae.move("c1", HELIUM)]);
    expect(modelShown()).toBe("Helium");
    expect(modelButton().getAttribute("aria-busy")).toBe("false");
  });

  test("a job set elsewhere before this window's answer arrives isn't put back", async () => {
    const s = await win({ released: ["endCheck"] });
    const held = s.fr.hold("models.set");
    await pickJob(END, c("menu.pickClaude"));
    await push(s, [
      s.dae.setJob("endCheck", SONNET),
      s.dae.setJob("endCheck", HELIUM),
    ]);
    held.resolve({});
    await settle();
    expect(await jobHintOf(END)).toBe(G);
  });

  test("old changes that come again with an old chat don't move the name", async () => {
    const s = await win({ model: OPUS, info: { lastSeq: 3 } });
    for (const event of [
      changed(SONNET, HELIUM),
      changed(HELIUM, SONNET),
      changed(OPUS, HELIUM),
    ]) {
      await push(s, [ev("c1", s.dae.next("c1"), event)]);
      expect(modelShown()).toBe("Opus 5.6");
    }
  });

  test("a chat moved elsewhere while it isn't open shows its model when it is", async () => {
    const s = await win({ others: [infoOf("c2")] });
    s.dae.move("c2", OPUS);
    await push(s, [
      {
        kind: "notification",
        method: "chat.stateChanged",
        params: {
          chatId: "c2",
          state: "idle",
          lastSeq: 1,
          pendingAsk: false,
          model: OPUS,
          provider: "claude",
        },
      },
    ]);
    await openChat(s, "c2");
    expect(modelShown()).toBe("Opus 5.6");
  });
});

describe("T-C5-06, 07 the other jobs (W3, W4)", () => {
  test("each pick is one models.set for its own job, and the chat stays", async () => {
    const s = await win({
      released: ALL_JOBS,
      dreams: { enabled: true, agreed: ["gemini", "claude"] },
      others: [infoOf("c2", OPUS)],
    });
    const box = fillBox(s);
    await pickJob(CHECKS, c("menu.pickGemini"));
    await pickJob(END, c("menu.pickClaude"));
    await pickJob(DREAMS, S);
    expect(s.fr.requests("models.set")).toEqual([
      { job: "autoChecks", model: HELIUM },
      { job: "endCheck", model: SONNET },
      { job: "dreams", model: SONNET },
    ]);
    expect(s.fr.requests("chat.setModel")).toEqual([]);
    expect(modelShown()).toBe("Helium");
    expectBox(s, box);
    for (const chat of ["c1", "c2"]) {
      await openChat(s, chat);
      await openMenu();
      expect(table(groupOf(ALL)), chat).toEqual([
        [CHECKS, c("menu.checksGemini")],
        [END, S],
        [DREAMS, S],
      ]);
      await key("Escape");
    }
    await pickJob(CHECKS, c("menu.same"));
    expect(s.fr.requests("models.set").at(-1)).toEqual({
      job: "autoChecks",
      model: null,
    });
  });

  test("a waiting pick of a job shows on its line, whose list is off", async () => {
    const s = await win({ released: ALL_JOBS });
    const held = s.fr.hold("models.set");
    await pickJob(END, c("menu.pickClaude"));
    await openMenu();
    expect(line(END).hint).toBe(`${S}…`);
    expect(line(CHECKS).hint).toBe(now(c("menu.checksGemini")));
    await click(line(END).el);
    expect(linesOf().every((l) => l.el.disabled)).toBe(true);
    held.resolve({});
    await settle();
    expect(line(c("menu.pickClaude")).isOn).toBe(true);
    expect(linesOf().some((l) => l.el.disabled)).toBe(false);
  });

  test("the heading stands before the jobs, for a screen reader too", async () => {
    await win({ dreams: {} });
    await openMenu();
    const groups = [...must(menu()).querySelectorAll("[role=group]")];
    expect(groups.map((g) => g.getAttribute("aria-label"))).toEqual([
      CHAT,
      ALL,
    ]);
    expect(text(groups[1]?.firstElementChild)).toBe(ALL);
  });

  test("the same provider as the chat names the model it means here and now", async () => {
    const s = await win({
      released: ALL_JOBS,
      others: [infoOf("c2", OPUS)],
    });
    expect(await jobHintOf(CHECKS)).toBe(now(c("menu.checksGemini")));
    expect(await jobHintOf(END)).toBe(now(G));
    await openChat(s, "c2");
    expect(await jobHintOf(CHECKS)).toBe(now(S));
    expect(await jobHintOf(END)).toBe(now(S));
    await push(s, [
      s.dae.set({
        autoChecks: { ...s.dae.jobs.autoChecks, offered: [HELIUM] },
      }),
    ]);
    expect(await jobHintOf(CHECKS)).toBe(c("menu.sameAsks"));
    await pick(G);
    expect(await jobHintOf(CHECKS)).toBe(now(c("menu.checksGemini")));
  });

  test("a picked job whose key is gone says so", async () => {
    const s = await win({ picked: { endCheck: HELIUM }, model: OPUS });
    expect(await jobHintOf(END)).toBe(G);
    await push(s, [s.dae.set({ keys: ["claude"] })]);
    expect(await jobHintOf(END)).toBe(NEEDS);
  });
});

describe("T-C5-09 while a run is going (W7)", () => {
  const working = [...START, ...message({ call: "read_file" })];
  test("the sentence stands there, the pick asks nothing, and the run goes on", async () => {
    const s = await win({ events: working });
    const box = fillBox(s);
    await openMenu();
    expect(notesOf()).toEqual([]);
    await be(s, "running");
    expect(notesOf(groupOf(CHAT))).toEqual([c("menu.next")]);
    await click(line(O).el);
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    expect(modelShown()).toBe("Opus 5.6");
    await tell(s, [
      { type: "messageStarted", messageId: "m9", role: "model" },
      { type: "textDelta", messageId: "m9", partIndex: 0, text: "Go on." },
    ]);
    expect(rowsShown().at(-1)).toContain("Go on.");
    expectBox(s, box);
  });

  test("a permission card stays and isn't answered", async () => {
    const s = await win({
      info: { state: "running", pendingAsk: true },
      events: [
        ...START,
        {
          type: "toolCall",
          messageId: "m1",
          partIndex: 0,
          callId: "k1",
          name: "run_shell",
          args: { command: "git push" },
        },
        {
          type: "permissionAsked",
          askId: "a1",
          callId: "k1",
          tool: "run_shell",
          summary: "git push",
          reasons: ["defaultAsk"],
          alwaysAllow: null,
          offers: ["allowOnce", "deny"],
          description: null,
        },
      ],
    });
    await openMenu();
    await key("y");
    await key("n");
    await click(line(S).el);
    expect(s.fr.requests("permission.answer")).toEqual([]);
    expect(document.querySelector("[data-ask-live]")).not.toBeNull();
    expect(modelShown()).toBe("Sonnet 5.6");
  });
});

describe("T-C5-11 by keyboard (W3, W9)", () => {
  const names = () => linesOf().map((l) => l.name);

  test("the arrows reach every line, and Enter picks", async () => {
    const s = await win({ released: ALL_JOBS, dreams: DREAMS_ON });
    const box = fillBox(s);
    act(() => {
      modelButton().focus();
    });
    await key("Enter");
    expect(focused()).toBe(line(G).el);
    const seen = [text(focused())];
    for (let i = 1; i < linesOf().length; i += 1) {
      await key("ArrowDown");
      seen.push(text(focused()));
    }
    expect(names().every((name, i) => seen[i]?.startsWith(name))).toBe(true);
    await key("ArrowDown", { repeat: true });
    expect(focused()).toBe(line(DREAMS).el);
    await key("Home");
    await key("ArrowDown");
    await key("Enter");
    expect(s.fr.requests("chat.setModel")).toEqual([
      { chatId: "c1", model: OPUS },
    ]);
    expectBox(s, box);
  });

  test("a job's list opens in place; Escape and its name go back one level, to the line it came from", async () => {
    const s = await win({ released: ALL_JOBS, info: { state: "running" } });
    await openMenu();
    for (const back of ["Escape", "name"]) {
      act(() => {
        line(END).el.focus();
      });
      await key("Enter");
      expect(names()).toEqual([
        c("menu.same"),
        c("menu.pickGemini"),
        c("menu.pickClaude"),
      ]);
      expect(focused()).toBe(line(c("menu.same")).el);
      if (back === "Escape") {
        await key("Escape");
      } else {
        await key("Home");
        expect(focused()?.getAttribute("aria-label")).toBe(c("menu.back"));
        await key("Enter");
      }
      expect(names()).toContain(O);
      expect(focused(), back).toBe(line(END).el);
    }
    await key("Escape");
    expect(menu()).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    expect(picksSent(s.fr)).toEqual([]);
  });

  test("Escape leaves the menu with the focus in the message box", async () => {
    const s = await win();
    fillBox(s);
    await openMenu();
    await key("Escape");
    expect(focused()).toBe(composer());
  });

  test("a key that belongs to Japanese input does nothing here", async () => {
    await win();
    await openMenu();
    const at = focused();
    act(() => {
      fireEvent.keyDown(must(at), { key: "Escape", isComposing: true });
      fireEvent.keyDown(must(at), { key: "ArrowDown", isComposing: true });
    });
    expect(menu()).not.toBeNull();
    expect(focused()).toBe(at);
  });

  test("each line says its group, its tick and its hint", async () => {
    await win({ keys: ["gemini"] });
    await openMenu();
    expect(must(menu()).getAttribute("aria-label")).not.toBeNull();
    expect(line(G).el.getAttribute("role")).toBe("menuitemradio");
    expect(line(G).el.getAttribute("aria-checked")).toBe("true");
    expect(text(line(O).el)).toContain(NEEDS);
    expect(line(CHECKS).el.getAttribute("role")).toBe("menuitem");
  });
});

describe("T-C5-12 opening and closing sends nothing (UN2)", () => {
  test("by every way, with an old chat, a reconnect, a reload and quick changes of chat", async () => {
    const old = Array.from({ length: 10 }, (_, i) =>
      i % 2 === 0 ? changed(OPUS, HELIUM) : changed(HELIUM, OPUS),
    );
    const s = await win({
      dreams: DREAMS_ON,
      released: ALL_JOBS,
      events: [...START, ...old],
      others: [infoOf("c2", OPUS)],
    });
    for (let i = 0; i < 20; i += 1) {
      await openMenu();
      await click(line(must([CHECKS, END, DREAMS][i % 3])).el);
      if (i % 4 === 0) {
        await key("Escape");
        await key("Escape");
      } else if (i % 4 === 1) {
        await click(must(document.querySelector(".chat-header, .rows")));
      } else if (i % 4 === 2) {
        await click(modelButton());
      } else {
        await key("Tab");
        if (menu() !== null) {
          await key("Escape");
        }
      }
      expect(menu(), String(i)).toBeNull();
    }
    await drop(s);
    await reconnect(s);
    act(() => {
      s.store.openChat("c2");
      s.store.openChat("c1");
      s.store.openChat("c2");
    });
    await settle();
    expect(modelShown()).toBe("Opus 5.6");
    expect(picksSent(s.fr)).toEqual([]);
    const again = await reload(s, [...START, ...old]);
    expect(modelShown()).toBe("Helium");
    expect(picksSent(again.fr)).toEqual([]);
  });

  test("an older daemon, which names no models: no button, no key card, no error", async () => {
    await win({
      configure: (fr) => {
        fr.models = undefined;
      },
    });
    expect(document.querySelector(".model-anchor")).toBeNull();
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(hasButton("Send")).toBe(true);
    expect(button("Send").disabled).toBe(true);
  });

  test("a stopped daemon leaves the menu closed", async () => {
    const s = await win({ keys: BOTH });
    await openMenu();
    await push(s, [conn("died")]);
    expect(menu()).toBeNull();
    expect(picksSent(s.fr)).toEqual([]);
  });
});
