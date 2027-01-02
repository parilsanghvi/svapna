// @vitest-environment jsdom
// The Usage page: its ways in and out, periods, tables, numbers, and what it does as time and the connection go (usage-and-limits-tests.md T-USE-47, 48, 50, 51, 55, 57), written by the test agent.
import { act, fireEvent } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { LimitUnit } from "../generated/LimitUnit";
import type { UsageRole } from "../generated/UsageRole";
import {
  BOTH,
  button,
  buttons,
  click,
  drop,
  fillBox,
  focused,
  hasButton,
  infoOf,
  key,
  must,
  reconnect,
  text,
} from "./claude5-fixtures";
import {
  LABEL,
  type Meter,
  NAME,
  NO_RECORDS,
  TF,
  USAGE,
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
  line,
  named,
  openPage,
  periods,
  pickPeriod,
  role,
  save,
  section,
  sections,
  sent,
  speaks,
  spent,
  stuck,
  unused,
  use,
  usagePage,
  useUsageEnv,
} from "./b6-fixtures";
import {
  type Deferred,
  composer,
  disconnected,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();
useUsageEnv();

const RULES =
  "Limits start over at midnight on this PC. Dreams use at most a fifth of each limit. A call that has begun is always finished, so tokens can end above it. Tokens are input plus output, and input includes what came from the cache.";
const ONLY_HERE =
  "This counts what svapna uses on this PC. Other apps with the same key aren't in it.";
const PERIODS = ["Today", "Yesterday", "This week", "All time"];

const palette = async (words: string): Promise<void> => {
  await key("k", { ctrlKey: true });
  const box = must(
    document.querySelector<HTMLInputElement>("dialog[open] input"),
    "the palette",
  );
  fireEvent.input(box, { target: { value: words } });
  await settle();
  await key("Enter");
};
const words = (): string => text(usagePage());
const times = (what: string): number => words().split(what).length - 1;

describe("T-USE-47 way in, way out (G1)", () => {
  test("the status line's numbers are a button that begins with Usage and opens the page", async () => {
    const s = await use((m) => {
      m.limit("gemini", { calls: 500 });
      m.use("claude", 31);
    });
    expect(text(line()).startsWith("Usage")).toBe(true);
    expect(named(line())).toMatch(/^Usage today: .*212 of 500 calls.*31 calls/);
    await openPage();
    expect(text(usagePage().querySelector("h1"))).toBe("Usage");
    expect(usagePage().contains(focused())).toBe(true);
    expect(sent(s)).toEqual([]);
  });

  test("Usage is in the palette, also when the line has no numbers", async () => {
    await use();
    await palette("usage");
    expect(USAGE()).not.toBeNull();
    document.body.innerHTML = "";
    const t = await use((m) => {
      m.of = {
        gemini: unused({ hasKey: false }),
        claude: unused({ hasKey: false }),
      };
    });
    t.m.totals = () => ({ day: t.m.day, providers: [] });
    await change(t);
    expect(document.querySelector(".statusbar .usage")).toBeNull();
    await palette("usage");
    expect(words()).toContain("Nothing used yet.");
  });

  test.each(["Back", "Escape"])(
    "%s leads back to the chat with the text in the box",
    async (how) => {
      const s = await use();
      const box = fillBox(s);
      await openPage();
      await (how === "Back" ? click(button("Back", usagePage())) : key(how));
      expect(USAGE()).toBeNull();
      expect(composer().value).toBe(box.value);
      expect(JSON.stringify(s.store.draft("c1").spans())).toBe(box.spans);
      expect(sent(s)).toEqual([]);
    },
  );

  test("Esc in a field stays on the page", async () => {
    await use();
    await openPage();
    await fill("gemini", "calls", "70");
    await key("Escape");
    expect(USAGE()).not.toBeNull();
    expect(field("gemini", "calls").value).toBe("70");
  });

  test("from Memory it leads back to Memory", async () => {
    await use();
    await palette("memory");
    expect(document.querySelector("section.memory")).not.toBeNull();
    await openPage();
    await key("Escape");
    expect(USAGE()).toBeNull();
    expect(document.querySelector("section.memory")).not.toBeNull();
  });
});

describe("T-USE-48 the four periods (G2)", () => {
  const four = {
    today: [role("wake", 16)],
    yesterday: [role("wake", 8)],
    week: [role("wake", 30)],
    allTime: [role("wake", 31)],
  };
  const group = (): HTMLElement =>
    must(
      button("Yesterday", usagePage()).closest<HTMLElement>("[role=group]"),
      "the group",
    );
  const pressed = (): string[] =>
    buttons(group())
      .filter((b) => b.getAttribute("aria-pressed") === "true")
      .map(text);

  test("each shows its own numbers, and the page opens on Today each time", async () => {
    const s = await use((m) => {
      m.day = "2027-01-01";
      m.since = "2026-12-27";
      m.of.gemini = held({ periods: four });
    });
    await openPage();
    expect(buttons(group()).map(text)).toEqual(PERIODS);
    expect(named(group())).not.toBe("");
    const asks = s.fr.requests("usage.get").length;
    const shown: [string, string, RegExp | null][] = [
      ["Today", "16", null],
      ["Yesterday", "8", null],
      ["This week", "30", /Since Monday, (?:28 Dec|Dec 28)(?!,? 2)/],
      ["All time", "31", /Since (?:27 Dec|Dec 27,) 2026/],
    ];
    for (const [name, calls, since] of shown) {
      const at = button(name, usagePage());
      await click(at);
      expect(pressed()).toEqual([name]);
      expect(focused()).toBe(at);
      expect(cells("gemini").at(-1)?.[1]).toBe(calls);
      if (since === null) {
        expect(words()).not.toContain("Since");
      } else {
        expect(words()).toMatch(since);
      }
    }
    expect(s.fr.requests("usage.get")).toHaveLength(asks);
    await key("Escape");
    await openPage();
    expect(pressed()).toEqual(["Today"]);
  });

  test("each is a Tab stop that Enter chooses", async () => {
    await use();
    await openPage();
    for (const one of buttons(group())) {
      expect(one.disabled).toBe(false);
      expect(one.tabIndex).toBe(0);
      act(() => {
        one.focus();
      });
      await key("Enter");
      expect(pressed()).toEqual([text(one)]);
    }
  });

  test.each([
    ["2027-01-03", /Since Monday, (?:28 Dec|Dec 28)/],
    ["2027-01-04", /Since Monday, (?:4 Jan|Jan 4)/],
  ])("on %s the week is its own", async (day, since) => {
    await use((m) => {
      m.day = day;
    });
    await openPage();
    await pickPeriod("This week");
    expect(words()).toMatch(since);
  });

  test("a day without the PC shows that nothing was used", async () => {
    await use();
    await openPage();
    await pickPeriod("Yesterday");
    expect(section("gemini").querySelector("table")).toBeNull();
    expect(text(section("gemini"))).toContain("Nothing used.");
  });
});

describe("T-USE-50 which providers and which jobs (G3, G4)", () => {
  const nobody = unused({ hasKey: false });

  test("no key, no use, no limit", async () => {
    await use((m) => {
      m.of = { gemini: nobody, claude: nobody };
    });
    await openPage();
    expect(sections()).toEqual([]);
    expect(words()).toContain("Nothing used yet.");
    expect(fields()).toEqual([]);
  });

  test("a key for Gemini alone", async () => {
    await use((m) => {
      m.of = { gemini: unused(), claude: nobody };
    });
    await openPage();
    expect(sections()).toEqual(["Gemini"]);
    expect(text(section("gemini"))).toContain("Nothing used.");
    expect(words()).not.toContain("Nothing used yet.");
    expect(fields()).toHaveLength(2);
  });

  test.each<[string, Parameters<typeof unused>[0]]>([
    [
      "used last month",
      { periods: periods([], { allTime: [role("wake", 3)] }) },
    ],
    ["a limit in the file", { limits: { calls: 5, damaged: [] } }],
    ["a limit that can't be read", { limits: { damaged: ["tokens"] } }],
  ])("Claude without a key, %s: shown after Gemini", async (_, patch) => {
    await use((m) => {
      m.of.claude = unused({ hasKey: false, ...patch });
    });
    await openPage();
    expect(sections()).toEqual(["Gemini", "Claude"]);
    expect(text(section("claude"))).toContain("Nothing used.");
  });

  test("a provider that can have no limit has its table and nothing about one", async () => {
    await use((m) => {
      m.of.claude = held({ limits: undefined });
    });
    await openPage();
    expect(cells("claude").at(-1)?.[1]).toBe("212");
    expect(section("claude").querySelector("textarea")).toBeNull();
    expect(text(section("claude"))).not.toMatch(/Daily limit|used today/);
  });

  test("the roles stand together as jobs, in order, and the total is their sum", async () => {
    const n = (name: string, calls: number) =>
      role(name, calls, {
        inputTokens: calls * 10,
        cachedInputTokens: calls * 3,
        outputTokens: calls * 2,
      });
    await use((m) => {
      m.of.gemini = held({
        periods: periods([
          n("otherRole", 64),
          n("dreamSkeptic", 128),
          n("futureRole", 256),
          n("dream", 1),
          n("completionJudge", 2),
          n("judgeStrong", 4),
          n("judgeLight", 8),
          n("summary", 16),
          n("wake", 32),
          n("unusedRole", 0),
        ]),
      });
    });
    await openPage();
    const row = (job: string, c: number) => [
      job,
      String(c),
      (c * 10).toLocaleString("en-US"),
      (c * 3).toLocaleString("en-US"),
      (c * 2).toLocaleString("en-US"),
    ];
    expect(cells("gemini").slice(1)).toEqual([
      row("Chats", 32),
      row("Summaries of long chats", 16),
      row("Auto mode's checks", 12),
      row("Check at a task's end", 2),
      row("Dreams", 129),
      row("futureRole", 256),
      row("otherRole", 64),
      row("Total", 511),
    ]);
  });
});

describe("T-USE-51 the numbers (G4, G5, G6a, G10, G12, G16)", () => {
  const LARGE: UsageRole[] = [
    role("wake", 1_284_332, {
      inputTokens: 10_000_000_000,
      cachedInputTokens: 9_000_000_000,
      outputTokens: 0,
    }),
  ];
  const HEADS = ["Calls", "Input tokens", "From cache", "Output tokens"];

  test.each(["en-US", "de-DE", "en-IN"])(
    "written out in full on a PC set to %s",
    async (locale) => {
      speaks(locale);
      await use((m) => {
        m.of.gemini = held({ periods: periods(LARGE) });
      });
      await openPage();
      expect(cells("gemini").at(-1)?.slice(1)).toEqual([
        "1,284,332",
        "10,000,000,000",
        "9,000,000,000",
        "0",
      ]);
    },
  );

  test.each(BOTH)(
    "%s: what was written to the cache has a column while a row tells of it",
    async (p) => {
      await use((m) => {
        m.of.gemini = unused();
        m.of[p] = held({
          periods: periods([
            role("wake", 2, { cacheWriteTokens: 7 }),
            role("dream", 1),
          ]),
        });
        m.of[p].periods.yesterday = [role("wake", 1)];
      });
      await openPage();
      const at = (cells(p)[0] ?? []).indexOf("Written to cache");
      expect([...(cells(p)[0] ?? [])].toSorted()).toEqual(
        ["Job", ...HEADS, "Written to cache"].toSorted(),
      );
      expect(cells(p).at(-1)?.[at]).toBe("7");
      await pickPeriod("Yesterday");
      expect(cells(p)[0]).not.toContain("Written to cache");
    },
  );

  test("calls without counts, and calls that aren't recorded", async () => {
    const s = await use();
    await openPage();
    const note = async (unknown: number, lost: number): Promise<string> => {
      await change(s, (m) => {
        m.of.gemini = held({
          notRecorded: lost,
          periods: periods([role("wake", 9, { unknownCalls: unknown })], {
            yesterday: [role("wake", 1)],
          }),
        });
      });
      return text(section("gemini"));
    };
    expect(await note(0, 0)).not.toMatch(/without counts|not recorded/);
    expect(await note(3, 0)).toContain("3 calls without counts");
    expect(await note(1, 0)).toContain("1 call without counts");
    expect(await note(1, 1)).toMatch(
      /1 call without counts.*1 call not recorded/,
    );
    expect(await note(0, 2)).toContain("2 calls not recorded");
    await pickPeriod("Yesterday");
    expect(text(section("gemini"))).not.toContain("not recorded");
  });

  test.each([1, 2])(
    "with %i providers the notes stand there once",
    async (n) => {
      await use((m) => {
        m.of.claude = n === 2 ? held() : unused({ hasKey: false });
      });
      await openPage();
      expect(sections()).toHaveLength(n);
      for (const note of [RULES, ONLY_HERE]) {
        expect(times(note)).toBe(1);
      }
      expect(words().indexOf(RULES)).toBeGreaterThan(
        words().lastIndexOf("used today"),
      );
      expect(words().indexOf(ONLY_HERE)).toBeGreaterThan(
        words().indexOf(RULES),
      );
    },
  );

  test("for a screen reader each number has its provider, its job and its column", async () => {
    await use((m) => {
      m.of.claude = held();
    });
    await openPage();
    for (const p of BOTH) {
      const table = must(section(p).querySelector("table"));
      expect(named(table)).toContain(NAME[p]);
      for (const [i, row] of [...table.rows].entries()) {
        const heads = row.querySelectorAll(
          i === 0 ? 'th[scope="col"]' : 'th[scope="row"]',
        );
        expect(heads).toHaveLength(i === 0 ? row.cells.length : 1);
      }
    }
  });

  test("no price anywhere", async () => {
    await use((m) => {
      m.of.claude = held();
    });
    await openPage();
    expect(words()).not.toMatch(/[$€₹]|price|cost/i);
  });
});

describe("T-USE-55 it stays current (G11)", () => {
  const five = (m: Meter) => {
    m.limit("gemini", { calls: 500 });
  };

  test("a half-typed number, its cursor and the focus stay", async () => {
    const s = await use(five);
    await openPage();
    const el = field("gemini", "calls");
    await fill("gemini", "calls", "70");
    act(() => {
      el.setSelectionRange(1, 1);
    });
    for (const calls of [213, 214, 215]) {
      await change(s, (m) => {
        m.use("gemini", calls);
      });
      expect(text(section("gemini"))).toContain(
        `${String(calls)} of 500 used today`,
      );
      expect(cells("gemini").at(-1)?.[1]).toBe(String(calls));
      expect([el.value, el.selectionStart, el.selectionEnd]).toEqual([
        "70",
        1,
        1,
      ]);
      expect(focused()).toBe(el);
    }
  });

  test.each([0, 1])(
    "midnight with the page open and %i calls under way",
    async (n) => {
      const s = await use(five);
      await openPage();
      await change(s, (m) => {
        m.midnight();
        m.of.gemini.used = { calls: n, tokens: 0 };
      });
      expect(text(section("gemini"))).toContain("Nothing used.");
      expect(text(section("gemini"))).toContain(
        `${String(n)} of 500 used today`,
      );
      await pickPeriod("Yesterday");
      expect(cells("gemini").at(-1)?.[1]).toBe("212");
    },
  );

  test("updates in a burst: one question at a time, and the last numbers stand there", async () => {
    const s = await use(five);
    await openPage();
    const first = s.fr.hold("usage.get");
    await change(s);
    const asks = s.fr.requests("usage.get").length;
    for (const calls of [220, 221, 222]) {
      await change(s, (m) => {
        m.use("gemini", calls);
      });
    }
    expect(s.fr.requests("usage.get")).toHaveLength(asks);
    first.resolve(s.m.get());
    await settle();
    expect(s.fr.requests("usage.get")).toHaveLength(asks + 1);
    expect(cells("gemini").at(-1)?.[1]).toBe("222");
  });
});

describe("T-USE-22 the meter can't be read: the page (G13, PR3)", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  const wait = async (ms: number): Promise<void> => {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });
    await settle();
  };
  const show = async (s: Awaited<ReturnType<typeof use>>): Promise<void> => {
    act(() => {
      s.store.openUsage();
    });
    await settle();
  };

  test.each([true, false])("with a limit: %s", async (isSet) => {
    const s = await use((m) => {
      m.limit("gemini", isSet ? { calls: 500 } : {});
      m.lose("gemini");
      m.of.claude = held();
    });
    await show(s);
    const at = section("gemini");
    expect(text(at)).toContain(NO_RECORDS);
    expect(at.querySelector("table")).toBeNull();
    expect(text(at)).not.toMatch(/used today|Nothing used|\b0\b/);
    expect(field("gemini", "calls").value).toBe(isSet ? "500" : "");
    expect(cells("claude").at(-1)?.[1]).toBe("212");
  });

  test("the page asks again every 5 seconds until it can be read, and not once it is left", async () => {
    const s = await use((m) => {
      m.lose("gemini");
    });
    const asks = () => s.fr.requests("usage.get").length;
    await show(s);
    const from = asks();
    await wait(4_900);
    expect(asks()).toBe(from);
    await wait(200);
    expect(asks()).toBe(from + 1);
    await wait(50_000);
    expect(asks()).toBe(from + 11);
    act(() => {
      s.store.leaveUsage();
    });
    await wait(60_000);
    expect(asks()).toBe(from + 11);
    await show(s);
    s.m.use("gemini", 5);
    await wait(5_000);
    expect(cells("gemini").at(-1)?.[1]).toBe("5");
    const now = asks();
    await wait(60_000);
    expect(asks()).toBe(now);
  });

  test("the limit can be taken out there", async () => {
    const s = await use((m) => {
      m.limit("gemini", { calls: 500 });
      m.lose("gemini");
    });
    await show(s);
    fireEvent.input(field("gemini", "calls"), { target: { value: "" } });
    await settle();
    act(() => {
      button("Save limits", usagePage()).click();
    });
    await settle();
    expect(sent(s)).toEqual([
      [{ provider: "gemini", unit: "calls", value: null }],
    ]);
  });
});

