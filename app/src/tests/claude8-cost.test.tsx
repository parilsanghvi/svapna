// @vitest-environment jsdom
// What dreams cost on each model, and a dream whose arguing side has no yes (claude8-dreams-tests.md T-C8-28 to 30), written by the test agent.
import { describe, expect, test } from "vitest";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import { w } from "./d10b-copy";
import {
  type SD,
  SET_ASK,
  SET_ON,
  button,
  dch,
  dst,
  hasButton,
  hides,
  main,
  morning,
  openD,
  openDP,
  rx,
  see,
  sent,
  settleCard,
  shows,
  tap,
  text,
  theCard,
  theNote,
  useD10bEnv,
} from "./d10b-fixtures";
import { PRICES } from "./dream-prices";

useD10bEnv(["pick_folder"]);

const HELIUM = "gemini-helium";
const SONNET = "claude-sonnet-5-6";
const OPUS = "claude-opus-5-6";
const FABLE = "claude-fable-5-2";
const NAME: Record<string, string> = {
  [HELIUM]: "Gemini Helium",
  [SONNET]: "Claude Sonnet 5.6",
  [OPUS]: "Claude Opus 5.6",
};
const NO_NIGHT =
  "Claude has no cheaper night rate, so a dream costs more there than on Gemini.";
const READS =
  "Dreams read all chats of all projects, whichever model held them.";

const providerOf = (model: string): string =>
  model.startsWith("claude-") ? "claude" : "gemini";
const FULL: Record<string, string> = {
  gemini: "Google Gemini",
  claude: "Anthropic Claude",
};
const on = (
  dream: string,
  skeptic = dream,
  more: Partial<DreamSettingsResult> = {},
): DreamSettingsResult => ({
  ...SET_ASK,
  models: { dream, dreamSkeptic: skeptic },
  providers: [...new Set([dream, skeptic].map(providerOf))],
  ...more,
});

async function atCard(settings: DreamSettingsResult): Promise<SD> {
  const s = await openD({ open: "c1", world: { settings } });
  await settleCard();
  return s;
}
// Every sum of money that is said, in order.
const sums = (el: Element): number[] =>
  [...text(el).matchAll(/\$([\d,]+\.\d\d)/g)].map((m) =>
    Number((m[1] ?? "").replaceAll(",", "")),
  );

type Row = [
  name: string,
  settings: DreamSettingsResult,
  model: string,
  usual: string,
  asOf: string,
  tokens: string,
  most: string,
];
const LOW = "$0.22 to $0.45";
const DEC27 = "27 Dec 2026";
const DEC31 = "31 Dec 2026";
const known: Row[] = [
  ["Sonnet", on(SONNET), SONNET, "$0.80", DEC31, "150,000", "$1.50"],
  ["Opus", on(OPUS), OPUS, "$1.60", DEC31, "150,000", "$3.00"],
  ["Helium", on(HELIUM), HELIUM, LOW, DEC27, "150,000", "about $1.13"],
  [
    "Sonnet reads and Opus argues",
    on(SONNET, OPUS),
    OPUS,
    "$1.60",
    DEC31,
    "150,000",
    "$3.00",
  ],
  [
    "Helium reads and Sonnet argues",
    on(HELIUM, SONNET),
    SONNET,
    "$0.80",
    DEC31,
    "150,000",
    "$1.50",
  ],
  [
    "Sonnet reads and Helium argues",
    on(SONNET, HELIUM),
    SONNET,
    "$0.80",
    DEC31,
    "150,000",
    "$1.50",
  ],
  [
    "the highest limit on Sonnet",
    on(SONNET, SONNET, { nightlyTokens: 5_000_000 }),
    SONNET,
    "$0.80",
    DEC31,
    "5,000,000",
    "$50.00",
  ],
  [
    "the highest limit on Opus",
    on(OPUS, OPUS, { nightlyTokens: 5_000_000 }),
    OPUS,
    "$1.60",
    DEC31,
    "5,000,000",
    "$100.00",
  ],
];

