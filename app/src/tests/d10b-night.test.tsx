// @vitest-environment jsdom
// One night's page, and the offer to merge (d10b-dream-screens-tests.md T-D10b-38 and 52).
import { describe, expect, test } from "vitest";
import type { MemoryItem } from "../generated/MemoryItem";
import { type WordId, count, w } from "./d10b-copy";
import {
  DREAMS,
  FADE,
  HELIUM,
  HOLD,
  type Known,
  N3,
  NEW,
  NOTE,
  PTR,
  ROOTP,
  type SD,
  TESTS,
  WAIT,
  back,
  button,
  buttons,
  candidate,
  clock,
  dch,
  focused,
  front,
  h1,
  hasButton,
  hides,
  inOrder,
  learnings,
  main,
  morning,
  must,
  need,
  nightDay,
  onLRN,
  onMemory,
  openD,
  openDP,
  openNight,
  part,
  quoted,
  rowOf,
  rowsIn,
  rx,
  see,
  sent,
  shows,
  tap,
  text,
  theDialog,
  theNote,
  titleOf,
  useD10bEnv,
  w2x,
  writes,
  since,
} from "./d10b-fixtures";
import { gone, next, store } from "./m5b-fixtures";

useD10bEnv();

const list = (): HTMLElement => see(w("DP2.learnings"), main());
const learn = (id: string): HTMLElement => rowOf(titleOf(id), list());

describe("T-D10b-38 one night", () => {
  test("its note in full, then a row for each learning", async () => {
    await openD(morning());
    await openNight(3);
    expect(focused()).toBe(h1());
    shows(h1(), rx("DP2.title", nightDay(3)));
    inOrder(
      main(),
      rx("NT2.accept", quoted(titleOf(HOLD))),
      rx("NT2.learned", quoted(titleOf(NEW))),
      rx("NT2.checking", quoted(titleOf(WAIT)), "3"),
      rx("NT2.gone.faded", quoted(titleOf(FADE))),
      rx("NT2.gone.hidden", quoted(titleOf(PTR))),
      rx("NT6.tokens", HELIUM, "41,000", "9,000"),
    );
    expect(hasButton(rx("NT4.undo", nightDay(3)), main())).toBe(true);
    expect(rowsIn(list())).toHaveLength(5);
    const said: [string, string, number][] = [
      [NEW, w("DP2.out.live"), 2],
      [WAIT, w("DP2.out.benched"), 1],
      [HOLD, w("DP2.out.needsYou"), 2],
      [FADE, w("DP2.out.deleted"), 1],
      [PTR, w("DP2.out.hidden"), 1],
    ];
    for (const [id, words, sources] of said) {
      shows(learn(id), words, count("DP2.sources", sources));
    }
    shows(learn(NEW), "alpha", new RegExp(quoted(titleOf(NEW))));
    expect(text(main()).split(w("DP3.byModel"))).toHaveLength(2);
  });

  const OUT: [Partial<Known>, WordId, WordId | null][] = [
    [{ outcome: "live", now: "live" }, "DP2.out.live", null],
    [{ outcome: "live", now: "deleted" }, "DP2.out.live", "DP3.now.deleted"],
    [{ outcome: "live", now: "rejected" }, "DP2.out.live", "DP3.now.rejected"],
    [{ outcome: "benched", now: "live" }, "DP2.out.benched", "DP3.now.live"],
    [{ outcome: "notYet", now: "open" }, "DP2.out.notYet", null],
    [{ outcome: "refused", now: "refused" }, "DP2.out.refused", null],
    [{ outcome: "dropped", now: "deleted" }, "DP2.out.dropped", null],
    [
      { outcome: "needsYou", now: "live" },
      "DP2.out.needsYou.past",
      "DP3.now.live",
    ],
    [
      { outcome: "needsYou", now: "benched", held: false },
      "DP2.out.needsYou.past",
      "DP3.now.accepted",
    ],
  ];
  test.each(OUT)("%j", async (patch, out, now) => {
    const one: Known = {
      ...must(learnings()[0]),
      held: false,
      ...patch,
    };
    await openD(morning({}, { learn: new Map([[NEW, one]]) }));
    await openNight(3);
    shows(learn(NEW), now === null ? w(out) : since(out, now));
  });

  test("a claim is in quotation marks like a title", async () => {
    await openD(
      morning(
        {},
        { learn: new Map([["cand0001", candidate({ now: "open" })]]) },
      ),
    );
    await openNight(3);
    shows(learn("cand0001"), new RegExp(quoted(titleOf("cand0001"))));
  });

  test("a night without a note, one whose details are gone, and one that is gone", async () => {
    const s = await openD({ world: { learn: new Map() } });
    await openNight(3);
    shows(main(), w("DP2.nothing"));
    await back();
    s.d.notes = [N3({ seen: true })];
    s.d.trimmed = true;
    await openNight(3);
    shows(main(), w("DP2.trimmed"), titleOf(NEW));
    expect(part(w("DP2.learnings"), main())).toBeNull();
    await openDP();
    s.d.runs = [];
    await tap(button(new RegExp(nightDay(3)), see(w("DP1.nights"), main())));
    shows(document.body, w("DP2.gone"));
  });
});

