// @vitest-environment jsdom
// The consent card (d10b-dream-screens-tests.md T-D10b-20 to 22, 54, 61).
import { describe, expect, test } from "vitest";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import { w } from "./d10b-copy";
import {
  CARD,
  DREAMS,
  E3,
  N3,
  NOTE,
  type SD,
  SET_ASK,
  SET_OFF,
  SET_ON,
  SET_OTHER,
  acts,
  back,
  before,
  box,
  boxPart,
  button,
  buttons,
  clock,
  closeApp,
  consentWords,
  consents1,
  dch,
  failNext,
  field,
  focused,
  GEMINI,
  hasButton,
  heading,
  hides,
  infoOf,
  inOrder,
  inside,
  into,
  keepAwakeTick,
  main,
  must,
  nameOf,
  off,
  onDP,
  openD,
  openDP,
  openMemoryPage,
  openSettings,
  pass,
  prefs,
  press,
  reach,
  refuseD,
  rx,
  say,
  see,
  sent,
  settleCard,
  shows,
  tap,
  text,
  theCard,
  tick,
  ticks,
  twice,
  useD10bEnv,
  user,
  w2x,
  write,
  writes,
  hold,
  HOLD,
  need,
} from "./d10b-fixtures";
import { disconnected, openChat, type } from "./harness";
import {
  POLITE,
  drop,
  forget,
  let5,
  must as sure,
  reconnect,
} from "./m5-fixtures";
import { chatPane, click, drafted, o1Info, setupCard } from "./o9-fixtures";

useD10bEnv(["pick_folder"]);

const YES = (keepAwake: boolean, providers = ["gemini"]) => ({
  enabled: true,
  providers,
  keepAwake,
});
const ask = (patch: Partial<DreamSettingsResult> = {}) => ({
  world: { settings: { ...SET_ASK, ...patch } },
});
// The empty new-chat view, with CARD ready for a press.
async function atCard(o: Parameters<typeof openD>[0] = ask()): Promise<SD> {
  const s = await openD({ open: "c1", ...o });
  await settleCard();
  return s;
}
const on = (): HTMLButtonElement => button(w("CS1.on"), theCard());
const no = (): HTMLButtonElement => button(w("CS1.no"), theCard());

