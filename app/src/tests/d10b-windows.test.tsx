// @vitest-environment jsdom
// Live updates, two windows, old answers and one whole morning (d10b-dream-screens-tests.md T-D10b-05, 49, 50, 59).
import { describe, expect, test } from "vitest";
import type { AllowedMethod } from "../relay/types";
import { w } from "./d10b-copy";
import {
  CAND,
  CARD,
  DREAMS,
  E3,
  FADE,
  HOLD,
  N3,
  NEW,
  NOTE,
  NO_PREVIEW,
  type OptsD,
  PTR,
  REP,
  type SD,
  SET_ASK,
  SET_OFF,
  SET_ON,
  TESTS,
  UNDO3,
  WAIT,
  WLIST,
  acceptButton,
  askDelete,
  back,
  box,
  boxPart,
  button,
  buttons,
  candidate,
  clock,
  dch,
  deletes,
  dst,
  entry,
  failNext,
  field,
  focusMayMove,
  focusOn,
  focused,
  front,
  hasButton,
  heading,
  hides,
  into,
  learnings,
  main,
  mark,
  maybeRow,
  morning,
  must,
  need,
  nightDay,
  noteOf,
  off,
  onDP,
  onLRN,
  openD,
  openDP,
  openHold,
  openLearning,
  openMem,
  openMemoryPage,
  openNight,
  openSettings,
  pass,
  pch,
  prefs,
  refuseD,
  press,
  relearn,
  rowOf,
  rowsIn,
  runOf,
  rx,
  say,
  see,
  scroller,
  seeAll,
  send,
  sent,
  shows,
  source,
  tap,
  text,
  theDialog,
  theNote,
  there,
  tick,
  ticks,
  titleOf,
  useD10bEnv,
  waiting,
  w2x,
  write,
  writes,
  wrong,
  hold,
  since,
} from "./d10b-fixtures";
import { note, spans, type } from "./harness";
import { C1, C2, OK, dlg, drop, reconnect, stat } from "./m5-fixtures";

useD10bEnv();

const foot = (): HTMLElement => see(w("CS3.title"), main());
const limit = (): HTMLInputElement => field(w("CS3.limit"), foot());
const nights = (): HTMLElement => see(w("DP1.nights"), main());
const undo = (): HTMLButtonElement =>
  button(rx("NT4.undo", nightDay(3)), theNote());
const known = (...more: ReturnType<typeof learnings>) =>
  new Map([...learnings(), ...more].map((one) => [one.id, one]));

interface Live {
  world?: () => OptsD;
  open: (s: SD) => Promise<Element>;
  push: (s: SD) => Promise<void>;
  after?: (s: SD) => void;
}
const listOf3 = () => ({
  world: { pending: new Map([["p1", [1, 2, 3].map((n) => waiting(n))]]) },
});

