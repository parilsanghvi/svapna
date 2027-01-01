// @vitest-environment jsdom
// The note in the morning (d10b-dream-screens-tests.md T-D10b-24 to 30).
import { describe, expect, test } from "vitest";
import type { DreamGoneWhy } from "../generated/DreamGoneWhy";
import type { DreamNeed } from "../generated/DreamNeed";
import type { DreamNote } from "../generated/DreamNote";
import type { DreamNotDone } from "../generated/DreamNotDone";
import { WORDS, type WordId, w } from "./d10b-copy";
import {
  CARD,
  DREAMS,
  FADE,
  HELIUM,
  HOLD,
  type Known,
  N3,
  NEW,
  NOTE,
  OWN,
  PTR,
  ROOTP,
  type SD,
  SET_ASK,
  SET_OFF,
  SET_ON,
  SET_OTHER,
  TESTS,
  WAIT,
  answered,
  askCard,
  asks,
  back,
  before,
  box,
  button,
  buttons,
  clock,
  closeApp,
  dch,
  failNext,
  focusMayMove,
  focusOn,
  focused,
  front,
  h1,
  hasButton,
  heading,
  heads,
  hides,
  inOrder,
  infoOf,
  inside,
  learned,
  learnings,
  main,
  mark,
  maybeRow,
  morning,
  must,
  nameOf,
  need,
  nightDay,
  noteOf,
  onDP,
  onLRN,
  onMemory,
  onPage,
  openD,
  openDP,
  openMemoryPage,
  openNight,
  part,
  pass,
  press,
  quoted,
  reach,
  rowOf,
  rowTexts,
  rowsIn,
  runOf,
  rx,
  say,
  see,
  seeded,
  sent,
  settleCard,
  shows,
  stops,
  tabKey,
  tap,
  text,
  theCard,
  theNote,
  titleOf,
  useD10bEnv,
  user,
  w2x,
  works,
  writes,
} from "./d10b-fixtures";
import { caret, openChat } from "./harness";
import { ASSERT, HELD, POLITE, forget, let5 } from "./m5-fixtures";
import { hint, title, menuButton, menuItems, T } from "./m5b-fixtures";
import { c } from "./m5-copy";
import { click, drafted, o1Info, setupCard } from "./o9-fixtures";

useD10bEnv();

const EVENING = "2026-12-25T16:00:00Z";
const ENDED = "2026-12-25T17:10:00Z";
const FIVE = "2026-12-25T23:30:00Z";
const notesAsked = (s: SD): number => sent(s, "dream.notes").length;
const seen = (s: SD) => sent(s, "dream.noteSeen");
const night = (d: SD["d"]): void => {
  d.notes = [N3()];
  d.needs = N3().needsYou ?? [];
};
const close = (): HTMLButtonElement => button(w("NT2.close"), theNote());

