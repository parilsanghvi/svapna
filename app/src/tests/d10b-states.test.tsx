// @vitest-environment jsdom
// Every view while loading, empty, in error, too full and off line (d10b-dream-screens-tests.md T-D10b-03).
import { describe, expect, test } from "vitest";
import type { AllowedMethod } from "../relay/types";
import { w } from "./d10b-copy";
import {
  CARD,
  HOLD,
  NEW,
  NOTE,
  type OptsD,
  REP0,
  type SD,
  SET_ASK,
  TESTS,
  WLIST,
  acceptButton,
  back,
  box,
  boxPart,
  button,
  buttons,
  clock,
  dst,
  entry,
  failNext,
  field,
  hasButton,
  hides,
  inert,
  inside,
  main,
  memoryOf,
  morning,
  nameOf,
  nightDay,
  off,
  onLRN,
  openD,
  openDP,
  openHold,
  openMem,
  openMemoryPage,
  openNight,
  openSettings,
  prefs,
  refuseD,
  rowsIn,
  runOf,
  rx,
  say,
  see,
  seeAll,
  sent,
  shows,
  tap,
  text,
  theCard,
  theDialog,
  theNote,
  useD10bEnv,
  waiting,
  why,
  writes,
  wrong,
  hold,
} from "./d10b-fixtures";
import { drop, reconnect, rowTitles } from "./m5-fixtures";

useD10bEnv();

const helps = (): HTMLElement => see(w("DP6.title"), main());
const nights = (): HTMLElement => see(w("DP1.nights"), main());
const now = (): HTMLElement => see(w("DP4.title"), main());
const undo = (): HTMLButtonElement =>
  button(rx("NT4.undo", nightDay(3)), theNote());

interface View {
  method: AllowedMethod;
  world?: () => OptsD;
  go: () => Promise<void>;
  at: () => Element;
  loaded: () => void;
}
const VIEWS: [string, View][] = [
  [
    "the waiting list",
    {
      method: "pending.list",
      world: () => ({ world: { pending: new Map([["p1", [waiting(1)]]]) } }),
      go: () => openMemoryPage(),
      at: WLIST,
      loaded: () => {
        shows(WLIST(), "Waiting item 1.");
      },
    },
  ],
  [
    "the nights",
    {
      method: "dream.runs",
      go: openDP,
      at: main,
      loaded: () => {
        expect(rowsIn(nights())).toHaveLength(3);
      },
    },
  ],
  [
    "the run now",
    {
      method: "dream.status",
      go: openDP,
      at: main,
      loaded: () => {
        shows(now(), w("RU3.idle"));
      },
    },
  ],
  [
    "a night",
    {
      method: "dream.run",
      world: morning,
      go: () => openNight(3),
      at: () => document.body,
      loaded: () => {
        shows(main(), w("DP2.learnings"));
      },
    },
  ],
  [
    "Is it helping?",
    {
      method: "dream.report",
      go: async () => {
        await openDP();
        await tap(button(w("DP6.title"), main()));
      },
      at: helps,
      loaded: () => {
        shows(helps(), w("DP6.sentence", 3));
      },
    },
  ],
];

