// @vitest-environment jsdom
// The page of one learning: Accept, "This is wrong", why, and Take back (d10b-dream-screens-tests.md T-D10b-31 to 33, 39, 40, 53).
import { describe, expect, test, vi } from "vitest";
import type { DreamSource } from "../generated/DreamSource";
import type { MemoryRef } from "../generated/MemoryRef";
import { WORDS, type WordId, w } from "./d10b-copy";
import {
  CAND,
  FADE,
  HOLD,
  IDX,
  KID,
  type Known,
  N3,
  NEW,
  OWN,
  type SD,
  TESTS,
  WAIT,
  WLIST,
  Watcher,
  SEE,
  acceptButton,
  acts,
  back,
  button,
  buttons,
  candidate,
  changeMemory,
  clock,
  day,
  dch,
  exactly,
  failNext,
  focused,
  front,
  h1,
  hasButton,
  heading,
  hides,
  inOrder,
  inert,
  inside,
  learnings,
  main,
  mark,
  maybeRow,
  morning,
  must,
  off,
  onLRN,
  onMemory,
  openD,
  openDP,
  openHold,
  openLearning,
  openMem,
  openMemoryPage,
  pass,
  press,
  quoted,
  radios,
  reach,
  refuseD,
  relearn,
  rowOf,
  rx,
  see,
  seeAll,
  sent,
  shows,
  source,
  tap,
  text,
  theDialog,
  theNote,
  titleOf,
  twice,
  useD10bEnv,
  user,
  w2x,
  waiting,
  watched,
  why,
  writes,
  wrong,
  hold,
} from "./d10b-fixtures";
import { ASSERT, C1, C2, P1, POLITE, dlg, forget, refuse } from "./m5-fixtures";
import { T, gone, unseenBy } from "./m5b-fixtures";
import { c } from "./m5-copy";

useD10bEnv();

const accepts = (s: SD) => sent(s, "dream.accept");
const rejects = (s: SD) => sent(s, "dream.reject");
const withLearn = (...more: Known[]) => ({
  learn: new Map([...learnings(), ...more].map((one) => [one.id, one])),
});
const holdOf = (patch: Partial<Known>): Known => ({
  ...must(learnings().find((one) => one.id === HOLD)),
  ...patch,
});
const LACK: ["title" | "summary" | "openWhen" | "body"][] = [
  ["title"],
  ["summary"],
  ["openWhen"],
  ["body"],
];
const lacking = (key: (typeof LACK)[number][0]): Known =>
  key === "title"
    ? holdOf({ title: null })
    : (Object.fromEntries(
        Object.entries(holdOf({})).filter(([k]) => k !== key),
      ) as Known);

