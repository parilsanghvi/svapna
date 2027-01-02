// @vitest-environment jsdom
// A daily limit in the status line, and the notice of a config.toml that can't be read (usage-and-limits-tests.md T-USE-21, 58), written by the test agent.
import { afterEach, describe, expect, test } from "vitest";
import type { ProviderId } from "../generated/ProviderId";
import { usedOf } from "../model/usageCopy";
import { BOTH, text } from "./claude5-fixtures";
import {
  MODEL_OF,
  type Meter,
  NAME,
  TF,
  type Use,
  change,
  held,
  line,
  named,
  otherOf,
  unused,
  use,
  useUsageEnv,
} from "./b6-fixtures";
import { connectedStatus, note, push, useComponentEnv } from "./harness";

useComponentEnv();
useUsageEnv();

// The line's parts after the button's word, the open chat's provider first.
const parts = (): string[] => {
  const [word, ...all] = [...line().children].map(text);
  expect(word).toBe("Usage");
  return all;
};
const REST = "212k in (0 cached) \u00b7 21.2k out";
const alone =
  (p: ProviderId, does: (m: Meter) => void) =>
  (m: Meter): void => {
    m.of[otherOf(p)] = unused({ hasKey: false });
    m.of[p] = held();
    does(m);
  };

describe.each(BOTH)("T-USE-58 the limit in the status line: %s", (p) => {
  const own = (does: (m: Meter) => void): Promise<Use> =>
    use(alone(p, does), { model: MODEL_OF[p] });
  const tokens = (limit: number, used: number, calls = 212) =>
    own((m) => {
      m.limit(p, { tokens: limit });
      m.of[p].used = { calls, tokens: used };
    });
  const first = () => parts()[0] ?? "";

  test("none: as before", async () => {
    await own(() => undefined);
    expect(parts()).toEqual([`212 calls \u00b7 ${REST}`]);
  });

  test("calls come first, then the line as before", async () => {
    await own((m) => {
      m.limit(p, { calls: 500 });
    });
    expect(parts()).toEqual([`${NAME[p]} 212 of 500 calls \u00b7 ${REST}`]);
    expect(named(line())).toContain("212 of 500 calls");
  });

  test("tokens come after the calls", async () => {
    await tokens(2_000_000, 1_199_999);
    expect(parts()).toEqual([
      `${NAME[p]} 212 calls \u00b7 1.1M of 2M tokens \u00b7 ${REST}`,
    ]);
  });

  test("both", async () => {
    await own((m) => {
      m.limit(p, { calls: 500, tokens: 2_000_000 });
      m.of[p].used = { calls: 212, tokens: 1_199_999 };
    });
    expect(parts()).toEqual([
      `${NAME[p]} 212 of 500 calls \u00b7 1.1M of 2M tokens \u00b7 ${REST}`,
    ]);
  });

  test.each([
    [2_000_000, 1_999_999, "1.9M of 2M tokens"],
    [2_000_000, 2_000_000, "2M of 2M tokens"],
    [1_250_000, 1_240_000, "1.2M of 1.25M tokens"],
  ])("of %i tokens %i are used", async (limit, used, words) => {
    await tokens(limit, used);
    expect(first()).toContain(words);
  });

  test("one token short of an uneven limit", async () => {
    await tokens(1_234_567, 1_234_566);
    const [, used, limit] = /([\d.]+)M of ([\d.]+)M tokens/.exec(first()) ?? [];
    expect(Number(used)).toBeLessThan(Number(limit));
  });

  test("over the limit, before the first call, and with a call under way", async () => {
    const s = await own((m) => {
      m.limit(p, { calls: 5 });
      m.use(p, 7);
    });
    expect(first()).toContain(`${NAME[p]} 7 of 5 calls`);
    await change(s, (m) => {
      m.of[p] = unused();
      m.limit(p, { calls: 500 });
    });
    expect(first()).toContain(`${NAME[p]} 0 of 500 calls`);
    await change(s, (m) => {
      m.use(p, 211);
      m.of[p].used = { calls: 212, tokens: 0 };
    });
    expect(first()).toContain(`${NAME[p]} 212 of 500 calls`);
  });

  test("a meter that can't be read, with no number for today", async () => {
    await own((m) => {
      m.limit(p, { calls: 500 });
      m.lose(p);
    });
    expect(parts()).toEqual([`${NAME[p]} usage can't be read`]);
  });

  test("a limit that can't be read, alone and beside a good one", async () => {
    for (const calls of [undefined, 500]) {
      document.body.innerHTML = "";
      await own((m) => {
        m.limit(p, {
          ...(calls !== undefined && { calls }),
          damaged: ["tokens"],
        });
      });
      expect(first().startsWith(`${NAME[p]} limit can't be read`)).toBe(true);
    }
  });

  test("a limit here, and none at the open chat's provider", async () => {
    const q = otherOf(p);
    await use(
      (m) => {
        m.of[q] = held();
        m.of[p] = held();
        m.limit(p, { calls: 500 });
      },
      { model: MODEL_OF[q] },
    );
    expect(parts()).toEqual([
      `${NAME[q]} 212 calls \u00b7 ${REST}`,
      `${NAME[p]} 212 of 500 calls \u00b7 ${REST}`,
    ]);
  });

  test.each([400, 495, 500])(
    "%i of 500: nothing pops up, sounds or is notified",
    async (calls) => {
      const s = await own((m) => {
        m.limit(p, { calls: 500 });
      });
      const notices = () =>
        document.querySelectorAll(
          ".status-notices > *, .banner, .notice, dialog[open]",
        ).length;
      const before = notices();
      await change(s, (m) => {
        m.use(p, calls);
      });
      expect(first()).toContain(`${String(calls)} of 500 calls`);
      expect(notices()).toBe(before);
      expect(s.fr.commands("notify_waiting")).toEqual([]);
    },
  );
});

