// @vitest-environment jsdom
// The limits on the Usage page: what may be typed, saving, unsaved numbers and damaged limits (usage-and-limits-tests.md T-USE-52, 53, 54, 56), written by the test agent.
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { LimitUnit } from "../generated/LimitUnit";
import type { ProviderId } from "../generated/ProviderId";
import {
  BOTH,
  buttons,
  click,
  button,
  focused,
  hasButton,
  infoOf,
  key,
  must,
  text,
  way,
} from "./claude5-fixtures";
import {
  CHANGE,
  CLEAR,
  DAMAGED,
  DISCARD,
  type Meter,
  NAME,
  NO_TABLE,
  REACHED,
  SAVE,
  TF,
  USAGE,
  type Use,
  WRONG,
  about,
  barError,
  barSays,
  callsOut,
  canSave,
  cells,
  change,
  enter,
  field,
  fields,
  fill,
  held,
  named,
  openPage,
  otherOf,
  periods,
  pickPeriod,
  role,
  save,
  saveButton,
  section,
  sent,
  spent,
  stuck,
  use,
  usagePage,
  useUsageEnv,
} from "./b6-fixtures";
import { RelayFailure, openChat, settle, useComponentEnv } from "./harness";
import { hear } from "./pol2-fixtures";

useComponentEnv();
useUsageEnv();

const UNITS: LimitUnit[] = ["calls", "tokens"];
const UNSAVED = "Unsaved changes";
const isBad = (el: Element) => el.getAttribute("aria-invalid") === "true";
const limits =
  (p: ProviderId, given: Parameters<Meter["limit"]>[1]) => (m: Meter) => {
    m.of[otherOf(p)] = held();
    m.of[p] = held();
    m.limit(p, given);
  };
const open = async (given?: (m: Meter) => void): Promise<Use> => {
  const s = await use(given);
  await openPage();
  return s;
};
const ctrlS = (repeat = false) => key("s", { ctrlKey: true, repeat });
const at = (p: ProviderId, unit: LimitUnit): HTMLElement =>
  must(field(p, unit).closest<HTMLElement>(".field"));

