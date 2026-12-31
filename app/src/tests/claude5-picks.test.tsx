// @vitest-environment jsdom
// Picks that fail, wait for a key or lose the connection (claude5-window-tests.md T-C5-04, 08, 27), written by the test agent.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { c } from "./claude5-copy";
import {
  ALL_JOBS,
  HELIUM,
  KEY_C,
  OPUS,
  SONNET,
  type Win,
  button,
  card,
  cardTitle,
  click,
  drop,
  expectBox,
  failure,
  fillBox,
  infoOf,
  jobHintOf,
  key,
  keyField,
  keysSent,
  line,
  linesOf,
  menu,
  modelButton,
  modelShown,
  must,
  openMenu,
  pick,
  pickJob,
  picksSent,
  reconnect,
  refuse,
  saveKey,
  text,
  theCard,
  turn,
  win,
} from "./claude5-fixtures";
import {
  disconnected,
  openChat,
  push,
  rpcError,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const END = c("menu.end");
const CHECKS = c("menu.checks");
const O = c("menu.opus");
const S = c("menu.sonnet");
const G = c("menu.gemini");
const CLAUDE = c("menu.pickClaude");
const isBusy = () => modelButton().getAttribute("aria-busy") === "true";
const models = (w: Win) =>
  w.fr.requests("chat.setModel").map((params) => params.model);

describe("T-C5-04 a pick that fails (W6)", () => {
  test.each([["unknownModel"], [undefined]])(
    "refused with %s: the old model stands, and one line says so",
    async (reason) => {
      const s = await win();
      const box = fillBox(s);
      refuse(s, "chat.setModel", reason);
      await pick(O);
      expect(modelShown()).toBe("Helium");
      expect(isBusy()).toBe(false);
      expect(failure()).toBe(c("fail.chat", { model: G }));
      expectBox(s, box);
      await openMenu();
      expect(line(G).isOn).toBe(true);
      expect(line(O).isOn).toBe(false);
      s.fr.on("chat.setModel", () => ({}));
      await click(line(S).el);
      expect(failure()).toBeNull();
    },
  );

  test("new chats keep the old model: the new one stands here", async () => {
    const s = await win();
    s.fr.on("chat.setModel", () => {
      s.fr.push([s.dae.move("c1", OPUS)]);
      return { newChatsKeepTheirs: true };
    });
    await pick(O);
    expect(modelShown()).toBe("Opus 5.6");
    expect(isBusy()).toBe(false);
    expect(failure()).toBe(c("fail.newChats"));
  });

  test("a job that couldn't be saved keeps its model", async () => {
    const s = await win({ released: ALL_JOBS });
    refuse(s, "models.set");
    await pickJob(END, CLAUDE);
    expect(failure()).toBe(c("fail.job"));
    expect(await jobHintOf(END)).toBe(c("menu.sameNow", { model: G }));
  });

  test("another window changed the model before the refusal: the line names the model the chat is on", async () => {
    const s = await win();
    const held = s.fr.hold("chat.setModel");
    await pick(O);
    await push(s, [s.dae.move("c1", SONNET)]);
    held.reject(rpcError(-32603));
    await settle();
    expect(modelShown()).toBe("Sonnet 5.6");
    expect(failure()).toBe(c("fail.chat", { model: S }));
  });

  test("the line belongs to its chat", async () => {
    const s = await win({ others: [infoOf("c2")] });
    const held = s.fr.hold("chat.setModel");
    await pick(O);
    await openChat(s, "c2");
    held.reject(rpcError(-32603));
    await settle();
    expect(failure()).toBeNull();
    expect(modelShown()).toBe("Helium");
    await openChat(s, "c1");
    expect(failure()).toBe(c("fail.chat", { model: G }));
  });
});

describe("T-C5-04, 27 the connection drops during a pick (V3)", () => {
  const dropped = async (w: Win, name = O) => {
    const held = w.fr.hold("chat.setModel");
    await pick(name);
    held.reject(disconnected());
    await drop(w);
  };

  test("nothing stays pending, the line says it isn't confirmed, and the reconnect sends nothing", async () => {
    const s = await win();
    const box = fillBox(s);
    await dropped(s);
    expect(modelShown()).toBe("Helium");
    expect(isBusy()).toBe(false);
    expect(failure()).toBe(c("fail.offline"));
    s.dae.move("c1", SONNET);
    await reconnect(s);
    expect(modelShown()).toBe("Sonnet 5.6");
    expect(failure()).toBe(c("fail.offline"));
    expect(models(s)).toEqual([OPUS]);
    expectBox(s, box);
  });

  test("the line goes once the pick turns out to be made", async () => {
    const s = await win();
    await dropped(s);
    s.dae.move("c1", OPUS);
    await reconnect(s);
    expect(modelShown()).toBe("Opus 5.6");
    expect(failure()).toBeNull();
    expect(models(s)).toEqual([OPUS]);
  });

  test("only the drop, with the answer still out", async () => {
    const s = await win();
    s.fr.hold("chat.setModel");
    await pick(O);
    await drop(s);
    expect(isBusy()).toBe(false);
    expect(failure()).toBe(c("fail.offline"));
    await reconnect(s);
    await pick(S);
    expect(modelShown()).toBe("Sonnet 5.6");
    expect(failure()).toBeNull();
    expect(models(s)).toEqual([OPUS, SONNET]);
  });

  test("a job's pick: the same, and it goes once it turns out to be made", async () => {
    const s = await win({ released: ALL_JOBS });
    const held = s.fr.hold("models.set");
    await pickJob(END, CLAUDE);
    held.reject(disconnected());
    await drop(s);
    expect(failure()).toBe(c("fail.offline"));
    await reconnect(s);
    expect(failure()).toBe(c("fail.offline"));
    expect(await jobHintOf(END)).toBe(c("menu.sameNow", { model: G }));
    await push(s, [s.dae.setJob("endCheck", SONNET)]);
    expect(failure()).toBeNull();
    expect(s.fr.requests("models.set")).toHaveLength(1);
  });

  test("two picks lost at once: one that was made doesn't hide the other", async () => {
    const s = await win({ released: ALL_JOBS });
    s.fr.hold("chat.setModel");
    s.fr.hold("models.set");
    await pick(O);
    await pickJob(END, CLAUDE);
    await drop(s);
    expect(failure()).toBe(c("fail.offline"));
    s.dae.setJob("endCheck", SONNET);
    await reconnect(s);
    expect(modelShown()).toBe("Helium");
    expect(failure()).toBe(c("fail.offline"));
  });

  test("another window's pick arrives, then the connection drops: this window's own is still named", async () => {
    const s = await win();
    const held = s.fr.hold("chat.setModel");
    await pick(O);
    await push(s, [s.dae.move("c1", SONNET)]);
    held.reject(disconnected());
    await drop(s);
    await reconnect(s);
    expect(modelShown()).toBe("Sonnet 5.6");
    expect(failure()).toBe(c("fail.offline"));
  });

  test.each(["the menu", "a job's list"])(
    "%s open: it closes, and shows the daemon's truth afterwards",
    async (what) => {
      const s = await win({ released: ALL_JOBS });
      await openMenu();
      if (what === "a job's list") {
        await click(line(END).el);
      }
      await drop(s);
      expect(menu()).toBeNull();
      await openMenu();
      const isOff = () =>
        linesOf()
          .filter((l) => l.isOn !== null)
          .every((l) => l.el.disabled);
      expect(isOff()).toBe(true);
      await click(line(O).el);
      expect(picksSent(s.fr)).toEqual([]);
      s.dae.move("c1", OPUS);
      s.dae.setJob("endCheck", SONNET);
      await reconnect(s);
      expect(isOff()).toBe(false);
      expect(line(O).isOn).toBe(true);
      expect(line(END).hint).toBe(S);
      expect(picksSent(s.fr)).toEqual([]);
    },
  );
});

describe("T-C5-08 a model whose key is missing (W5)", () => {
  const without = (more: Parameters<typeof win>[0] = {}) =>
    win({ keys: ["gemini"], released: ALL_JOBS, ...more });

  test("the line says so; the card names the provider and what follows; the change goes out once, after the key", async () => {
    const s = await without();
    const box = fillBox(s);
    await openMenu();
    expect(line(O).hint).toBe(c("menu.needsKey"));
    expect(line(G).hint).toBeNull();
    await click(line(O).el);
    expect(cardTitle()).toBe(c("key.titleClaude"));
    expect(text(theCard())).toContain(c("key.needs", { provider: "Claude" }));
    expect(text(theCard())).toContain(c("key.then", { model: O }));
    expect(picksSent(s.fr)).toEqual([]);
    expect(modelShown()).toBe("Helium");
    await saveKey(KEY_C);
    expect(picksSent(s.fr)).toEqual(["set_key", "chat.setModel"]);
    expect(models(s)).toEqual([OPUS]);
    expect(card()).toBeNull();
    expect(modelShown()).toBe("Opus 5.6");
    expectBox(s, box);
  });

  test.each(["Escape", c("key.notNow"), "the window"])(
    "closed with %s: the old model stands, also when the key comes later",
    async (by) => {
      const s = await without();
      await pick(O);
      if (by === "Escape") {
        await key("Escape");
      } else if (by === "the window") {
        act(() => {
          theCard().dispatchEvent(new Event("cancel", { cancelable: true }));
          (theCard() as HTMLDialogElement).close();
        });
        await turn();
      } else {
        await click(button(by, theCard()));
      }
      expect(card()).toBeNull();
      await push(s, [s.dae.set({ keys: ["gemini", "claude"] })]);
      expect(modelShown()).toBe("Helium");
      expect(picksSent(s.fr)).toEqual([]);
    },
  );

  test.each(["Escape", c("key.notNow")])(
    "closed with %s while the key is being saved: the key stays, the change isn't made",
    async (by) => {
      const s = await without();
      const held = s.fr.hold("set_key");
      await pick(O);
      await saveKey(KEY_C);
      if (by === "Escape") {
        await key("Escape");
      } else {
        await click(button(by, theCard()));
      }
      expect(card()).toBeNull();
      held.resolve(undefined);
      await settle();
      expect(models(s)).toEqual([]);
      expect(modelShown()).toBe("Helium");
    },
  );

  test("a wrong key first: only the right one sends the change", async () => {
    const s = await without();
    await pick(O);
    const held = s.fr.hold("set_key");
    await saveKey("hello");
    held.reject(rpcError(-32602, "notAClaudeKey"));
    await settle();
    expect(models(s)).toEqual([]);
    expect(card()).not.toBeNull();
    await saveKey(KEY_C);
    expect(models(s)).toEqual([OPUS]);
    expect(keysSent(s.fr)).toHaveLength(2);
  });

  test("the key is stored in another window: the pick goes through once, or the card ends", async () => {
    const s = await without();
    await pick(O);
    await push(s, [s.dae.set({ keys: ["gemini", "claude"] })]);
    expect(models(s).length).toBeLessThan(2);
    expect(card()).toBeNull();
  });

  test.each([
    [CHECKS, c("key.thenChecks", { provider: "Claude" }), "autoChecks"],
    [END, c("key.thenEnd", { provider: "Claude" }), "endCheck"],
  ])("%s: the same, for the job", async (job, then, id) => {
    const s = await without();
    await pickJob(job, CLAUDE);
    expect(cardTitle()).toBe(c("key.titleClaude"));
    expect(text(theCard())).toContain(then);
    await key("Escape");
    expect(picksSent(s.fr)).toEqual([]);
    await pickJob(job, CLAUDE);
    await saveKey(KEY_C);
    expect(s.fr.requests("models.set")).toEqual([{ job: id, model: SONNET }]);
    expect(models(s)).toEqual([]);
    expect(modelShown()).toBe("Helium");
  });

  test("the key is there and the change then fails: the old model stands, and the line says so", async () => {
    const s = await without();
    refuse(s, "chat.setModel");
    await pick(O);
    await saveKey(KEY_C);
    expect(card()).toBeNull();
    expect(modelShown()).toBe("Helium");
    expect(failure()).toBe(c("fail.chat", { model: G }));
    await openMenu();
    expect(line(O).hint).toBeNull();
  });

  test("the connection drops with a key pasted: the card stays, Save is off, and nothing goes out by itself", async () => {
    const s = await without();
    await pick(O);
    const el = keyField();
    act(() => {
      el.value = KEY_C;
    });
    await drop(s);
    expect(keyField()).toBe(el);
    expect(button("Save key", theCard()).disabled).toBe(true);
    await key("Enter");
    await reconnect(s);
    expect(picksSent(s.fr)).toEqual([]);
    expect(must(card())).not.toBeNull();
    await click(button("Save key", theCard()));
    expect(picksSent(s.fr)).toEqual(["set_key", "chat.setModel"]);
    expect(modelShown()).toBe("Opus 5.6");
    expect(s.dae.modelOf("c1")).not.toBe(HELIUM);
  });
});