describe("T-D10b-31 see it, then Accept", () => {
  const all = (): void => {
    inOrder(
      main(),
      titleOf(HOLD),
      `Summary of ${HOLD}.`,
      `Hint of ${HOLD}.`,
      `Text of ${HOLD}.`,
      "push it when the tests are green",
      "yes, push",
      w("NT3.why"),
      `Argument for ${HOLD}.`,
      `Argument against ${HOLD}.`,
      rx("NT3.starts", "5"),
      rx("NT3.expires", day("2027-01-24")),
      w("NT3.allowRules"),
      w("NT3.accept"),
    );
    shows(main(), "alpha");
    expect(hasButton(w("NT5.button"), main())).toBe(true);
  };

  test("from the note, from the waiting list and from DP", async () => {
    await openHold({
      world: {
        ...morning().world,
        pending: new Map([
          [
            "p1",
            [
              waiting(1, {
                state: "needsYou",
                shown: false,
                hiddenWhy: "needsYou",
                learning: HOLD,
              } as never),
            ],
          ],
        ]),
      },
    });
    all();
    await back();
    expect(hasButton(w("NT3.accept"), theNote())).toBe(false);
    await openMemoryPage();
    expect(hasButton(w("NT3.accept"), WLIST())).toBe(false);
    await tap(button(w("NT3.see"), WLIST()));
    all();
    await openDP();
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
    await tap(button(w("NT3.see"), see(w("DP1.needs"), main())));
    all();
  });

  test.each([
    [1, w("NT3.starts.one")],
    [0, w("NT3.starts.zero")],
  ])("%s days left", async (daysLeft, words) => {
    await openHold({
      world: { ...morning().world, ...withLearn(holdOf({ daysLeft })) },
    });
    shows(main(), words);
  });

  test("without a number of days there is no line about the start", async () => {
    const none = Object.fromEntries(
      Object.entries(holdOf({})).filter(([k]) => k !== "daysLeft"),
    ) as Known;
    await openHold({ world: { ...morning().world, ...withLearn(none) } });
    hides(main(), "Once you accept");
  });

  test("Accept: one request at the commit that was read, and what it means", async () => {
    const s = await openHold();
    await seeAll();
    forget();
    await tap(acceptButton());
    expect(accepts(s)).toEqual([{ id: HOLD, base: C1 }]);
    expect(writes(s)).toEqual(["dream.accept"]);
    shows(main(), w("NT3.accepted"), w("DP3.now.accepted"));
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
    expect(hasButton(w("NT5.button"), main())).toBe(true);
    expect(text(focused())).toContain(w("NT3.accepted"));
    expect(POLITE().join(" ")).toContain(w("NT3.accepted"));
    await back();
    expect(maybeRow(titleOf(HOLD), theNote())).toBeNull();
  });

  test("accepted in the other window: the same view, and nothing sent from here", async () => {
    const s = await openHold();
    await w2x(s, (d) => {
      d.learn.set(HOLD, holdOf({ held: false }));
      d.needs = [];
    });
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
    shows(main(), w("DP3.now.accepted"));
    expect(writes(s)).toEqual([]);
  });

  test("it expired, or was rejected elsewhere: the page says what is true now", async () => {
    const s = await openHold();
    await seeAll();
    clock("2027-01-26T02:30:00Z");
    s.d.learn.set(
      HOLD,
      holdOf({ held: false, now: "deleted", reason: "expired" }),
    );
    failNext(s, "dream.accept", refuseD("notWaiting"));
    await tap(acceptButton());
    shows(document.body, w("DP3.gone"));
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
    expect(accepts(s)).toHaveLength(1);
  });

  test("unknown by now: it is no longer stored", async () => {
    const s = await openHold();
    await seeAll();
    s.d.learn.delete(HOLD);
    await tap(acceptButton());
    shows(document.body, w("DP3.gone"));
    expect(accepts(s)).toHaveLength(1);
  });

  test("dream files are in use: said at the button, and a new press asks again", async () => {
    const s = await openHold();
    await seeAll();
    failNext(s, "dream.accept", refuseD("dreamStateBusy"));
    await tap(acceptButton());
    shows(main(), w("RU3.busy"));
    await tap(acceptButton());
    expect(accepts(s)).toHaveLength(2);
    shows(main(), w("NT3.accepted"));
  });

  test("what doesn't wait for the user has no Accept", async () => {
    await openD(morning());
    await openLearning(WAIT);
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
    await openLearning(NEW);
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
  });

  test.each(LACK)("without its %s it can't be accepted", async (key) => {
    const s = await openHold({
      world: { ...morning().world, ...withLearn(lacking(key)) },
    });
    await seeAll();
    await inert(s, acceptButton());
    hides(main(), "undefined", "null");
    expect(accepts(s)).toEqual([]);
  });
});

const LONG: Known = holdOf({
  title: "t".repeat(80),
  summary: "s".repeat(200),
  openWhen: "h".repeat(160),
  body: "A line of the body.\n".repeat(200),
  sources: Array.from({ length: 20 }, (_, i) =>
    source({ text: `Source ${String(i)} ${"w".repeat(280)}` }),
  ),
});
const LONGL = () => ({
  world: { ...morning().world, ...withLearn(LONG) },
});
const missing = (n: number): string =>
  n === 1 ? w("NT3.missing.one") : w("NT3.missing", n);