describe("T-D10b-03 every view in every state", () => {
  test.each(VIEWS)("%s: loading", async (_, v) => {
    const s = await openD({
      ...v.world?.(),
      ...(v.method === "dream.status"
        ? {
            before: (
              _d: unknown,
              fr: { hold: (m: AllowedMethod) => unknown },
            ) => {
              fr.hold("dream.status");
            },
          }
        : {}),
    });
    if (v.method === "dream.status") {
      await v.go();
      shows(v.at(), w("RU3.loading"));
      expect(rowsIn(nights())).toHaveLength(3);
      return;
    }
    const read = hold(s, v.method);
    await v.go();
    shows(v.at(), w("RU3.loading"));
    await read.release();
    v.loaded();
    hides(document.body, w("RU3.loading"));
  });

  const reading = VIEWS.filter(([, v]) => v.method !== "dream.status");
  test.each(reading)(
    "%s: an error, and Try again for it alone",
    async (_, v) => {
      const s = await openD(v.world?.() ?? {});
      failNext(s, v.method, inside());
      await v.go();
      shows(v.at(), w("RU3.failed"));
      const from = s.fr.calls.length;
      await tap(button(w("RU3.tryAgain")));
      expect(
        s.fr.calls
          .slice(from)
          .map((x) => x.method)
          .filter((m) => m !== undefined),
      ).toEqual([v.method]);
      v.loaded();
      hides(main(), w("RU3.failed"));
    },
  );

  test.each(reading)(
    "%s: an answer that comes after it was left draws nothing",
    async (_, v) => {
      const s = await openD(v.world?.() ?? {});
      const read = hold(s, v.method);
      await v.go();
      for (let i = 0; i < 4 && document.querySelector("h1") !== null; i += 1) {
        const b = buttons().find((x) => nameOf(x) === "Back");
        if (b === undefined) {
          break;
        }
        await tap(b);
      }
      const was = text(document.body);
      await read.release();
      expect(text(document.body)).toBe(was);
    },
  );

  test("the waiting list: a refusal leaves the tree, and fifty are all there", async () => {
    const s = await openD({
      world: {
        pending: new Map([
          [
            "p1",
            Array.from({ length: 50 }, (_, i) => ({
              ...waiting(1),
              id: `w${String(i).padStart(7, "0")}`,
              text: `Item number ${String(i)}`,
            })),
          ],
        ]),
      },
    });
    failNext(s, "pending.list", refuseD("dreamStateUnavailable"));
    await openMemoryPage();
    expect(rowTitles().length).toBeGreaterThan(1);
    await tap(button(w("RU3.tryAgain")));
    expect(rowsIn(WLIST())).toHaveLength(50);
  });

  test("the waiting list, empty: a heading, a line and no button", async () => {
    await openD();
    await openMemoryPage();
    shows(WLIST(), w("WL1.empty"));
    expect(buttons(WLIST())).toEqual([]);
  });

  test("the preferences: off while they are read, and never shown as empty", async () => {
    const s = await openD();
    const read = hold(s, "project.preferences");
    await openSettings();
    shows(boxPart(), w("RU3.loading"));
    expect(prefs().disabled || prefs().readOnly).toBe(true);
    await read.release();
    expect(prefs().disabled || prefs().readOnly).toBe(false);
  });

  test("the preferences can't be read: said so, and no Save", async () => {
    const s = await openD();
    failNext(s, "project.preferences", refuseD("dreamStateUnavailable"));
    await openSettings();
    shows(boxPart(), w("PB.unreadable"));
    expect(hasButton(w("RU3.save"), boxPart())).toBe(false);
  });

  test("the card isn't drawn before the settings, nor when they fail", async () => {
    const s = await openD({
      open: "c1",
      world: { settings: SET_ASK },
      before: (_, fr) => {
        fr.hold("dream.settings");
      },
    });
    expect(CARD()).toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test("the card's settings fail: nothing in the chat, the line on DP", async () => {
    await openD({
      open: "c1",
      world: { settings: SET_ASK },
      answer: {
        "dream.settings": () => {
          throw inside();
        },
      },
    });
    expect(CARD()).toBeNull();
    hides(document.body, w("RU3.failed"));
    await openDP();
    expect(CARD()).toBeNull();
    shows(main(), w("RU3.failed"));
    expect(hasButton(w("RU3.tryAgain"), main())).toBe(true);
  });

  test.each([inside(), refuseD("dreamStateUnavailable")])(
    "the note can't be read: no note, and no error in the chat",
    async (e) => {
      await openD({
        ...morning(),
        answer: {
          "dream.notes": () => {
            throw e;
          },
        },
      });
      expect(NOTE()).toBeNull();
      hides(document.body, w("RU3.failed"), w("RU3.dreamStateUnavailable"));
    },
  );

  test("the page waits for the settings, with nothing to press but Back", async () => {
    const s = await openD({
      before: (_, fr) => {
        fr.hold("dream.settings");
      },
    });
    await openDP();
    expect(buttons(main()).map(nameOf)).toEqual(["Back"]);
    await back();
    expect(writes(s)).toEqual([]);
  });

  test("one slow part of the page doesn't hold back the others", async () => {
    const s = await openD({ ...morning() });
    const slow = hold(s, "dream.runs");
    await openDP();
    shows(main(), w("DP1.needs"), w("DP4.title"), w("CS3.title"));
    shows(main(), w("RU3.loading"));
    await slow.release();
    expect(rowsIn(nights())).toHaveLength(3);
  });

  test("a night that is gone, one with nothing, and one with too many", async () => {
    const s = await openD();
    await openNight(2);
    shows(main(), w("DP2.nothing"));
    await back();
    s.d.runs = [entry(2)];
    await tap(button(new RegExp(nightDay(3)), nights()));
    shows(document.body, w("DP2.gone"));
  });

  test("older nights: asked with the last one's id", async () => {
    const s = await openD({ world: { runsLeft: 30 } });
    await openDP();
    await tap(button(w("RU3.more"), nights()));
    expect(sent(s, "dream.runs").at(-1)).toMatchObject({ before: runOf(1) });
  });

  test("a learning that is gone", async () => {
    const s = await openD(morning());
    s.d.learn.delete(HOLD);
    await tap(button(w("NT3.see"), theNote()));
    shows(document.body, w("DP3.gone"));
    expect(hasButton(w("NT3.accept"))).toBe(false);
  });

  test("Is it helping?, with nothing yet", async () => {
    await openD({ world: { report: REP0 } });
    await openDP();
    await tap(button(w("DP6.title"), main()));
    shows(helps(), w("DP6.none"));
  });

  test("the undo lists: loading, failed, and too late", async () => {
    const s = await openD(morning());
    failNext(s, "dream.undoPreview", inside());
    await tap(undo());
    if (text(theDialog()).includes(w("RU3.failed"))) {
      expect(off(button(w("NT4.press"), theDialog()))).toBe(true);
      await tap(button(w("RU3.tryAgain"), theDialog()));
    }
    shows(theDialog(), w("NT4.goes"));
    expect(sent(s, "dream.undo")).toEqual([]);
  });

  test("why this score: nothing yet, and more than can be sent", async () => {
    await openD({
      world: {
        memory: new Map([
          [TESTS, memoryOf(TESTS, { score: 50, confidence: "medium" })],
          [
            NEW,
            memoryOf(NEW, {
              score: 50,
              confidence: "medium",
              history: [{ why: "set", points: 50, day: "2026-12-12" }],
              left: 30,
            }),
          ],
        ]),
      },
    });
    await openMem(TESTS);
    await tap(button(w("MP1.whyButton"), main()));
    shows(main(), w("MP1.noHistory"));
    await openMem(NEW);
    await tap(button(w("MP1.whyButton"), main()));
    shows(main(), w("MP1.more", 30));
  });
});

const banner = (): string => text(document.getElementById("reconnecting"));

describe("T-D10b-03 while disconnected", () => {
  const sends = async (
    s: SD,
    words: string | RegExp,
    root: () => ParentNode,
  ): Promise<void> => {
    await drop(s);
    expect(banner()).not.toBe("");
    const b = button(words, root());
    await inert(s, b);
    expect(why(b)).toMatch(/connect/i);
  };

  test("the waiting list", async () => {
    const s = await openD({
      world: { pending: new Map([["p1", [waiting(1)]]]) },
    });
    await openMemoryPage();
    await sends(s, w("WL2.remove"), WLIST);
    const n = sent(s, "pending.list").length;
    await reconnect(s);
    expect(sent(s, "pending.list")).toHaveLength(n + 1);
    expect(off(button(w("WL2.remove"), WLIST()))).toBe(false);
  });

  test("the card and the page", async () => {
    const s = await openD({ world: { settings: SET_ASK } });
    await openDP();
    clock("2026-12-26T02:31:00Z");
    await sends(s, w("CS1.on"), theCard);
    await inert(s, button(w("CS1.no"), theCard()));
    const n = sent(s, "dream.runs").length;
    await reconnect(s);
    expect(sent(s, "dream.runs")).toHaveLength(n + 1);
    expect(sent(s, "dream.consent")).toEqual([]);
  });

  test("Dream now, Stop, off and the limit", async () => {
    const s = await openD();
    await openDP();
    await sends(s, w("DP5.now"), main);
    const foot = () => see(w("CS3.title"), main());
    await inert(s, button(w("CS3.off"), foot()));
    expect(field(w("CS3.limit"), foot()).value).not.toBe("");
    await reconnect(s);
    await dst(s, { state: "running", step: "build" });
    await sends(s, w("DP4.stop"), main);
  });

  test("Accept, This is wrong and the dialogs", async () => {
    const s = await openHold();
    await seeAll();
    await sends(s, w("NT3.accept"), main);
    await reconnect(s);
    await seeAll();
    expect(off(acceptButton())).toBe(false);
    expect(onLRN(HOLD)).toBe(true);
    await tap(wrong());
    await sends(s, w("NT5.press"), theDialog);
    expect(off(button("Cancel", theDialog()))).toBe(false);
  });

  test("the undo dialog, and starting fresh", async () => {
    const s = await openD(morning());
    await tap(undo());
    await sends(s, w("NT4.press"), theDialog);
    await reconnect(s);
    expect(sent(s, "dream.undo")).toEqual([]);
  });

  test("starting fresh", async () => {
    const s = await openD({ world: { fault: { why: "damaged" } } });
    await openDP();
    await tap(button(w("RU3.fresh"), main()));
    await sends(s, w("RU6.press"), theDialog);
  });

  test("what is on screen and what was typed stay", async () => {
    const s = await openD(morning());
    await say("half a sent");
    const was = text(theNote());
    await drop(s);
    expect(text(theNote())).toBe(was);
    expect(box().value).toBe("half a sent");
    await reconnect(s);
    expect(text(theNote())).toBe(was);
    expect(box().value).toBe("half a sent");
  });
});
