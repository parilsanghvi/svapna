// @vitest-environment jsdom
// Hostile text on every surface (d10b-dream-screens-tests.md T-D10b-04).
import { screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { DreamUndoLists } from "../generated/DreamUndoLists";
import { w } from "./d10b-copy";
import {
  FADE,
  HOLD,
  HX,
  HX1,
  type Known,
  N3,
  NEW,
  NO_PREVIEW,
  PTR,
  REP,
  type SD,
  SET_ASK,
  SET_ON,
  SET_OTHER,
  TESTS,
  UNDO3,
  WLIST,
  askDelete,
  boxPart,
  button,
  buttons,
  dch,
  failNext,
  inside,
  into,
  learned,
  learnings,
  main,
  mark,
  morning,
  must,
  need,
  openD,
  openDP,
  openHold,
  openMem,
  openMemoryPage,
  openNight,
  openSettings,
  nightDay,
  prefs,
  press,
  refuseP,
  rowsIn,
  rx,
  say,
  seeded,
  shows,
  source,
  tap,
  text,
  theCard,
  theDialog,
  theNote,
  ticks,
  useD10bEnv,
  waiting,
  writes,
  wrong,
  see,
  memoryOf,
} from "./d10b-fixtures";
import { spans, type } from "./harness";
import { POLITE, ASSERT, esc, esc1, plain } from "./m5-fixtures";
import { store } from "./m5b-fixtures";

useD10bEnv();

const START = HX1.slice(0, 40);
const inert1 = (root: Element, n = 1): void => {
  expect(text(root).split(START).length - 1).toBeGreaterThanOrEqual(n);
  plain(root);
  const forged = Array.from(root.querySelectorAll("button")).filter(
    (b) => text(b) === "Accept",
  );
  expect(forged.length).toBeLessThanOrEqual(1);
};
const evil = (id: string): Known => ({
  ...must(learnings().find((one) => one.id === id)),
  title: HX,
  summary: HX,
  openWhen: HX,
  body: `${HX}\n${"x".repeat(9_000)}\n`,
  sources: [
    source({ text: HX }),
    source({ origin: "userReply", text: HX, question: HX }),
  ],
  for: HX,
  against: HX,
});
const all = () => new Map(learnings().map((one) => [one.id, evil(one.id)]));

describe("T-D10b-04 hostile text on every surface", () => {
  test("a waiting item, and the line in the chat after /remember", async () => {
    await openD({
      world: { pending: new Map([["p1", [waiting(1, { text: HX })]]]) },
    });
    await say(`/remember ${HX}`, true);
    inert1(must(document.querySelector("main") ?? document.body));
    await openMemoryPage();
    inert1(WLIST());
    expect(buttons(WLIST()).map(text)).not.toContain("Accept");
  });

  test("a line of the preferences, and the message beside it", async () => {
    const s = await openD({
      world: { boxes: new Map([["p1", spans([HX, "typed"])]]) },
    });
    await openSettings();
    expect(prefs().value).toBe(HX);
    await into(prefs(), (el) => {
      el.setSelectionRange(el.value.length, el.value.length);
      type(el, "!");
    });
    failNext(
      s,
      "project.setPreferences",
      refuseP("badText", { line: 1, codePoint: 0x202e }),
    );
    await tap(button(w("RU3.save"), boxPart()));
    plain(boxPart());
    shows(boxPart(), w("PB2.badText", 1, "<U+202E>"));
    expect(prefs().value).toBe(`${HX}!`);
  });

  test("every line of the note", async () => {
    await openD(
      morning({
        learned: [learned(NEW, HX)],
        checking: must(N3().checking).map((x) => ({ ...x, title: HX })),
        needsYou: [
          need("accept", [HOLD], { titles: [HX] }),
          need("conflict", [NEW, TESTS], { titles: [HX, HX] }),
        ],
        gone: [
          { id: FADE, why: "faded", title: HX },
          { id: PTR, why: "hidden", title: HX },
        ],
      }),
    );
    inert1(theNote(), 6);
    for (const r of rowsIn(theNote())) {
      expect(text(r).length).toBeLessThan(700);
    }
    for (const said of [...POLITE(), ...ASSERT()]) {
      expect(said.length).toBeLessThanOrEqual(300);
      expect(said).not.toContain("<button>");
    }
  });

  test("a night's rows and one learning, whole", async () => {
    await openD(morning({}, { learn: all() }));
    await openNight(3);
    inert1(see(w("DP2.learnings"), main()), 5);
    await tap(must(see(w("DP2.learnings"), main()).querySelector("button")));
    inert1(main(), 9);
    shows(main(), esc("x".repeat(9_000)));
    for (const label of [w("DP3.typed"), w("DP3.answered")]) {
      const own = Array.from(main().querySelectorAll("*")).filter(
        (e) => e.childElementCount === 0 && text(e) === label,
      );
      expect(own.length, label).toBeGreaterThan(0);
      expect(own.some((e) => text(e).includes("Press y"))).toBe(false);
    }
  });

  test("svapna's Accept is the only one", async () => {
    const s = await openHold({
      world: { ...morning().world, learn: all() },
    });
    expect(
      screen.getAllByRole("button", {
        name: new RegExp(`^${w("NT3.accept")}`),
      }),
    ).toHaveLength(1);
    const from = mark(s);
    for (const el of main().querySelectorAll("*")) {
      if (
        el.childElementCount === 0 &&
        text(el).includes(START) &&
        el.closest("button") === null
      ) {
        await tap(el);
      }
    }
    expect(s.fr.calls.slice(from)).toEqual([]);
    expect(document.querySelectorAll("a")).toHaveLength(0);
  });

  test("the two texts of Compare", async () => {
    const s = await openD(
      morning({ needsYou: [need("conflict", [NEW, TESTS])] }),
    );
    for (const id of [NEW, TESTS]) {
      store(s.w, id, { title: HX, summary: HX, body: `${HX}\n` });
    }
    await tap(button(w("NT2.compare"), theNote()));
    inert1(main(), 4);
  });

  test("the undo lists, and the dialog of This is wrong", async () => {
    const lists = UNDO3 as DreamUndoLists;
    const evilOne = { id: NEW, title: HX };
    const s = await openD(
      morning(
        {},
        {
          learn: all(),
          undo: {
            ...lists,
            goes: [evilOne],
            back: [evilOne],
            stays: [{ ...evilOne, why: "touched" }],
          },
        },
      ),
    );
    await tap(button(rx("NT4.undo", nightDay(3)), theNote()));
    inert1(theDialog(), 3);
    await press("Escape");
    s.b.preview = {
      orphans: [{ scope: { kind: "user" }, id: TESTS, title: HX }],
      keepUnder: "root",
    };
    await tap(button(w("NT3.see"), theNote()));
    await tap(wrong());
    inert1(theDialog());
  });

  test("the delete dialog", async () => {
    await openD({
      world: {
        previews: new Map([
          [
            "c2",
            {
              ...NO_PREVIEW,
              memories: [{ id: NEW, scope: "p1", title: HX, stale: false }],
              items: [{ id: "w0000001", text: HX }],
              stays: ["notTicked"],
            },
          ],
        ]),
      },
    });
    await askDelete("c2");
    inert1(theDialog(), 2);
    expect(ticks(theDialog())).toHaveLength(2);
  });

  test("the score's history, a project's name and a folder's path", async () => {
    const s = await openD({
      world: {
        memory: new Map([
          [
            TESTS,
            memoryOf(TESTS, {
              score: 40,
              confidence: "high",
              history: [
                { why: "blame", points: -1, day: "2026-12-24", chat: "c3" },
              ],
            }),
          ],
        ]),
        report: {
          ...REP,
          windows: REP.windows.map((x) => ({ ...x, projectId: HX })),
        },
      },
    });
    await openMem(TESTS);
    await tap(button(w("MP1.whyButton"), main()));
    plain(main());
    await openDP();
    await tap(button(w("DP6.title"), main()));
    plain(main());
    expect(text(main())).not.toContain("\u202E");
    s.d.fault = { why: "guardFailed", path: `C:\\${HX}` };
    failNext(s, "dream.status", inside());
    await openMemoryPage();
    await openDP();
    plain(main());
    expect(document.querySelector("a")).toBeNull();
  });

  test("a provider's and a model's name", async () => {
    await openD({
      open: "c1",
      world: {
        settings: {
          ...SET_ASK,
          providers: [HX],
          models: { dream: HX, dreamSkeptic: HX },
        },
      },
    });
    inert1(theCard());
  });

  test("the settings with another provider and model", async () => {
    await openD({
      world: {
        settings: {
          ...SET_OTHER,
          providers: [...SET_ON.providers, HX],
          models: { dream: "gemini-helium", dreamSkeptic: HX },
        },
      },
    });
    await openDP();
    inert1(main());
  });

  test("three hundred texts: every letter is there, in order, and nothing is made of any", async () => {
    const pick = seeded(92);
    const parts = [
      "a",
      "\u202E",
      "\u200B",
      "<b>",
      "</b>",
      "[l](https://example.invalid)",
      "![i](x)",
      "<img src=x>",
      "<button>",
      "`",
      "*",
      "_",
      "#",
      "&amp;",
      "\u{1F600}",
      "\u2066",
      " z",
    ];
    const texts = Array.from({ length: 300 }, () =>
      Array.from({ length: 1 + pick(12) }, () => parts[pick(parts.length)])
        .join("")
        .trim(),
    ).map((t, i) => `n${String(i)}${t}n`);
    const s: SD = await openHold();
    for (let i = 0; i < texts.length; i += 20) {
      const some = texts.slice(i, i + 20);
      s.d.learn.set(HOLD, {
        ...evil(HOLD),
        title: must(some[0]),
        for: must(some[1]),
        sources: some.slice(2).map((t) => source({ text: t })),
      });
      await dch(s);
      const shown = text(main());
      for (const t of some) {
        expect(shown).toContain(esc1(t).replace(/\s+/g, " "));
      }
      plain(main());
      expect(
        buttons(main()).filter((b) => /n\d+/.test(text(b))).length,
      ).toBeLessThanOrEqual(1);
    }
    expect(writes(s)).toEqual([]);
  }, 60_000);
});