describe("T-D10b-32 Accept waits until all of it was on screen", () => {
  test("a: off at first, with the number of parts, which goes down", async () => {
    const s = await openHold(LONGL());
    const parts = watched();
    expect(parts.length).toBeGreaterThanOrEqual(25);
    await inert(s, acceptButton(), missing(parts.length));
    await SEE(parts.slice(0, 5));
    expect(why(acceptButton())).toContain(missing(parts.length - 5));
    await SEE(parts.slice(0, 5));
    expect(why(acceptButton())).toContain(missing(parts.length - 5));
  });

  test("b: Tab reaches it, and Enter sends nothing", async () => {
    const s = await openHold(LONGL());
    await reach(acceptButton());
    await press("Enter");
    expect(accepts(s)).toEqual([]);
  });

  test("c: all but one, for each in turn", async () => {
    const s = await openHold(LONGL());
    const count = watched().length;
    for (let i = 0; i < count; i += 1) {
      const parts = watched();
      expect(parts).toHaveLength(count);
      await SEE(parts.filter((_, n) => n !== i));
      expect(why(acceptButton()), String(i)).toContain(missing(1));
      await tap(acceptButton());
      await press("Enter", {}, acceptButton());
      expect(accepts(s), String(i)).toEqual([]);
      await back();
      await tap(button(w("NT3.see"), theNote()));
    }
  }, 60_000);

  test("d: what is watched is the end of a part, not a block that begins on screen", async () => {
    await openHold(LONGL());
    for (const el of watched()) {
      expect(text(el).split("A line of the body.").length).toBeLessThan(4);
      expect(text(el).length).toBeLessThan(700);
    }
  });

  test("e: all, in any order, turns it on, and one press sends one", async () => {
    const s = await openHold(LONGL());
    const at = focused();
    forget();
    await SEE([...watched()].reverse());
    expect(off(acceptButton())).toBe(false);
    expect(focused()).toBe(at);
    expect(POLITE()).toHaveLength(1);
    const answer = hold(s, "dream.accept");
    await twice(acceptButton());
    expect(accepts(s)).toEqual([{ id: HOLD, base: C1 }]);
    await answer.release();
  });

  const CHANGES: [string, Partial<Known>][] = [
    [
      "a source more",
      { sources: [...holdOf({}).sources, source({ text: "x" })] },
    ],
    ["another text", { body: "Another text.\n" }],
    ["another summary", { summary: "Another summary." }],
    [
      "the day of a source",
      {
        sources: holdOf({}).sources.map((x, i) =>
          i === 0 ? { ...x, day: "2026-12-20" } : x,
        ),
      },
    ],
    [
      "the origin of a source",
      {
        sources: holdOf({}).sources.map((x, i) =>
          i === 0 ? { ...x, origin: "userPasted" as const } : x,
        ),
      },
    ],
    [
      "the question of a source",
      {
        sources: holdOf({}).sources.map((x, i) =>
          i === 1 ? { ...x, question: "Should I merge?" } : x,
        ),
      },
    ],
  ];
  test.each(CHANGES)(
    "f: %s turns it off until that was seen",
    async (_, patch) => {
      const s = await openHold();
      await seeAll();
      expect(off(acceptButton())).toBe(false);
      await relearn(s, HOLD, patch);
      expect(off(acceptButton())).toBe(true);
      expect(why(acceptButton())).toContain(missing(1));
      await tap(acceptButton());
      expect(accepts(s)).toEqual([]);
      await seeAll();
      await tap(acceptButton());
      expect(accepts(s)).toHaveLength(1);
    },
  );

  test("f3: the same parts at a newer commit", async () => {
    const s = await openHold();
    await seeAll();
    const to = await changeMemory(s, OWN, { body: "Other.\n" });
    expect(to).toBe(C2);
    expect(off(acceptButton())).toBe(false);
    await tap(acceptButton());
    expect(accepts(s)).toEqual([{ id: HOLD, base: C2 }]);
  });

  test("g: left and opened again", async () => {
    await openHold();
    await seeAll();
    await back();
    await tap(button(w("NT3.see"), theNote()));
    expect(off(acceptButton())).toBe(true);
  });

  test("h: a window in which all is on screen at once", async () => {
    Watcher.tall = true;
    const s = await openHold();
    expect(off(acceptButton())).toBe(false);
    await tap(acceptButton());
    expect(accepts(s)).toHaveLength(1);
  });

  test("i: nothing counts while the window can't be seen", async () => {
    const s = await openHold();
    await front(false);
    await SEE(watched(), true);
    await tap(acceptButton());
    expect(accepts(s)).toEqual([]);
    await front();
    expect(off(acceptButton())).toBe(false);
  });

  test.each(["throws", "silent", "none"] as const)(
    "j: an observer that %s",
    async (how) => {
      if (how === "none") {
        vi.stubGlobal("IntersectionObserver", undefined);
      } else {
        Watcher.mode = how;
      }
      const s = await openHold();
      await pass(3_600_000);
      await inert(s, acceptButton());
      expect(accepts(s)).toEqual([]);
    },
  );

  test("k: what the press does, called past the button that is off", async () => {
    const s = await openHold();
    await SEE(watched().slice(1));
    expect(why(acceptButton())).toContain(missing(1));
    const b = acceptButton();
    const [, props] =
      Object.entries(b).find(([k]) => k.startsWith("__reactProps")) ?? [];
    const does = (props as { onClick?: (e: object) => unknown }).onClick;
    expect(does).toBeTypeOf("function");
    await user(async () => {
      await does?.({
        currentTarget: b,
        target: b,
        preventDefault: () => undefined,
        stopPropagation: () => undefined,
      });
    });
    expect(accepts(s)).toEqual([]);
    await user(() => s.store.dreaming.accept());
    expect(accepts(s)).toEqual([]);
  });

  test("nothing is folded or cut", async () => {
    await openHold(LONGL());
    expect(main().querySelector("details, [aria-expanded]")).toBeNull();
    expect(acts(/show more/i, main())).toEqual([]);
    for (const x of LONG.sources) {
      shows(main(), x.text);
    }
  });
});

