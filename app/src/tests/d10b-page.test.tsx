// @vitest-environment jsdom
// The Dreams page: the sidebar's number, its parts, the run now and why none runs (d10b-dream-screens-tests.md T-D10b-36, 37, 41, 42, 44, 56).
import { describe, expect, test } from "vitest";
import type { DreamNeed } from "../generated/DreamNeed";
import type { DreamNowRefusal } from "../generated/DreamNowRefusal";
import type { DreamRunEntry } from "../generated/DreamRunEntry";
import type { DreamStatus } from "../generated/DreamStatus";
import type { DreamStep } from "../generated/DreamStep";
import type { DreamWhy } from "../generated/DreamWhy";
import { type WordId, w } from "./d10b-copy";
import {
  CARD,
  DREAMS,
  E3,
  HOLD,
  N3,
  NEW,
  NOTE,
  OWN,
  type SD,
  SET_ASK,
  SET_OFF,
  SET_ON,
  SET_MOVED,
  SET_OTHER,
  TESTS,
  WAIT,
  acts,
  back,
  before,
  box,
  button,
  buttons,
  clock,
  closeApp,
  dch,
  dst,
  entry,
  failNext,
  failing,
  field,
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
  main,
  morning,
  must,
  nameOf,
  need,
  nightDay,
  noteOf,
  onDP,
  onLRN,
  onPage,
  openD,
  openDP,
  openMemoryPage,
  openNight,
  part,
  press,
  refuseD,
  rowOf,
  rowsIn,
  runOf,
  rx,
  see,
  seeAll,
  sent,
  shows,
  tap,
  text,
  theCard,
  theNote,
  titleOf,
  useD10bEnv,
  w2x,
  works,
  writes,
  acceptButton,
  hold,
} from "./d10b-fixtures";
import {
  HELD,
  OK,
  C1,
  POLITE,
  UNAV,
  forget,
  let5,
  sidebar,
  stat,
} from "./m5-fixtures";
import { c } from "./m5-copy";

useD10bEnv();

const three = (): DreamNeed[] => [
  need("accept", [HOLD]),
  need("notWorking", [TESTS]),
  need("belowLine", [OWN]),
];
const nights = (): HTMLElement => see(w("DP1.nights"), main());
const now = (): HTMLElement => see(w("DP4.title"), main());

describe("T-D10b-36 the sidebar's number, and no Windows notification", () => {
  test("one button under Memory, with the number in words", async () => {
    const s = await openD({ world: { needs: three() } });
    expect(acts(/^Dreams\b/, sidebar())).toHaveLength(1);
    const it = must(DREAMS());
    shows(it, w("NT7.entry"), w("NT7.needsYou", 3));
    expect(nameOf(it)).toContain(w("NT7.needsYou", 3));
    const all = buttons(sidebar());
    const memory = all.findIndex((b) => nameOf(b) === c("PG-1"));
    expect(all[memory + 1]).toBe(it);
    await w2x(s, (d) => {
      d.needs = [];
    });
    expect(text(DREAMS())).toBe(w("NT7.entry"));
  });

  test("what may only be asked tomorrow isn't counted until then", async () => {
    const s = await openD({
      world: {
        needs: three().map((n, i) => (i === 0 ? { ...n, later: true } : n)),
      },
    });
    shows(DREAMS(), w("NT7.needsYou", 2));
    await w2x(s, (d) => {
      d.needs = three();
    });
    shows(DREAMS(), w("NT7.needsYou", 3));
    await w2x(s, (d) => {
      d.needs = [need("accept", [HOLD], { later: true })];
    });
    expect(text(DREAMS())).toBe(w("NT7.entry"));
  });

  test("it stays after the note is closed, and learned things don't count", async () => {
    await openD(morning());
    await tap(button(w("NT2.close"), theNote()));
    shows(DREAMS(), w("NT7.needsYou.one"));
  });

  test.each([
    ["held", true],
    ["refused", false],
  ])("there without a number while its reads are %s", async (_, waits) => {
    await openD({
      ...morning(),
      before: (_d, fr) => {
        const held = fr.hold("dream.notes");
        held.promise.catch(() => undefined);
        if (!waits) {
          held.reject(inside());
        }
      },
    });
    expect(text(DREAMS())).toBe(w("NT7.entry"));
  });

  test("no command to Windows when a night ends or fails", async () => {
    const s = await openD();
    const from = s.fr.calls.length;
    await dst(s, { state: "running", step: "build" });
    await w2x(s, (d) => {
      d.notes = [N3()];
      d.needs = three();
    });
    await dst(s, { state: "waiting", why: "retry" });
    await dst(s, {});
    expect(
      s.fr.calls
        .slice(from)
        .map((x) => x.cmd)
        .filter((x) => x !== "daemon_request" && x !== "ack_events"),
    ).toEqual([]);
  });
});