describe("T-D10b-20 the card, its two buttons and its tick", () => {
  test("in the empty new-chat view, above the box, and it takes no focus", async () => {
    await atCard();
    shows(theCard(), w("CS1.title"));
    expect(before(theCard(), box())).toBe(true);
    expect(theCard().contains(focused())).toBe(false);
    await say("Fix the");
    expect(CARD()).not.toBeNull();
    expect(box().value).toBe("Fix the");
    expect(focused()).toBe(box());
  });

  test("not on the start screen, in a chat, in an onboarding chat, or on other pages", async () => {
    const s = await openD({
      ...ask(),
      open: null,
      chats: [infoOf("c1"), infoOf("c2"), o1Info()],
      stored: { o1: drafted() },
    });
    expect(CARD()).toBeNull();
    await user(() => openChat(s, "c2"));
    expect(CARD()).toBeNull();
    await user(() => openChat(s, "o1"));
    expect(CARD()).toBeNull();
    await openSettings();
    expect(CARD()).toBeNull();
    await openMemoryPage();
    expect(CARD()).toBeNull();
    await openDP();
    expect(CARD()).not.toBeNull();
  });

  test("not in c2, nor while an answer runs there", async () => {
    await openD(ask());
    expect(CARD()).toBeNull();
  });

  test("Set up checks comes first; skipped, CARD follows", async () => {
    await atCard({ ...ask(), setup: true });
    expect(setupCard()).not.toBeNull();
    expect(CARD()).toBeNull();
    await user(() => click(button("Skip", sure(setupCard()))));
    expect(setupCard()).toBeNull();
    expect(CARD()).not.toBeNull();
  });

  test("before a key is saved it is on DP only", async () => {
    const s = await openD({ open: "c1", ...ask({ ask: false }) });
    expect(CARD()).toBeNull();
    await openDP();
    expect(CARD()).not.toBeNull();
    await back();
    expect(CARD()).toBeNull();
    const at = focused();
    await w2x(s, (d) => (d.settings = SET_ASK));
    expect(CARD()).not.toBeNull();
    expect(focused()).toBe(at);
  });

  test("in c2 nothing appears when the key is saved", async () => {
    const s = await openD(ask({ ask: false }));
    await w2x(s, (d) => (d.settings = SET_ASK));
    expect(CARD()).toBeNull();
  });

  test("nobody has to answer: the message goes out, and the next new chat asks again", async () => {
    const s = await atCard();
    await say("Fix the loop", true);
    expect(writes(s)).toEqual(["chat.send"]);
    s.fr.chats = [infoOf("c1", { lastSeq: 1 }), infoOf("c2"), infoOf("c3")];
    clock("2027-02-24T02:30:00Z");
    closeApp();
    const again = await openD({ open: "c1", ...ask() });
    expect(CARD()).not.toBeNull();
    expect(writes(again)).toEqual([]);
  });

  test("two buttons and one tick, and the tick sends nothing", async () => {
    const s = await atCard();
    expect(buttons(theCard()).map(text)).toEqual([w("CS1.on"), w("CS1.no")]);
    expect(ticks(theCard())).toHaveLength(1);
    expect(keepAwakeTick().checked).toBe(false);
    await tap(keepAwakeTick());
    expect(keepAwakeTick().checked).toBe(true);
    await tap(sure(keepAwakeTick().closest("label") ?? keepAwakeTick()));
    expect(keepAwakeTick().checked).toBe(false);
    await press("Enter", {}, keepAwakeTick());
    expect(writes(s)).toEqual([]);
  });

  const PRESSES: [string, boolean, Record<string, unknown>][] = [
    ["CS1.on", false, YES(false)],
    ["CS1.on", true, YES(true)],
    ["CS1.no", false, { enabled: false, keepAwake: false }],
    ["CS1.no", true, { enabled: false, keepAwake: true }],
  ];
  test.each(PRESSES)("%s with the tick %s", async (key, ticked, want) => {
    const s = await atCard();
    if (ticked) {
      await tap(keepAwakeTick());
    }
    forget();
    await tap(key === "CS1.on" ? on() : no());
    expect(consents1(s)).toEqual([expect.objectContaining(want)]);
    expect(writes(s)).toEqual(["dream.consent"]);
    expect(CARD()).toBeNull();
    if (key === "CS1.on") {
      expect(POLITE().filter((t) => t === w("CS1.isOn"))).toHaveLength(1);
      expect(focused()).toBe(box());
    }
    await dch(s);
    expect(CARD()).toBeNull();
  });

  test("Esc answers nothing", async () => {
    const s = await atCard();
    await reach(on());
    await press("Escape");
    expect(CARD()).not.toBeNull();
    expect(writes(s)).toEqual([]);
  });

  test.each([
    ["CS1.on", refuseD("configUnwritable")],
    ["CS1.no", inside()],
    ["CS1.on", disconnected()],
  ])(
    "%s fails: one line, and the next press asks again",
    async (key, error) => {
      const s = await atCard();
      await tap(keepAwakeTick());
      const press1 = () => tap(key === "CS1.on" ? on() : no());
      failNext(s, "dream.consent", error);
      await press1();
      shows(theCard(), w("CS1.failed"));
      expect(keepAwakeTick().checked).toBe(true);
      hides(document.body, w("CS1.isOn"));
      expect(consents1(s)).toHaveLength(1);
      await press1();
      expect(consents1(s)).toHaveLength(2);
      expect(CARD()).toBeNull();
    },
  );

  test("the answer was lost but had got through: the reconnect takes CARD away", async () => {
    const s = await atCard();
    const consent = hold(s, "dream.consent");
    await tap(on());
    await drop(s);
    await consent.fail(disconnected());
    shows(theCard(), w("CS1.failed"));
    s.d.settings = SET_ON;
    await reconnect(s);
    expect(CARD()).toBeNull();
    expect(consents1(s)).toHaveLength(1);
  });

  test("a double click sends one; an answer from another window takes it away", async () => {
    const s = await atCard();
    const consent = hold(s, "dream.consent");
    await twice(on());
    expect(consents1(s)).toHaveLength(1);
    await consent.release();
    closeApp();
    const other = await atCard();
    await w2x(other, (d) => (d.settings = SET_OFF));
    expect(consents1(other)).toEqual([]);
  });

  test.each([
    ["asked", SET_ASK, true],
    ["off", SET_OFF, false],
    ["another provider", SET_OTHER, false],
  ])("on DP, %s", async (_, settings, both) => {
    await openD({ world: { settings } });
    await openDP();
    expect(hasButton(w("CS1.on"), theCard())).toBe(true);
    expect(hasButton(w("CS1.no"), theCard())).toBe(both);
    expect(ticks(theCard())).toHaveLength(1);
    const first = must(main().querySelector("h2, h3"));
    expect(theCard().contains(first)).toBe(true);
  });

  test.each([
    [true, false, true],
    [true, true, false],
    [false, false, false],
  ])("a stored tick %s, taken away %s", async (stored, taken, want) => {
    const s = await openD({
      world: { settings: { ...SET_OFF, keepAwake: stored } },
    });
    await openDP();
    await settleCard();
    expect(keepAwakeTick().checked).toBe(stored);
    if (taken) {
      await tap(keepAwakeTick());
    }
    await tap(on());
    expect(consents1(s)).toEqual([YES(want)]);
  });

  test("CARD waits for the settings", async () => {
    let answer = (): void => undefined;
    await openD({
      open: "c1",
      ...ask(),
      before: (d, fr) => {
        const held = fr.hold("dream.settings");
        answer = () => {
          held.resolve(d.settings);
        };
      },
    });
    expect(CARD()).toBeNull();
    await let5(answer);
    expect(CARD()).not.toBeNull();
  });
});