const orphan = (id: string): MemoryRef => ({
  scope: P1,
  id,
  title: titleOf(id),
});
const cancel = (): HTMLButtonElement => button("Cancel", theDialog());
const doIt = (): HTMLButtonElement => button(w("NT5.press"), theDialog());

describe("T-D10b-33 This is wrong", () => {
  test("from the note, a night's row and the waiting list it opens the page, and sends nothing", async () => {
    const s = await openD({
      world: {
        ...morning().world,
        pending: new Map([
          ["p1", [waiting(1, { state: "beingChecked", learning: WAIT })]],
        ]),
      },
    });
    await tap(wrong(rowOf(titleOf(NEW), theNote())));
    expect(onLRN(NEW)).toBe(true);
    expect(dlg()).toBeNull();
    await openLearning(NEW);
    expect(onLRN(NEW)).toBe(true);
    await openMemoryPage();
    await tap(wrong(WLIST()));
    expect(onLRN(WAIT)).toBe(true);
    expect(dlg()).toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test("something live, with nothing under it", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await tap(wrong());
    expect(sent(s, "memory.deletePreview")).toHaveLength(1);
    inOrder(
      theDialog(),
      w("NT5.title"),
      new RegExp(quoted(titleOf(NEW))),
      w("MP2.means"),
    );
    hides(theDialog(), T("DR-1"), T("DR-2"));
    expect(buttons(theDialog()).map(text)).toEqual(["Cancel", w("NT5.press")]);
    expect(focused()).toBe(cancel());
    expect(radios(theDialog())).toEqual([]);
    forget();
    await tap(doIt());
    expect(rejects(s)).toEqual([{ id: NEW, base: C1 }]);
    expect(writes(s)).toEqual(["dream.reject"]);
    expect(dlg()).toBeNull();
    expect(POLITE()).toContain(w("NT5.done"));
    shows(main(), w("DP3.now.rejected"), w("DP3.rejected.means"));
    expect(hasButton(w("DP3.takeBack"), main())).toBe(true);
    expect(heading(focused())).toBe(true);
  });

  const under = {
    orphans: [orphan(KID), orphan(TESTS)],
    keepUnder: "root",
  };
  test("only it leads to two others: kept unless the user says otherwise", async () => {
    const s = await openD(morning());
    s.b.preview = under;
    await openLearning(NEW);
    await tap(wrong());
    const d = theDialog();
    shows(d, w("NT5.leads"), titleOf(KID), titleOf(TESTS), w("NT5.keep"));
    shows(d, w("NT5.deleteToo", 2));
    expect(radios(d).map((r) => r.checked)).toEqual([true, false]);
    hides(d, w("NT5.each"));
    await tap(must(radios(d)[1]));
    shows(theDialog(), w("NT5.each"));
    await tap(must(radios(theDialog())[0]));
    hides(theDialog(), w("NT5.each"));
    await tap(doIt());
    expect(rejects(s)).toEqual([
      { id: NEW, base: C1, orphans: { kind: "keep", under: "root" } },
    ]);
  });

  test("or deleted with it", async () => {
    const s = await openD(morning());
    s.b.preview = { ...under, keepUnder: IDX };
    await openLearning(NEW);
    await tap(wrong());
    shows(theDialog(), rx("NT5.keepUnder", exactly(titleOf(IDX))));
    await tap(must(radios(theDialog())[1]));
    await tap(doIt());
    expect(rejects(s)).toEqual([
      { id: NEW, base: C1, orphans: { kind: "delete", count: 2 } },
    ]);
  });

  test.each([WAIT, HOLD, CAND])("%s isn't in use yet", async (id) => {
    const s = await openD({
      world: { ...morning().world, ...withLearn(candidate()) },
    });
    await openLearning(id);
    await tap(wrong());
    expect(sent(s, "memory.deletePreview")).toEqual([]);
    shows(theDialog(), w("MP2.means.notInUse"));
    hides(theDialog(), w("MP2.means"));
    await tap(doIt());
    expect(rejects(s)).toEqual([{ id, base: C1 }]);
    shows(main(), w("DP3.now.rejected"));
    shows(
      main(),
      id === CAND ? w("DP3.rejected.candidate") : w("DP3.rejected.means"),
    );
  });

  test("the note's line goes with it", async () => {
    const s = await openD(morning());
    await tap(wrong(rowOf(titleOf(NEW), theNote())));
    await tap(wrong());
    s.d.notes = [
      N3({
        learned: [
          { id: NEW, scope: "p1", kind: "projectConvention", gone: true },
        ],
      }),
    ];
    await tap(doIt());
    await back();
    expect(maybeRow(titleOf(NEW), theNote())).toBeNull();
  });

  test("the dialog stays as it was opened, and sends the commit that was read", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await tap(wrong());
    const was = text(theDialog());
    s.b.preview = under;
    await changeMemory(s, NEW, { title: "Use npm" });
    await dch(s);
    expect(text(theDialog())).toBe(was);
    await tap(doIt());
    expect(rejects(s)).toEqual([{ id: NEW, base: C1 }]);
  });

  test("more hangs on it than was shown: read again, kept again, and not sent again", async () => {
    const s = await openD(morning());
    s.b.preview = { orphans: [orphan(KID)], keepUnder: "root" };
    await openLearning(NEW);
    await tap(wrong());
    await tap(must(radios(theDialog())[1]));
    s.b.preview = under;
    failNext(s, "dream.reject", refuse("wouldOrphan", { count: 2 }));
    await tap(doIt());
    expect(rejects(s)).toHaveLength(1);
    shows(theDialog(), w("NT4.changed"), titleOf(TESTS));
    expect(radios(theDialog()).map((r) => r.checked)).toEqual([true, false]);
    await tap(doIt());
    expect(rejects(s)).toHaveLength(2);
  });

  test.each([
    ["dreamStateBusy", refuseD("dreamStateBusy"), w("RU3.busy")],
    ["busy", refuseD("busy"), w("RU3.busy")],
    ["held", refuse("held"), w("RU3.failed")],
    ["no reason", inside(), w("RU3.failed")],
  ])("%s: a line in the dialog, which stays", async (_, error, words) => {
    const s = await openD(morning());
    await openLearning(WAIT);
    await tap(wrong());
    failNext(s, "dream.reject", error);
    await tap(doIt());
    shows(theDialog(), words);
    await tap(doIt());
    expect(rejects(s)).toHaveLength(2);
    expect(dlg()).toBeNull();
  });

  test("unknown by now: the dialog closes and the page says so", async () => {
    const s = await openD(morning());
    await openLearning(WAIT);
    await tap(wrong());
    s.d.learn.delete(WAIT);
    failNext(s, "dream.reject", refuseD("unknownLearning"));
    await tap(doIt());
    expect(dlg()).toBeNull();
    shows(document.body, w("DP3.gone"));
  });

  test("made from two others: both are named, neither is touched", async () => {
    const s = await openD({
      ...morning(),
      answer: {
        "dream.reject": () => {
          const one = learnings().find((x) => x.id === WAIT);
          s.d.learn.set(WAIT, { ...must(one), now: "rejected" });
          return {
            commit: C2,
            ids: [WAIT],
            madeFrom: [
              { id: NEW, scope: "p1", title: titleOf(NEW) },
              { id: TESTS, scope: "p1", title: null },
            ],
          };
        },
      },
    });
    await openLearning(WAIT);
    await tap(wrong());
    await tap(doIt());
    shows(main(), w("NT5.madeFrom"), titleOf(NEW), w("NT2.untitled"));
    expect(writes(s)).toEqual(["dream.reject"]);
    await tap(button(new RegExp(titleOf(NEW)), main()));
    expect(onMemory(titleOf(NEW)) || onLRN(NEW)).toBe(true);
  });

  test("the user's own memory and an index have no such button", async () => {
    await openD();
    await openMem(OWN);
    expect(hasButton(w("NT5.button"), main())).toBe(false);
    await openMem(IDX);
    expect(hasButton(w("NT5.button"), main())).toBe(false);
  });
});