describe("T-D10b-37 the page from top to bottom, and the nights", () => {
  test.each([
    ["the learning side", SET_MOVED, [rx("RU3.provider", "other")]],
    ["the arguing side", SET_OTHER, [w("DP4.paused"), w("RU3.input")]],
  ])(
    "its parts in order, with another provider for %s and a paused run",
    async (_, settings, words) => {
      await openD({
        world: {
          settings,
          needs: three(),
          status: { state: "paused", why: "input", tokens: 9, cap: 150_000 },
        },
      });
      await openDP();
      const at = [
        w("CS1.title"),
        w("DP1.needs"),
        w("DP4.title"),
        w("DP1.nights"),
        w("DP6.title"),
        w("CS3.title"),
      ].map((t) => must(heads(main()).find((h) => text(h).startsWith(t))));
      for (const [i, h] of at.slice(1).entries()) {
        expect(before(must(at[i]), h), text(h)).toBe(true);
      }
      shows(now(), ...words);
      expect(hasButton(w("DP5.now"), main())).toBe(false);
    },
  );

  test("with nothing waiting the first two aren't there", async () => {
    await openD();
    await openDP();
    expect(CARD()).toBeNull();
    expect(part(w("DP1.needs"), main())).toBeNull();
    hides(main(), w("DP1.needs"));
  });

  test("what needs you is whole, also from old nights and for tomorrow", async () => {
    const all: DreamNeed[] = [
      need("accept", [HOLD]),
      need("rootFull", [WAIT]),
      need("titleTaken", [WAIT, NEW]),
      need("notWorking", [TESTS]),
      need("missed", [TESTS]),
      need("belowLine", [OWN]),
      need("codeGone", [OWN]),
      need("conflict", [NEW, TESTS]),
      need("secret", [NEW], { titles: [null] }),
      need("unchecked", [OWN], { later: true }),
    ];
    await openD({ world: { needs: all } });
    await openDP();
    const rows = rowsIn(see(w("DP1.needs"), main()));
    expect(rows).toHaveLength(10);
    for (const r of rows) {
      expect(buttons(r), text(r)).toHaveLength(1);
    }
  });

  const counts = { learned: 1, checking: 2, needsYou: 1, gone: 2 };
  const RUNS: [string, Partial<DreamRunEntry>, string[], string[]][] = [
    [
      "all four",
      { note: true, counts },
      [
        w("DP1.learned", 1),
        w("DP1.checking", 2),
        w("DP1.needsYou.one"),
        w("DP1.gone", 2),
      ],
      [],
    ],
    [
      "parts of nought are left out",
      {
        note: true,
        counts: { learned: 0, checking: 0, needsYou: 2, gone: 1 },
      },
      [w("DP1.needsYou", 2), w("DP1.gone", 1)],
      ["learned", "being checked", "0 "],
    ],
    ["no note", { note: false }, [w("DP1.nothing")], []],
    ["empty", { end: "empty" }, [w("DP1.noChats")], []],
    ["cancelled", { end: "cancelled" }, [w("DP1.dropped")], []],
    [
      "stopped",
      { note: false, stopped: true },
      [w("DP1.nothing"), w("DP1.stopped")],
      [],
    ],
  ];
  test.each(RUNS)("a night's line: %s", async (_, patch, has, not) => {
    await openD({ world: { runs: [entry(3, patch)] } });
    await openDP();
    const row = must(rowsIn(nights())[0]);
    shows(row, new RegExp(nightDay(3)), ...has);
    hides(row, ...not);
  });

  test.each([
    ["unanswered", SET_ASK, rx("RU3.off")],
    ["off", SET_OFF, rx("RU3.off")],
    ["another provider", SET_MOVED, rx("RU3.provider", "other")],
  ])("under the card, %s", async (_, settings, words) => {
    await openD({ world: { settings, needs: three() } });
    await openDP();
    expect(rowsIn(see(w("DP1.needs"), main()))).toHaveLength(3);
    shows(now(), words);
    expect(hasButton(w("DP5.now"), main())).toBe(false);
  });

  // Claude C8 X4: the yes to the learning side's provider is enough to dream.
  test("under the card, another provider for the arguing side alone", async () => {
    const s = await openD({ world: { settings: SET_OTHER, needs: three() } });
    await openDP();
    expect(CARD()).not.toBeNull();
    shows(now(), w("RU3.idle"));
    hides(now(), rx("RU3.provider", "other"));
    await tap(button(w("DP5.now"), now()));
    expect(sent(s, "dream.now")).toHaveLength(1);
  });

  test("two runs of one day are told apart by their time", async () => {
    await openD({
      world: {
        runs: [E3(), entry(3, { run: runOf(30), at: "2026-12-25T06:00:00Z" })],
      },
    });
    await openDP();
    const [a, b] = rowsIn(nights()).map(text);
    expect(a).not.toBe(b);
    expect(a).toMatch(/10[:.]40/);
    expect(b).toMatch(/11[:.]30/);
  });

  test("a row opens the night; Back and Esc return to it, and from DP to the chat", async () => {
    await openD();
    for (const leave of [back, () => press("Escape")]) {
      await openNight(3);
      expect(onPage(rx("DP2.title", nightDay(3)))).toBe(true);
      expect(focused()).toBe(h1());
      await leave();
      expect(onDP()).toBe(true);
      expect(focused()).toBe(button(new RegExp(nightDay(3)), nights()));
      await leave();
      expect(onDP()).toBe(false);
      expect(box()).not.toBeNull();
    }
  });

  test("older nights are asked for, and none is there twice", async () => {
    const all = Array.from({ length: 60 }, (_, i) => entry(3 - i));
    const s = await openD({
      answer: {
        "dream.runs": (p) => {
          const from = all.filter(
            (r) => p.before === undefined || r.run < (p.before as string),
          );
          return {
            runs: from.slice(0, 30),
            left: Math.max(0, from.length - 30),
          };
        },
      },
    });
    await openDP();
    const rows = () =>
      rowsIn(nights()).filter((r) => r.querySelector("button") !== null);
    expect(rows()).toHaveLength(30);
    await tap(button(w("RU3.more"), nights()));
    expect(sent(s, "dream.runs").at(-1)).toMatchObject({ before: runOf(-26) });
    expect(rows()).toHaveLength(60);
    expect(new Set(rows().map(text)).size).toBe(60);
    expect(hasButton(w("RU3.more"), nights())).toBe(false);
  });
});