describe("T-D10b-05 a live update moves nothing", () => {
  const ROWS: [string, Live][] = [
    [
      "the waiting list",
      {
        world: listOf3,
        open: async () => {
          await openMemoryPage();
          return button(w("WL2.remove"), rowOf("Waiting item 3.", WLIST()));
        },
        push: async (s) => {
          s.d.pending.set("p1", [waiting(2), waiting(3), waiting(4)]);
          await pch(s);
        },
        after: () => {
          expect(rowsIn(WLIST())).toHaveLength(3);
          expect(maybeRow("Waiting item 1.", WLIST())).toBeNull();
        },
      },
    ],
    [
      "the preferences",
      {
        open: async () => {
          await openSettings();
          await into(prefs(), (el) => {
            type(el, "Half a sentence");
          });
          prefs().setSelectionRange(4, 4);
          return prefs();
        },
        push: async (s) => {
          s.d.boxes.set("p1", spans(["Their text.", "typed"]));
          await pch(s);
        },
        after: () => {
          expect(prefs().value).toBe("Half a sentence");
          expect(prefs().selectionStart).toBe(4);
          shows(boxPart(), w("PB1.changedElsewhere"));
        },
      },
    ],
    [
      "a night's row",
      {
        open: async () => {
          await openDP();
          return button(new RegExp(nightDay(2)), nights());
        },
        push: async (s) => {
          await dst(s, { state: "running", step: "read" });
          await dst(s, { state: "running", step: "build" });
          await dst(s, {});
          await w2x(s, (d) => {
            d.runs = [entry(4), ...d.runs];
          });
        },
        after: () => {
          expect(rowsIn(nights())).toHaveLength(4);
          shows(rowsIn(nights())[0] ?? null, new RegExp(nightDay(4)));
        },
      },
    ],
    [
      "the limit, half typed",
      {
        open: async () => {
          await openDP();
          await focusOn(limit());
          await write(limit(), "12");
          return limit();
        },
        push: (s) => there(s, "dream.setSettings", { nightlyTokens: 90_000 }),
        after: () => {
          expect(limit().value).toBe("12");
        },
      },
    ],
    [
      "Is it helping?",
      {
        open: async () => {
          await openDP();
          await tap(button(w("DP6.title"), main()));
          return button(w("DP6.title"), main());
        },
        push: (s) =>
          w2x(s, (d) => {
            d.report = {
              ...REP,
              compared: 4,
              windows: [
                { ...must(REP.windows[0]), run: runOf(-1) },
                ...REP.windows,
              ],
            };
          }),
        after: () => {
          shows(main(), w("DP6.sentence", 4));
        },
      },
    ],
    [
      "a night's page",
      {
        world: morning,
        open: async () => {
          await openNight(3);
          return must(
            rowOf(titleOf(FADE), see(w("DP2.learnings"), main())).querySelector(
              "button",
            ),
          );
        },
        push: (s) => there(s, "dream.reject", { id: NEW, base: C1 }),
        after: () => {
          shows(
            rowOf(titleOf(NEW), see(w("DP2.learnings"), main())),
            since("DP2.out.live", "DP3.now.rejected"),
          );
        },
      },
    ],
    [
      "one learning",
      {
        world: morning,
        open: async () => {
          await tap(button(w("NT3.see"), theNote()));
          await focusOn(wrong());
          return wrong();
        },
        push: async (s) => {
          await relearn(s, HOLD, {
            sources: [
              ...must(s.d.learn.get(HOLD)).sources,
              source({ text: "One more of your words" }),
            ],
          });
          await stat(s, OK(C2));
        },
        after: () => {
          shows(main(), "One more of your words");
        },
      },
    ],
    [
      "the note",
      {
        world: () =>
          morning({
            needsYou: [need("accept", [HOLD]), need("notWorking", [TESTS])],
          }),
        open: () =>
          Promise.resolve(must(buttons(rowOf(titleOf(NEW), theNote()))[0])),
        push: (s) => there(s, "dream.accept", { id: HOLD, base: C1 }),
        after: () => {
          expect(maybeRow(rx("NT2.accept", ".*"), theNote())).toBeNull();
        },
      },
    ],
    [
      "why this score",
      {
        open: async () => {
          await openMem(TESTS);
          await tap(button(w("MP1.whyButton"), main()));
          return button(w("MP1.whyButton"), main());
        },
        push: dch,
        after: () => {
          shows(main(), w("MP1.why.blame"));
        },
      },
    ],
    [
      "the undo dialog",
      {
        world: morning,
        open: async () => {
          await tap(undo());
          return button("Cancel", theDialog());
        },
        push: async (s) => {
          s.d.undo = { ...UNDO3, base: C2, goes: [] };
          await stat(s, OK(C2));
          await dch(s);
        },
        after: () => {
          shows(theDialog(), titleOf(WAIT));
        },
      },
    ],
    [
      "start fresh",
      {
        open: async () => {
          await openDP();
          await tap(button(w("RU3.fresh"), main()));
          return must(buttons(theDialog())[0]);
        },
        world: () => ({ world: { fault: { why: "damaged" } } }),
        push: async (s) => {
          await stat(s, OK(C2));
          await dch(s);
        },
      },
    ],
  ];
  test.each(ROWS)("%s", async (_, row) => {
    const s = await openD(row.world?.() ?? {});
    const at = await row.open(s);
    await focusOn(at);
    const page = document.querySelector("h1") === null ? null : scroller();
    if (page !== null) {
      page.scrollTop = 40;
    }
    await row.push(s);
    expect(focused()).toBe(at);
    expect(at.isConnected).toBe(true);
    if (page !== null) {
      expect(scroller().scrollTop).toBe(40);
    }
    row.after?.(s);
  });

  const HELD: [string, AllowedMethod, string | RegExp, () => Promise<void>][] =
    [
      ["the note", "dream.notes", titleOf(NEW), () => Promise.resolve()],
      ["the page", "dream.runs", new RegExp(nightDay(2)), openDP],
      ["a night", "dream.run", titleOf(PTR), () => openNight(3)],
    ];
  test.each(HELD)(
    "%s keeps its old content until the new is there",
    async (_, method, words, go) => {
      const s = await openD(morning());
      await go();
      const read = hold(s, method);
      await dch(s);
      shows(document.body, words);
      hides(document.body, w("RU3.loading"));
      await read.release();
      shows(document.body, words);
    },
  );

  test("the focused row itself goes: the next one, then the one before, then the heading", async () => {
    const s = await openD(listOf3());
    await openMemoryPage();
    const remove = (n: number) =>
      button(w("WL2.remove"), rowOf(`Waiting item ${String(n)}.`, WLIST()));
    await focusOn(remove(2));
    const without = async (...left: number[]) => {
      focusMayMove();
      s.d.pending.set(
        "p1",
        left.map((n) => waiting(n)),
      );
      await pch(s);
    };
    await without(1, 3);
    expect(focused()).toBe(remove(3));
    await without(1);
    expect(focused()).toBe(remove(1));
    await without();
    expect(heading(focused())).toBe(true);
    expect(focused()).not.toBe(document.body);
  });
});

