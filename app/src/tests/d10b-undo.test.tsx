// @vitest-environment jsdom
// Undoing a night (d10b-dream-screens-tests.md T-D10b-34 and 35).
import { describe, expect, test } from "vitest";
import type { DreamRefusal } from "../generated/DreamRefusal";
import type { DreamUndoLists } from "../generated/DreamUndoLists";
import { WORDS, type WordId, w } from "./d10b-copy";
import {
  FADE,
  HOLD,
  N3,
  NEW,
  NOTE,
  PTR,
  type SD,
  UNDO3,
  WAIT,
  back,
  button,
  clock,
  dch,
  entry,
  E3,
  failNext,
  focused,
  hasButton,
  heading,
  hides,
  inOrder,
  inert,
  inside,
  main,
  morning,
  must,
  nightDay,
  noteOf,
  off,
  openD,
  openNight,
  part,
  refuseD,
  rowOf,
  rowsIn,
  runOf,
  rx,
  see,
  sent,
  shows,
  tap,
  text,
  theDialog,
  theNote,
  titleOf,
  twice,
  useD10bEnv,
  w2x,
  writes,
  hold,
  since,
} from "./d10b-fixtures";
import { disconnected } from "./harness";
import {
  C1,
  C2,
  POLITE,
  dlg,
  drop,
  forget,
  reconnect,
  refuse,
} from "./m5-fixtures";

useD10bEnv();

const LISTS = UNDO3 as DreamUndoLists;
const undoes = (s: SD) => sent(s, "dream.undo");
const undo = (n = 3): RegExp => rx("NT4.undo", nightDay(n));
const doIt = (): HTMLButtonElement => button(w("NT4.press"), theDialog());
const ids = (n: number, name: string) =>
  Array.from({ length: n }, (_, i) => ({
    id: `${name}${String(i).padStart(4, "0")}`,
    title: `${name} ${String(i)}`,
  }));
const lists = (patch: Partial<DreamUndoLists>) =>
  morning({}, { undo: { ...LISTS, ...patch } });

async function opened(o = morning()): Promise<SD> {
  const s = await openD(o);
  await tap(button(undo(), theNote()));
  return s;
}

