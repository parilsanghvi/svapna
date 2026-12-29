// @vitest-environment jsdom
// The score, "This is wrong" and the marks on the Memory pages (d10b-dream-screens-tests.md T-D10b-45, 46, 51).
import { describe, expect, test } from "vitest";
import type { DreamMemoryResult } from "../generated/DreamMemoryResult";
import { type WordId, w } from "./d10b-copy";
import {
  FADE,
  IDX,
  NEW,
  OWN,
  PTR,
  ROOTP,
  TESTS,
  WAIT,
  acts,
  before,
  button,
  buttons,
  day,
  dch,
  failing,
  focused,
  h1,
  hasButton,
  hides,
  inOrder,
  inert,
  inside,
  main,
  memoryOf,
  must,
  nameOf,
  off,
  onMemory,
  openD,
  openMem,
  openMemoryPage,
  part,
  press,
  refuseD,
  rowsIn,
  rx,
  sent,
  shows,
  tap,
  text,
  theDialog,
  titleOf,
  useD10bEnv,
  user,
  why,
  writes,
  hold,
  scroller,
} from "./d10b-fixtures";
import {
  C1,
  HELD,
  OK,
  P1,
  UNAV,
  dlg,
  drop,
  memory,
  openUser,
  reconnect,
  row,
  rowTitles,
  rows,
  stat,
  toggle,
  write,
} from "./m5-fixtures";
import {
  T,
  entry,
  fromMenu,
  menuButton,
  menuItems,
  only,
} from "./m5b-fixtures";
import { c } from "./m5-copy";

useD10bEnv();

const answer = (id: string, patch: Partial<DreamMemoryResult>) => ({
  world: { memory: new Map([[id, memoryOf(id, patch)]]) },
});
const LINES: WordId[] = [
  "MP1.high",
  "MP1.medium",
  "MP1.low",
  "MP1.neverUsed",
  "MP1.notLive",
  "MP3.fading",
  "MP3.stale",
  "MP3.notWorking",
];
const noScore = (): void => {
  hides(main(), /Score \d/, ...LINES.map((id) => w(id)));
  expect(hasButton(w("MP1.whyButton"), main())).toBe(false);
};
const whyScore = (): HTMLButtonElement => button(w("MP1.whyButton"), main());

describe("T-D10b-45 the score and its marks", () => {
  test("a score with its confidence and the last use, after the text", async () => {
    const s = await openD();
    await openMem(TESTS);
    inOrder(
      main(),
      titleOf(TESTS),
      w("MP1.score", 40),
      w("MP1.high"),
      rx("MP1.lastUsed", day("2026-12-24")),
    );
    expect(whyScore().getAttribute("aria-expanded")).toBe("false");
    expect(sent(s, "dream.memory")).toEqual([
      expect.objectContaining({ id: TESTS }),
    ]);
    expect(writes(s)).toEqual([]);
  });

  test("one that was never used", async () => {
    await openD();
    await openMem(NEW);
    shows(main(), w("MP1.score", 50), w("MP1.medium"), w("MP1.neverUsed"));
  });

  test("one that is fading", async () => {
    await openD(
      answer(FADE, { score: 12, confidence: "low", state: "deletion" }),
    );
    await openMem(FADE);
    shows(main(), w("MP1.score", 12), w("MP1.low"), w("MP3.fading"));
  });

  test("one that is out of date, one that doesn't work, one not in use yet", async () => {
    const s = await openD(
      answer(NEW, { score: 40, confidence: "medium", state: "stale" }),
    );
    await openMem(NEW);
    shows(main(), w("MP3.stale"));
    s.d.memory.set(NEW, memoryOf(NEW, { state: "probation" }));
    await dch(s);
    shows(main(), w("MP1.notLive"));
    hides(main(), /Score \d/);
    s.d.marks = {
      stale: [],
      fading: [],
      notWorking: [{ id: TESTS, scope: "p1" }],
      left: 0,
    };
    await openMem(TESTS);
    shows(main(), w("MP3.notWorking"), w("MP3.notWorking.why"));
  });

  test("nothing of this for the user's own memory and for an index", async () => {
    await openD();
    await openMem(OWN);
    noScore();
    await openMem(IDX);
    noScore();
  });

  test("Why this score: the history, newest first, with its points", async () => {
    const s = await openD(
      answer(TESTS, {
        score: 39.5,
        confidence: "medium",
        lastUsed: "2026-12-24",
        history: [
          { why: "decay", points: -0.25, day: "2026-12-25" },
          { why: "blame", points: -10, day: "2026-12-24", chat: "c3" },
          { why: "blame", points: 0, day: "2026-12-23", chat: "zz" },
          { why: "contradicted", points: -5, day: "2026-12-22" },
          { why: "reward", points: 5, day: "2026-12-21" },
          { why: "set", points: 50, day: "2026-12-12" },
        ],
        left: 30,
      }),
    );
    await openMem(TESTS);
    hides(main(), w("MP1.why.reward"));
    await tap(whyScore());
    expect(whyScore().getAttribute("aria-expanded")).toBe("true");
    const all = [
      [w("MP1.why.decay"), /[-\u2212]0\.25/, "2026-12-25"],
      [w("MP1.why.blame"), /[-\u2212]10/, "2026-12-24"],
      [w("MP1.why.blame"), /(?:^|\D)0(?:\D|$)/, "2026-12-23"],
      [w("MP1.why.contradicted"), /[-\u2212]5/, "2026-12-22"],
      [w("MP1.why.reward"), /\+5/, "2026-12-21"],
    ] as const;
    const list = rowsIn(main()).filter((r) =>
      all.some(([words]) => text(r).includes(words)),
    );
    expect(list).toHaveLength(5);
    for (const [i, [words, points, at]] of all.entries()) {
      shows(must(list[i]), words, points, new RegExp(day(at)));
    }
    shows(main(), rx("MP1.why.set", day("2026-12-12")), w("MP1.more", 30));
    expect(buttons(must(list[1]))).toHaveLength(1);
    expect(buttons(must(list[2]))).toEqual([]);
    const score = /Score (\S+) of 100/.exec(text(main()))?.[1];
    expect(["39.5", "40", "39"]).toContain(score);
    hides(main(), "%", "\u2605");
    await tap(must(buttons(must(list[1]))[0]));
    expect(s.store.getSnapshot().openChatId).toBe("c3");
  });

  test("no history yet, and one that can't be read", async () => {
    const s = await openD(answer(TESTS, { score: 50, confidence: "medium" }));
    await openMem(TESTS);
    await tap(whyScore());
    shows(main(), w("MP1.noHistory"));
    failing(s, "dream.memory", refuseD("dreamStateUnavailable"));
    await openMem(NEW);
    noScore();
    shows(main(), titleOf(NEW));
  });

  test("the page stands before the score has been read", async () => {
    const s = await openD();
    const read = hold(s, "dream.memory");
    await openMem(TESTS);
    shows(h1(), titleOf(TESTS));
    expect(hasButton(T("ND-53", 0), main())).toBe(true);
    noScore();
    await read.release();
    shows(main(), w("MP1.score", 40));
  });
});

