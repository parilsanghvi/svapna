// @vitest-environment jsdom
// Dreams on another provider (claude5-window-tests.md T-C5-10, 32), written by the test agent.
import { describe, expect, test, vi } from "vitest";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import { c } from "./claude5-copy";
import {
  ALL_JOBS,
  HELIUM,
  KEY_C,
  OPUS,
  SONNET,
  START,
  type Win,
  button,
  buttons,
  card,
  cardTitle,
  click,
  dreamSettings,
  drop,
  expectBox,
  fillBox,
  focused,
  jobHintOf,
  key,
  line,
  message,
  modelShown,
  must,
  notesOf,
  openMenu,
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
import { w } from "./d10b-copy";
import {
  disconnected,
  push,
  rpcError,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const DREAMS = c("menu.dreams");
const G = c("menu.gemini");
const S = c("menu.sonnet");
const READS = w("CS2.reads");
const ON = { enabled: true, agreed: ["gemini"] };
const ON_CLAUDE: Partial<DreamSettingsResult> = {
  enabled: true,
  agreed: ["claude"],
  providers: ["claude"],
  models: { dream: SONNET, dreamSkeptic: SONNET },
};
const chatCard = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".dream-card");
const readable = (el: Element | null): string => {
  expect(el?.closest("[hidden], [aria-hidden=true], details:not([open])")).toBe(
    null,
  );
  return text(el);
};
// CS1: a press so soon after the question was drawn doesn't count.
const later = (): void => {
  const at = performance.now() + 5000;
  vi.spyOn(performance, "now").mockReturnValue(at);
};

interface Way {
  name: string;
  dreams: Partial<DreamSettingsResult>;
  picked: string;
  to: string;
  toName: string;
  provider: string;
  from: string;
  title: string;
  yes: string;
  no: string;
}
const TO_CLAUDE: Way = {
  name: "from Gemini to Claude",
  dreams: ON,
  picked: HELIUM,
  to: SONNET,
  toName: S,
  provider: "claude",
  from: G,
  title: w("CS2.pick.title", "Claude"),
  yes: w("CS2.use", "Claude"),
  no: w("CS2.stay", "Gemini"),
};
const TO_GEMINI: Way = {
  name: "from Claude to Gemini",
  dreams: ON_CLAUDE,
  picked: SONNET,
  to: HELIUM,
  toName: G,
  provider: "gemini",
  from: S,
  title: w("CS2.pick.title", "Gemini"),
  yes: w("CS2.use", "Gemini"),
  no: w("CS2.stay", "Claude"),
};

const asked = async (way: Way, more: Partial<DreamSettingsResult> = {}) => {
  const s = await win({
    released: ALL_JOBS,
    picked: { dreams: way.picked },
    dreams: { ...way.dreams, ...more },
  });
  refuse(s, "models.set", "needsYes");
  await pickJob(DREAMS, way.toName);
  return s;
};

describe.each([TO_CLAUDE, TO_GEMINI])(
  "T-C5-10 a pick of a provider without a yes, $name (W8)",
  (way) => {
    test("the card names the provider, the model, its price and the most, and what dreams read", async () => {
      const s = await asked(way);
      expect(s.fr.requests("models.set")).toEqual([
        { job: "dreams", model: way.to },
      ]);
      expect(cardTitle()).toBe(way.title);
      const said = readable(theCard());
      expect(said).toContain(w("CS2.pick.lead", way.from, way.toName));
      expect(said).toContain(READS);
      const isClaude = way.provider === "claude";
      expect(said).toContain(
        isClaude
          ? w("CS3.cost", "$0.80", way.toName, "31 Dec 2026")
          : w("CS3.cost", "$0.22 to $0.45", way.toName, "27 Dec 2026"),
      );
      expect(said).toContain(
        w("CS2.limit.standard", "150,000", isClaude ? "$1.50" : "about $1.13"),
      );
      expect(said.includes(w("CS2.noNight"))).toBe(isClaude);
      expect(buttons(theCard()).map(text)).toEqual([way.yes, way.no]);
      expect(focused()?.tagName).toBe("H2");
      await key("Enter");
      expect(s.fr.requests("dream.consent")).toEqual([]);
    });

    test("until the yes the menu shows the old model, not as pending", async () => {
      const s = await asked(way);
      await openMenu();
      expect(line(DREAMS).hint).toBe(way.from);
      expect(s.store.getSnapshot().models.pendingJobs).toEqual({});
    });

    test.each(["the second button", "Escape"])(
      "%s: nothing is sent, and dreams stay where they are",
      async (by) => {
        const s = await asked(way);
        if (by === "Escape") {
          await key("Escape");
        } else {
          await click(button(way.no, theCard()));
        }
        expect(card()).toBeNull();
        expect(s.fr.requests("dream.consent")).toEqual([]);
        expect(s.fr.requests("models.set")).toHaveLength(1);
        expect(await jobHintOf(DREAMS)).toBe(way.from);
      },
    );

    test("the yes: one answer with the model in it, and the menu shows it", async () => {
      const s = await asked(way);
      const box = fillBox(s);
      const held = s.fr.hold("dream.consent");
      await click(button(way.yes, theCard()));
      await click(button(way.yes, theCard()));
      expect(s.fr.requests("dream.consent")).toEqual([
        {
          enabled: true,
          providers: [way.provider],
          keepAwake: false,
          model: way.to,
        },
      ]);
      s.fr.on("dream.settings", () =>
        dreamSettings(way === TO_CLAUDE ? ON_CLAUDE : ON),
      );
      held.resolve({});
      await push(s, [s.dae.setJob("dreams", way.to)]);
      expect(card()).toBeNull();
      expect(await jobHintOf(DREAMS)).toBe(way.toName);
      expect(s.fr.requests("models.set")).toHaveLength(1);
      expect(modelShown()).toBe("Helium");
      expectBox(s, box);
    });

    test("the yes can't be stored: the card stays and says so", async () => {
      const s = await asked(way);
      s.fr.on("dream.consent", () => Promise.reject(rpcError(-32603)));
      await click(button(way.yes, theCard()));
      expect(text(theCard())).toContain(w("CS1.failed"));
      expect(await Promise.resolve(cardTitle())).toBe(way.title);
    });

    test("the connection drops with the card open: nothing goes out by itself", async () => {
      const s = await asked(way);
      await drop(s);
      if (card() !== null) {
        await click(button(way.yes, theCard()));
      }
      await reconnect(s);
      expect(s.fr.requests("dream.consent")).toEqual([]);
      expect(s.fr.requests("models.set")).toHaveLength(1);
      expect(s.dae.jobs.dreams.picked).toBe(way.picked);
    });

    test("another limit: the most is worked out from it", async () => {
      await asked(way, { nightlyTokens: 100_000 });
      const said = text(theCard());
      const most = way.provider === "claude" ? "$1.00" : "$0.75";
      expect(said).toContain(w("CS2.limit.standard", "100,000", most));
      expect(said).not.toMatch(/\$1\.[1-9]/);
    });
  },
);

describe("T-C5-10 the other ways a pick for dreams goes", () => {
  test("a provider with a yes: no card", async () => {
    const s = await win({
      released: ALL_JOBS,
      dreams: { enabled: true, agreed: ["gemini", "claude"] },
    });
    await pickJob(DREAMS, S);
    expect(card()).toBeNull();
    expect(await jobHintOf(DREAMS)).toBe(S);
    expect(s.fr.requests("dream.consent")).toEqual([]);
  });

  test.each([
    [G, HELIUM, "gemini"],
    [S, SONNET, "claude"],
  ])(
    "while dreams are off, a pick of %s opens the whole first question",
    async (name, model, provider) => {
      const s = await win({
        released: ALL_JOBS,
        dreams: { enabled: false, agreed: [] },
      });
      await pickJob(DREAMS, name);
      expect(picksSent(s.fr)).toEqual([]);
      expect(cardTitle()).toBe(w("CS1.title"));
      const said = text(theCard());
      for (const words of [
        w("CS2.lead"),
        READS,
        w(
          "CS2.sends",
          provider === "claude" ? "Anthropic Claude" : "Google Gemini",
        ),
        w("CS2.when"),
        w("CS2.typedOnly"),
        w("CS2.windows"),
        w("CS1.keepAwake"),
      ]) {
        expect(said).toContain(words);
      }
      later();
      await click(button(w("CS1.on"), theCard()));
      expect(s.fr.requests("dream.consent")).toEqual([
        { enabled: true, providers: [provider], keepAwake: false, model },
      ]);
      expect(card()).toBeNull();
    },
  );

  test("Keep dreams off is a no, and names no model", async () => {
    const s = await win({
      released: ALL_JOBS,
      dreams: { enabled: false, agreed: [] },
    });
    await pickJob(DREAMS, S);
    await click(button(w("CS1.no"), theCard()));
    expect(s.fr.requests("dream.consent")).toMatchObject([{ enabled: false }]);
    expect(s.fr.requests("dream.consent")[0]).not.toHaveProperty("model");
    expect(s.fr.requests("models.set")).toEqual([]);
  });

  test("never answered: the first question too, once the daemon asks for a yes", async () => {
    const s = await win({ released: ALL_JOBS, dreams: {} });
    refuse(s, "models.set", "needsYes");
    await pickJob(DREAMS, S);
    expect(cardTitle()).toBe(w("CS1.title"));
    expect(s.fr.requests("dream.consent")).toEqual([]);
  });

  test("the key first, then the question", async () => {
    const s = await win({
      released: ALL_JOBS,
      keys: ["gemini"],
      dreams: ON,
    });
    refuse(s, "models.set", "needsYes");
    await pickJob(DREAMS, S);
    expect(text(theCard())).toContain(
      c("key.thenDreams", { provider: "Claude" }),
    );
    await saveKey(KEY_C);
    await turn();
    expect(cardTitle()).toBe(TO_CLAUDE.title);
    expect(picksSent(s.fr)).toEqual(["set_key", "models.set"]);
  });

  test("the key of a provider with a yes: dreams move, and the card says so", async () => {
    const s = await win({
      released: ALL_JOBS,
      keys: ["gemini"],
      dreams: { enabled: true, agreed: ["gemini", "claude"] },
    });
    await pickJob(DREAMS, S);
    expect(text(theCard())).toContain(
      c("key.thenDreamsYes", { provider: "Claude" }),
    );
    await saveKey(KEY_C);
    expect(card()).toBeNull();
    expect(s.dae.jobs.dreams.picked).toBe(SONNET);
  });

  test("the pick is lost with the connection: no card, and no yes", async () => {
    const s = await win({ released: ALL_JOBS, dreams: ON });
    const held = s.fr.hold("models.set");
    await pickJob(DREAMS, S);
    await drop(s);
    held.reject(disconnected());
    await settle();
    await reconnect(s);
    expect(card()).toBeNull();
    expect(s.fr.requests("dream.consent")).toEqual([]);
  });
});

describe("T-C5-32 everybody reads what dreams read (W8)", () => {
  const first = (dreams: Partial<DreamSettingsResult>, keys?: "claude") =>
    win({
      dreams: { ask: true, ...dreams },
      ...(keys !== undefined && { keys: [keys], model: SONNET }),
    });

  test.each<[string, Partial<DreamSettingsResult>]>([
    ["the first card for Gemini", {}],
    ["the first card for Claude", { ...ON_CLAUDE, enabled: null, agreed: [] }],
    ["the card that config.toml caused", { ...ON_CLAUDE, agreed: ["gemini"] }],
  ])("%s", async (_, dreams) => {
    await first(dreams);
    expect(readable(chatCard())).toContain(READS);
    expect(must(chatCard()).querySelector("[title]")).toBeNull();
  });

  test("the card that config.toml caused: both answers, and staying sets the old provider's model", async () => {
    const s = await win({
      dreams: { ...ON_CLAUDE, agreed: ["gemini"], ask: true },
      picked: { dreams: SONNET },
      released: ALL_JOBS,
    });
    const at = must(chatCard());
    expect(text(at)).toContain(
      w("CS2.otherProvider.instead", "Anthropic Claude", "Google Gemini"),
    );
    expect(buttons(at).map(text)).toEqual([TO_CLAUDE.yes, TO_CLAUDE.no]);
    await click(button(TO_CLAUDE.no, at));
    expect(picksSent(s.fr)).toEqual([]);
    later();
    await click(button(TO_CLAUDE.no, at));
    expect(s.fr.requests("models.set")).toEqual([
      { job: "dreams", model: HELIUM },
    ]);
    expect(s.fr.requests("dream.consent")).toEqual([]);
  });

  test("the yes on it is for Claude alone, and names no picked model", async () => {
    const s = await win({
      dreams: { ...ON_CLAUDE, agreed: ["gemini"], ask: true },
      picked: { dreams: SONNET },
      released: ALL_JOBS,
    });
    later();
    await click(button(TO_CLAUDE.yes, must(chatCard())));
    expect(s.fr.requests("dream.consent")).toEqual([
      { enabled: true, providers: ["claude"], keepAwake: false },
    ]);
  });

  test.each<[string, Partial<DreamSettingsResult>, boolean]>([
    ["a yes to Gemini long ago", ON, true],
    ["dreams turned off", { enabled: false }, true],
    ["no dreams on Claude yet", ON, false],
  ])(
    "the menu, %s: beside the dreams line, with no card",
    async (_, dreams, isReleased) => {
      const s = await win({
        dreams,
        released: isReleased ? ALL_JOBS : [],
        events: [...START, ...message({ text: "Done." })],
      });
      expect(card()).toBeNull();
      expect(chatCard()).toBeNull();
      await openMenu();
      expect(notesOf()).toEqual([READS]);
      expect(line(DREAMS).el.nextElementSibling?.textContent).toBe(READS);
      expect(picksSent(s.fr)).toEqual([]);
    },
  );

  test("a build without dreams has neither the line nor the sentence", async () => {
    const s: Win = await win({ model: OPUS });
    await openMenu();
    expect(notesOf()).toEqual([]);
    expect(s.store.getSnapshot().dreams.on).toBe(false);
  });
});