describe("T-D10b-41 the run now, and Stop", () => {
  const STEPS: [string, WordId][] = [
    ["lateFacts", "DP4.step.lateFacts"],
    ["read", "DP4.step.reading"],
    ["labels", "DP4.step.labels"],
    ["group", "DP4.step.group"],
    ["debate", "DP4.step.debate"],
    ["promotions", "DP4.step.promotions"],
    ["build", "DP4.step.build"],
    ["somethingNew", "DP4.step.other"],
  ];
  test("each step in words, with the tokens, and none announced", async () => {
    const s = await openD();
    await openDP();
    await dst(s, { state: "running", step: "lateFacts" });
    forget();
    for (const [step, id] of STEPS) {
      await dst(s, { state: "running", step: step as DreamStep });
      shows(now(), w(id), w("DP4.tokens", "38,200", "150,000"));
      expect(hasButton(w("DP4.stop"), now())).toBe(true);
    }
    expect(POLITE()).toEqual([]);
    hides(now(), "somethingNew");
  });

  test("paused, waiting and over the limit", async () => {
    const s = await openD();
    await openDP();
    await dst(s, { state: "paused", why: "battery" });
    shows(now(), w("DP4.paused"), w("RU3.battery"));
    shows(now(), w("DP4.tokens", "38,200", "150,000"));
    expect(hasButton(w("DP4.stop"), now())).toBe(true);
    await dst(s, { state: "waiting", why: "task" });
    shows(now(), w("RU3.task"));
    expect(hasButton(w("DP4.stop"), now())).toBe(true);
    await dst(s, { state: "running", step: "build", tokens: 151_020 });
    shows(now(), w("DP4.tokens", "151,020", "150,000"));
    await dst(s, {});
    expect(hasButton(w("DP4.stop"), main())).toBe(false);
  });

  test("Stop: one request, Stopping until it is idle, then what was kept", async () => {
    const s = await openD();
    await openDP();
    await dst(s, { state: "running", step: "debate" });
    await tap(button(w("DP4.stop"), now()));
    expect(sent(s, "dream.stop")).toEqual([{}]);
    expect(document.querySelector("dialog[open]")).toBeNull();
    shows(now(), w("DP4.stopping"));
    await dst(s, { state: "running", step: "promotions" });
    shows(now(), w("DP4.stopping"));
    await dst(s, {});
    shows(now(), w("DP4.stopped"));
    expect(hasButton(w("DP5.now"), main())).toBe(true);
    expect(CARD()).toBeNull();
    expect(writes(s)).toEqual(["dream.stop"]);
  });

  test("a run that only waited keeps nothing", async () => {
    const s = await openD();
    await openDP();
    await dst(s, { state: "waiting", why: "input" });
    await tap(button(w("DP4.stop"), now()));
    await dst(s, {});
    shows(now(), w("DP4.stopped.nothing"));
    hides(now(), w("DP4.stopped"));
  });

  test("it ended in the moment of the press, or was stopped elsewhere", async () => {
    const s = await openD();
    await openDP();
    await dst(s, { state: "running", step: "build" });
    const answer = hold(s, "dream.stop");
    await tap(button(w("DP4.stop"), now()));
    await dst(s, {});
    await answer.release();
    hides(main(), w("DP4.stopping"));
    await dst(s, { state: "running", step: "build" });
    await dst(s, {});
    expect(hasButton(w("DP4.stop"), main())).toBe(false);
  });
});