describe("T-USE-58 the two numbers", () => {
  test("never look the same while there is room, for 200 pairs", () => {
    let seed = 20_270_105;
    const next = () => {
      seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
      return seed / 2_147_483_648;
    };
    for (let i = 0; i < 200; i += 1) {
      const limit = 1 + Math.floor(10 ** (next() * 10));
      const short = 1 + Math.floor(next() * next() * Math.min(limit, 1_000));
      const used = Math.max(0, limit - short);
      const [u, l] = usedOf(used, limit).split(" of ");
      expect(u, `${String(used)} of ${String(limit)}`).not.toBe(l);
      const [a, b] = usedOf(limit, limit).split(" of ");
      expect(a, String(limit)).toBe(b);
    }
  });
});

describe("T-USE-58 a narrow window", () => {
  const wide = window.innerWidth;
  const size = (innerWidth: number) => {
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: innerWidth,
    });
  };
  afterEach(() => {
    size(wide);
  });

  test("the tooltip holds both parts whole, and so does the button's name", async () => {
    size(720);
    await use((m) => {
      m.of.claude = held();
      for (const p of BOTH) {
        m.limit(p, { calls: 500, tokens: 2_000_000 });
      }
    });
    const tip =
      document.querySelector<HTMLElement>(".status-line.narrow")?.title ?? "";
    const both = BOTH.map(
      (p) =>
        `${NAME[p]} 212 of 500 calls \u00b7 233.2k of 2M tokens \u00b7 ${REST}`,
    );
    expect(tip.startsWith(both.join("\n"))).toBe(true);
    for (const one of both) {
      expect(named(line())).toContain(one);
    }
  });
});

describe("T-USE-21 the notice under the status line (L11)", () => {
  const notice = () => text(document.querySelector(".status-notices"));

  test.each(["at the start of the window", "told later"])(
    "a file that can't be read, %s: it ends with what that means for calls",
    async (when) => {
      const warning = { unreadable: true, keys: [] };
      const s = await use(
        (m) => {
          m.config = "unreadable";
        },
        {
          configure: (fr) => {
            if (when !== "told later") {
              fr.status = connectedStatus({ configWarning: warning });
            }
          },
        },
      );
      if (when === "told later") {
        await push(s, [note("daemon.configWarning", warning)]);
      }
      expect(notice()).toContain("config.toml couldn't be read");
      expect(notice()).toContain(TF);
    },
  );

  test("a damaged limit is named, and nothing says that the whole file is", async () => {
    const s = await use();
    await push(s, [
      note("daemon.configWarning", {
        unreadable: false,
        keys: ["daily_limits.gemini_calls"],
      }),
    ]);
    expect(notice()).toContain("daily_limits.gemini_calls");
    expect(notice()).not.toContain(TF);
  });
});
