// @vitest-environment jsdom
// The three settings at the foot of the Dreams page (d10b-dream-screens-tests.md T-D10b-23).
import { describe, expect, test } from "vitest";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import { w } from "./d10b-copy";
import {
  CARD,
  HELIUM,
  type SD,
  SET_ASK,
  SET_OFF,
  SET_ON,
  buttons,
  button,
  dch,
  exactly,
  dst,
  failNext,
  field,
  focused,
  hasButton,
  heading,
  hides,
  inside,
  main,
  openD,
  openDP,
  openSettings,
  press,
  refuseD,
  rx,
  see,
  sent,
  shows,
  tap,
  text,
  theCard,
  tick,
  ticks,
  useD10bEnv,
  why,
  write,
  writes,
} from "./d10b-fixtures";

useD10bEnv();

const foot = (): HTMLElement => see(w("CS3.title"));
const limit = (): HTMLInputElement => field(w("CS3.limit"), foot());
const saveLimit = (): Promise<void> => tap(button(w("RU3.save"), foot()));
const sets = (s: SD) => sent(s, "dream.setSettings");
async function at(settings: DreamSettingsResult = SET_ON): Promise<SD> {
  const s = await openD({ world: { settings } });
  await openDP();
  return s;
}

describe("T-D10b-23 the three settings", () => {
  test("at the foot of DP and nowhere else", async () => {
    await at();
    shows(foot(), w("CS1.isOn"), w("CS3.off"), w("CS3.limit"));
    expect(ticks(foot())).toHaveLength(1);
    expect(tick(w("CS3.keepAwake"), foot()).checked).toBe(false);
    expect(limit().value).toBe("150,000");
    expect(buttons(foot()).map(text).sort()).toEqual(
      [w("CS3.off"), w("RU3.save")].sort(),
    );
    shows(foot(), rx("CS3.modelsInFile", HELIUM));
    await openSettings();
    hides(main(), w("CS3.off"), w("CS3.keepAwake"), w("CS3.limit"));
  });

  test("two models are both named", async () => {
    await at({
      ...SET_ON,
      models: { dream: "gemini-helium", dreamSkeptic: "other-model" },
    });
    shows(foot(), rx("CS3.modelsInFile.two", HELIUM, "other-model"));
  });

  test("off: one write, no dialog, CARD leads, and the way back only shows CARD", async () => {
    const s = await at();
    await tap(button(w("CS3.off"), foot()));
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(sets(s)).toEqual([{ enabled: false }]);
    expect(CARD()).not.toBeNull();
    hides(foot(), w("CS1.isOn"));
    await tap(button(w("CS3.on"), foot()));
    expect(heading(focused())).toBe(true);
    expect(theCard().contains(focused())).toBe(true);
    expect(writes(s)).toEqual(["dream.setSettings"]);
  });

  test("off while a run works: only the setting is sent", async () => {
    const s = await at();
    await dst(s, { state: "running", step: "debate" });
    await tap(button(w("CS3.off"), foot()));
    expect(writes(s)).toEqual(["dream.setSettings"]);
  });

  test.each([
    ["0", 0],
    ["5,000,000", 5_000_000],
    ["5000000", 5_000_000],
  ])("a limit of %s is saved with its own button", async (typed, want) => {
    const s = await at();
    await write(limit(), typed);
    expect(sets(s)).toEqual([]);
    await saveLimit();
    expect(sets(s)).toEqual([{ nightlyTokens: want }]);
    if (want === 0) {
      shows(foot(), w("CS3.zero"));
      expect(text(foot())).not.toContain("$");
    } else {
      shows(foot(), w("CS3.fromNextNight"));
    }
  });

  test.each(["5,000,001", "-1", "1.5", "", "many"])(
    "%j is not sent",
    async (typed) => {
      const s = await at();
      await write(limit(), typed);
      await saveLimit();
      expect(sets(s)).toEqual([]);
      shows(foot(), w("CS3.badLimit"));
      expect(why(limit())).toContain(w("CS3.badLimit"));
    },
  );

  test("the daemon's badSetting shows the same line", async () => {
    const s = await at();
    failNext(s, "dream.setSettings", refuseD("badSetting"));
    await write(limit(), "200,000");
    await saveLimit();
    shows(foot(), w("CS3.badLimit"));
  });

  test("a lower limit says nothing about the next night", async () => {
    await at();
    await write(limit(), "100,000");
    await saveLimit();
    hides(foot(), w("CS3.fromNextNight"));
  });

  test.each([
    ["on", SET_ON],
    ["off", SET_OFF],
    ["unanswered", SET_ASK],
  ])("keeping the PC awake, with dreams %s", async (_, settings) => {
    const s = await at(settings);
    const it = () => tick(w("CS3.keepAwake"), foot());
    await tap(it());
    expect(sets(s)).toEqual([{ keepAwake: true }]);
    expect(it().checked).toBe(true);
    await press(" ", {}, it());
    expect(sets(s)).toEqual([{ keepAwake: true }, { keepAwake: false }]);
    expect(it().checked).toBe(false);
    expect(s.d.settings.enabled).toBe(settings.enabled);
    expect(document.querySelector("dialog[open]")).toBeNull();
  });

  test("the cost: a sum for a model whose price is known only", async () => {
    const s = await at();
    shows(
      foot(),
      rx("CS3.cost", exactly("$0.22 to $0.45"), HELIUM, "27 Dec 2026"),
      w("CS2.limit.standard", "150,000", "about $1.13"),
    );
    s.d.settings = {
      ...SET_ON,
      models: { dream: "other-model", dreamSkeptic: "other-model" },
    };
    await dch(s);
    shows(foot(), rx("CS3.priceUnknown", "80,000"));
    expect(text(foot())).not.toContain("$");
  });

  test("a config that can't be written: the old values are back", async () => {
    const s = await at();
    failNext(s, "dream.setSettings", inside());
    await tap(tick(w("CS3.keepAwake"), foot()));
    expect(tick(w("CS3.keepAwake"), foot()).checked).toBe(false);
    shows(foot(), w("CS1.failed"));
    failNext(s, "dream.setSettings", inside());
    await tap(button(w("CS3.off"), foot()));
    expect(hasButton(w("CS3.off"), foot())).toBe(true);
    expect(CARD()).toBeNull();
  });
});