describe("T-D10b-21 what the card says", () => {
  test("all of it, in view, before the tick and the buttons", async () => {
    await atCard();
    for (const words of consentWords()) {
      shows(theCard(), words);
    }
    const said = consentWords();
    inOrder(theCard(), sure(said[0]), sure(said[1]), w("CS1.keepAwake"));
    for (const b of buttons(theCard())) {
      expect(before(keepAwakeTick(), b)).toBe(true);
    }
    expect(theCard().querySelector("details, [aria-expanded]")).toBeNull();
  });

  test("the chats the user already has are named only when there are any", async () => {
    await atCard();
    shows(theCard(), w("CS2.oldChats"));
    closeApp();
    await openD({
      open: "c1",
      ...ask(),
      chats: [infoOf("c1")],
    });
    await settleCard();
    hides(theCard(), w("CS2.oldChats"));
  });

  test("another limit, and a limit of 0", async () => {
    await atCard(ask({ nightlyTokens: 400_000 }));
    shows(theCard(), w("CS2.limit.standard", "400,000", "$3.00"));
    hides(theCard(), "$1.13");
  });

  test("a limit of 0 makes no call and costs nothing", async () => {
    await atCard(ask({ nightlyTokens: 0 }));
    shows(theCard(), w("CS3.zero"));
    expect(text(theCard())).not.toContain("$");
  });

  test("a new provider leads, and a yes names both", async () => {
    const s = await openD({ world: { settings: SET_OTHER } });
    await openDP();
    await settleCard();
    const card = theCard();
    shows(
      card,
      rx("CS2.otherProvider", "other", GEMINI),
      rx(
        "CS2.sends.more",
        `(?:${GEMINI} and other|other and ${GEMINI}|${GEMINI}, other)`,
      ),
      rx("CS3.priceUnknown", "80,000"),
      rx("CS2.limit", "150,000"),
    );
    hides(card, w("CS2.lead"), "$");
    await tap(on());
    expect(consents1(s)).toEqual([YES(false, ["gemini", "other"])]);
  });

  test("another provider instead of the agreed one", async () => {
    const s = await openD({
      world: { settings: { ...SET_OTHER, providers: ["other"] } },
    });
    await openDP();
    await settleCard();
    shows(theCard(), rx("CS2.otherProvider.instead", "other", GEMINI));
    await tap(on());
    expect(consents1(s)).toEqual([YES(false, ["other"])]);
  });

  test("the provider changes while the card is open", async () => {
    const s = await atCard();
    s.d.settings = { ...SET_ASK, providers: ["third"] };
    const read = hold(s, "dream.settings");
    await dch(s);
    await tap(on());
    expect(consents1(s)).toEqual([YES(false)]);
    await read.release();
    shows(theCard(), w("CS2.changed"), "third");
    await settleCard();
    await tap(on());
    expect(consents1(s).at(-1)).toEqual(YES(false, ["third"]));
  });

  test("a hostile provider is shown escaped and sent as it came", async () => {
    const bad = "x\u202Ey <b>z</b>";
    const s = await atCard(ask({ providers: [bad] }));
    shows(theCard(), "x<U+202E>y <b>z</b>");
    expect(theCard().querySelector("b")).toBeNull();
    await tap(on());
    expect(consents1(s)).toEqual([YES(false, [bad])]);
  });
});