describe("T-D10b-24 when the note is there", () => {
  test.each([
    ["the start screen", null],
    ["c2 open", "c2"],
  ])("a: %s", async (_, open) => {
    await openD({ open, ...morning() });
    expect(NOTE()).not.toBeNull();
  });

  test("b: the window was behind all night", async () => {
    const s = await openD({
      before: () => {
        clock(EVENING);
      },
    });
    await front(false);
    clock(ENDED);
    await w2x(s, night);
    expect(NOTE()).toBeNull();
    clock("2026-12-26T02:30:00Z");
    await front();
    expect(NOTE()).not.toBeNull();
  });

  test("c and d: in front all night with a message half typed", async () => {
    const s = await openD({
      before: () => {
        clock(EVENING);
      },
    });
    await say("Half a sentence");
    caret(box(), 4);
    clock(ENDED);
    await w2x(s, night);
    expect(NOTE()).toBeNull();
    clock("2026-12-25T23:28:00Z");
    await dch(s);
    expect(NOTE()).toBeNull();
    clock(FIVE);
    await dch(s);
    expect(NOTE()).not.toBeNull();
    expect(box().value).toBe("Half a sentence");
    expect(box().selectionStart).toBe(4);
    expect(focused()).toBe(box());
    expect(writes(s)).toEqual([]);
  });

  test.each([
    ["d2: woken at 07:30", "2026-12-26T02:00:00Z", true],
    ["d4: finished by a restart at 08:00", "2026-12-26T02:30:00Z", true],
    ["d5: this clock is 50 seconds behind", "2026-12-25T23:29:10Z", true],
    ["more than a minute before", "2026-12-25T23:28:50Z", false],
  ])("%s", async (_, now, there) => {
    const s = await openD({
      before: () => {
        clock(EVENING);
      },
    });
    clock(now);
    await w2x(s, night);
    expect(NOTE() !== null).toBe(there);
  });

  test("d3: in front again at 23:30 and at 04:58 it isn't due", async () => {
    const s = await openD({
      before: () => {
        clock(EVENING);
      },
    });
    night(s.d);
    for (const at of ["2026-12-25T18:00:00Z", "2026-12-25T23:28:00Z"]) {
      clock(at);
      await front(false);
      await front();
      expect(NOTE()).toBeNull();
    }
    expect(POLITE()).not.toContain(w("NT1.announce.one", 1));
  });

  test("e and f: nothing unseen, or closed in the other window", async () => {
    const s = await openD();
    await front(false);
    await front();
    expect(NOTE()).toBeNull();
    s.d.notes = [N3({ seen: true })];
    await front(false);
    await front();
    expect(NOTE()).toBeNull();
  });

  test("f2: closed here, and the daemon didn't hear it", async () => {
    const s = await openD(morning());
    failNext(s, "dream.noteSeen", inside());
    await tap(close());
    expect(NOTE()).toBeNull();
    await front(false);
    await front();
    await dch(s);
    expect(NOTE()).toBeNull();
    expect(seen(s)).toHaveLength(1);
  });

  test("g: the next night joins it at 05:00, on one card", async () => {
    const s = await openD(morning());
    clock("2026-12-26T17:10:00Z");
    await w2x(s, (d) => {
      d.notes = [
        noteOf(4, { learned: [learned(TESTS)] }),
        N3({ needsYou: [] }),
      ];
      d.needs = [];
    });
    hides(theNote(), titleOf(TESTS));
    clock("2026-12-26T23:30:00Z");
    await dch(s);
    expect(
      heads().filter((h) => text(h).startsWith("What svapna did")),
    ).toHaveLength(1);
    inOrder(theNote(), titleOf(TESTS), titleOf(NEW));
    await tap(close());
    expect(seen(s)).toEqual([{ run: runOf(4) }]);
  });

  test("h: in front three times, there once and said once", async () => {
    const s = await openD();
    night(s.d);
    forget();
    for (let i = 0; i < 3; i += 1) {
      await front(false);
      await front();
    }
    expect(NOTE()).not.toBeNull();
    expect(POLITE().filter((t) => t === w("NT1.announce.one", 1))).toHaveLength(
      1,
    );
  });

  test("i: the read fails, and the next time in front asks again", async () => {
    const s = await openD({
      ...morning(),
      before: (_, fr) => {
        const held = fr.hold("dream.notes");
        held.promise.catch(() => undefined);
        held.reject(inside());
      },
    });
    expect(NOTE()).toBeNull();
    hides(document.querySelector("section.chat"), w("RU3.failed"));
    expect(ASSERT()).toEqual([]);
    const from = notesAsked(s);
    await front(false);
    await front();
    expect(notesAsked(s)).toBeGreaterThan(from);
    expect(NOTE()).not.toBeNull();
  });

  test("j: dreams were turned off after that night", async () => {
    await openD(morning({}, { settings: SET_OFF }));
    expect(NOTE()).not.toBeNull();
  });

  test("k: not over another page, there on return", async () => {
    await openD(morning());
    await openMemoryPage();
    expect(NOTE()).toBeNull();
    await openDP();
    expect(NOTE()).toBeNull();
    await back();
    expect(NOTE()).not.toBeNull();
  });

  test("l: not in an onboarding chat", async () => {
    await openD({
      ...morning(),
      open: "o1",
      chats: [infoOf("c2"), o1Info()],
      stored: { o1: drafted() },
    });
    expect(NOTE()).toBeNull();
  });

  test("no timer asks for it", async () => {
    const s = await openD(morning());
    const from = mark(s);
    await pass(3_600_000);
    expect(s.fr.calls.slice(from).map((x) => x.method)).toEqual([]);
  });
});