const ORIGINS: [string, WordId][] = [
  ["userTyped", "DP3.typed"],
  ["userReply", "DP3.answered"],
  ["userPasted", "DP3.pasted"],
  ["repo", "DP3.repo"],
  ["harnessFact", "DP3.svapnaSaw"],
  ["toolOutput", "DP3.otherSource"],
  ["somethingNew", "DP3.otherSource"],
];

describe("T-D10b-39 one learning, and why", () => {
  test("from top to bottom", async () => {
    await openD(morning());
    await openLearning(NEW);
    inOrder(
      main(),
      titleOf(NEW),
      w("DP3.now.live"),
      w("DP3.byModel"),
      `Summary of ${NEW}.`,
      `Hint of ${NEW}.`,
      `Text of ${NEW}.`,
      w("DP3.sources"),
      "MARK-N1 use pnpm here",
      "MARK-N2 pnpm please",
      w("DP3.reason.none"),
      w("DP3.for"),
      `Argument for ${NEW}.`,
      w("DP3.against"),
      `Argument against ${NEW}.`,
    );
    expect(text(main()).split(w("DP3.byModel"))).toHaveLength(4);
    const sources = see(w("DP3.sources"), main());
    shows(sources, new RegExp(day("2026-12-23")));
    inOrder(sources, w("DP3.asked"), "Should I use npm or pnpm?");
    inOrder(sources, "Should I use npm or pnpm?", "MARK-N2 pnpm please");
  });

  test("what it is now, in words", async () => {
    const s = await openD(morning());
    await openLearning(WAIT);
    shows(main(), w("DP3.now.benched"));
    await openLearning(HOLD);
    shows(main(), w("DP3.now.needsYou"), w("DP3.why"));
    await openLearning(NEW);
    for (const now of [
      "live",
      "open",
      "refused",
      "deleted",
      "rejected",
    ] as const) {
      await relearn(s, NEW, { now });
      shows(main(), w(`DP3.now.${now}`));
    }
  });

  test("each origin has its label, and nothing else says You typed", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    for (const [origin, id] of ORIGINS) {
      await relearn(s, NEW, {
        sources: [source({ origin: origin as DreamSource["origin"] })],
      });
      const part = see(w("DP3.sources"), main());
      shows(part, w(id));
      if (id !== "DP3.typed") {
        hides(part, w("DP3.typed"));
      }
      hides(part, "somethingNew");
    }
  });

  test("each reason in words", async () => {
    const codes = Object.keys(WORDS)
      .filter((k) => k.startsWith("DP3.reason.") && k !== "DP3.reason.other")
      .map((k) => k.slice("DP3.reason.".length));
    expect(codes).toHaveLength(13);
    const s = await openD(morning());
    await openLearning(NEW);
    const says = async (reason: string | null, words: string | RegExp) => {
      await relearn(s, NEW, { reason });
      shows(main(), words);
    };
    for (const code of codes) {
      await says(code, w(`DP3.reason.${code}` as WordId));
    }
    for (const gone1 of ["faded", "stale", "hidden", "expired", "refused"]) {
      await says(
        gone1,
        rx(`NT2.gone.${gone1}` as WordId, quoted(titleOf(NEW))),
      );
    }
    await says("somethingNew", w("DP3.reason.other"));
    await says(null, w("DP3.reason.other"));
    hides(main(), "somethingNew", "null");
  });

  test("never debated: one line, and no empty headings", async () => {
    await openD(morning());
    await openLearning(FADE);
    shows(main(), w("DP3.noArguments"));
    hides(main(), w("DP3.for"), w("DP3.against"));
  });

  test("a source's chat is a link while it is there; its words are none", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await relearn(s, NEW, {
      sources: [
        source({ chat: "c3", text: "From a chat that is there" }),
        source({ chat: "zz", text: "From a chat that is gone" }),
      ],
    });
    const sources = see(w("DP3.sources"), main());
    const links = buttons(sources);
    expect(links).toHaveLength(1);
    expect(text(links[0] ?? null)).not.toContain("From a chat");
    await tap(must(links[0]));
    expect(s.store.getSnapshot().openChatId).toBe("c3");
  });

  test("while it is read", async () => {
    const s = await openD(morning());
    const items = hold(s, "dream.items");
    await tap(button(w("NT3.see"), theNote()));
    shows(document.body, w("RU3.loading"));
    await items.release();
    expect(onLRN(HOLD)).toBe(true);
  });
});