describe("T-USE-52 what may be typed (G7, G16, L1)", () => {
  const GOOD: [LimitUnit, string, number][] = [
    ["calls", "500", 500],
    ["calls", "1", 1],
    ["calls", "1000000", 1_000_000],
    ["calls", "1,000,000", 1_000_000],
    ["calls", "1 000 000", 1_000_000],
    ["calls", "10,000", 10_000],
    ["calls", "5,00,000", 500_000],
    ["calls", "10 000", 10_000],
    ["calls", "10,00,000", 1_000_000],
    ["tokens", "10,00,000", 1_000_000],
    ["tokens", "12,34,567", 1_234_567],
    ["tokens", "10,000,000,000", 10_000_000_000],
  ];
  test.each(GOOD)("%s: %j is %i", async (unit, typed, value) => {
    for (const p of BOTH) {
      document.body.innerHTML = "";
      const s = await open((m) => {
        m.of.claude = held();
      });
      await fill(p, unit, typed);
      expect(isBad(field(p, unit))).toBe(false);
      await save();
      expect(sent(s)).toEqual([[{ provider: p, unit, value }]]);
    }
  });

  test.each(["", "   "])("%j means no limit", async (typed) => {
    const s = await open(limits("gemini", { calls: 500 }));
    await fill("gemini", "calls", typed);
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "gemini", unit: "calls", value: null }],
    ]);
  });

  const BAD: [LimitUnit, string[]][] = [
    [
      "calls",
      [
        "1,5",
        "1,2,3",
        ",5",
        "5,",
        "1,,000",
        "1000,000",
        "1,0000",
        "1,000 000",
        "0",
        "1,000,001",
        "10,00,000,000",
        "-5",
        "1.5",
        "1.000",
        "1e6",
        "5k",
        "five",
      ],
    ],
    ["tokens", ["10,000,000,001", "0", "1,5"]],
  ];
  test.each(BAD)("%s: what is refused, with the message", async (unit, all) => {
    const s = await open((m) => {
      m.of.claude = held();
    });
    for (const p of BOTH) {
      for (const typed of all) {
        const el = field(p, unit);
        await fill(p, unit, typed);
        expect(isBad(el), typed).toBe(true);
        expect(about(el), typed).toContain(WRONG(unit));
        await save();
        await ctrlS();
        expect(el.value).toBe(typed);
      }
      await fill(p, unit, "");
      expect(isBad(field(p, unit))).toBe(false);
    }
    expect(sent(s)).toEqual([]);
  });

  test.each<[string, () => Promise<void>]>([
    ["Save", save],
    ["Ctrl+S", () => ctrlS()],
  ])(
    "one bad field and three good ones, %s: nothing goes out, and the bad one has the focus",
    async (_, press) => {
      const s = await open((m) => {
        m.of.claude = held();
      });
      await fill("gemini", "calls", "100");
      await fill("claude", "calls", "1,5");
      await fill("claude", "tokens", "5000");
      await fill("gemini", "tokens", "1000");
      await press();
      expect(sent(s)).toEqual([]);
      expect(focused()).toBe(field("claude", "calls"));
      await fill("claude", "calls", "15");
      await press();
      expect(sent(s)).toHaveLength(1);
      expect(sent(s)[0]).toHaveLength(4);
    },
  );

  test("all four at once: each has its own message, and the first gets the focus", async () => {
    await open((m) => {
      m.of.claude = held();
    });
    for (const p of BOTH) {
      for (const unit of UNITS) {
        await fill(p, unit, "x");
      }
    }
    expect(fields().map(isBad)).toEqual([true, true, true, true]);
    for (const p of BOTH) {
      for (const unit of UNITS) {
        expect(about(field(p, unit))).toContain(WRONG(unit));
      }
    }
    await save();
    expect(focused()).toBe(field("gemini", "calls"));
  });
});