const user = (): Known => ({
  ...must(learnings()[0]),
  id: ROOTP,
  title: titleOf(ROOTP),
  scope: "user",
  kind: "userPreference",
});
const offer = () => {
  const o = morning(
    { needsYou: [need("merge", [ROOTP, NEW, TESTS])] },
    {
      needs: [],
      learn: new Map([...learnings(), user()].map((one) => [one.id, one])),
    },
  );
  return o;
};
const copies = (): HTMLElement => see(w("NT2.copies"), main());
const deleted = (s: SD, id: string): void => {
  gone(s.w, id);
  next(s.w);
};

describe("T-D10b-52 the offer to merge", () => {
  test("on the note, first, and nowhere that counts", async () => {
    await openD(offer());
    const line = rowOf(rx("NT2.merge", quoted(titleOf(ROOTP))), theNote());
    expect(rowsIn(theNote())[0]).toBe(line);
    expect(text(DREAMS())).toBe(w("NT7.entry"));
    await openDP();
    expect(part(w("DP1.needs"), main())).toBeNull();
    await openNight(3);
    shows(main(), rx("NT2.merge", quoted(titleOf(ROOTP))));
  });

  test("See it: both copies with their text, nothing chosen, and Close ends it", async () => {
    const s = await openD(offer());
    store(s.w, NEW, { body: "Copy one.\n" });
    store(s.w, TESTS, { body: "Copy two.\n" });
    const line = rowOf(rx("NT2.merge", quoted(titleOf(ROOTP))), theNote());
    await tap(must(buttons(line)[0]));
    expect(onLRN(ROOTP)).toBe(true);
    shows(copies(), titleOf(NEW), "Copy one.", titleOf(TESTS), "Copy two.");
    expect(buttons(copies()).filter((b) => text(b) === "Delete")).toHaveLength(
      2,
    );
    expect(copies().querySelector("input:checked")).toBeNull();
    await tap(button(new RegExp(titleOf(TESTS)), copies()));
    expect(onMemory(titleOf(TESTS))).toBe(true);
    await back();
    await back();
    expect(writes(s)).toEqual([]);
    await tap(button(w("NT2.close"), theNote()));
    clock("2026-12-27T02:30:00Z");
    await front(false);
    await front();
    expect(NOTE()).toBeNull();
    expect(sent(s, "dream.noteSeen")).toHaveLength(1);
  });

  test("one copy is deleted: the other is left", async () => {
    const s = await openD(offer());
    const line = () =>
      rowOf(new RegExp(`${quoted(titleOf(ROOTP))} now holds`), theNote());
    await tap(must(buttons(line())[0]));
    await tap(must(buttons(copies()).find((b) => text(b) === "Delete")));
    await tap(must(buttons(theDialog()).find((b) => text(b) === "Delete")));
    expect(sent(s, "memory.delete")).toHaveLength(1);
    hides(copies(), titleOf(NEW));
    shows(copies(), titleOf(TESTS));
    await back();
    s.d.notes = [
      N3({
        needsYou: [
          need("merge", [ROOTP, NEW, TESTS], {
            titles: [titleOf(ROOTP), null, titleOf(TESTS)],
            scopes: ["user", null, "p1"],
            gone: true,
          }),
        ],
      }),
    ];
    await dch(s);
    shows(line(), rx("NT2.merge.one", quoted(titleOf(ROOTP))));
  });

  test("a copy that was gone before isn't listed", async () => {
    const s = await openD(offer());
    deleted(s, NEW);
    await w2x(s, (d) => {
      d.notes = [
        N3({
          needsYou: [
            need("merge", [ROOTP, NEW, TESTS], {
              titles: [titleOf(ROOTP), null, titleOf(TESTS)],
              scopes: ["user", null, "p1"],
              gone: true,
            }),
          ],
        }),
      ];
    });
    await tap(
      must(
        buttons(
          rowOf(rx("NT2.merge.one", quoted(titleOf(ROOTP))), theNote()),
        )[0],
      ),
    );
    shows(copies(), titleOf(TESTS));
    hides(copies(), titleOf(NEW), w("NT2.deleted"));
    const items: MemoryItem[] = s.w.graphs.get("p1")?.items ?? [];
    expect(items.some((i) => i.id === NEW)).toBe(false);
  });
});