describe("T-D10b-42 why no dream runs, and the way out", () => {
  interface Out {
    words: (string | RegExp)[];
    now: boolean;
  }
  const STATUS: [string, Partial<DreamStatus>, Out][] = [
    [
      "input",
      { state: "waiting", why: "input" },
      { words: [w("RU3.input"), w("RU3.input.byDay")], now: true },
    ],
    [
      "battery",
      { state: "waiting", why: "battery" },
      { words: [w("RU3.battery")], now: true },
    ],
    [
      "retry with its time",
      { state: "waiting", why: "retry", next: "2026-12-26T03:15:00Z" },
      {
        words: [rx("RU3.retry", "0?8[:.]45(?:[ \\u202F]?[AaPp][Mm])?")],
        now: true,
      },
    ],
    [
      "retry without one",
      { state: "waiting", why: "retry" },
      { words: [w("RU3.retry.soon")], now: true },
    ],
    [
      "purge",
      { state: "waiting", why: "purge" },
      { words: [w("RU3.purge")], now: false },
    ],
    [
      "notReady",
      { state: "waiting", why: "notReady" },
      { words: [w("RU3.notReady")], now: false },
    ],
    [
      "idle",
      { state: "idle" },
      { words: [w("RU3.idle"), w("RU3.idle.byDay")], now: true },
    ],
    [
      "an unknown one",
      { state: "waiting", why: "somethingNew" as DreamWhy },
      { words: [w("RU3.other")], now: true },
    ],
  ];
  test.each(STATUS)("as the status: %s", async (_, status, out) => {
    const s = await openD();
    await openDP();
    await dst(s, status);
    shows(now(), ...out.words);
    expect(hasButton(w("DP5.now"), now())).toBe(out.now);
    hides(now(), "somethingNew");
    if (status.why !== undefined) {
      await dst(s, { state: "running", step: "read" });
      hides(now(), ...out.words);
    }
  });

  const REFUSED: [DreamNowRefusal, string][] = [
    ["memoryHeld", w("RU3.memoryHeld")],
    ["memoryUnavailable", w("RU3.memoryUnavailable")],
    ["purgeWaiting", w("RU3.purge")],
    ["notReady", w("RU3.notReady")],
    ["capUsed", w("RU3.capUsed")],
  ];
  test.each(REFUSED)("as the answer: %s", async (why, words) => {
    const s = await openD({
      answer: { "dream.now": () => ({ started: false, why }) },
    });
    await openDP();
    await tap(button(w("DP5.now"), now()));
    expect(sent(s, "dream.now")).toEqual([{}]);
    shows(now(), words);
    hides(now(), w("RU3.idle"));
    await dst(s, {});
    hides(now(), words);
  });

  test("the running task's chat can be opened", async () => {
    const s = await openD();
    await works(s, "c3");
    await openDP();
    await dst(s, { state: "waiting", why: "task" });
    await tap(button(w("RU3.openChat"), now()));
    expect(s.store.getSnapshot().openChatId).toBe("c3");
    expect(onDP()).toBe(false);
  });

  test.each([
    ["held", HELD, w("RU3.memoryHeld")],
    ["unavailable", UNAV("ioFailed"), w("RU3.memoryUnavailable")],
  ])("memory is %s: the way to the Memory page", async (_, status, words) => {
    const s = await openD();
    await stat(s, status);
    await openDP();
    await dst(s, { state: "waiting", why: "memory" });
    shows(now(), words);
    await tap(button(w("NT2.openMemory"), now()));
    expect(document.querySelector("section.memory")).not.toBeNull();
    await stat(s, OK(C1));
  });

  test.each(["notAnswered", "off", "providerNotAgreed"] as const)(
    "%s as the answer: the card, focused",
    async (why) => {
      const s = await openD({
        answer: { "dream.now": () => ({ started: false, why }) },
      });
      await openDP();
      s.d.settings = why === "providerNotAgreed" ? SET_MOVED : SET_OFF;
      await tap(button(w("DP5.now"), now()));
      expect(theCard().contains(focused())).toBe(true);
      expect(heading(focused())).toBe(true);
      expect(hasButton(w("DP5.now"), main())).toBe(false);
      expect(writes(s)).toEqual(["dream.now"]);
    },
  );

  test("the limit is used up: its field, and from when a new one counts", async () => {
    await openD({
      answer: { "dream.now": () => ({ started: false, why: "capUsed" }) },
    });
    await openDP();
    await tap(button(w("DP5.now"), now()));
    await tap(button(w("RU3.changeLimit"), now()));
    const foot = see(w("CS3.title"), main());
    expect(focused()).toBe(field(w("CS3.limit"), foot));
    shows(foot, w("CS3.fromNextNight"));
  });

  test("a run works already: it is on top", async () => {
    const s = await openD({
      answer: {
        "dream.now": () => ({ started: false, why: "alreadyRunning" }),
      },
    });
    await openDP();
    s.d.status = {
      state: "running",
      step: "debate",
      tokens: 5,
      cap: 150_000,
    };
    await tap(button(w("DP5.now"), now()));
    shows(now(), w("RU3.alreadyRunning"));
    await dst(s, { state: "running", step: "debate" });
    shows(now(), w("DP4.step.debate"));
  });

  test.each([
    ["damaged", {}, w("RU3.dreamStateUnavailable"), true],
    ["newerFormat", {}, w("RU3.dreamStateUnavailable"), true],
    [
      "guardFailed",
      { path: "C:\\home\\dreams" },
      w("RU3.guardFailed", "C:\\home\\dreams"),
      false,
    ],
  ])("dream files: %s", async (why, extra, words, canStart) => {
    const s = await openD();
    s.d.fault = { why, ...extra };
    failing(s, "dream.status", refuseD("dreamStateUnavailable", s.d.fault));
    await openDP();
    shows(main(), words);
    expect(hasButton(w("RU3.fresh"), main())).toBe(canStart);
    const from = s.fr.calls.length;
    await tap(button(w("RU3.openLog"), main()));
    expect(s.fr.calls.slice(from).map((x) => x.cmd)).toContain(
      "open_diagnostics_log",
    );
  });

  test("keeping the PC awake changes the words of two rows", async () => {
    const s = await openD();
    await openDP();
    for (const [status, one, two] of [
      [{ state: "waiting", why: "input" }, "RU3.input", "RU3.input.byDay"],
      [{ state: "idle" }, "RU3.idle", "RU3.idle.byDay"],
    ] as const) {
      await dst(s, status);
      shows(now(), w(one), w(two));
      await w2x(s, (d) => {
        d.settings = { ...SET_ON, keepAwake: true };
      });
      shows(now(), w(one));
      hides(now(), w(two));
      await w2x(s, (d) => {
        d.settings = SET_ON;
      });
      shows(now(), w(two));
    }
  });

  test("left open over a night: it follows by itself, and no timer asks", async () => {
    const s = await openD({ world: { runs: [entry(2)] } });
    await openDP();
    shows(now(), w("RU3.idle"));
    await dst(s, { state: "waiting", why: "input" });
    await dst(s, { state: "running", step: "read" });
    shows(now(), w("DP4.step.reading"));
    await dst(s, {});
    await w2x(s, (d) => {
      d.runs = [E3(), entry(2)];
    });
    shows(now(), w("RU3.idle"));
    shows(rowsIn(nights())[0] ?? null, new RegExp(nightDay(3)));
  });

  test("Dream now fails without a reason", async () => {
    const s = await openD();
    await openDP();
    failNext(s, "dream.now", inside());
    await tap(button(w("DP5.now"), now()));
    shows(main(), w("RU3.failed"));
    expect(sent(s, "dream.now")).toHaveLength(1);
  });
});