describe("T-D10b-22 no way round the card", () => {
  const FULL = {
    notes: [N3()],
    runs: [E3()],
    pending: new Map([
      [
        "p1",
        [
          {
            id: "w0000001",
            text: "A thing.",
            at: "2026-12-25T10:00:00Z",
            state: "waiting",
            shown: true,
          },
        ],
      ],
    ]),
  };
  // Everything on a view that can be pressed, the yes aside.
  const controls = (): HTMLElement[] =>
    Array.from(
      document.querySelectorAll<HTMLElement>(
        "button, input[type='checkbox'], input[type='radio'], a[href], [role='menuitem'], [role='option']",
      ),
    ).filter((b) => text(b) !== w("CS1.on") && b.closest("[inert]") === null);
  const key = (b: Element): string => `${b.tagName}:${nameOf(b)}`;
  const VIEWS: [string, (s: SD) => Promise<void>][] = [
    ["new chat", () => Promise.resolve()],
    ["c2", (s) => user(() => openChat(s, "c2"))],
    ["DP", () => openDP()],
    [
      "a night",
      async () => {
        await openDP();
        await tap(button(/25 Dec|Dec 25/, see(w("DP1.nights"))));
      },
    ],
    ["memory", () => openMemoryPage()],
    ["settings", () => openSettings()],
  ];
  const SETS: [string, DreamSettingsResult][] = [
    ["asked", SET_ASK],
    ["off", SET_OFF],
    ["other", SET_OTHER],
  ];
  const cases = SETS.flatMap(([a, x]) =>
    VIEWS.map(([b, go]) => [`${a}, ${b}`, x, go] as const),
  );

  test.each(cases)(
    "%s: every control pressed once",
    async (_, settings, go) => {
      const start = async () => {
        const s = await openD({
          open: "c1",
          world: { ...FULL, settings },
        });
        await go(s);
        await settleCard();
        return s;
      };
      const first = await start();
      const names = controls().map(key);
      expect(names.length).toBeGreaterThan(5);
      const all: SD[] = [first];
      for (const [i, name] of names.entries()) {
        closeApp();
        const s = await start();
        all.push(s);
        const b = controls()[i];
        if (b === undefined || key(b) !== name) {
          continue;
        }
        await tap(b);
        const offers = name.endsWith(w("CS3.on"));
        if (offers) {
          expect(CARD(), name).not.toBeNull();
          expect(heading(focused()) && theCard().contains(focused())).toBe(
            true,
          );
        }
      }
      for (const s of all) {
        expect(consents1(s).filter((p) => p.enabled !== false)).toEqual([]);
        for (const p of sent(s, "dream.setSettings")) {
          expect(p.enabled ?? false).toBe(false);
        }
      }
    },
    120_000,
  );

  test("commands, the box and the limit neither", async () => {
    const s = await openD({ world: { ...FULL, settings: SET_OFF } });
    await say("/dream now", true);
    await back();
    await say("/remember x", true);
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "One.");
    });
    await tap(button(w("RU3.save"), boxPart()));
    await openDP();
    for (const limit of ["0", "5000000"]) {
      const at = must(
        Array.from(
          see(w("CS3.title")).querySelectorAll<HTMLInputElement>("input"),
        ).find((i) => i.type !== "checkbox"),
      );
      await user(() => {
        at.focus();
      });
      await write(at, limit);
      await tap(button(w("RU3.save"), see(w("CS3.title"))));
    }
    expect(consents1(s)).toEqual([]);
    expect(sent(s, "dream.setSettings")).toHaveLength(2);
    for (const p of sent(s, "dream.setSettings")) {
      expect("enabled" in p).toBe(false);
    }
  });
});