describe("T-D10b-34 undo this night", () => {
  test("in the note's foot and on its night, and on no other night", async () => {
    await openD(morning());
    expect(hasButton(undo(), theNote())).toBe(true);
    await openNight(3);
    expect(hasButton(undo(), main())).toBe(true);
    await openNight(2);
    expect(hasButton(/^Undo/, main())).toBe(false);
  });

  test.each<DreamRefusal>([
    "notNewest",
    "tooOld",
    "nothingToUndo",
    "alreadyUndone",
  ])("%s: there is no button", async (none) => {
    await openD(morning({}, { undo: { none } }));
    expect(hasButton(/^Undo/, theNote())).toBe(false);
    await openNight(3);
    expect(hasButton(/^Undo/, main())).toBe(false);
  });

  test("a: the three lists, and what it means", async () => {
    const s = await opened();
    const d = theDialog();
    inOrder(
      d,
      rx("NT4.title", nightDay(3)),
      w("NT4.goes"),
      titleOf(NEW),
      titleOf(WAIT),
      titleOf(HOLD),
      w("NT4.back"),
      titleOf(FADE),
      w("NT4.stays"),
      titleOf(PTR),
      w("NT4.why.touched"),
    );
    shows(d, w("NT4.counts"));
    expect(focused()).toBe(button("Cancel", d));
    expect(writes(s)).toEqual([]);
  });

  const EMPTY: [string, Partial<DreamUndoLists>, WordId][] = [
    ["b", { goes: [] }, "NT4.goes"],
    ["c", { back: [] }, "NT4.back"],
    ["d", { stays: [] }, "NT4.stays"],
  ];
  test.each(EMPTY)("%s: an empty list is left out", async (_, patch, id) => {
    await opened(lists(patch));
    expect(part(w(id), theDialog())).toBeNull();
    expect(text(theDialog()).includes(w("NT4.counts"))).toBe(id !== "NT4.goes");
    expect(off(doIt())).toBe(false);
  });

  test("e: only what stays: nothing can be undone", async () => {
    const s = await opened(lists({ goes: [], back: [] }));
    await inert(s, doIt(), w("NT4.nothing"));
    expect(undoes(s)).toEqual([]);
  });

  test("f: sixty in a list are all there; f2: of more than 200 the rest is counted", async () => {
    await opened(lists({ goes: ids(60, "goes"), back: ids(231, "back") }));
    expect(rowsIn(see(w("NT4.goes"), theDialog()))).toHaveLength(60);
    const long = see(w("NT4.back"), theDialog());
    expect(
      rowsIn(long).filter((r) =>
        /^back \d/.test(text(r).replace(/["\u201C]/g, "")),
      ),
    ).toHaveLength(200);
    shows(long, w("NT4.more", 31));
  });

  test("g: each reason why something stays", async () => {
    const whys = [
      "touched",
      "moved",
      "hidden",
      "returned",
      "gone",
      "titleTaken",
      "secret",
      "codeRefGone",
      "evidenceGone",
      "somethingNew",
    ];
    const stays = whys.map((why, i) => ({
      id: `stay000${String(i)}`,
      title: why === "secret" ? null : `Stays ${String(i)}`,
      why,
    }));
    await opened(lists({ stays: stays as unknown as DreamUndoLists["stays"] }));
    const at = see(w("NT4.stays"), theDialog());
    for (const [i, why] of whys.entries()) {
      const key = `NT4.why.${why}`;
      const id = (key in WORDS ? key : "NT4.why.other") as WordId;
      shows(
        rowOf(why === "secret" ? w("NT2.untitled") : `Stays ${String(i)}`, at),
        w(id),
      );
    }
    hides(at, "somethingNew", "null");
  });

  test("the press sends the preview's two values, once", async () => {
    const s = await opened();
    forget();
    const answer = hold(s, "dream.undo");
    await twice(doIt());
    expect(undoes(s)).toEqual([{ run: runOf(3), base: C1 }]);
    await answer.release();
    expect(dlg()).toBeNull();
    expect(POLITE()).toContain(w("NT4.done"));
    expect(writes(s)).toEqual(["dream.undo"]);
    if (NOTE() !== null) {
      expect(hasButton(/^Undo/, theNote())).toBe(false);
    }
    expect(heading(focused())).toBe(true);
    await openNight(3);
    expect(hasButton(/^Undo/, main())).toBe(false);
    shows(
      rowOf(titleOf(NEW), see(w("DP2.learnings"), main())),
      since("DP2.out.live", "DP3.now.rejected"),
    );
  });

  test("Cancel sends nothing", async () => {
    const s = await opened();
    await tap(button("Cancel", theDialog()));
    expect(dlg()).toBeNull();
    expect(focused()).toBe(button(undo(), theNote()));
    expect(writes(s)).toEqual([]);
  });
});

describe("T-D10b-35 undo, when time or memory has moved on", () => {
  test("a: seen a week later it still names its own day", async () => {
    await openD({
      ...morning(),
      before: () => {
        clock("2027-01-01T02:30:00Z");
      },
    });
    expect(hasButton(undo(), theNote())).toBe(true);
  });

  const ENDS: [string, DreamRefusal, string][] = [
    ["b: past the seventh day", "tooOld", w("NT4.tooOld")],
    ["c: a newer night came", "notNewest", w("NT4.notNewest")],
    ["e: undone in the other window", "alreadyUndone", w("NT4.alreadyUndone")],
  ];
  test.each(ENDS)("%s", async (_, none, words) => {
    const s = await opened();
    s.d.undo = { none };
    failNext(s, "dream.undo", refuseD(none));
    await tap(doIt());
    expect(dlg()).toBeNull();
    shows(document.body, words);
    expect(hasButton(undo())).toBe(false);
    expect(undoes(s)).toHaveLength(1);
  });

  test("d: memory moved: read and drawn again, and only a new press sends", async () => {
    const s = await opened();
    s.d.undo = { ...LISTS, base: C2, goes: [LISTS.goes[0]].map(must) };
    failNext(s, "dream.undo", refuse("staleBase"));
    await tap(doIt());
    shows(theDialog(), w("NT4.changed"));
    hides(theDialog(), titleOf(WAIT));
    expect(focused()).toBe(button("Cancel", theDialog()));
    expect(undoes(s)).toHaveLength(1);
    await tap(doIt());
    expect(undoes(s).at(-1)).toEqual({ run: runOf(3), base: C2 });
  });

  test("d2: memory moves before the press: the dialog stays as drawn", async () => {
    const s = await opened();
    const was = text(theDialog());
    s.d.undo = { ...LISTS, base: C2, goes: [] };
    await dch(s);
    expect(text(theDialog())).toBe(was);
    failNext(s, "dream.undo", refuse("staleBase"));
    await tap(doIt());
    expect(undoes(s)).toEqual([{ run: runOf(3), base: C1 }]);
    shows(theDialog(), w("NT4.changed"));
  });

  test.each([
    ["held", refuse("held"), w("RU3.failed")],
    ["dreamStateBusy", refuseD("dreamStateBusy"), w("RU3.busy")],
    ["no reason", inside(), w("RU3.failed")],
  ])("f: %s: the line inside, and the dialog stays", async (_, e, words) => {
    const s = await opened();
    failNext(s, "dream.undo", e);
    await tap(doIt());
    shows(theDialog(), words);
    await tap(doIt());
    expect(undoes(s)).toHaveLength(2);
    expect(dlg()).toBeNull();
  });

  test("g: the connection goes after the press: not sent again", async () => {
    const s = await opened();
    const answer = hold(s, "dream.undo");
    await tap(doIt());
    await drop(s);
    await answer.fail(disconnected());
    const reads = sent(s, "dream.undoPreview").length;
    await reconnect(s);
    expect(undoes(s)).toHaveLength(1);
    expect(sent(s, "dream.undoPreview").length).toBeGreaterThan(reads);
  });

  test("h: the night that can be undone is an older one", async () => {
    await openD({
      world: {
        notes: [
          noteOf(3, { learned: must(N3().learned) }),
          noteOf(2, { gone: must(N3().gone) }),
        ],
        runs: [E3(), entry(2, { note: true })],
        undo: { ...LISTS, run: runOf(2) },
      },
    });
    expect(hasButton(undo(2), theNote())).toBe(true);
    expect(hasButton(undo(3), theNote())).toBe(false);
    await openNight(2);
    expect(hasButton(undo(2), main())).toBe(true);
    await back();
  });

  test("the preview is read while the dialog is open: loading, and off", async () => {
    const s = await openD(morning());
    const read = hold(s, "dream.undoPreview");
    await tap(button(undo(), theNote()));
    if (dlg() !== null && text(theDialog()).includes(w("RU3.loading"))) {
      expect(off(doIt())).toBe(true);
    }
    await read.release();
    await w2x(s, () => undefined);
    shows(theDialog(), w("NT4.goes"));
    expect(undoes(s)).toEqual([]);
  });
});