describe('T-D10b-46 "This is wrong" on a memory\'s page', () => {
  test("a button of its own, tied to what it means, and it leads back to the list", async () => {
    const s = await openD();
    await openMem(TESTS);
    const it = button(w("NT5.button"), main());
    expect(why(it)).toContain(w("MP2.onPage"));
    shows(main(), w("MP2.onPage"));
    await tap(it);
    shows(theDialog(), w("MP2.means"), titleOf(TESTS));
    await tap(button(w("NT5.press"), theDialog()));
    expect(sent(s, "dream.reject")).toEqual([{ id: TESTS, base: C1 }]);
    expect(sent(s, "memory.delete")).toEqual([]);
    shows(h1(), c("PG-4", { name: "alpha" }));
    expect(focused()).toBe(h1());
    expect(rowTitles()).not.toContain(titleOf(TESTS));
    await tap(button(T("TR-14", 3), main()));
    const gone1 = entry(titleOf(TESTS));
    await tap(must(gone1.querySelector("button[aria-expanded]")));
    await tap(button(T("DL-5", 1), entry(titleOf(TESTS))));
    shows(h1(), c("FM-1", { title: s.w.version.title }, 2));
  });

  test("Delete is as it was", async () => {
    const s = await openD();
    await openMem(TESTS);
    await user(() => fromMenu(T("ND-53", 7)));
    shows(must(dlg()), T("DR-1"), T("DR-2"));
    hides(must(dlg()), w("MP2.means"));
    await tap(button(T("DR-7", 1), must(dlg())));
    expect(only(s, "memory.delete")).toMatchObject({
      id: TESTS,
      scope: P1,
      base: C1,
    });
    expect(sent(s, "dream.reject")).toEqual([]);
  });

  test("the user's own memory, an index and the list have none", async () => {
    await openD();
    await openMem(OWN);
    expect(hasButton(w("NT5.button"))).toBe(false);
    hides(main(), w("MP2.onPage"));
    await openMem(IDX);
    expect(hasButton(w("NT5.button"))).toBe(false);
    await openMemoryPage();
    await toggle(titleOf(IDX));
    expect(rowTitles()).toContain(titleOf(TESTS));
    expect(acts(w("NT5.button"), memory())).toEqual([]);
  });

  test("off for the reason that Delete is off", async () => {
    const s = await openD();
    await openMem(TESTS);
    const it = () => button(w("NT5.button"), main());
    const like = async (): Promise<void> => {
      await inert(s, it());
      await tap(menuButton());
      const del = must(menuItems().find((i) => text(i) === T("ND-53", 7)));
      expect(off(del)).toBe(true);
      expect(why(del)).not.toBe("");
      expect(why(it())).toContain(why(del));
      await press("Escape");
    };
    for (const status of [HELD, UNAV("ioFailed")]) {
      await stat(s, status);
      if (hasButton(w("NT5.button"), main())) {
        await like();
      }
    }
    await stat(s, OK(C1));
    await drop(s);
    await like();
    await reconnect(s);
    expect(it().getAttribute("aria-disabled")).not.toBe("true");
  });
});