describe("T-D10b-50 a change in one window reaches the other", () => {
  test("the key is saved: the card comes", async () => {
    const s = await openD({
      open: "c1",
      noKey: true,
      world: { settings: SET_ASK },
    });
    expect(CARD()).toBeNull();
    s.fr.hasKey = true;
    await dch(s);
    await front(false);
    await front();
    expect(CARD()).not.toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test.each([true, false])("the answer %s: the card goes", async (enabled) => {
    const s = await openD({ open: "c1", world: { settings: SET_ASK } });
    expect(CARD()).not.toBeNull();
    await there(s, "dream.consent", {
      enabled,
      keepAwake: false,
      providers: ["gemini"],
    });
    expect(CARD()).toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test("the settings at the foot", async () => {
    const s = await openD();
    await openDP();
    await there(s, "dream.setSettings", {
      nightlyTokens: 90_000,
      keepAwake: true,
    });
    expect(limit().value.replace(/\D/g, "")).toBe("90000");
    expect(tick(w("CS3.keepAwake"), foot()).checked).toBe(true);
    await there(s, "dream.setSettings", { enabled: false });
    expect(CARD()).not.toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test("the note is closed", async () => {
    const s = await openD(morning());
    await focusOn(box());
    await there(s, "dream.noteSeen", { run: runOf(3) });
    expect(NOTE()).toBeNull();
    expect(focused()).toBe(box());
  });

  test("HOLD is accepted", async () => {
    const s = await openHold();
    shows(DREAMS(), w("NT7.needsYou.one"));
    await there(s, "dream.accept", { id: HOLD, base: C1 });
    shows(main(), w("DP3.now.accepted"));
    expect(hasButton(w("NT3.accept"), main())).toBe(false);
    expect(text(DREAMS())).toBe(w("NT7.entry"));
    expect(writes(s)).toEqual([]);
  });

  test("WAIT is rejected, and a candidate is, and is taken back", async () => {
    const s = await openD(morning({}, { learn: known(candidate()) }));
    await openLearning(CAND);
    await there(s, "dream.reject", { id: CAND, base: C1 });
    expect(hasButton(w("DP3.takeBack"), main())).toBe(true);
    await there(s, "dream.dropRejection", { id: CAND });
    expect(hasButton(w("DP3.takeBack"), main())).toBe(false);
    shows(main(), w("DP3.now.open"));
    s.d.notes = [
      N3({
        checking: must(N3().checking).map((x) =>
          x.id === WAIT
            ? {
                id: x.id,
                scope: x.scope,
                kind: x.kind,
                left: x.left,
                gone: true,
              }
            : x,
        ),
      }),
    ];
    await there(s, "dream.reject", { id: WAIT, base: C1 });
    await back();
    await back();
    await back();
    expect(maybeRow(titleOf(WAIT), theNote())).toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test("the night is undone while its dialog is open here", async () => {
    const s = await openD(morning());
    await tap(undo());
    const was = text(theDialog());
    await there(s, "dream.undo", { run: runOf(3), base: C1 });
    expect(text(theDialog())).toBe(was);
    failNext(s, "dream.undo", refuseD("alreadyUndone"));
    await tap(button(w("NT4.press"), theDialog()));
    expect(dlg()).toBeNull();
    shows(document.body, w("NT4.alreadyUndone"));
    await openNight(3);
    shows(
      rowOf(titleOf(NEW), see(w("DP2.learnings"), main())),
      since("DP2.out.live", "DP3.now.rejected"),
    );
  });

  test("a night is applied, and at 05:00 its note is there", async () => {
    const s = await openD({ open: null, world: { runs: [entry(2)] } });
    clock("2026-12-26T17:10:00Z");
    await w2x(s, (d) => {
      d.runs = [entry(4, { note: true, seen: false }), entry(2)];
    });
    expect(NOTE()).toBeNull();
    clock("2026-12-26T23:30:00Z");
    await w2x(s, (d) => {
      d.notes = [noteOf(4, { needsYou: [need("accept", [HOLD])] })];
      d.needs = [need("accept", [HOLD])];
    });
    expect(NOTE()).not.toBeNull();
    shows(DREAMS(), w("NT7.needsYou.one"));
    await openDP();
    shows(rowsIn(nights())[0] ?? null, new RegExp(nightDay(4)));
  });

  test("dreams start fresh", async () => {
    const s = await openD({ world: { fault: { why: "damaged" } } });
    await openDP();
    expect(hasButton(w("RU3.fresh"), main())).toBe(true);
    await there(s, "dream.startFresh", { seen: "damaged" });
    hides(main(), w("RU3.dreamStateUnavailable"));
    shows(main(), w("DP5.what.1"));
    expect(writes(s)).toEqual([]);
  });

  test("ten pushes, few reads, and nothing is asked without one", async () => {
    const s = await openD();
    await openDP();
    const from = mark(s);
    await send(
      s,
      ...Array.from({ length: 10 }, () => note("dream.changed", {})),
    );
    const count = new Map<string, number>();
    for (const x of s.fr.calls.slice(from)) {
      const m = x.method ?? "";
      count.set(m, (count.get(m) ?? 0) + 1);
    }
    expect(count.get("dream.runs")).toBeGreaterThan(0);
    for (const [m, n] of count) {
      expect(n, m).toBeLessThanOrEqual(2);
    }
    expect(count.has("dream.report")).toBe(false);
    expect(count.has("dream.memory")).toBe(false);
    const quiet = mark(s);
    await pass(3_600_000);
    expect(s.fr.calls.slice(quiet).map((x) => x.method)).toEqual([]);
  });

  test("a push that was missed while disconnected is made up for", async () => {
    const s = await openD();
    await openDP();
    await drop(s);
    s.d.runs = [entry(4), ...s.d.runs];
    await reconnect(s);
    expect(rowsIn(nights())).toHaveLength(4);
  });
});

describe("T-D10b-59 an old answer never covers a newer one", () => {
  const count = (s: SD, m: AllowedMethod): number => sent(s, m).length;

  test("a: the note, and an Accept meanwhile", async () => {
    const s = await openHold();
    await seeAll();
    const { notes, needs } = s.d;
    const old = hold(s, "dream.notes");
    await dch(s);
    const n = count(s, "dream.notes");
    s.d.notes = notes.map((x) => ({ ...x, needsYou: [] }));
    await tap(acceptButton());
    await old.release({ notes, needsYou: needs, left: 0 });
    expect(count(s, "dream.notes")).toBe(n + 1);
    await back();
    expect(maybeRow(rx("NT2.accept", ".*"), theNote())).toBeNull();
    expect(text(DREAMS())).toBe(w("NT7.entry"));
  });

  test("b: the waiting list, and a Remove meanwhile", async () => {
    const s = await openD(listOf3());
    await openMemoryPage();
    const old = hold(s, "pending.list");
    await pch(s);
    const n = count(s, "pending.list");
    await tap(button(w("WL2.remove"), rowOf("Waiting item 1.", WLIST())));
    await old.release({ items: [1, 2, 3].map((x) => waiting(x)) });
    expect(maybeRow("Waiting item 1.", WLIST())).toBeNull();
    expect(count(s, "pending.list")).toBe(n + 1);
  });

  test("c: the settings, and off meanwhile", async () => {
    const s = await openD();
    await openDP();
    const old = hold(s, "dream.settings");
    await dch(s);
    const n = count(s, "dream.settings");
    await tap(button(w("CS3.off"), foot()));
    await old.release(SET_ON);
    expect(CARD()).not.toBeNull();
    expect(s.d.settings.enabled).toBe(SET_OFF.enabled);
    expect(count(s, "dream.settings")).toBe(n + 1);
  });

  test.each(["dream.notes", "dream.runs", "dream.settings"] as const)(
    "d: %s: five pushes, one read after it",
    async (m) => {
      const s = await openD();
      await openDP();
      const old = hold(s, m);
      await dch(s);
      const n = count(s, m);
      for (let i = 0; i < 5; i += 1) {
        await dch(s);
      }
      expect(count(s, m)).toBe(n);
      await old.release();
      expect(count(s, m)).toBe(n + 1);
    },
  );

  test("e: the status, and a run that starts meanwhile", async () => {
    const s = await openD();
    await openDP();
    const old = hold(s, "dream.status");
    await drop(s);
    await reconnect(s);
    const idle = s.d.status;
    await dst(s, { state: "running", step: "debate" });
    await old.release(idle);
    shows(main(), w("DP4.step.debate"));
  });

  test("f: the reason of a refusal stays until something changes", async () => {
    const s = await openD({
      answer: { "dream.now": () => ({ started: false, why: "capUsed" }) },
    });
    await openDP();
    await tap(button(w("DP5.now"), main()));
    shows(main(), w("RU3.capUsed"));
    await front(false);
    await front();
    shows(main(), w("RU3.capUsed"));
    await dst(s, {});
    hides(main(), w("RU3.capUsed"));
  });

  test("g: one learning's answer doesn't show on another's page", async () => {
    const s = await openD(morning());
    await openNight(3);
    const rows = () => see(w("DP2.learnings"), main());
    const old = hold(s, "dream.run");
    await tap(must(rowOf(titleOf(WAIT), rows()).querySelector("button")));
    await back();
    await tap(must(rowOf(titleOf(HOLD), rows()).querySelector("button")));
    await old.release();
    expect(onLRN(HOLD)).toBe(true);
    hides(main(), `Text of ${WAIT}.`);
    expect(off(acceptButton())).toBe(true);
    await seeAll();
    expect(off(acceptButton())).toBe(false);
  });
});

describe("T-D10b-49 the story of one morning", () => {
  test("from the evening to a deleted chat", async () => {
    const s = await openD({
      world: { runs: [entry(2)] },
      before: () => {
        clock("2026-12-25T16:00:00Z");
      },
    });
    const did: string[] = [];
    const step = (...now: string[]): void => {
      did.push(...now);
      expect(writes(s)).toEqual(did);
    };
    await say("Half a sen");
    await front(false);
    clock("2026-12-25T17:10:00Z");
    await w2x(s, (d) => {
      d.runs = [E3(), entry(2)];
    });
    expect(NOTE()).toBeNull();
    expect(text(DREAMS())).toBe(w("NT7.entry"));
    step();

    clock("2026-12-25T23:30:00Z");
    await w2x(s, (d) => {
      d.notes = [N3()];
      d.needs = [need("accept", [HOLD])];
    });
    clock("2026-12-26T02:30:00Z");
    await front();
    expect(NOTE()).not.toBeNull();
    shows(DREAMS(), w("NT7.needsYou.one"));
    expect(box().value).toBe("Half a sen");
    await say("Half a sentence, finished.", true);
    step("chat.send");
    expect(NOTE()).not.toBeNull();

    await tap(button(w("NT3.see"), theNote()));
    await seeAll();
    await tap(acceptButton());
    step("dream.accept");
    expect(sent(s, "dream.accept")).toEqual([{ id: HOLD, base: C1 }]);
    s.d.notes = [N3({ needsYou: [] })];
    await dch(s);
    await back();
    expect(theNote().contains(focused())).toBe(true);

    await tap(wrong(rowOf(titleOf(NEW), theNote())));
    expect(onLRN(NEW)).toBe(true);
    await tap(wrong());
    s.d.notes = [
      N3({
        needsYou: [],
        learned: [
          { id: NEW, scope: "p1", kind: "projectConvention", gone: true },
        ],
      }),
    ];
    s.d.undo = {
      ...UNDO3,
      base: C2,
      goes: [
        { id: WAIT, title: titleOf(WAIT) },
        { id: HOLD, title: titleOf(HOLD) },
      ],
      stays: [{ id: NEW, title: titleOf(NEW), why: "gone" }],
    };
    await tap(button(w("NT5.press"), theDialog()));
    step("dream.reject");
    await back();
    expect(maybeRow(titleOf(NEW), theNote())).toBeNull();

    await tap(undo());
    const lists = theDialog();
    shows(see(w("NT4.goes"), lists), titleOf(WAIT), titleOf(HOLD));
    shows(see(w("NT4.back"), lists), titleOf(FADE));
    shows(rowOf(titleOf(NEW), see(w("NT4.stays"), lists)), w("NT4.why.gone"));
    await tap(button(w("NT4.press"), theDialog()));
    step("dream.undo");
    expect(sent(s, "dream.undo")).toEqual([{ run: runOf(3), base: C2 }]);

    expect(text(DREAMS())).toBe(w("NT7.entry"));
    await openNight(3);
    shows(
      rowOf(titleOf(WAIT), see(w("DP2.learnings"), main())),
      since("DP2.out.benched", "DP3.now.rejected"),
    );
    expect(hasButton(/^Undo/, main())).toBe(false);
    await back();
    expect(onDP()).toBe(true);
    await back();
    expect(document.querySelector("h1")?.textContent).not.toBe(w("NT7.entry"));

    s.d.previews.set("c2", {
      ...NO_PREVIEW,
      memories: [
        { id: TESTS, scope: "p1", title: titleOf(TESTS), stale: false },
      ],
      stays: ["notTicked"],
    });
    await askDelete("c2");
    shows(theDialog(), titleOf(TESTS));
    expect(ticks(theDialog()).map((t) => t.checked)).toEqual([false]);
    await press("Escape");
    expect(deletes(s)).toEqual([]);
    await askDelete("c2");
    await tap(must(buttons(theDialog()).find((b) => text(b) === "Delete")));
    step("chat.delete");
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [], items: [] }]);
  });
});
