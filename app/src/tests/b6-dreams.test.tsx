// @vitest-environment jsdom
// Dreams and a daily limit in the window: why none runs, what the note says, and the way to the limit (usage-and-limits-tests.md T-USE-42, 47, 69), written by the test agent.
import { beforeEach, describe, expect, test } from "vitest";
import type { DreamNotDone } from "../generated/DreamNotDone";
import type { DreamNowRefusal } from "../generated/DreamNowRefusal";
import type { DreamSize } from "../generated/DreamSize";
import type { ProviderId } from "../generated/ProviderId";
import { must } from "./a4-fixtures";
import { w } from "./d10b-copy";
import {
  NOTE,
  type OptsD,
  type SD,
  SET_ASK,
  button,
  command,
  dst,
  entry,
  focused,
  hasButton,
  hides,
  main,
  noteOf,
  openD,
  openDP,
  openNight,
  see,
  sent,
  shows,
  tap,
  text,
  theCard,
  useD10bEnv,
} from "./d10b-fixtures";
import {
  Meter,
  NAME,
  TF,
  USAGE,
  field,
  held,
  spent,
  usagePage,
  useUsageEnv,
} from "./b6-fixtures";
import { BOTH } from "./claude5-fixtures";
import { note, push } from "./harness";

useD10bEnv();
useUsageEnv();

let m = new Meter();
beforeEach(() => {
  m = new Meter();
  m.of.claude = held();
});

const SIZE: DreamSize = { needed: 34_000, share: 20_000 };
const WORDS: Record<
  "dailyLimit" | "limitUnreadable" | "limitTooSmall",
  (p: ProviderId) => string
> = {
  dailyLimit: (p) => w("RU3.dailyLimit", NAME[p]),
  limitUnreadable: (p) => w("RU3.limitUnreadable", NAME[p]),
  limitTooSmall: (p) => w("RU3.limitTooSmall", NAME[p]),
};
const SIZED = (p: ProviderId) =>
  `${WORDS.limitTooSmall(p)} ${w("RU3.limitSize", "34,000", NAME[p], "20,000")}`;

const now = (): HTMLElement => see(w("DP4.title"), main());
const told = async (o: OptsD = {}): Promise<SD> => {
  const s = await openD({
    ...o,
    answer: { ...o.answer, "usage.get": () => m.get() },
  });
  await push(s, [note("usage.totals", m.totals())]);
  return s;
};

describe("T-USE-42 why no dream runs now (D5c, D8)", () => {
  const ROWS: [DreamNowRefusal, DreamSize | undefined, typeof SIZED][] = [
    ["dailyLimit", undefined, WORDS.dailyLimit],
    ["limitUnreadable", undefined, WORDS.limitUnreadable],
    ["limitTooSmall", undefined, WORDS.limitTooSmall],
    ["limitTooSmall", SIZE, SIZED],
  ];
  describe.each(BOTH)("%s", (provider) => {
    test.each(ROWS)("%s, measured: %j", async (why, size, words) => {
      spent(provider)(m);
      const s = await told({
        answer: {
          "dream.now": () => ({
            started: false,
            why,
            provider,
            ...(size !== undefined && { size }),
          }),
        },
      });
      await openDP();
      await tap(button(w("DP5.now"), now()));
      shows(now(), words(provider));
      if (why === "limitTooSmall") {
        hides(now(), "midnight");
      }
      if (size === undefined) {
        hides(now(), "needs room for");
      }
      expect(sent(s, "dream.now")).toEqual([{}]);
      await tap(button(w("RU3.changeDailyLimit"), now()));
      expect(focused()).toBe(field(provider, "calls"));
      expect(sent(s, "usage.setLimits")).toEqual([]);
      await tap(button("Back", usagePage()));
      expect(USAGE()).toBeNull();
      expect(hasButton(w("DP5.now"), main()) || text(now()) !== "").toBe(true);
    });

    test.each(["waiting", "paused"] as const)(
      "%s for it: the same words and the same button",
      async (state) => {
        spent(provider)(m);
        const s = await told();
        await openDP();
        await dst(s, { state, why: "dailyLimit", provider });
        shows(now(), WORDS.dailyLimit(provider));
        await tap(button(w("RU3.changeDailyLimit"), now()));
        expect(focused()).toBe(field(provider, "calls"));
      },
    );
  });

  test("config.toml can't be read, which hides the yes too: its words come, no consent card, and the way leads to the words on the page", async () => {
    m.config = "unreadable";
    const s = await told({
      world: { settings: SET_ASK },
      answer: {
        "dream.now": () => ({
          started: false,
          why: "limitUnreadable",
          provider: "gemini",
        }),
      },
    });
    await command("/dream now");
    shows(now(), WORDS.limitUnreadable("gemini"));
    await tap(button(w("RU3.changeDailyLimit"), now()));
    expect(text(focused())).toBe(TF);
    expect(sent(s, "dream.consent")).toEqual([]);
    expect(theCard).toThrow();
  });
});

describe("T-USE-69 what the note says (D5d, D8)", () => {
  const LINES: [DreamNotDone["why"], DreamSize | undefined, typeof SIZED][] = [
    ["dailyShare", undefined, (p) => w("NT2.notDone.dailyShare", NAME[p])],
    ["dailyLimit", undefined, (p) => w("NT2.notDone.dailyLimit", NAME[p])],
    [
      "limitUnreadable",
      undefined,
      (p) => w("NT2.notDone.limitUnreadable", NAME[p]),
    ],
    [
      "limitTooSmall",
      undefined,
      (p) => w("NT2.notDone.limitTooSmall", NAME[p]),
    ],
    ["limitTooSmall", SIZE, SIZED],
  ];
  const night = (one: DreamNotDone) => ({
    world: {
      notes: [noteOf(3, { notDone: [one] })],
      runs: [entry(3, { note: true, seen: false })],
    },
  });

  describe.each(BOTH)("%s", (provider) => {
    test.each(LINES)("%s, measured: %j", async (why, size, words) => {
      const one: DreamNotDone = {
        why,
        provider,
        ...(size !== undefined && { size }),
      };
      await told(night(one));
      const at = must(NOTE());
      shows(at, words(provider));
      await tap(button(w("RU3.changeDailyLimit"), at));
      expect(focused()).toBe(field(provider, "calls"));
    });

    test("on the night's own page it leads there too", async () => {
      await told(night({ why: "dailyShare", provider }));
      await openNight(3);
      shows(main(), w("NT2.notDone.dailyShare", NAME[provider]));
      await tap(button(w("RU3.changeDailyLimit"), main()));
      expect(focused()).toBe(field(provider, "calls"));
    });
  });

  test("another reason has no such button", async () => {
    await told(night({ why: "budget" }));
    expect(hasButton(w("RU3.changeDailyLimit"))).toBe(false);
  });
});
