// @vitest-environment jsdom
// "Is it helping?" (d10b-dream-screens-tests.md T-D10b-43).
import { describe, expect, test } from "vitest";
import type { DreamReportResult } from "../generated/DreamReportResult";
import { count, w } from "./d10b-copy";
import {
  REP,
  REP0,
  type SD,
  buttons,
  button,
  before,
  endOf,
  failNext,
  hasButton,
  heads,
  hides,
  inside,
  main,
  must,
  nightDay,
  openD,
  openDP,
  rate,
  runOf,
  see,
  sent,
  shows,
  tap,
  text,
  useD10bEnv,
  writes,
} from "./d10b-fixtures";

useD10bEnv();

const fold = (): HTMLButtonElement => button(w("DP6.title"), main());
const helps = (): HTMLElement => see(w("DP6.title"), main());
const asked = (s: SD) => sent(s, "dream.report");
const table = (): HTMLTableElement | null => helps().querySelector("table");
const body = (): HTMLTableRowElement[] =>
  Array.from(table()?.querySelectorAll("tr") ?? []).filter(
    (r) => r.querySelector("td") !== null,
  );
async function opened(report: DreamReportResult = REP): Promise<SD> {
  const s = await openD({ world: { report } });
  await openDP();
  await tap(fold());
  return s;
}
const windows = (n: number): DreamReportResult["windows"] =>
  Array.from({ length: n }, (_, i) => ({
    run: runOf(-i),
    at: endOf(-i),
    projectId: "p1",
    passedFirst: rate([15, 20], [10, 20]),
    notCorrected: rate([10, 20], [12, 20]),
  }));

describe("T-D10b-43 Is it helping?", () => {
  test("closed at first, between the nights and the settings, and asked at each opening", async () => {
    const s = await openD();
    await openDP();
    expect(fold().getAttribute("aria-expanded")).toBe("false");
    expect(asked(s)).toEqual([]);
    const at = (t: string) =>
      must(heads(main()).find((h) => text(h).startsWith(t)));
    expect(before(at(w("DP1.nights")), at(w("DP6.title")))).toBe(true);
    expect(before(at(w("DP6.title")), at(w("CS3.title")))).toBe(true);
    await tap(fold());
    expect(asked(s)).toEqual([{}]);
    await tap(fold());
    await tap(fold());
    expect(asked(s)).toHaveLength(2);
    expect(writes(s)).toEqual([]);
  });

  test("three dreams: the sentence, the table and the lines below", async () => {
    await opened();
    shows(helps(), w("DP6.sentence", 3), w("DP6.beforeAfter"));
    const rows = body();
    expect(rows).toHaveLength(3);
    shows(
      rows[0] ?? null,
      new RegExp(nightDay(-20)),
      "alpha",
      /80% \(24 of 30\),? then 55% \(11 of 20\)/,
      /90% \(27 of 30\),? then 90% \(18 of 20\)/,
    );
    shows(rows[1] ?? null, new RegExp(nightDay(-40)), w("DP6.tooFew"));
    shows(rows[1] ?? null, /45% \(9 of 20\),? then 70% \(14 of 20\)/);
    shows(rows[2] ?? null, "beta", w("DP6.noTests"));
    shows(
      helps(),
      w("DP6.cut", 4),
      w("DP6.filling.one"),
      w("DP6.drops", 1, 6, 1, 5),
    );
    for (const p of text(helps()).matchAll(/\d+%(.{0,3})/g)) {
      expect(p[1]).toMatch(/^ \(\d/);
    }
    expect(buttons(must(table()))).toEqual([]);
  });

  test("a table for a screen reader", async () => {
    await opened();
    const heads1 = Array.from(
      must(table()).querySelectorAll("th[scope='col'], thead th"),
    ).map(text);
    expect(heads1).toEqual([
      w("DP6.night"),
      w("DP6.project"),
      w("DP6.passed"),
      w("DP6.notCorrected"),
    ]);
    for (const r of body()) {
      const named = Array.from(r.querySelectorAll("th[scope='row']"))
        .map(text)
        .join(" ");
      expect(named).toMatch(/\d/);
      expect(named).toMatch(/alpha|beta/);
    }
  });

  test("a: no dream yet, and b: none with a full window", async () => {
    await opened(REP0);
    shows(helps(), w("DP6.none"));
    expect(table()).toBeNull();
    hides(helps(), w("DP6.beforeAfter"), "still collecting", "too few tasks");
  });

  test("b: two are filling", async () => {
    await opened({ ...REP0, filling: 2 });
    shows(helps(), w("DP6.none"), w("DP6.filling", 2), w("DP6.tooFew"));
    expect(table()).toBeNull();
  });

  test.each([
    ["c", 10, 10],
    ["d", 10, 11],
    ["one", 1, 1],
  ])("%s: %s rows of %s dreams", async (_, n, compared) => {
    await opened({ ...REP, windows: windows(n), compared, cut: 0, filling: 0 });
    expect(body()).toHaveLength(n);
    shows(helps(), count("DP6.sentence", compared));
    hides(helps(), "still collecting", "had too few tasks");
  });

  test("d2: two windows of one dream stay in the answer's order", async () => {
    const [one] = windows(1);
    const it = must(one);
    await opened({
      ...REP,
      windows: [it, { ...it, projectId: "p2" }],
      compared: 1,
    });
    expect(body().map((r) => text(r).includes("beta"))).toEqual([false, true]);
    shows(helps(), w("DP6.sentence.one"));
  });

  test("g: too few for the drops", async () => {
    await opened({ ...REP, drops: null });
    shows(helps(), w("DP6.tooFew"));
    hides(helps(), "The numbers fell");
  });

  test("h: a drop and a rise are plain rows", async () => {
    await opened({
      ...REP,
      windows: [
        ...windows(1),
        {
          ...must(windows(2)[1]),
          passedFirst: rate([10, 20], [18, 20]),
        },
      ],
    });
    const [a, b] = body();
    expect(a?.querySelector("svg, img")).toBeNull();
    expect(b?.querySelector("svg, img")).toBeNull();
    expect(a?.className).toBe(b?.className);
    hides(helps(), /better|worse|improv|because|proves/i);
  });

  test("i: dream files can't be read", async () => {
    const s = await openD();
    await openDP();
    s.d.fault = { why: "damaged" };
    await tap(fold());
    shows(helps(), w("RU3.dreamStateUnavailable"));
    expect(hasButton(w("RU3.fresh"), main())).toBe(true);
  });

  test("j: an error, and Try again for this part only", async () => {
    const s = await openD();
    await openDP();
    failNext(s, "dream.report", inside());
    await tap(fold());
    shows(helps(), w("RU3.failed"));
    const from = s.fr.calls.length;
    await tap(button(w("RU3.tryAgain"), helps()));
    expect(s.fr.calls.slice(from).map((x) => x.method)).toEqual([
      "dream.report",
    ]);
    expect(body()).toHaveLength(3);
  });
});