describe("T-D10b-25 it never gets in the way", () => {
  test("in the flow of the page, after the box, and no dialog", async () => {
    await openD(morning());
    expect(before(box(), theNote())).toBe(true);
    expect(
      theNote().closest("dialog, [role='dialog'], [aria-modal='true']"),
    ).toBeNull();
  });

  test("typing, Enter, Esc and Shift+Tab stay the chat's", async () => {
    const s = await openD();
    await say("Fix");
    await w2x(s, night);
    expect(NOTE()).not.toBeNull();
    expect(focused()).toBe(box());
    await say(" it", true);
    expect(sent(s, "chat.send")).toHaveLength(1);
    await works(s);
    await press("Escape", {}, box());
    expect(sent(s, "chat.cancel")).toHaveLength(1);
    expect(NOTE()).not.toBeNull();
    await works(s, "c2", false);
    await press("Tab", { shiftKey: true }, box());
    expect(sent(s, "chat.setMode")).toHaveLength(1);
    expect(NOTE()).not.toBeNull();
    expect(seen(s)).toEqual([]);
  });

  test("Tab alone goes from the box to the note, through it and out", async () => {
    await openD(morning());
    await focusOn(box());
    const first = button(w("NT3.see"), theNote());
    await reach(first);
    const inNote = stops().filter((e) => theNote().contains(e));
    const from = inNote.indexOf(first);
    for (const next of inNote.slice(from + 1)) {
      await tabKey();
      expect(focused()).toBe(next);
    }
    await tabKey();
    expect(theNote().contains(focused())).toBe(false);
  });

  const COUNTS: [string, Partial<DreamNote>, string][] = [
    ["one needs you", {}, w("NT1.announce.one", 1)],
    [
      "two need you",
      { needsYou: [need("accept", [HOLD]), need("notWorking", [TESTS])] },
      w("NT1.announce", 1, 2),
    ],
    ["none needs you", { needsYou: [] }, w("NT1.announce.none", 1)],
    [
      "nothing learned and nothing to do",
      { needsYou: [], learned: [] },
      w("NT1.announce.other"),
    ],
  ];
  test.each(COUNTS)("said once: %s", async (_, patch, words) => {
    const s = await openD();
    forget();
    await w2x(s, (d) => {
      d.notes = [N3(patch)];
      d.needs = patch.needsYou ?? N3().needsYou ?? [];
    });
    const said = POLITE().filter((t) => /note/i.test(t));
    expect(said).toEqual([words]);
    await dch(s);
    expect(POLITE().filter((t) => /note/i.test(t))).toEqual([words]);
  });

  test("Close: gone at the press, one request, and an old answer doesn't bring it back", async () => {
    const s = await openD(morning());
    const old = s.fr.hold("dream.notes");
    await dch(s);
    const answer = s.fr.hold("dream.noteSeen");
    await tap(close());
    expect(NOTE()).toBeNull();
    expect(focused()).toBe(box());
    expect(seen(s)).toEqual([{ run: runOf(3) }]);
    await let5(() => {
      old.resolve({ notes: [N3()], needsYou: [], left: 0 });
      answer.resolve({});
    });
    expect(NOTE()).toBeNull();
    expect(writes(s)).toEqual(["dream.noteSeen"]);
  });

  test("a failed Close: closed in this window, back in a new one", async () => {
    const s = await openD(morning());
    failNext(s, "dream.noteSeen", inside());
    await tap(close());
    await dch(s);
    expect(NOTE()).toBeNull();
    closeApp();
    await openD(morning());
    expect(NOTE()).not.toBeNull();
  });

  test.each([
    ["it works", false],
    ["it fails", true],
  ])("See all marks it seen and opens the page: %s", async (_, fails) => {
    const s = await openD(morning());
    if (fails) {
      failNext(s, "dream.noteSeen", inside());
    }
    await tap(button(w("NT2.seeAll"), theNote()));
    expect(onDP()).toBe(true);
    expect(seen(s)).toEqual([{ run: runOf(3) }]);
    await back();
    expect(NOTE()).toBeNull();
  });

  test("no other button marks it seen, and what isn't due isn't marked", async () => {
    const s = await openD(morning());
    await tap(button(w("NT3.see"), theNote()));
    await back();
    expect(NOTE()).not.toBeNull();
    expect(writes(s)).toEqual([]);
    clock("2026-12-26T17:10:00Z");
    await w2x(s, (d) => {
      d.notes = [noteOf(4, { learned: [learned(TESTS)] }), N3()];
    });
    await tap(close());
    expect(seen(s)).toEqual([{ run: runOf(3) }]);
  });
});

