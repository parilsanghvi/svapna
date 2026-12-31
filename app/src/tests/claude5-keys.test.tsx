// @vitest-environment jsdom
// The key cards (claude5-window-tests.md T-C5-13, 15 to 18), written by the test agent.
import { act } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ProviderId } from "../generated/ProviderId";
import { c } from "./claude5-copy";
import {
  ALL_JOBS,
  BOTH,
  HELIUM,
  KEY_ADMIN,
  KEY_C,
  KEY_OAT,
  OPUS,
  SONNET,
  START,
  type Win,
  be,
  button,
  buttons,
  card,
  cardError,
  cardTitle,
  click,
  drop,
  enterKey,
  expectBox,
  fillBox,
  focused,
  hasButton,
  infoOf,
  key,
  keyField,
  keysSent,
  line,
  menu,
  modelShown,
  must,
  noKey,
  openMenu,
  pick,
  picksSent,
  reconnect,
  rowsShown,
  saveKey,
  stopText,
  stopped,
  tell,
  text,
  theCard,
  turn,
  way,
  ways,
  win,
} from "./claude5-fixtures";
import {
  CANARY_KEY,
  composer,
  disconnected,
  n3Sweep,
  openChat,
  push,
  rpcError,
  sentMessage,
  settle,
  spans,
  type,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const SAVE = c("key.save");
const ANY = c("key.titleAny");
const KEY_G = CANARY_KEY;
const WHERE: Record<ProviderId, string> = {
  gemini: "https://aistudio.google.com/apikey",
  claude: "https://platform.claude.com/keys/api-keys",
};
const choice = (words: string): HTMLInputElement =>
  must(
    [...theCard().querySelectorAll("label")]
      .find((label) => text(label) === words)
      ?.querySelector("input") ??
      [
        ...theCard().querySelectorAll<HTMLInputElement>("input[type=radio]"),
      ].find((el) => text(el.labels?.[0]) === words),
    words,
  );
const link = (): HTMLElement =>
  must(theCard().querySelector<HTMLElement>("[role=link]"));
const refuseKey = (w: Win, reason?: string): void => {
  w.fr.setKey = (provider, value) => {
    w.fr.calls.push({ cmd: "set_key", params: { provider, key: value } });
    return Promise.reject(rpcError(-32602, reason));
  };
};
const openKeys = async (w: Win): Promise<void> => {
  act(() => {
    w.store.picks.openKeys();
  });
  await settle();
};

describe("T-C5-13 the first start (K1, C3 K6)", () => {
  test("no key: both providers to choose from, one is enough, and the card closes", async () => {
    const s = await win({ model: null, keys: [], open: null });
    expect(cardTitle()).toBe(ANY);
    expect(text(theCard())).toContain(c("key.which"));
    expect(text(theCard())).toContain(c("key.kept"));
    expect(choice(c("key.google")).checked).toBe(true);
    await click(link());
    await click(choice(c("key.anthropic")));
    expect(keyField().labels?.[0]?.textContent).toBe(c("key.titleClaude"));
    expect(text(link())).toBe(c("key.get", { provider: "Claude" }));
    await click(link());
    expect(s.fr.commands("open_url").map((call) => call.params)).toEqual([
      { url: WHERE.gemini },
      { url: WHERE.claude },
    ]);
    await saveKey(KEY_C);
    expect(keysSent(s.fr)).toEqual([{ provider: "claude", key: KEY_C }]);
    expect(card()).toBeNull();
    expect(picksSent(s.fr)).toEqual(["set_key"]);
  });

  test.each<[ProviderId[]]>([[["gemini"]], [["claude"]], [BOTH]])(
    "with %s there is no card at the start",
    async (keys) => {
      await win({ keys, model: keys[0] === "claude" ? SONNET : HELIUM });
      expect(card()).toBeNull();
    },
  );

  test("a key sits in either provider's place: the window asks for both, and tells no daemon the key", async () => {
    const s = await win({ keys: ["claude"], model: SONNET });
    expect(s.fr.requests("provider.hasKey")).toEqual([
      { provider: "gemini" },
      { provider: "claude" },
    ]);
  });

  test.each<[ProviderId, string]>([
    ["claude", SONNET],
    ["gemini", HELIUM],
  ])(
    "the card closed, a message sent, closed again, then only the %s key: Continue runs it",
    async (provider, model) => {
      const s = await win({ model: null, keys: [] });
      expect(cardTitle()).toBe(ANY);
      await key("Escape");
      expect(card()).toBeNull();
      expect(modelShown()).toBe(c("menu.choose"));
      type(composer(), "Fix it");
      await click(button("Send"));
      expect(sentMessage(s.fr)).toEqual(spans(["Fix it", "typed"]));
      await tell(s, [...START, ...noKey(null)]);
      await be(s, "stopped");
      expect(cardTitle()).toBe(ANY);
      await click(button(c("key.notNow"), theCard()));
      expect(card()).toBeNull();
      expect(rowsShown()[0]).toContain("Fix the login redirect");
      expect(stopText()).toEqual([c("chat.noKeyAtAll")]);
      expect(ways()).toEqual([c("chat.addKey")]);
      expect(modelShown()).toBe(c("menu.choose"));
      await click(way(c("chat.addKey")));
      expect(cardTitle()).toBe(ANY);
      if (provider === "claude") {
        await click(choice(c("key.anthropic")));
      }
      await saveKey(provider === "claude" ? KEY_C : KEY_G);
      expect(text(theCard())).toContain(c("key.saved"));
      expect(s.fr.requests("chat.resume")).toEqual([]);
      await push(s, [s.dae.set({ keys: [provider] }), s.dae.move("c1", model)]);
      await click(button(c("chat.continue"), theCard()));
      expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
      expect(card()).toBeNull();
      expect(modelShown()).toBe(
        provider === "claude" ? "Sonnet 5.6" : "Helium",
      );
      expect(s.fr.requests("chat.setModel")).toEqual([]);
    },
  );

  test("an old chat on Gemini: its own card is for Gemini", async () => {
    const s = await win({ keys: [], events: START });
    await key("Escape");
    await tell(s, noKey("gemini"));
    await be(s, "stopped");
    expect(cardTitle()).toBe(c("key.titleGemini"));
    expect(theCard().querySelectorAll("input[type=radio]")).toHaveLength(0);
    expect(text(link())).toBe(c("key.get", { provider: "Gemini" }));
  });
});

describe("T-C5-15 a key in the wrong card (K3)", () => {
  const forGemini = (keys: ProviderId[] = ["claude"]) =>
    win({ model: keys.length === 0 ? null : SONNET, keys });

  test("a Claude key in Gemini's card, none stored: one button, which stores it as Claude's", async () => {
    const s = await win({ model: null, keys: [] });
    await saveKey(KEY_C);
    expect(cardError()).toBe(c("key.looksClaude"));
    expect(keysSent(s.fr)).toEqual([]);
    expect(hasButton(SAVE, theCard())).toBe(false);
    act(() => {
      keyField().focus();
    });
    act(() => {
      keyField().form?.requestSubmit();
    });
    await settle();
    expect(keysSent(s.fr)).toEqual([]);
    await click(button(c("key.saveClaude"), theCard()));
    expect(keysSent(s.fr)).toEqual([{ provider: "claude", key: KEY_C }]);
    expect(card()).toBeNull();
  });

  test("one is stored: the button says that it replaces it, and Gemini's key is still asked for", async () => {
    const s = await forGemini();
    await pick(c("menu.gemini"));
    const then = c("key.then", { model: c("menu.gemini") });
    expect(text(theCard())).toContain(then);
    await saveKey(` ${KEY_C} `);
    expect(cardError()).toBe(c("key.looksClaude"));
    expect(text(theCard())).not.toContain(then);
    expect(hasButton(c("key.saveClaude"), theCard())).toBe(false);
    expect(keysSent(s.fr)).toEqual([]);
    await click(button(c("key.replaceClaude"), theCard()));
    expect(s.fr.requests("chat.setModel")).toEqual([]);
    expect(keysSent(s.fr)).toHaveLength(1);
    expect(keysSent(s.fr)[0]).toMatchObject({ provider: "claude" });
    expect(cardTitle()).toBe(c("key.titleGemini"));
    expect(text(theCard())).toContain(c("key.savedClaude"));
    await saveKey(KEY_G);
    expect(s.fr.requests("chat.setModel")).toEqual([
      { chatId: "c1", model: HELIUM },
    ]);
    expect(card()).toBeNull();
  });

  test("a change in the field brings Save key back", async () => {
    const s = await forGemini();
    await pick(c("menu.gemini"));
    await saveKey(KEY_C);
    await enterKey(KEY_G);
    expect(cardError()).toBeNull();
    expect(text(theCard())).toContain(
      c("key.then", { model: c("menu.gemini") }),
    );
    expect(hasButton(c("key.replaceClaude"), theCard())).toBe(false);
    await click(button(SAVE, theCard()));
    expect(keysSent(s.fr)).toEqual([{ provider: "gemini", key: KEY_G }]);
  });

  test.each([
    ["Gemini's key", KEY_G],
    ["another maker's", ["sk", "proj", "canary-C5"].join("-")],
    ["no key", "hello"],
  ])("%s in Claude's card: what it isn't, and no button", async (_, value) => {
    const s = await win({ keys: ["gemini"] });
    refuseKey(s, "notAClaudeKey");
    await pick(c("menu.opus"));
    await saveKey(value);
    expect(cardError()).toBe(c("key.notClaude"));
    expect(buttons(theCard()).map(text)).toEqual([SAVE, c("key.notNow")]);
    expect(keyField().value).toBe("");
    n3Sweep(s.store, value);
    expect(s.fr.requests("chat.setModel")).toEqual([]);
  });

  test.each([
    ["an admin key", "claude", KEY_ADMIN],
    ["a login token", "claude", KEY_OAT],
    ["an admin key", "gemini", KEY_ADMIN],
    ["a login token", "gemini", KEY_OAT],
  ] as const)(
    "%s in %s's card: svapna needs an API key, and no button",
    async (_, provider, value) => {
      const s =
        provider === "claude"
          ? await win({ keys: ["gemini"] })
          : await forGemini();
      refuseKey(s, "notAnApiKey");
      await pick(c(provider === "claude" ? "menu.opus" : "menu.gemini"));
      await saveKey(value);
      expect(cardError()).toBe(c("key.notApi"));
      expect(buttons(theCard()).map(text)).toEqual([SAVE, c("key.notNow")]);
      n3Sweep(s.store, value);
    },
  );
});

test("T-C5-26 in a small window the field comes into view when the card opens, and again with an error", async () => {
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(700);
  const s = await win({ keys: ["gemini"] });
  await pick(c("menu.opus"));
  const boxes = [theCard(), must(theCard().querySelector("form"))];
  expect(boxes.map((box) => box.scrollTop)).toEqual([700, 700]);
  for (const box of boxes) {
    box.scrollTop = 0;
  }
  refuseKey(s, "notAClaudeKey");
  await saveKey("hello");
  expect(cardError()).toBe(c("key.notClaude"));
  expect(boxes.map((box) => box.scrollTop)).toEqual([700, 700]);
});

describe("T-C5-16 the key is never shown and doesn't stay (K4)", () => {
  const nowhere = (w: Win): void => {
    n3Sweep(w.store, KEY_C);
    expect(
      JSON.stringify(w.fr.calls.filter((call) => call.cmd !== "set_key")),
    ).not.toContain(KEY_C);
  };
  const open = async (): Promise<Win> => {
    const s = await win({ keys: ["gemini"] });
    await pick(c("menu.opus"));
    await enterKey(KEY_C);
    expect(keyField().type).toBe("password");
    expect(keyField().getAttribute("autocomplete")).toBe("off");
    expect(document.documentElement.outerHTML).not.toContain(KEY_C);
    expect(JSON.stringify(s.store.getSnapshot())).not.toContain(KEY_C);
    return s;
  };

  test("while it is being saved, and once it is stored", async () => {
    const s = await open();
    const held = s.fr.hold("set_key");
    await click(button(SAVE, theCard()));
    expect(keyField().value).toBe("");
    nowhere(s);
    held.resolve(undefined);
    await settle();
    expect(card()).toBeNull();
    nowhere(s);
  });

  test("a second press while it is being saved sends nothing", async () => {
    const s = await open();
    s.fr.hold("set_key");
    await click(button(SAVE, theCard()));
    await enterKey(KEY_C);
    await click(button(SAVE, theCard()));
    expect(keysSent(s.fr)).toHaveLength(1);
  });

  test("Escape, and a new card", async () => {
    const s = await open();
    await key("Escape");
    nowhere(s);
    await pick(c("menu.opus"));
    expect(keyField().value).toBe("");
    nowhere(s);
  });

  test.each([
    ["the store fails", () => rpcError(-32603, "internal")],
    ["the connection drops", () => disconnected()],
  ])("%s: the user is told to paste it again", async (_, error) => {
    const s = await open();
    const held = s.fr.hold("set_key");
    await click(button(SAVE, theCard()));
    if (error().message === "disconnected") {
      await drop(s);
    }
    held.reject(error());
    await settle();
    expect(cardError()).toBe(c("key.notStored"));
    expect(keyField().value).toBe("");
    expect(focused()).toBe(keyField());
    nowhere(s);
    await reconnect(s);
    expect(keysSent(s.fr)).toHaveLength(1);
    expect(s.fr.requests("chat.setModel")).toEqual([]);
  });

  test("a Claude key that waits in Gemini's card goes with the card", async () => {
    const s = await win({ keys: ["claude"], model: SONNET });
    await pick(c("menu.gemini"));
    await saveKey(KEY_C);
    expect(JSON.stringify(s.store.getSnapshot())).not.toContain(KEY_C);
    expect(document.documentElement.outerHTML).not.toContain(KEY_C);
    await key("Escape");
    nowhere(s);
  });
});

describe("T-C5-17 API keys: replacing and removing (K2)", () => {
  const row = (name: string): HTMLElement =>
    must(
      [...theCard().querySelectorAll<HTMLElement>("[role=group]")].find((g) =>
        text(g).startsWith(name),
      ),
    );
  const claude = () => row("Anthropic Claude");
  const gemini = () => row("Google Gemini");
  const ask = (provider: string) => c("keys.ask", { provider });
  const question = () => text(theCard().querySelector("[role=alertdialog] p"));

  test("both are listed with whether there is a key, never a part of it", async () => {
    const s = await win({ keys: ["gemini"] });
    await openKeys(s);
    expect(cardTitle()).toBe(c("keys.title"));
    expect(text(gemini())).toContain(c("keys.stored"));
    expect(buttons(gemini()).map(text)).toEqual([
      c("keys.replace"),
      c("keys.remove"),
    ]);
    expect(text(claude())).toContain(c("keys.none"));
    expect(buttons(claude()).map(text)).toEqual([c("keys.add")]);
    expect(focused()).toBe(button(c("keys.replace"), gemini()));
    await click(button(c("keys.close"), theCard()));
    expect(card()).toBeNull();
    expect(picksSent(s.fr)).toEqual([]);
  });

  test.each(["claude", "gemini"] as const)(
    "replace %s's: the new key goes to it, and the list comes back",
    async (provider) => {
      const s = await win();
      await openKeys(s);
      const mine = provider === "claude" ? claude : gemini;
      await click(button(c("keys.replace"), mine()));
      expect(cardTitle()).toBe(
        c(provider === "claude" ? "key.titleClaude" : "key.titleGemini"),
      );
      expect(text(theCard())).toContain(c("key.replaces"));
      await key("Escape");
      expect(cardTitle()).toBe(c("keys.title"));
      await click(button(c("keys.replace"), mine()));
      await saveKey(provider === "claude" ? KEY_C : KEY_G);
      expect(keysSent(s.fr)).toMatchObject([{ provider }]);
      expect(cardTitle()).toBe(c("keys.title"));
    },
  );

  test("removing asks once, with the focus on Cancel, and says what stops", async () => {
    const s = await win({ dreams: { enabled: true, agreed: ["gemini"] } });
    await openKeys(s);
    await click(button(c("keys.remove"), claude()));
    expect(question()).toBe(ask("Claude"));
    expect(text(focused())).toBe(c("keys.no"));
    await key("Enter");
    expect(theCard().querySelector("[role=alertdialog]")).toBeNull();
    await click(button(c("keys.remove"), gemini()));
    expect(question()).toBe(
      `${ask("Gemini")} ${c("keys.askJobs", {
        provider: "Gemini",
        jobs: `${c("keys.jobChecks")}, ${c("keys.jobEnd")} and ${c("keys.jobDreams")}`,
      })}`,
    );
    await key("Escape");
    expect(cardTitle()).toBe(c("keys.title"));
    expect(theCard().querySelector("[role=alertdialog]")).toBeNull();
    expect(picksSent(s.fr)).toEqual([]);
    await key("Escape");
    expect(card()).toBeNull();
  });

  test("the jobs on Claude are named too, once they run there", async () => {
    const s = await win({
      released: ALL_JOBS,
      picked: { endCheck: SONNET, autoChecks: HELIUM },
    });
    await openKeys(s);
    await click(button(c("keys.remove"), claude()));
    expect(question()).toBe(
      `${ask("Claude")} ${c("keys.askJobs", { provider: "Claude", jobs: c("keys.jobEnd") })}`,
    );
  });

  test("removed: one request, the menu says needs a key, and the text and the run stay", async () => {
    const s = await win({ model: SONNET, info: { state: "running" } });
    const box = fillBox(s);
    await openKeys(s);
    await click(button(c("keys.remove"), claude()));
    await click(button(c("keys.yes"), theCard()));
    expect(s.fr.requests("provider.removeKey")).toEqual([
      { provider: "claude" },
    ]);
    expect(text(claude())).toContain(c("keys.none"));
    await click(button(c("keys.close"), theCard()));
    await openMenu();
    expect(line(c("menu.opus")).hint).toBe(c("menu.needsKey"));
    expect(line(c("menu.sonnet")).hint).toBe(c("menu.needsKey"));
    expect(line(c("menu.gemini")).hint).toBeNull();
    await key("Escape");
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    expectBox(s, box);
  });

  test("another window removes it: the open menu says so", async () => {
    const s = await win();
    await openMenu();
    await push(s, [s.dae.set({ keys: ["gemini"] })]);
    expect(line(c("menu.opus")).hint).toBe(c("menu.needsKey"));
    expect(menu()).not.toBeNull();
  });

  test("it can't be removed, twice pressed, or the connection drops: the key stays listed", async () => {
    const s = await win();
    await openKeys(s);
    await click(button(c("keys.remove"), claude()));
    const held = s.fr.hold("provider.removeKey");
    await click(button(c("keys.yes"), theCard()));
    await click(button(c("keys.yes"), theCard()));
    expect(s.fr.requests("provider.removeKey")).toHaveLength(1);
    held.reject(rpcError(-32603));
    await settle();
    expect(theCard().querySelector(".ask-error")).not.toBeNull();
    expect(question()).toBe(ask("Claude"));
    const again = s.fr.hold("provider.removeKey");
    await click(button(c("keys.yes"), theCard()));
    await drop(s);
    again.reject(disconnected());
    await settle();
    expect(button(c("keys.yes"), theCard()).disabled).toBe(true);
    await reconnect(s);
    expect(s.fr.requests("provider.removeKey")).toHaveLength(2);
    expect(button(c("keys.yes"), theCard()).disabled).toBe(false);
    await click(button(c("keys.no"), theCard()));
    expect(text(claude())).toContain(c("keys.stored"));
  });

  test("the last key goes: no card comes by itself, and every line needs a key", async () => {
    const s = await win({ keys: ["gemini"] });
    await openKeys(s);
    await click(button(c("keys.remove"), gemini()));
    await click(button(c("keys.yes"), theCard()));
    await click(button(c("keys.close"), theCard()));
    expect(card()).toBeNull();
    await openMenu();
    expect(line(c("menu.gemini")).hint).toBe(c("menu.needsKey"));
  });
});

describe("T-C5-18 a run stops for a key (W5, C3 K6)", () => {
  const events: ChatEvent[] = [...START, ...noKey("claude")];

  test("in another chat: no card and no focus taken there; it opens with its chat, for Claude", async () => {
    const s = await win({
      model: HELIUM,
      others: [infoOf("c2", SONNET, { state: "running" })],
      keys: ["gemini"],
    });
    const box = fillBox(s);
    await push(s, [
      {
        kind: "notification",
        method: "chat.stateChanged",
        params: {
          chatId: "c2",
          state: "stopped",
          lastSeq: 4,
          pendingAsk: false,
        },
      },
    ]);
    expect(card()).toBeNull();
    expect(focused()).toBe(composer());
    expectBox(s, box);
    await openChat(s, "c2");
    await tell(s, events, "c2");
    expect(cardTitle()).toBe(c("key.titleClaude"));
    expect(text(theCard())).toContain(c("key.needs", { provider: "Claude" }));
    await saveKey(KEY_C);
    expect(text(theCard())).toContain(c("key.saved"));
    expect(s.fr.requests("chat.resume")).toEqual([]);
    await click(button(c("chat.continue"), theCard()));
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c2" }]);
    expect(keysSent(s.fr)).toEqual([{ provider: "claude", key: KEY_C }]);
  });

  test("a card closed after the key is saved leaves Continue in the chat", async () => {
    const s = await win({
      model: SONNET,
      keys: ["gemini"],
      info: { state: "stopped" },
      events,
    });
    await key("Escape");
    expect(stopText()).toEqual([c("chat.noKey", { provider: "Claude" })]);
    await click(way(c("chat.addKey")));
    await saveKey(KEY_C);
    await key("Escape");
    expect(card()).toBeNull();
    expect(stopText()).toEqual([c("key.saved")]);
    expect(ways()).toEqual([c("chat.continue")]);
    await click(way(c("chat.continue")));
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
  });

  test("a rejected key says rejected, and after its replacement Continue is there", async () => {
    await win({
      model: OPUS,
      info: { state: "stopped" },
      events: [...START, ...noKey("claude", "keyRejected")],
    });
    expect(cardTitle()).toBe(c("key.titleClaude"));
    expect(text(theCard())).toContain(c("key.replaces"));
    await key("Escape");
    expect(stopText()).toEqual([
      c("chat.badKey", { who: "Anthropic", provider: "Claude" }),
    ]);
    expect(ways()).toEqual([c("chat.replaceKey")]);
    await click(way(c("chat.replaceKey")));
    await saveKey(KEY_C);
    expect(text(theCard())).toContain(c("key.saved"));
  });

  test("a card that was closed doesn't come back by itself", async () => {
    const s = await win({
      model: SONNET,
      keys: ["gemini"],
      info: { state: "stopped" },
      events,
    });
    await key("Escape");
    await turn();
    await openMenu();
    await key("Escape");
    expect(card()).toBeNull();
    await drop(s);
    await reconnect(s);
    expect(card()).toBeNull();
  });

  test("a stop that has nothing to do with keys opens no card", async () => {
    await win({
      info: { state: "stopped" },
      events: [...START, ...stopped("quotaExhausted")],
    });
    expect(card()).toBeNull();
  });
});