const MARKS = {
  stale: [
    { id: PTR, scope: "p1", title: titleOf(PTR) },
    { id: "stale002", scope: "p1", title: null },
  ],
  fading: [
    { id: TESTS, scope: "p1" },
    { id: FADE, scope: "p1" },
  ],
  notWorking: [{ id: TESTS, scope: "p1" }],
  left: 0,
};
const stalePart = (): HTMLElement | null => part(w("MP3.staleTitle"), memory());

describe("T-D10b-51 marks in the memory list", () => {
  test("in the tree and in the filter's list, before the title", async () => {
    const s = await openD({ world: { marks: MARKS } });
    await openMemoryPage();
    expect(sent(s, "dream.marks")).toEqual([{ projectId: "p1" }]);
    await toggle(titleOf(IDX));
    const check = (): void => {
      const it = row(titleOf(TESTS));
      shows(it, w("MP3.fading"), w("MP3.notWorking"));
      shows(row(titleOf(FADE)), w("MP3.fading"));
      hides(row(titleOf(FADE)), w("MP3.notWorking"));
      const name = nameOf(it);
      expect(name.indexOf(w("MP3.fading"))).toBeGreaterThan(-1);
      expect(name.indexOf(w("MP3.fading"))).toBeLessThan(
        name.indexOf(titleOf(TESTS)),
      );
    };
    check();
    const filter = must(memory().querySelector('[data-focus="memory-filter"]'));
    await write(filter, "S");
    check();
    expect(rowTitles()).not.toContain(titleOf(PTR));
  });

  test("the stale ones under a heading of their own, after the tree", async () => {
    await openD({ world: { marks: MARKS } });
    await openMemoryPage();
    const list = must(stalePart());
    expect(rowsIn(list)).toHaveLength(2);
    shows(list, titleOf(PTR), w("NT2.untitled"));
    expect(before(must(rows().at(-1)), list)).toBe(true);
    expect(list.contains(row(titleOf(OWN)))).toBe(false);
    await tap(button(new RegExp(titleOf(PTR)), list));
    expect(onMemory(titleOf(PTR))).toBe(true);
  });

  test("none, more than can be sent, and the user's page", async () => {
    const s = await openD({
      world: {
        marks: {
          stale: [],
          fading: [{ id: ROOTP, scope: "user" }],
          notWorking: [{ id: TESTS, scope: "p1" }],
          left: 30,
        },
      },
    });
    await openUser();
    expect(sent(s, "dream.marks")).toEqual([{}]);
    expect(stalePart()).toBeNull();
    shows(row(titleOf(ROOTP)), w("MP3.fading"));
    shows(memory(), w("MP3.more", 30));
    hides(memory(), w("MP3.notWorking"));
  });

  test("they can't be read: the tree is as it was", async () => {
    const s = await openD({ world: { marks: MARKS } });
    failing(s, "dream.marks", inside());
    await openMemoryPage();
    expect(stalePart()).toBeNull();
    expect(rowTitles()).toEqual([titleOf(IDX), titleOf(OWN)]);
    hides(memory(), w("MP3.fading"), w("RU3.failed"));
  });

  test("a push asks again and moves nothing", async () => {
    const s = await openD({ world: { marks: MARKS } });
    await openMemoryPage();
    await toggle(titleOf(IDX));
    const at = focused();
    const was = rowTitles();
    scroller().scrollTop = 40;
    await dch(s);
    expect(sent(s, "dream.marks")).toHaveLength(2);
    expect(focused()).toBe(at);
    expect(rowTitles()).toEqual(was);
    expect(scroller().scrollTop).toBe(40);
  });

  test("held: marks where there is a tree, nothing where there is none", async () => {
    await openD({ world: { marks: MARKS }, memory: HELD });
    await openMemoryPage();
    expect(stalePart() !== null).toBe(rows().length > 0);
  });

  test("a memory that is being checked has no row", async () => {
    await openD({ world: { marks: MARKS } });
    await openMemoryPage();
    expect(rowTitles()).not.toContain(titleOf(WAIT));
  });
});