describe("T-D10b-44 before the first night", () => {
  const WHAT = [w("DP5.what.1"), w("DP5.what.2"), w("DP5.what.3")];
  test("three lines and Dream now", async () => {
    const s = await openD({ world: { runs: [] } });
    await openDP();
    inOrder(main(), ...WHAT);
    expect(part(w("DP1.nights"), main())).toBeNull();
    expect(part(w("DP1.needs"), main())).toBeNull();
    await tap(button(w("DP5.now"), main()));
    expect(writes(s)).toEqual(["dream.now"]);
    hides(main(), ...WHAT);
    shows(now(), w("DP4.step.lateFacts"));
    s.d.runs = [entry(3, { end: "empty" })];
    await dst(s, {});
    await dch(s);
    expect(rowsIn(nights())).toHaveLength(1);
    hides(main(), ...WHAT);
  });

  test.each([
    ["unanswered", SET_ASK],
    ["off", SET_OFF],
  ])("%s: the card is the way to a first dream", async (_, settings) => {
    await openD({ world: { settings, runs: [] } });
    await openDP();
    inOrder(main(), w("CS1.title"), w("RU3.off"));
    inOrder(main(), w("CS1.title"), ...WHAT);
    expect(hasButton(w("DP5.now"), main())).toBe(false);
  });
});