describe("T-USE-53 saving (G6, G7, G8, G16)", () => {
  test("at first: empty fields that say No limit, and Save is off", async () => {
    const s = await open((m) => {
      m.of.claude = held();
    });
    expect(fields()).toHaveLength(4);
    for (const el of fields()) {
      expect([el.value, el.placeholder]).toEqual(["", "No limit"]);
    }
    expect(canSave()).toBe(false);
    expect(barSays()).toBe("");
    await ctrlS();
    await click(saveButton());
    expect(sent(s)).toEqual([]);
    expect(saveButton().classList.contains("primary")).toBe(true);
    expect(usagePage().querySelectorAll("button.primary")).toHaveLength(1);
  });

  test("a change turns Save on, and the old number turns it off again", async () => {
    await open(limits("claude", { calls: 1000 }));
    for (const same of ["1000", "1,000", "1 000"]) {
      await fill("claude", "calls", "999");
      expect([canSave(), barSays()]).toEqual([true, UNSAVED]);
      await fill("claude", "calls", same);
      expect([canSave(), barSays()], same).toEqual([false, ""]);
    }
  });

  test.each<[string, () => Promise<void>]>([
    ["one press", save],
    [
      "a double press",
      async () => {
        act(() => {
          saveButton().click();
          saveButton().click();
        });
        await settle();
      },
    ],
    ["Ctrl+S", () => ctrlS()],
    [
      "a held Ctrl+S",
      async () => {
        await ctrlS();
        await ctrlS(true);
        await ctrlS(true);
      },
    ],
  ])("%s sends once, and only what differs", async (_, press) => {
    for (const p of BOTH) {
      document.body.innerHTML = "";
      const s = await open(limits(p, { calls: 500, tokens: 9_000 }));
      const answer = s.fr.hold("usage.setLimits");
      await fill(p, "calls", "700");
      await fill(p, "tokens", "");
      await fill(p, "tokens", "9000");
      await fill(otherOf(p), "tokens", "5");
      await fill(otherOf(p), "tokens", "");
      await press();
      const changes = [{ provider: p, unit: "calls" as const, value: 700 }];
      expect(sent(s)).toEqual([changes]);
      expect(canSave()).toBe(false);
      s.m.save(changes);
      answer.resolve({});
      await settle();
      expect([canSave(), barSays(), barError()]).toEqual([
        false,
        "Saved.",
        null,
      ]);
      expect(text(at(p, "calls"))).toContain("212 of 700 used today");
    }
  });

  test("Discard changes puts back the saved numbers in all fields and sends nothing", async () => {
    const s = await open(limits("gemini", { calls: 500 }));
    expect(button(DISCARD, usagePage()).disabled).toBe(true);
    await fill("gemini", "calls", "x");
    await fill("claude", "tokens", "77");
    await click(button(DISCARD, usagePage()));
    expect(fields().map((el) => el.value)).toEqual(["500", "", "", ""]);
    expect([canSave(), barSays()]).toEqual([false, ""]);
    expect(sent(s)).toEqual([]);
  });

  test("under each field stands today's use against the saved limit, in every period", async () => {
    const s = await open((m) => {
      m.of.gemini = held({
        used: { calls: 212, tokens: 1_284_332 },
        periods: periods([
          role("wake", 211, {
            inputTokens: 1_200_000,
            cachedInputTokens: 1_100_000,
            outputTokens: 84_332,
          }),
        ]),
      });
      m.limit("gemini", { calls: 500 });
    });
    for (const name of ["Yesterday", "This week", "All time", "Today"]) {
      await pickPeriod(name);
      expect(about(field("gemini", "calls"))).toEqual([
        "212 of 500 used today",
      ]);
      expect(about(field("gemini", "tokens"))).toEqual([
        "1,284,332 used today",
      ]);
    }
    expect(cells("gemini").at(-1)?.[1]).toBe("211");
    await fill("gemini", "calls", "300");
    expect(text(at("gemini", "calls"))).toContain("212 of 500 used today");
    await change(s, (m) => {
      m.use("gemini", 212);
      m.limit("gemini", { calls: 500 });
    });
    expect(cells("gemini").at(-1)?.[1]).toBe("212");
    expect(text(at("gemini", "calls"))).toContain("212 of 500 used today");
  });

  test.each([
    [
      -32603,
      undefined,
      "svapna couldn't write config.toml, so the old limits still hold.",
    ],
    [
      -32010,
      { reason: "damaged", file: "config.toml" },
      "svapna can't read config.toml any more, so nothing was saved. Correct the file first.",
    ],
  ])(
    "the daemon refuses with %i: the words, the typed number, and a second press",
    async (code, data, words) => {
      const s = await open(limits("gemini", { calls: 500 }));
      const answer = s.fr.hold("usage.setLimits");
      await fill("gemini", "calls", "700");
      await save();
      answer.reject(new RelayFailure(code, "LEAK", data));
      await settle();
      expect(barError()).toBe(words);
      const bar = must(usagePage().querySelector(".save-bar"));
      expect(text(bar).indexOf(words)).toBeLessThan(text(bar).indexOf(SAVE));
      expect(field("gemini", "calls").value).toBe("700");
      expect([canSave(), barSays()]).toEqual([true, UNSAVED]);
      await save();
      expect(sent(s)).toHaveLength(2);
      expect([canSave(), barSays(), barError()]).toEqual([
        false,
        "Saved.",
        null,
      ]);
    },
  );

  test.each(UNITS)(
    "%s at or below today's use: said before saving, politely, once",
    async (unit) => {
      const s = await open((m) => {
        m.use("gemini", 212, 212);
      });
      const heard = hear();
      const el = field("gemini", unit);
      const says = () => text(at("gemini", unit)).includes(REACHED);
      enter(el, "213");
      await settle();
      expect(says()).toBe(false);
      enter(el, "212");
      await settle();
      expect(says()).toBe(true);
      expect(about(el)).toContain(REACHED);
      expect(isBad(el)).toBe(false);
      expect(focused()).toBe(el);
      enter(el, "5");
      await settle();
      expect(says()).toBe(true);
      expect(heard.polite().filter((one) => one === REACHED)).toHaveLength(1);
      enter(el, "500");
      await settle();
      expect(says()).toBe(false);
      enter(el, "5");
      await settle();
      expect(heard.polite().filter((one) => one === REACHED)).toHaveLength(2);
      expect(heard.assertive()).toEqual([]);
      await save();
      expect(sent(s)).toEqual([[{ provider: "gemini", unit, value: 5 }]]);
    },
  );
});