describe("T-D10b-26 one card at a time, in order", () => {
  test("a permission card first, then the note", async () => {
    const s = await openD();
    await asks(s);
    await w2x(s, night);
    expect(askCard()).not.toBeNull();
    expect(NOTE()).toBeNull();
    await answered(s);
    expect(NOTE()).not.toBeNull();
    expect(seen(s)).toEqual([]);
  });

  test("a permission card while the focus is in the note", async () => {
    focusMayMove();
    const s = await openD(morning());
    await focusOn(close());
    await asks(s);
    expect(askCard()).not.toBeNull();
    expect(NOTE()).toBeNull();
    expect(focused()).not.toBe(document.body);
    await answered(s);
    expect(NOTE()).not.toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test.each([
    ["asked", SET_ASK, true],
    ["on", SET_ON, false],
  ])("a new project's first chat, dreams %s", async (_, settings, consents) => {
    await openD({ open: "c1", setup: true, ...morning({}, { settings }) });
    expect(setupCard()).not.toBeNull();
    expect(CARD()).toBeNull();
    expect(NOTE()).toBeNull();
    await user(() => click(button("Skip", must(setupCard()))));
    expect(CARD() !== null).toBe(consents);
    expect(NOTE() !== null).toBe(!consents);
    if (consents) {
      await settleCard();
      await tap(button(w("CS1.no"), theCard()));
      expect(NOTE()).not.toBeNull();
    }
  });

  test("another provider: the card in a new chat, the note in c2", async () => {
    const s = await openD({
      open: "c1",
      ...morning({}, { settings: SET_OTHER }),
    });
    expect(CARD()).not.toBeNull();
    expect(NOTE()).toBeNull();
    await user(() => openChat(s, "c2"));
    expect(CARD()).toBeNull();
    expect(NOTE()).not.toBeNull();
  });

  test("memory's hold line is a line, not a card", async () => {
    await openD({ ...morning(), open: "c1", memory: HELD });
    shows(document.body, c("SN-5"));
    expect(NOTE()).not.toBeNull();
  });

  test("y, a and n do nothing in the note", async () => {
    const s = await openD(morning());
    await focusOn(close());
    for (const key of ["y", "a", "n"]) {
      await press(key);
    }
    expect(writes(s)).toEqual([]);
    expect(NOTE()).not.toBeNull();
  });
});

const made = (id: string, patch: Partial<Known> = {}): Known => ({
  ...must(learnings()[0]),
  id,
  title: titleOf(id),
  ...patch,
});

interface Row {
  need: DreamNeed;
  words: RegExp;
  press: string;
  opens: () => void;
}

describe("T-D10b-27 the eleven kinds", () => {
  const Q = (id: string): string => quoted(titleOf(id));
  const ROWS: [string, Row][] = [
    [
      "accept",
      {
        need: need("accept", [HOLD]),
        words: rx("NT2.accept", Q(HOLD)),
        press: w("NT3.see"),
        opens: () => {
          expect(onLRN(HOLD)).toBe(true);
        },
      },
    ],
    [
      "rootFull in p1",
      {
        need: need("rootFull", [WAIT], { scopes: ["p1"] }),
        words: rx("NT2.rootFull", Q(WAIT)),
        press: w("NT2.openMemory"),
        opens: () => {
          expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
        },
      },
    ],
    [
      "rootFull for the user",
      {
        need: need("rootFull", [WAIT], { scopes: ["user"] }),
        words: rx("NT2.rootFull", Q(WAIT)),
        press: w("NT2.openMemory"),
        opens: () => {
          expect(text(h1())).toBe(c("PG-3"));
        },
      },
    ],
    [
      "rootFull of nobody any more",
      {
        need: need("rootFull", [WAIT], { scopes: [null] }),
        words: rx("NT2.rootFull", Q(WAIT)),
        press: w("NT2.openMemory"),
        opens: () => {
          expect(onDP()).toBe(true);
        },
      },
    ],
    [
      "titleTaken",
      {
        need: need("titleTaken", [WAIT, NEW]),
        words: rx("NT2.titleTaken", Q(WAIT)),
        press: w("NT2.openMemory"),
        opens: () => {
          expect(onMemory(titleOf(NEW))).toBe(true);
        },
      },
    ],
    [
      "notWorking",
      {
        need: need("notWorking", [TESTS]),
        words: rx("NT2.notWorking", Q(TESTS)),
        press: w("NT2.reword"),
        opens: () => {
          expect(title().value).toBe(titleOf(TESTS));
        },
      },
    ],
    [
      "missed",
      {
        need: need("missed", [TESTS]),
        words: rx("NT2.missed", Q(TESTS)),
        press: w("NT2.reword"),
        opens: () => {
          expect(focused()).toBe(hint());
        },
      },
    ],
    ...(["belowLine", "codeGone", "unchecked"] as const).map(
      (what): [string, Row] => [
        what,
        {
          need: need(what, [OWN]),
          words: rx(`NT2.${what}`, Q(OWN)),
          press: w("NT2.openMemory"),
          opens: () => {
            expect(onMemory(titleOf(OWN))).toBe(true);
          },
        },
      ],
    ),
    [
      "conflict",
      {
        need: need("conflict", [NEW, TESTS]),
        words: rx("NT2.conflict", Q(NEW), Q(TESTS)),
        press: w("NT2.compare"),
        opens: () => {
          shows(main(), w("NT2.needs.conflict.do"));
          inOrder(main(), titleOf(NEW), titleOf(TESTS));
          expect(text(main()).split(w("DP3.byModel"))).toHaveLength(3);
        },
      },
    ],
    [
      "secret, live",
      {
        need: need("secret", [NEW], { titles: [null] }),
        words: rx("NT2.secret"),
        press: w("NT2.openMemory"),
        opens: () => {
          expect(onMemory(titleOf(NEW))).toBe(true);
        },
      },
    ],
    [
      "secret, on the bench",
      {
        need: need("secret", [WAIT], { titles: [null] }),
        words: rx("NT2.secret"),
        press: "",
        opens: () => {
          expect(onLRN(WAIT)).toBe(true);
        },
      },
    ],
  ];

  test.each(ROWS)("%s", async (_, row) => {
    const s = await openD(morning({ needsYou: [row.need] }));
    const line = () => rowOf(row.words, theNote());
    expect(buttons(line())).toHaveLength(1);
    const b = () =>
      row.press === "" ? must(buttons(line())[0]) : button(row.press, line());
    shows(DREAMS(), w("NT7.needsYou.one"));
    await tap(b());
    row.opens();
    expect(writes(s)).toEqual([]);
    await back();
    expect(focused()).toBe(b());
    await w2x(s, (d) => {
      d.needs = [];
    });
    expect(maybeRow(row.words, theNote())).toBeNull();
    hides(DREAMS(), "need");
    await openDP();
    expect(part(w("DP1.needs"), main())).toBeNull();
  });

  test("a title stands in quotation marks in an element of its own", async () => {
    await openD(morning());
    for (const id of [HOLD, NEW, WAIT, PTR]) {
      const own = Array.from(theNote().querySelectorAll("*")).filter(
        (e) => text(e).replace(/["\u201C\u201D]/g, "") === titleOf(id),
      );
      expect(own.length, id).toBeGreaterThan(0);
    }
  });

  test("Compare names a writer only under what a dream wrote, and links both", async () => {
    await openD(morning({ needsYou: [need("conflict", [NEW, OWN])] }));
    await tap(button(w("NT2.compare"), theNote()));
    expect(text(main()).split(w("DP3.byModel"))).toHaveLength(2);
    await tap(button(new RegExp(titleOf(OWN)), main()));
    expect(onMemory(titleOf(OWN))).toBe(true);
  });

  test("merge: the user memory with its copies below", async () => {
    await openD(
      morning(
        { needsYou: [need("merge", [ROOTP, NEW, TESTS])] },
        {
          needs: [],
          learn: new Map(
            [...learnings(), made(ROOTP, { scope: "user" })].map((one) => [
              one.id,
              one,
            ]),
          ),
        },
      ),
    );
    const line = rowOf(rx("NT2.merge", quoted(titleOf(ROOTP))), theNote());
    await tap(must(buttons(line)[0]));
    expect(onLRN(ROOTP)).toBe(true);
    const copies = see(w("NT2.copies"), main());
    shows(copies, titleOf(NEW), titleOf(TESTS));
  });

  test.each(["codeGone", "unchecked"] as const)(
    "%s with a file on the bench opens its page, whole",
    async (what) => {
      await openD(morning({ needsYou: [need(what, [PTR])] }));
      await tap(button(w("NT2.openMemory"), theNote()));
      expect(onMemory(titleOf(PTR))).toBe(true);
      expect(hasButton("Edit", main())).toBe(true);
      await tap(menuButton());
      expect(menuItems().map(text)).toContain(T("ND-53", 7));
    },
  );

  test("no title, and a kind this app doesn't know", async () => {
    const odd = need("accept", [HOLD]);
    await openD(
      morning({
        needsYou: [
          need("notWorking", [TESTS], { titles: [null] }),
          { ...odd, what: "somethingNew" as DreamNeed["what"] },
        ],
      }),
    );
    shows(theNote(), rx("NT2.notWorking", w("NT2.untitled")));
    expect(text(theNote())).not.toMatch(/["\u201C]\s*["\u201D]/);
    const line = rowOf(w("NT2.other"), theNote());
    await tap(must(buttons(line)[0]));
    expect(onDP()).toBe(true);
  });

  test("the line went meanwhile: Back lands on the next one, else on the heading", async () => {
    focusMayMove();
    const both = [need("accept", [HOLD]), need("notWorking", [TESTS])];
    const s = await openD(morning({ needsYou: both }));
    await tap(button(w("NT3.see"), theNote()));
    await w2x(s, (d) => {
      d.needs = both.slice(1);
    });
    await back();
    expect(focused()).toBe(button(w("NT2.reword"), theNote()));
    await tap(button(w("NT2.reword"), theNote()));
    await w2x(s, (d) => {
      d.needs = [];
    });
    await back();
    const next = rowOf(rx("NT2.learned", quoted(titleOf(NEW))), theNote());
    expect(focused()).toBe(button(w("NT5.button"), next));
  });

  test("the line went and no other has a button: Back lands on the heading", async () => {
    const only = [need("accept", [HOLD])];
    const s = await openD(
      morning({ needsYou: only, learned: [], checking: [] }),
    );
    await tap(button(w("NT3.see"), theNote()));
    await w2x(s, (d) => {
      d.needs = [];
    });
    await back();
    expect(heading(focused())).toBe(true);
    expect(theNote().contains(focused())).toBe(true);
  });
});

const TOKENS = (a = "41,000", b = "9,000"): RegExp =>
  rx("NT6.tokens", HELIUM, a, b);
const MORE = /^And \d+ more\.$/;
const lines = (): string[] =>
  rowTexts(theNote()).filter(
    (t) => !MORE.test(t) && !/tokens in|standard price/.test(t),
  );
const goneAs = (why: string, id: string, title?: string) => ({
  id,
  why: why as DreamGoneWhy,
  ...(title === undefined ? {} : { title }),
});
const extra = (n: number) =>
  Array.from({ length: n }, (_, i) =>
    goneAs("hidden", `extra00${String(i)}`, `Extra ${String(i)}`),
  );

describe("T-D10b-28 order, six lines and the foot", () => {
  test("last night's five lines, and the foot", async () => {
    await openD(morning());
    const note = theNote();
    shows(note, rx("NT.title.one", nightDay(3)));
    expect(lines()).toHaveLength(5);
    inOrder(
      note,
      rx("NT2.accept", quoted(titleOf(HOLD))),
      rx("NT2.learned", quoted(titleOf(NEW))),
      rx("NT2.checking", quoted(titleOf(WAIT)), "3"),
      rx("NT2.gone.faded", quoted(titleOf(FADE))),
      rx("NT2.gone.hidden", quoted(titleOf(PTR))),
      w("NT2.seeAll"),
      rx("NT4.undo", nightDay(3)),
      TOKENS(),
    );
    hides(note, rx("NT2.checking", quoted(titleOf(HOLD)), "5"));
    expect(before(must(rowsIn(note).at(-1)), close())).toBe(true);
    expect(text(note)).not.toContain("$");
    hides(note, "standard price");
  });

  test.each([
    [1, "NT2.checking.one"],
    [0, "NT2.checking.zero"],
  ] as const)("%s days left", async (left, id) => {
    const checking = must(N3().checking).map((x) => ({ ...x, left }));
    await openD(morning({ checking }));
    shows(theNote(), rx(id, quoted(titleOf(WAIT))));
  });

  test("six lines at most, and the rest is counted", async () => {
    const s = await openD(morning({ gone: [...must(N3().gone), ...extra(1)] }));
    expect(lines()).toHaveLength(6);
    expect(text(theNote())).not.toMatch(/And \d+ more/);
    await w2x(s, (d) => {
      d.notes = [N3({ gone: [...must(N3().gone), ...extra(2)] })];
    });
    expect(lines()).toHaveLength(6);
    shows(theNote(), w("NT2.more", 1));
    shows(theNote(), rx("NT2.accept", quoted(titleOf(HOLD))));
  });

  test("more than six that need you: six of them, and nothing else", async () => {
    const all = Array.from({ length: 8 }, (_, i) =>
      need("belowLine", [`many000${String(i)}`], {
        titles: [`Many ${String(i)}`],
        scopes: ["p1"],
      }),
    );
    await openD(morning({ needsYou: all }));
    expect(lines()).toHaveLength(6);
    for (const t of lines()) {
      expect(t).toMatch(/Many \d/);
    }
  });

  test.each([
    [0, null],
    [1, w("NT6.standard.one")],
    [2, w("NT6.standard.some", 2)],
  ])("%s calls at the standard price", async (standard, words) => {
    const cost = must(N3().cost).map((x) => ({ ...x, standard }));
    await openD(morning({ cost }));
    if (words === null) {
      hides(theNote(), "standard price");
    } else {
      shows(theNote(), words);
    }
  });

  test("two models have a line each; a night without a cost has none", async () => {
    const one = must(must(N3().cost)[0]);
    const s = await openD(
      morning({
        cost: [one, { ...one, model: "other-model", input: 1_200, output: 30 }],
      }),
    );
    shows(theNote(), TOKENS(), rx("NT6.tokens", "other-model", "1,200", "30"));
    await w2x(s, (d) => {
      d.notes = [N3({ cost: [] })];
    });
    hides(theNote(), "tokens in");
  });

  const MEMORY = [
    "faded",
    "stale",
    "hidden",
    "reworded",
    "contradicted",
    "expired",
    "refused",
    "rejectedBefore",
  ];
  const ITEM = [
    "dropped",
    "lineGone",
    "sourceGone",
    "merged",
    "debateRejected",
    "userRejected",
    "undone",
    "notPromoted",
    "chatDeleted",
  ];
  test.each([...MEMORY, "someNewWhy"])("gone: %s", async (why) => {
    const key = `NT2.gone.${why}`;
    const id = (key in WORDS ? key : "NT2.gone.other") as WordId;
    await openD(morning({ gone: [goneAs(why, PTR, titleOf(PTR))] }));
    expect(lines().some((t) => rx(id, quoted(titleOf(PTR))).test(t))).toBe(
      true,
    );
    hides(theNote(), "someNewWhy");
  });
  test.each(ITEM)("a waiting item left: %s", async (why) => {
    await openD(morning({ gone: [goneAs(why, "w0000001")] }));
    const id = `NT2.gone.${why}` as WordId;
    const words = rx(id, w("NT2.untitledItem"));
    expect(
      lines().some((t) => new RegExp(words.source, "i").test(t)),
      text(theNote()),
    ).toBe(true);
  });

  test.each([
    "budget",
    "partSkipped",
    "memoryHeld",
    "memoryUnavailable",
    "memoryRefused",
    "failedCheck",
    "skepticFallback",
    "quotaExhausted",
    "spendLimit",
    "creditUsedUp",
    "declined",
    "authFailed",
    "modelNotFound",
    "someNewWhy",
  ])("not done: %s", async (why) => {
    const key = `NT2.notDone.${why}`;
    const id = (key in WORDS ? key : "NT2.notDone.other") as WordId;
    await openD(
      morning({ notDone: [{ why: why as DreamNotDone["why"] }], gone: [] }),
    );
    expect(lines()).toContain(w(id));
  });
});

describe("T-D10b-29 five nights at once, and what is already settled", () => {
  const nights = (): DreamNote[] =>
    [3, 2, 1, 0, -1].map((n) =>
      noteOf(n, {
        learned: [
          learned(`nite000${String(n + 1)}`, `Night ${String(n)} first`),
          learned(`nite001${String(n + 1)}`, `Night ${String(n)} second`),
        ],
        cost: must(N3().cost),
        ...(n === 1 ? { needsYou: [need("accept", [HOLD])] } : {}),
      }),
    );

  const rangeTitle = () =>
    text(must(heads().find((h) => text(h).startsWith("What svapna did"))));

  test.each([
    ["two months", -22],
    ["two years", -357],
  ])("nights over %s: both days in full", async (_, first) => {
    const one = (n: number) => noteOf(n, { learned: [learned(NEW)] });
    await openD({ world: { notes: [one(3), one(first)], needs: [] } });
    expect(rangeTitle()).toMatch(
      new RegExp(
        `^${rx("NT.title.range", nightDay(first), nightDay(3)).source}$`,
      ),
    );
  });

  test("nothing in it is true any more, only the tokens are left: no card", async () => {
    const gone = {
      id: NEW,
      scope: "p1",
      kind: "projectConvention" as const,
      gone: true,
    };
    const note = noteOf(3, { learned: [gone], cost: must(N3().cost) });
    await openD({ world: { notes: [note], needs: [] } });
    expect(NOTE()).toBeNull();
    await openNight(3);
    shows(main(), rx("NT2.learned", w("NT2.deleted")));
  });

  test("one card, what needs you first, then newest first, each with its day", async () => {
    const s = await openD({
      world: { notes: nights(), needs: [need("accept", [HOLD])] },
    });
    expect(
      heads().filter((h) => text(h).startsWith("What svapna did")),
    ).toHaveLength(1);
    expect(rangeTitle()).toMatch(
      /^What svapna did, (21 to 25 Dec[a-z]*|Dec[a-z]* 21 to 25)$/,
    );
    expect(lines()).toHaveLength(6);
    inOrder(
      theNote(),
      rx("NT2.accept", quoted(titleOf(HOLD))),
      "Night 3 first",
      "Night 3 second",
      "Night 2 first",
      "Night 2 second",
      "Night 1 first",
    );
    shows(theNote(), w("NT2.more", 5), TOKENS("205,000", "45,000"));
    expect(rowOf("Night 3 first").textContent).toMatch(new RegExp(nightDay(3)));
    expect(rowOf("Night 2 first").textContent).toMatch(new RegExp(nightDay(2)));
    await tap(close());
    expect(seen(s)).toEqual([{ run: runOf(3) }]);
  });

  test("what was settled since has no line", async () => {
    await openD({ world: { notes: nights(), needs: [] } });
    hides(theNote(), titleOf(HOLD));
  });

  test("what waits from a night seen long ago is only counted", async () => {
    await openD({
      world: {
        notes: [noteOf(3, { learned: [learned(NEW)] })],
        needs: [need("accept", [HOLD])],
      },
    });
    hides(theNote(), titleOf(HOLD));
    shows(DREAMS(), w("NT7.needsYou.one"));
    await openDP();
    shows(see(w("DP1.needs"), main()), titleOf(HOLD));
  });

  test("learned and gone since: not on the card, still in the night", async () => {
    const gone = {
      id: NEW,
      scope: "p1",
      kind: "projectConvention" as const,
      gone: true,
    };
    await openD(morning({ learned: [gone] }));
    hides(theNote(), "Learned", w("NT2.deleted"));
    shows(theNote(), rx("NT2.gone.faded", quoted(titleOf(FADE))));
    await openNight(3);
    shows(main(), rx("NT2.learned", w("NT2.deleted")));
    const line = rowOf(rx("NT2.learned", w("NT2.deleted")), main());
    expect(buttons(line)).toEqual([]);
  });

  test("a title that can't be sent", async () => {
    const one = { id: NEW, scope: "p1", kind: "projectConvention" as const };
    await openD(morning({ learned: [one] }));
    shows(theNote(), rx("NT2.learned", w("NT2.untitled")));
  });
});

describe("T-D10b-30 no words of a model in the note", () => {
  const WORD = new Set(
    Object.values(WORDS).flatMap((t) => t.toLowerCase().match(/[a-z']+/g)),
  );
  const MONTH = /^(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*$/;

  test("200 random answers", async () => {
    const next = seeded(30);
    const s = await openD({
      world: {
        learn: new Map(
          learnings().map((one) => [
            one.id,
            {
              ...one,
              body: `MODEL-body ${one.id}`,
              for: "MODEL-for",
              against: "MODEL-against",
            },
          ]),
        ),
      },
    });
    const kinds = ["accept", "rootFull", "notWorking", "missed", "codeGone"];
    const whys = ["faded", "stale", "hidden", "expired", "merged"];
    for (let run = 0; run < 200; run += 1) {
      const title = () => `TITLE-${String(next(1000))}`;
      const needs = Array.from({ length: next(3) }, (_, i) =>
        need(
          must(kinds[next(5)]) as DreamNeed["what"],
          [`need000${String(i)}`],
          {
            titles: [title()],
            scopes: ["p1"],
          },
        ),
      );
      const note = noteOf(3, {
        learned: Array.from({ length: next(4) }, (_, i) =>
          learned(`lern000${String(i)}`, title()),
        ),
        gone: Array.from({ length: 1 + next(3) }, (_, i) =>
          goneAs(must(whys[next(5)]), `gone000${String(i)}`, title()),
        ),
        needsYou: needs,
        cost: must(N3().cost),
      });
      await w2x(s, (d) => {
        d.notes = [note];
        d.needs = needs;
      });
      const at = theNote();
      const said = [
        text(at),
        ...Array.from(at.querySelectorAll("*")).map(nameOf),
        ...POLITE(),
      ].join(" ");
      expect(said).not.toContain("MODEL-");
      const walk = document.createTreeWalker(at, NodeFilter.SHOW_TEXT);
      const rest: string[] = [];
      while (walk.nextNode()) {
        const t = walk.currentNode.nodeValue ?? "";
        if (!t.includes("TITLE-")) {
          rest.push(t);
          continue;
        }
        const own = text(walk.currentNode.parentElement);
        expect(own).toMatch(/^["\u201C]?TITLE-\d+["\u201D]?$/);
      }
      const odd = (
        rest
          .join(" ")
          .toLowerCase()
          .match(/[a-z']+/g) ?? []
      ).filter(
        (x) =>
          !WORD.has(x) && !MONTH.test(x) && !/^(google|gemini|helium)$/.test(x),
      );
      expect(odd, `run ${String(run)}`).toEqual([]);
    }
  }, 180_000);

  test("it asks for nothing that holds such words", async () => {
    const s = await openD(morning());
    expect(NOTE()).not.toBeNull();
    for (const m of ["dream.run", "dream.items", "memory.node"] as const) {
      expect(sent(s, m), m).toEqual([]);
    }
    expect(onPage(w("NT7.entry"))).toBe(false);
  });
});