describe("T-D10b-56 a dream that worked by day asks the next day", () => {
  const byDay = (d: SD["d"]): void => {
    const at = "2026-12-26T05:30:00Z";
    d.runs = [entry(4, { at, note: true, seen: false }), ...d.runs];
    d.notes = [noteOf(4, { at, needsYou: [need("accept", [HOLD])] })];
    d.needs = [need("accept", [HOLD], { later: true })];
  };
  const quiet = (): void => {
    expect(NOTE()).toBeNull();
    expect(text(DREAMS())).toBe(w("NT7.entry"));
  };
  const nextDay = async (s: SD): Promise<void> => {
    clock("2026-12-26T23:30:00Z");
    await w2x(s, (d) => {
      d.needs = d.needs.map((n) => need(n.what, n.ids));
    });
  };

  test.each([
    ["only looked at", false],
    ["accepted from DP", true],
  ])("%s that day", async (_, accepted) => {
    const s = await openD();
    clock("2026-12-26T05:30:00Z");
    forget();
    await w2x(s, byDay);
    quiet();
    for (let hour = 6; hour < 11; hour += 1) {
      clock(`2026-12-26T${String(hour).padStart(2, "0")}:30:00Z`);
      await front(false);
      await front();
      quiet();
    }
    expect(POLITE()).toEqual([]);
    clock("2026-12-26T11:30:00Z");
    await openDP();
    shows(rowsIn(nights())[0] ?? null, new RegExp(nightDay(4)));
    const needs = see(w("DP1.needs"), main());
    shows(needs, titleOf(HOLD));
    if (accepted) {
      await tap(button(w("NT3.see"), needs));
      expect(onLRN(HOLD)).toBe(true);
      await seeAll();
      await tap(acceptButton());
      await back();
    }
    await back();
    quiet();
    await nextDay(s);
    if (accepted) {
      expect(text(DREAMS())).toBe(w("NT7.entry"));
      expect(document.body.textContent).not.toContain(titleOf(HOLD));
    } else {
      shows(rowOf(titleOf(HOLD), theNote()), titleOf(HOLD));
      shows(DREAMS(), w("NT7.needsYou.one"));
    }
    expect(writes(s)).toEqual(accepted ? ["dream.accept"] : []);
  });

  test("a new window and a new chat that day show nothing", async () => {
    const s = await openD();
    byDay(s.d);
    const { notes, needs, runs } = s.d;
    closeApp();
    clock("2026-12-26T09:30:00Z");
    await openD({
      open: "c1",
      chats: [infoOf("c1"), infoOf("c2")],
      world: { notes, needs, runs },
    });
    quiet();
    await openMemoryPage();
    await let5(() => undefined);
    quiet();
  });
});