describe("T-USE-54 unsaved numbers (G9, L8)", () => {
  test("they are there again after Back, Esc, another chat and the stop's button", async () => {
    const s = await stuck("gemini", callsOut("gemini"), spent("gemini"), {
      others: [infoOf("c2")],
    });
    const isKept = () => {
      expect(field("gemini", "calls").value).toBe("700");
      expect([canSave(), barSays()]).toEqual([true, UNSAVED]);
    };
    await openPage();
    await fill("gemini", "calls", "700");
    await click(button("Back", usagePage()));
    await openPage();
    isKept();
    act(() => {
      (focused() as HTMLElement).blur();
    });
    await key("Escape");
    expect(USAGE()).toBeNull();
    await click(way(CHANGE));
    isKept();
    await openChat(s, "c2");
    expect(USAGE()).toBeNull();
    await openPage();
    isKept();
    expect(sent(s)).toEqual([]);
  });

  test("another window saves the same field: what is typed stays, beside the new limit", async () => {
    const s = await open(limits("gemini", { calls: 500 }));
    await fill("gemini", "calls", "700");
    await change(s, (m) => {
      m.limit("gemini", { calls: 300 });
    });
    expect(field("gemini", "calls").value).toBe("700");
    expect(text(at("gemini", "calls"))).toContain("212 of 300 used today");
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "gemini", unit: "calls", value: 700 }],
    ]);
  });

  test("another window saves another provider's: it shows, and isn't sent from here", async () => {
    const s = await open(limits("gemini", { calls: 500 }));
    await fill("gemini", "calls", "700");
    await change(s, (m) => {
      m.limit("claude", { calls: 40 });
    });
    expect(field("claude", "calls").value).toBe("40");
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "gemini", unit: "calls", value: 700 }],
    ]);
  });

  test("what is typed while a save is under way stays", async () => {
    const s = await open(limits("gemini", { calls: 500 }));
    const answer = s.fr.hold("usage.setLimits");
    await fill("gemini", "calls", "700");
    await save();
    await fill("gemini", "calls", "800");
    s.m.save([{ provider: "gemini", unit: "calls", value: 700 }]);
    answer.resolve({});
    await settle();
    expect(field("gemini", "calls").value).toBe("800");
    expect([canSave(), barSays()]).toEqual([true, UNSAVED]);
  });
});

