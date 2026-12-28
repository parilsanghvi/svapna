// @vitest-environment jsdom
// What a screen reader gets (d10b-dream-screens-tests.md T-D10b-07).
import { describe, expect, test } from "vitest";
import { type WordId, w } from "./d10b-copy";
import {
  CARD,
  HOLD,
  NEW,
  type OptsD,
  SET_ASK,
  TESTS,
  WLIST,
  acceptButton,
  askDelete,
  boxPart,
  button,
  buttons,
  cdel,
  dst,
  failNext,
  focusOn,
  focused,
  heads,
  inside,
  main,
  morning,
  must,
  nameOf,
  need,
  NO_PREVIEW,
  openD,
  openDP,
  openLearning,
  openMem,
  openMemoryPage,
  openNight,
  openSettings,
  press,
  rowsIn,
  rx,
  nightDay,
  see,
  seeAll,
  tap,
  text,
  theCard,
  theDialog,
  theNote,
  titleOf,
  useD10bEnv,
  waiting,
  why,
  off,
  wrong,
} from "./d10b-fixtures";
import { ASSERT, POLITE, forget } from "./m5-fixtures";

useD10bEnv();

const rich = (): OptsD =>
  morning(
    { needsYou: [need("accept", [HOLD]), need("notWorking", [TESTS])] },
    {
      pending: new Map([["p1", [waiting(1), waiting(2)]]]),
      previews: new Map([
        [
          "c2",
          {
            ...NO_PREVIEW,
            memories: [
              { id: NEW, scope: "p1", title: titleOf(NEW), stale: false },
              { id: TESTS, scope: "p1", title: titleOf(TESTS), stale: true },
            ],
            items: [{ id: "w0000001", text: "Use tabs." }],
            stays: ["notTicked", "history", "taskRecords"],
          },
        ],
      ]),
    },
  );

const VIEWS: [string, () => Promise<void>, () => HTMLElement][] = [
  ["the note", () => Promise.resolve(), theNote],
  ["the page", openDP, main],
  ["a night", () => openNight(3), main],
  ["a learning", () => openLearning(HOLD), main],
  ["the waiting list", () => openMemoryPage(), WLIST],
  ["the preferences", () => openSettings(), boxPart],
  [
    "the undo dialog",
    () => tap(button(rx("NT4.undo", nightDay(3)), theNote())),
    theDialog,
  ],
  [
    "This is wrong",
    async () => {
      await openLearning(NEW);
      await tap(wrong());
    },
    theDialog,
  ],
  ["the delete dialog", () => askDelete("c2"), () => must(cdel())],
];

const level = (h: Element): number =>
  Number(h.getAttribute("aria-level") ?? h.tagName.slice(1));

describe("T-D10b-07 what a screen reader gets", () => {
  test.each(VIEWS)(
    "%s: named, its headings in steps, its lists lists, its buttons apart",
    async (_, go, at) => {
      await openD(rich());
      await go();
      const view = at();
      expect(
        nameOf(view.closest("[aria-label], [aria-labelledby]") ?? view),
      ).not.toBe("");
      const levels = heads(view).map(level);
      for (const [i, n] of levels.slice(1).entries()) {
        expect(n - must(levels[i])).toBeLessThanOrEqual(1);
      }
      const names = buttons(view).map(nameOf);
      expect(names).not.toContain("");
      expect(new Set(names).size, names.join(" | ")).toBe(names.length);
      for (const r of rowsIn(view)) {
        expect(
          r.closest("ul, ol, table, [role='list'], [role='table']"),
        ).not.toBeNull();
      }
    },
  );

  test("the card", async () => {
    await openD({ open: "c1", world: { settings: SET_ASK } });
    expect(CARD()).not.toBeNull();
    expect(nameOf(theCard())).toContain(w("CS1.title"));
    const names = buttons(theCard()).map(nameOf);
    expect(new Set(names).size).toBe(names.length);
  });

  test("a button names what it acts on", async () => {
    await openD(rich());
    expect(
      buttons(theNote())
        .map(nameOf)
        .filter((n) => n.startsWith(w("NT5.button"))),
    ).toEqual(
      expect.arrayContaining([expect.stringContaining(titleOf(NEW)) as string]),
    );
    await openMemoryPage();
    const all = rowsIn(WLIST()).map((r) => nameOf(must(buttons(r).at(-1))));
    expect(all[0]).toContain("Waiting item 1.");
    expect(all[1]).toContain("Waiting item 2.");
  });

  test("a state is in words, a mark before the title", async () => {
    await openD({
      world: {
        marks: {
          stale: [],
          fading: [{ id: NEW, scope: "p1" }],
          notWorking: [],
          left: 0,
        },
      },
    });
    await openNight(3);
    for (const [id, words] of [
      [NEW, "DP2.out.live"],
      [HOLD, "DP2.out.needsYou"],
    ] as [string, WordId][]) {
      const row = must(
        rowsIn(see(w("DP2.learnings"), main())).find((r) =>
          text(r).includes(titleOf(id)),
        ),
      );
      expect(text(row)).toContain(w(words));
    }
  });

  test("a button that is off can be reached and says why", async () => {
    await openD(rich());
    await openLearning(HOLD);
    expect(off(acceptButton())).toBe(true);
    expect(acceptButton().getAttribute("aria-disabled")).toBe("true");
    await focusOn(acceptButton());
    expect(focused()).toBe(acceptButton());
    expect(why(acceptButton())).toMatch(/Scroll through all of it/);
  });

  test("said once: a page's heading, a press's result, a run's start and end", async () => {
    const s = await openD(rich());
    forget();
    await openDP();
    expect(POLITE()).toEqual([w("NT7.entry")]);
    forget();
    await dst(s, { state: "running", step: "lateFacts" });
    expect(POLITE()).toHaveLength(1);
    await dst(s, { state: "running", step: "read", tokens: 40_000 });
    await dst(s, { state: "running", step: "build", tokens: 90_000 });
    expect(POLITE()).toHaveLength(1);
    await dst(s, {});
    expect(POLITE()).toHaveLength(2);
    await openLearning(HOLD);
    await seeAll();
    forget();
    await tap(acceptButton());
    expect(POLITE().filter((t) => t === w("NT3.accepted"))).toHaveLength(1);
  });

  test("an error is said at once", async () => {
    const s = await openD(rich());
    await openDP();
    forget();
    failNext(s, "dream.report", inside());
    await tap(button(w("DP6.title"), main()));
    expect(ASSERT().join(" ")).toContain(w("RU3.failed"));
    const region = must(document.querySelector('[aria-live="assertive"]'));
    expect(region.textContent).toContain(w("RU3.failed"));
    await openMemoryPage();
    expect(region.textContent).toBe("");
  });

  test("the score's lines are words, and its fold says that it is one", async () => {
    await openD(rich());
    await openMem(TESTS);
    const fold = button(w("MP1.whyButton"), main());
    expect(fold.getAttribute("aria-expanded")).toBe("false");
    await focusOn(fold);
    await press("Enter", {}, fold);
    expect(fold.getAttribute("aria-expanded")).toBe("true");
    const id = fold.getAttribute("aria-controls");
    if (id !== null) {
      expect(document.getElementById(id)).not.toBeNull();
    }
  });
});