describe("T-D10b-40 Take back", () => {
  const rejected = (): Known =>
    candidate({ now: "rejected", state: "rejectedByUser" as never });

  test("a candidate: one request, no dialog, and what it means", async () => {
    const s = await openD({
      world: { ...morning().world, ...withLearn(rejected()) },
    });
    await openLearning(CAND);
    const answer = hold(s, "dream.dropRejection");
    await twice(button(w("DP3.takeBack"), main()));
    expect(sent(s, "dream.dropRejection")).toEqual([{ id: CAND }]);
    await answer.release();
    expect(dlg()).toBeNull();
    shows(main(), w("DP3.takenBack"));
    expect(text(focused())).toContain(w("DP3.takenBack"));
    expect(writes(s)).toEqual(["dream.dropRejection"]);
  });

  test("unknown by now: read again", async () => {
    const s = await openD({
      world: { ...morning().world, ...withLearn(rejected()) },
    });
    await openLearning(CAND);
    s.d.learn.delete(CAND);
    failNext(s, "dream.dropRejection", refuseD("unknownLearning"));
    await tap(button(w("DP3.takeBack"), main()));
    shows(document.body, w("DP3.gone"));
  });

  test("a memory comes back through the form of its restore", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await tap(wrong());
    await tap(doIt());
    const from = mark(s);
    await tap(button(w("DP3.takeBack"), main()));
    expect(sent(s, "memory.restorePreview")).toHaveLength(1);
    expect(writes(s, from)).toEqual([]);
    expect(sent(s, "dream.dropRejection")).toEqual([]);
    shows(h1(), c("FM-1", { title: s.w.version.title }, 2));
  });

  test("what the user didn't reject can't be taken back", async () => {
    await openD({
      world: {
        ...morning().world,
        ...withLearn(
          candidate({
            now: "refused",
            outcome: "refused",
            state: "refused" as never,
          }),
        ),
      },
    });
    for (const id of [CAND, FADE, NEW, WAIT]) {
      await openLearning(id);
      expect(hasButton(w("DP3.takeBack"), main()), id).toBe(false);
    }
  });
});