describe("T-USE-56 a damaged limit (G13, G16, L10)", () => {
  const isDamaged = (p: ProviderId, unit: LimitUnit = "calls"): void => {
    const el = field(p, unit);
    expect([el.value, el.placeholder]).toEqual(["", "Can't be read"]);
    expect(isBad(el)).toBe(true);
    expect(about(el)).toContain(DAMAGED(p));
    expect(about(el).join()).not.toContain(CLEAR);
    expect(hasButton(CLEAR, at(p, unit))).toBe(true);
  };
  const isFine = (p: ProviderId, unit: LimitUnit = "calls"): void => {
    expect(text(at(p, unit))).not.toContain(DAMAGED(p));
    expect(hasButton(CLEAR, at(p, unit))).toBe(false);
    expect(field(p, unit).placeholder).toBe("No limit");
  };
  const clearIt = (p: ProviderId, unit: LimitUnit = "calls") =>
    click(button(CLEAR, at(p, unit)));

  test.each(BOTH)("%s: how it stands there", async (p) => {
    await open(limits(p, { damaged: ["tokens"] }));
    isDamaged(p, "tokens");
    isFine(p);
    isFine(otherOf(p));
    expect(named(button(CLEAR, at(p, "tokens")))).toBe(
      `Clear ${NAME[p]}'s token limit`,
    );
    expect(canSave()).toBe(false);
  });

  test("another field is saved: that one alone goes, and this one stays damaged", async () => {
    const s = await open(limits("gemini", { damaged: ["calls"] }));
    await fill("claude", "calls", "500");
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "claude", unit: "calls", value: 500 }],
    ]);
    isDamaged("gemini");
  });

  test("a number is saved there", async () => {
    const s = await open(limits("claude", { damaged: ["calls"] }));
    await fill("claude", "calls", "500");
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "claude", unit: "calls", value: 500 }],
    ]);
    isFine("claude");
  });

  test("Clear it: nothing goes out before Save, and then null does", async () => {
    const s = await open(limits("claude", { damaged: ["calls"] }));
    await clearIt("claude");
    expect(sent(s)).toEqual([]);
    expect([canSave(), barSays()]).toEqual([true, UNSAVED]);
    await click(button("Back", usagePage()));
    await openPage();
    expect([canSave(), barSays()]).toEqual([true, UNSAVED]);
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "claude", unit: "calls", value: null }],
    ]);
    isFine("claude");
  });

  test("a number typed and taken out again, and another field saved: still damaged", async () => {
    const s = await open(limits("gemini", { damaged: ["calls"] }));
    await fill("gemini", "calls", "500");
    await fill("gemini", "calls", "");
    isDamaged("gemini");
    await fill("gemini", "tokens", "9000");
    await save();
    expect(sent(s)).toEqual([
      [{ provider: "gemini", unit: "tokens", value: 9000 }],
    ]);
    isDamaged("gemini");
  });

  test("Clear it, then Discard changes: damaged as at first", async () => {
    const s = await open(limits("gemini", { damaged: ["calls"] }));
    await clearIt("gemini");
    await click(button(DISCARD, usagePage()));
    isDamaged("gemini");
    expect(canSave()).toBe(false);
    expect(sent(s)).toEqual([]);
  });

  test("Clear it with the keyboard keeps the focus on the page", async () => {
    await open(limits("gemini", { damaged: ["calls"] }));
    act(() => {
      button(CLEAR, at("gemini", "calls")).focus();
    });
    await key("Enter");
    expect(at("gemini", "calls").contains(focused())).toBe(true);
  });

  test("all four damaged: each has its words and its button, and no word of the table", async () => {
    await open((m) => {
      m.of.claude = held();
      for (const p of BOTH) {
        m.limit(p, { damaged: ["calls", "tokens"] });
      }
    });
    for (const p of BOTH) {
      for (const unit of UNITS) {
        isDamaged(p, unit);
      }
    }
    expect(text(usagePage())).not.toContain(NO_TABLE);
    expect(text(usagePage())).not.toContain(TF);
  });

  test("daily_limits isn't a table: the words in place of all fields, beside the tables", async () => {
    const s = await open((m) => {
      m.config = "limitsNotATable";
      m.of.claude = held();
    });
    for (const p of BOTH) {
      expect(text(section(p))).toContain(NO_TABLE);
      expect(cells(p).at(-1)?.[1]).toBe("212");
    }
    expect(fields()).toEqual([]);
    expect(hasButton(CLEAR, usagePage())).toBe(false);
    expect(
      buttons(usagePage()).filter((b) => text(b) === SAVE && !b.disabled),
    ).toEqual([]);
    expect(text(usagePage())).not.toContain(TF);
    await ctrlS();
    expect(sent(s)).toEqual([]);
  });
});

test("Enter in a field saves nothing by itself and adds no line", async () => {
  const s = await open();
  await fill("gemini", "calls", "70");
  expect(fireEvent.keyDown(field("gemini", "calls"), { key: "Enter" })).toBe(
    false,
  );
  await settle();
  expect(field("gemini", "calls").value).toBe("70");
  expect(sent(s).length).toBeLessThan(2);
});