describe("T-USE-21 config.toml can't be read: the page (L11)", () => {
  test("the tables stand there, and the words in place of the fields", async () => {
    const s = await use((m) => {
      m.config = "unreadable";
      m.of.claude = held();
    });
    await openPage();
    for (const p of BOTH) {
      expect(cells(p).at(-1)?.[1]).toBe("212");
      expect(text(section(p))).toContain(TF);
    }
    expect(fields()).toEqual([]);
    expect(usagePage().querySelector("[placeholder]")).toBeNull();
    expect(words()).not.toMatch(/No limit|Clear it/);
    expect(
      buttons(usagePage()).filter(
        (b) => text(b) === "Save limits" && !b.disabled,
      ),
    ).toEqual([]);
    await key("s", { ctrlKey: true });
    expect(sent(s)).toEqual([]);
  });
});

describe("T-USE-57 away from the daemon (G14)", () => {
  const typeIt = async (unit: LimitUnit = "calls") => {
    const s = await use(spent("gemini", 212));
    await openPage();
    await fill("gemini", unit, "700");
    return s;
  };

  test("the numbers stay, typing works, and nothing is sent", async () => {
    const s = await typeIt();
    await drop(s);
    expect(cells("gemini").at(-1)?.[1]).toBe("212");
    expect(text(section("gemini"))).toContain("212 of 212 used today");
    expect(canSave()).toBe(false);
    await fill("gemini", "calls", "800");
    expect(field("gemini", "calls").value).toBe("800");
    await key("s", { ctrlKey: true });
    await key("Enter");
    expect(sent(s)).toEqual([]);
    await reconnect(s);
    expect(sent(s)).toEqual([]);
    expect(canSave()).toBe(true);
    expect(field("gemini", "calls").value).toBe("800");
  });

  test.each([true, false])(
    "it drops after the press, and the daemon stored it: %s",
    async (isStored) => {
      const s = await typeIt();
      const answer: Deferred<unknown> = s.fr.hold("usage.setLimits");
      await save();
      await drop(s);
      answer.reject(disconnected());
      await settle();
      if (isStored) {
        s.m.save([{ provider: "gemini", unit: "calls", value: 700 }]);
      }
      await reconnect(s);
      expect(field("gemini", "calls").value).toBe("700");
      expect(canSave()).toBe(!isStored);
      expect(barSays()).toBe(isStored ? "" : "Unsaved changes");
      expect(sent(s)).toHaveLength(1);
      expect(text(section("gemini"))).toContain(
        `212 of ${isStored ? "700" : "212"} used today`,
      );
    },
  );

  test("another chat's page and back while it is away keep the numbers", async () => {
    const s = await stuck("gemini", callsOut("gemini"), spent("gemini"), {
      others: [infoOf("c2")],
    });
    await openPage();
    await drop(s);
    await key("Escape");
    await openPage();
    expect(text(section("gemini"))).toContain("500 of 500 used today");
    expect(hasButton("Save limits", usagePage())).toBe(true);
    expect(LABEL.calls).toBe(text(usagePage().querySelector("label")));
  });
});

test("the field's name is read with its group (G16)", async () => {
  await use((m) => {
    m.of.claude = held();
  });
  await openPage();
  for (const p of BOTH) {
    const group = must(field(p, "calls").closest("[role=group]"));
    expect(named(group)).toBe(`${NAME[p]} daily limit`);
    expect(group.contains(field(p, "tokens"))).toBe(true);
    enter(field(p, "calls"), "1");
    expect(focused()).toBe(field(p, "calls"));
  }
});