describe("T-D10b-61 no yes by accident", () => {
  const WAYS: [string, (b: HTMLElement) => Promise<void>][] = [
    ["click", (b) => tap(b)],
    [
      "Enter",
      async (b) => {
        await press("Enter", {}, b);
      },
    ],
    [
      "Space",
      async (b) => {
        await press(" ", {}, b);
      },
    ],
  ];
  const PLACES: [string, () => Promise<void>][] = [
    ["new chat", () => Promise.resolve()],
    ["DP", () => openDP()],
  ];
  const all = WAYS.flatMap(([a, does]) =>
    PLACES.flatMap(([b, go]) =>
      (["CS1.on", "CS1.no"] as const).map(
        (k) => [`${a}, ${b}, ${k}`, does, go, k] as const,
      ),
    ),
  );
  test.each(all)("%s", async (_, does, go, k) => {
    const s = await openD({ open: "c1", ...ask() });
    await go();
    const it = () => button(w(k), theCard());
    await pass(400);
    await does(it());
    expect(consents1(s), "a").toEqual([]);
    await pass(3_600_000);
    s.d.settings = { ...SET_ASK, providers: ["third"] };
    await dch(s);
    await pass(400);
    await does(it());
    expect(consents1(s), "c").toEqual([]);
    await pass(200);
    await does(it());
    expect(consents1(s), "d").toHaveLength(1);
    if (k === "CS1.on") {
      expect(consents1(s)).toEqual([YES(false, ["third"])]);
    }
  });

  test("b: after 0.6 seconds one press sends one", async () => {
    const s = await openD({ open: "c1", ...ask() });
    await pass(600);
    await tap(on());
    expect(consents1(s)).toHaveLength(1);
  });

  test("e: CARD that comes back waits again", async () => {
    const s = await atCard();
    await openDP();
    await settleCard();
    await back();
    await pass(400);
    await tap(on());
    expect(consents1(s)).toEqual([]);
    closeApp();
    const later = await atCard({ ...ask(), setup: true });
    await user(() => click(button("Skip", sure(setupCard()))));
    await pass(400);
    await tap(on());
    expect(consents1(later)).toEqual([]);
  });

  test("drawn again with the same names, the time goes on", async () => {
    const s = await openD({ open: "c1", ...ask() });
    await pass(400);
    await say("x");
    await dch(s);
    await pass(200);
    await tap(on());
    expect(consents1(s)).toHaveLength(1);
  });

  test("held settings: DP has nothing to press but Back", async () => {
    let answer = (): void => undefined;
    await openD({
      ...ask(),
      before: (d, fr) => {
        const held = fr.hold("dream.settings");
        answer = () => {
          held.resolve(d.settings);
        };
      },
    });
    await openDP();
    expect(buttons(main()).map(text)).toEqual(["Back"]);
    await let5(answer);
    expect(CARD()).not.toBeNull();
  });
});