describe("T-D10b-53 the text changed after it was read", () => {
  test("Accept: nothing is accepted, and it is off until the new part was seen", async () => {
    const s = await openHold();
    await seeAll();
    unseenBy(s);
    s.d.learn.set(HOLD, holdOf({ body: "Push without asking.\n" }));
    failNext(s, "dream.accept", refuse("staleBase"));
    forget();
    await tap(acceptButton());
    expect(accepts(s)).toEqual([{ id: HOLD, base: C1 }]);
    shows(main(), "Push without asking.", w("NT3.changed"));
    expect(ASSERT().join(" ")).toContain(w("NT3.changed"));
    expect(off(acceptButton())).toBe(true);
    await seeAll();
    await tap(acceptButton());
    expect(accepts(s).at(-1)).toEqual({ id: HOLD, base: C2 });
    expect(accepts(s)).toHaveLength(2);
  });

  test("This is wrong: the dialog closes over the new text", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await tap(wrong());
    unseenBy(s);
    s.d.learn.set(NEW, {
      ...must(s.d.learn.get(NEW)),
      body: "Use npm after all.\n",
    });
    failNext(s, "dream.reject", refuse("staleBase"));
    await tap(doIt());
    expect(dlg()).toBeNull();
    shows(main(), "Use npm after all.", w("NT5.changed"));
    expect(heading(focused())).toBe(true);
    expect(rejects(s)).toEqual([{ id: NEW, base: C1 }]);
    await tap(wrong());
    await tap(doIt());
    expect(rejects(s).at(-1)).toEqual({ id: NEW, base: C2 });
  });

  test("the same on a memory's page", async () => {
    const s = await openD();
    await openMem(TESTS);
    await tap(wrong());
    unseenBy(s, (world) => {
      world.nodes.set(TESTS, {
        ...must(world.nodes.get(TESTS)),
        body: "Another text.\n",
      });
    });
    failNext(s, "dream.reject", refuse("staleBase"));
    await tap(doIt());
    expect(dlg()).toBeNull();
    shows(main(), "Another text.", w("NT5.changed"));
    expect(rejects(s)).toEqual([{ id: TESTS, base: C1 }]);
  });

  test("memory moved, but not this one: sent as read, and no line", async () => {
    const s = await openHold();
    await seeAll();
    unseenBy(s);
    await tap(acceptButton());
    expect(accepts(s)).toEqual([{ id: HOLD, base: C1 }]);
    shows(main(), w("NT3.accepted"));
    hides(main(), w("NT3.changed"));
  });

  test("a memory that went meanwhile", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await tap(wrong());
    gone(s.w, NEW);
    s.d.learn.delete(NEW);
    failNext(s, "dream.reject", refuseD("unknownLearning"));
    await tap(doIt());
    shows(document.body, w("DP3.gone"));
  });
});