describe("T-C8-29 the numbers on the card", () => {
  test.each(known)("%s", async (_, settings, model, usual, asOf, n, most) => {
    await atCard(settings);
    const card = theCard();
    shows(
      card,
      w("CS3.cost", usual, NAME[model] ?? model, asOf),
      w("CS2.limit.standard", n, most),
      READS,
    );
    for (const provider of settings.providers) {
      shows(card, FULL[provider] ?? provider);
    }
    const isOnClaude = settings.models.dream.startsWith("claude-");
    (isOnClaude ? shows : hides)(card, NO_NIGHT);
  });

  test.each([
    ["Fable, set by hand", on(FABLE)],
    ["a typed name", on("claude-something-new")],
    ["Sonnet with a model without a price", on(SONNET, FABLE)],
    ["a model without a price with Opus", on(FABLE, OPUS)],
  ])("no price is known: %s", async (_, settings) => {
    await atCard(settings);
    shows(
      theCard(),
      w("CS3.priceUnknown", "80,000"),
      w("CS2.limit", "150,000"),
      NO_NIGHT,
      READS,
    );
    expect(text(theCard())).not.toContain("$");
  });

  test.each([SONNET, OPUS, HELIUM, FABLE])(
    "the card names the model: %s",
    async (model) => {
      await atCard(on(model));
      shows(theCard(), NAME[model] ?? model);
      const line = w("CS2.model", NAME[model] ?? model);
      (model === FABLE ? shows : hides)(theCard(), line);
    },
  );

  test.each([
    [SONNET, HELIUM],
    [HELIUM, SONNET],
    [SONNET, OPUS],
  ])("the card names both models: %s and %s", async (dream, skeptic) => {
    await atCard(on(dream, skeptic));
    shows(
      theCard(),
      w("CS2.model.two", NAME[dream] ?? dream, NAME[skeptic] ?? skeptic),
    );
  });

  test("a limit of 0 costs nothing on Claude either, and no night rate is spoken of", async () => {
    await atCard(on(SONNET, SONNET, { nightlyTokens: 0 }));
    shows(theCard(), w("CS2.model", "Claude Sonnet 5.6"), w("CS3.zero"), READS);
    hides(theCard(), NO_NIGHT);
    expect(text(theCard())).not.toContain("$");
  });

  test("a limit of 1 costs a cent at most", async () => {
    await atCard(on(SONNET, SONNET, { nightlyTokens: 1 }));
    expect(sums(theCard()).at(-1)).toBe(0.01);
  });

  test("the limit changes while the card is open", async () => {
    const s = await atCard(on(SONNET));
    s.d.settings = on(SONNET, SONNET, { nightlyTokens: 400_000 });
    await dch(s);
    shows(theCard(), w("CS2.limit.standard", "400,000", "$4.00"));
    hides(theCard(), "$1.50");
  });

  test("the numbers are the daemon's, not the window's own", async () => {
    const prices = PRICES.map((price) => ({
      ...price,
      usualLow: 37,
      usualHigh: 37,
      output: 1234,
      asOf: "1 Mar 2027",
    }));
    await atCard(on(SONNET, SONNET, { prices }));
    shows(
      theCard(),
      w("CS3.cost", "$0.37", "Claude Sonnet 5.6", "1 Mar 2027"),
      w("CS2.limit.standard", "150,000", "about $1.86"),
    );
  });
});

describe("T-C8-29 and P4: another model of the same provider in the settings", () => {
  test("no card, and the price lines have the new numbers", async () => {
    const agreed = { enabled: true, ask: false, agreed: ["claude"] };
    const s = await openD({
      world: { settings: { ...SET_ON, ...on(SONNET, SONNET, agreed) } },
    });
    await openDP();
    const foot = () => see(w("CS3.title"));
    shows(foot(), w("CS2.limit.standard", "150,000", "$1.50"));
    s.d.settings = { ...SET_ON, ...on(OPUS, OPUS, agreed) };
    await dch(s);
    shows(
      foot(),
      w("CS3.cost", "$1.60", "Claude Opus 5.6", DEC31),
      w("CS2.limit.standard", "150,000", "$3.00"),
    );
    expect(document.querySelector(".dream-card")).toBeNull();
  });
});

describe("T-C8-30 a usual night never costs more than the most", () => {
  test.each([
    ["10,000 tokens on Sonnet", on(SONNET, SONNET, { nightlyTokens: 10_000 })],
    ["1 token on Opus", on(OPUS, OPUS, { nightlyTokens: 1 })],
    ["20,000 tokens on Helium", on(HELIUM, HELIUM, { nightlyTokens: 20_000 })],
  ])("%s", async (_, settings) => {
    await atCard(settings);
    const said = sums(theCard());
    const most = said.pop() ?? 0;
    expect(said.length).toBeGreaterThan(0);
    for (const usual of said) {
      expect(usual, text(theCard())).toBeLessThanOrEqual(most);
    }
  });
});

describe("T-C8-20 the note says nothing of a cheaper rate on Claude", () => {
  const cost = (model: string) => ({
    model,
    input: 1_200,
    output: 30,
    standard: 2,
  });

  test.each([SONNET, OPUS, FABLE])("a night on %s", async (model) => {
    await openD(morning({ cost: [cost(model)] }));
    shows(theNote(), rx("NT6.tokens", model, "1,200", "30"));
    hides(theNote(), "standard price");
  });

  test("a night on both: only Gemini's calls are spoken of", async () => {
    await openD(morning({ cost: [cost(HELIUM), cost(SONNET)] }));
    const said = text(theNote());
    expect(said.split("standard price")).toHaveLength(2);
    expect(said.indexOf("standard price")).toBeLessThan(said.indexOf(SONNET));
  });
});

// The yes to the model that reads is enough to dream (As built, X4).
describe("T-C8-28 the arguing side has no yes yet", () => {
  const half = on(SONNET, HELIUM, { enabled: true, agreed: ["claude"] });

  test("the card still asks for the second provider", async () => {
    await openD({ world: { settings: half } });
    await openDP();
    await settleCard();
    shows(
      theCard(),
      w("CS2.otherProvider", FULL.gemini ?? "", FULL.claude ?? ""),
    );
  });

  test("a dream that runs is shown, and can be stopped", async () => {
    const s = await openD({ world: { settings: half } });
    await openDP();
    await dst(s, { state: "running", step: "read" });
    shows(main(), w("DP4.step.reading"));
    expect(hasButton(w("DP4.stop"), main())).toBe(true);
    await tap(button(w("DP4.stop"), main()));
    expect(sent(s, "dream.stop")).toEqual([{}]);
  });
});