describe("T-D10b-54 a story: from the key to the first note", () => {
  test("one window, no reload", async () => {
    const s = await openD({
      open: "c1",
      setup: true,
      chats: [infoOf("c1")],
      world: { settings: { ...SET_ASK, ask: false }, runs: [], notes: [] },
      before: () => {
        clock("2026-12-25T12:30:00Z");
      },
      noKey: true,
    });
    expect(CARD()).toBeNull();
    s.fr.hasKey = true;
    await w2x(s, (d) => (d.settings = SET_ASK));
    expect(setupCard()).not.toBeNull();
    expect(CARD()).toBeNull();
    await user(() => click(button("Skip", sure(setupCard()))));
    expect(CARD()).not.toBeNull();
    expect(keepAwakeTick().checked).toBe(false);
    hides(theCard(), w("CS2.oldChats"));

    await say("Fix the loop", true);
    expect(writes(s)).toEqual(["chat.send"]);
    s.fr.on("chat.create", () => {
      s.fr.chats = [infoOf("c1", { lastSeq: 1 }), infoOf("c2")];
      return { chatId: "c2", projectId: "p1", mode: "ask" };
    });
    clock("2026-12-25T13:30:00Z");
    await let5(() => {
      s.fr.push([
        {
          kind: "notification",
          method: "chat.event",
          params: {
            chatId: "c1",
            seq: 1,
            event: {
              type: "userMessage",
              messageId: "u1",
              spans: [{ text: "Fix the loop", origin: "typed" }],
            },
          },
        },
      ]);
    });
    expect(CARD()).toBeNull();
    await tap(button(/^New chat/));
    expect(CARD()).not.toBeNull();
    shows(theCard(), w("CS2.oldChats"));
    await settleCard();
    await tap(keepAwakeTick());
    await tap(on());
    expect(consents1(s)).toEqual([YES(true)]);
    expect(CARD()).toBeNull();

    await openDP();
    expect(CARD()).toBeNull();
    shows(main(), w("DP5.what.1"), w("DP5.what.2"), w("DP5.what.3"));
    const foot = see(w("CS3.title"));
    shows(foot, w("CS1.isOn"));
    expect(tick(w("CS3.keepAwake"), foot).checked).toBe(true);
    expect(field(w("CS3.limit"), foot).value.replace(/\D/g, "")).toBe("150000");

    clock("2026-12-25T17:10:00Z");
    await w2x(s, (d) => {
      d.runs = [E3()];
      d.notes = [N3()];
      d.needs = [need("accept", [HOLD], { later: true })];
    });
    expect(hasButton(/25 Dec|Dec 25/, see(w("DP1.nights")))).toBe(true);
    await back();
    expect(NOTE()).toBeNull();
    expect(DREAMS()?.textContent).not.toMatch(/\d/);
    clock("2026-12-25T23:30:30Z");
    await w2x(s, (d) => {
      d.needs = N3().needsYou ?? [];
    });
    expect(NOTE()).not.toBeNull();
    expect(CARD()).toBeNull();
    expect(writes(s)).toEqual(["chat.send", "dream.consent"]);
    expect(onDP()).toBe(false);
    expect(chatPane()).toBeDefined();
    expect(off(button(w("NT2.close")))).toBe(false);
    expect(acts(w("CS1.on"))).toEqual([]);
  });
});
