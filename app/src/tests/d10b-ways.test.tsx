// @vitest-environment jsdom
// The keyboard, and the way back between the pages (d10b-dream-screens-tests.md T-D10b-06 and 58).
import { describe, expect, test } from "vitest";
import { w } from "./d10b-copy";
import {
  CARD,
  DREAMS,
  HOLD,
  NEW,
  NOTE,
  type SD,
  SET_ASK,
  TESTS,
  WAIT,
  WLIST,
  Watcher,
  acceptButton,
  asks,
  back,
  box,
  boxPart,
  button,
  buttons,
  byKey,
  candidate,
  dch,
  deletes,
  dst,
  field,
  focusMayMove,
  focusOn,
  focused,
  h1,
  heading,
  infoOf,
  into,
  keepAwakeTick,
  learnings,
  main,
  maybeRow,
  morning,
  must,
  need,
  nightDay,
  onDP,
  onLRN,
  onMemory,
  onPage,
  openD,
  openDP,
  openHold,
  openLearning,
  openMem,
  openMemoryPage,
  openNight,
  openSettings,
  prefs,
  press,
  reach,
  rowOf,
  rx,
  say,
  see,
  send,
  sent,
  settleCard,
  shows,
  tabKey,
  tap,
  text,
  theCard,
  theDialog,
  theNote,
  tick,
  titleOf,
  useD10bEnv,
  waiting,
  works,
  write,
  wrong,
  NO_PREVIEW,
  CAND,
  askDelete,
  radios,
  scroller,
} from "./d10b-fixtures";
import { note, type } from "./harness";
import { C1, P1, dlg, maybe, MEMP } from "./m5-fixtures";

useD10bEnv();

const inChat = (id: string, s: SD): void => {
  expect(document.querySelector("section.memory")).toBeNull();
  expect(onDP()).toBe(false);
  expect(s.store.getSnapshot().openChatId).toBe(id);
};
const esc = (): Promise<boolean> => press("Escape");

describe("T-D10b-06 keyboard only", () => {
  test("Accept from the note", async () => {
    Watcher.tall = true;
    const s = await openD(morning());
    await byKey(button(w("NT3.see"), theNote()));
    expect(focused()).toBe(h1());
    await byKey(acceptButton());
    expect(sent(s, "dream.accept")).toEqual([{ id: HOLD, base: C1 }]);
  });

  test("This is wrong, with a choice for what hangs on it", async () => {
    const s = await openD(morning());
    s.b.preview = {
      orphans: [{ scope: P1, id: TESTS, title: titleOf(TESTS) }],
      keepUnder: "root",
    };
    await byKey(wrong(rowOf(titleOf(NEW), theNote())));
    await byKey(wrong());
    expect(focused()).toBe(button("Cancel", theDialog()));
    const [keep, del] = radios(theDialog());
    await reach(must(keep));
    const taken = await press("ArrowDown", {}, must(keep));
    if (!taken && !must(del).checked) {
      await focusOn(must(del));
      await press(" ", {}, must(del));
    }
    await byKey(button(w("NT5.press"), theDialog()));
    expect(sent(s, "dream.reject")).toEqual([
      { id: NEW, base: C1, orphans: { kind: "delete", count: 1 } },
    ]);
  });

  test("undo the night, and take back a rejection", async () => {
    const s = await openD(
      morning(
        {},
        {
          learn: new Map(
            [
              ...learnings(),
              candidate({ now: "rejected", state: "rejectedByUser" as never }),
            ].map((one) => [one.id, one]),
          ),
        },
      ),
    );
    await byKey(button(rx("NT4.undo", nightDay(3)), theNote()));
    await byKey(button(w("NT4.press"), theDialog()));
    expect(sent(s, "dream.undo")).toHaveLength(1);
    await byKey(must(DREAMS()));
    await byKey(button(new RegExp(nightDay(3)), see(w("DP1.nights"))));
    await byKey(
      must(
        rowOf(titleOf(CAND), see(w("DP2.learnings"))).querySelector("button"),
      ),
    );
    await byKey(button(w("DP3.takeBack"), main()));
    expect(sent(s, "dream.dropRejection")).toEqual([{ id: CAND }]);
  });

  test.each([true, false])("the card's answer: %s", async (yes) => {
    const s = await openD({ open: "c1", world: { settings: SET_ASK } });
    await settleCard();
    if (yes) {
      await byKey(keepAwakeTick(), " ");
      expect(keepAwakeTick().checked).toBe(true);
    }
    await byKey(button(yes ? w("CS1.on") : w("CS1.no"), theCard()));
    expect(sent(s, "dream.consent")).toHaveLength(1);
    expect(sent(s, "dream.consent")[0]).toMatchObject({
      enabled: yes,
      keepAwake: yes,
    });
    expect(CARD()).toBeNull();
  });

  test("the limit, keeping the PC awake, and off", async () => {
    const s = await openD();
    await byKey(must(DREAMS()));
    const foot = () => see(w("CS3.title"), main());
    const limit = field(w("CS3.limit"), foot());
    await reach(limit);
    await write(limit, "90000");
    await press("Enter", {}, limit);
    if (sent(s, "dream.setSettings").length === 0) {
      await byKey(button(w("RU3.save"), foot()));
    }
    const awake = () => tick(w("CS3.keepAwake"), foot());
    await byKey(awake(), " ");
    await byKey(awake(), " ");
    await byKey(button(w("CS3.off"), foot()));
    expect(sent(s, "dream.setSettings")).toEqual([
      { nightlyTokens: 90_000 },
      { keepAwake: true },
      { keepAwake: false },
      { enabled: false },
    ]);
  });

  test("a waiting item is added and removed", async () => {
    const s = await openD({
      world: { pending: new Map([["p1", [waiting(1)]]]) },
    });
    await reach(box());
    await say("/remember Use tabs.", true);
    expect(sent(s, "pending.add")).toHaveLength(1);
    await byKey(button(w("CP2.see")));
    await byKey(button(w("WL2.remove"), rowOf("Waiting item 1.", WLIST())));
    expect(sent(s, "pending.drop")).toEqual([{ itemId: "w0000001" }]);
  });

  test("the preferences are saved", async () => {
    const s = await openD();
    await openSettings();
    await reach(prefs());
    await into(prefs(), (el) => {
      type(el, "Short answers.");
    });
    await byKey(button(w("RU3.save"), boxPart()));
    expect(sent(s, "project.setPreferences")).toHaveLength(1);
  });

  test("a run is stopped, and two parts are opened", async () => {
    const s = await openD();
    await dst(s, { state: "running", step: "build" });
    await byKey(must(DREAMS()));
    await byKey(button(w("DP4.stop"), main()));
    expect(sent(s, "dream.stop")).toHaveLength(1);
    const helps = () => button(w("DP6.title"), main());
    await byKey(helps());
    expect(helps().getAttribute("aria-expanded")).toBe("true");
    await openMem(TESTS);
    const score = () => button(w("MP1.whyButton"), main());
    await byKey(score());
    expect(score().getAttribute("aria-expanded")).toBe("true");
  });

  test("dreams start fresh", async () => {
    const s = await openD();
    s.d.fault = { why: "damaged" };
    await byKey(must(DREAMS()));
    await byKey(button(w("RU3.fresh"), main()));
    await byKey(button(w("RU6.press"), theDialog()));
    expect(sent(s, "dream.startFresh")).toEqual([{ seen: "damaged" }]);
  });

  test("a chat is deleted with one memory ticked", async () => {
    const s = await openD({
      world: {
        previews: new Map([
          [
            "c2",
            {
              ...NO_PREVIEW,
              memories: [
                { id: NEW, scope: "p1", title: titleOf(NEW), stale: false },
              ],
            },
          ],
        ]),
      },
    });
    await askDelete("c2");
    await byKey(tick(titleOf(NEW), theDialog()), " ");
    const del = must(buttons(theDialog()).find((b) => text(b) === "Delete"));
    await byKey(del);
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [NEW], items: [] }]);
  });

  test("Esc goes one page back for one press, and stops no answer", async () => {
    const s = await openD(morning());
    await works(s);
    await openNight(3);
    await tap(
      must(
        rowOf(titleOf(NEW), see(w("DP2.learnings"))).querySelector("button"),
      ),
    );
    expect(onLRN(NEW)).toBe(true);
    await esc();
    expect(onPage(rx("DP2.title", nightDay(3)))).toBe(true);
    for (let i = 0; i < 20; i += 1) {
      await press("Escape", { repeat: true });
    }
    expect(onPage(rx("DP2.title", nightDay(3)))).toBe(true);
    await esc();
    expect(onDP()).toBe(true);
    await esc();
    inChat("c2", s);
    expect(sent(s, "chat.cancel")).toEqual([]);
  });

  test("Esc on the Memory page goes one page back too", async () => {
    const s = await openD();
    await openMem(TESTS);
    await esc();
    expect(onMemory(titleOf(TESTS))).toBe(false);
    expect(maybe()).not.toBeNull();
    await esc();
    inChat("c2", s);
  });

  test("in a field Esc keeps the text, in a dialog it closes the dialog only", async () => {
    await openD(morning());
    await openDP();
    const limit = field(w("CS3.limit"), see(w("CS3.title"), main()));
    await focusOn(limit);
    await write(limit, "12");
    await press("Escape", {}, limit);
    expect(onDP()).toBe(true);
    expect(limit.value).toBe("12");
    await openLearning(NEW);
    await tap(wrong());
    await esc();
    expect(dlg()).toBeNull();
    expect(onLRN(NEW)).toBe(true);
    expect(focused()).toBe(wrong());
  });

  test("the row is gone: the focus goes to the next one, else to the heading", async () => {
    const s = await openD(morning());
    await openLearning(WAIT);
    s.d.learn.delete(WAIT);
    await back();
    await dch(s);
    expect(maybeRow(titleOf(WAIT), see(w("DP2.learnings"), main()))).toBeNull();
    const at = focused();
    expect(
      at === h1() ||
        heading(at) ||
        text(at?.closest("li, tr") ?? null).includes(titleOf(HOLD)),
    ).toBe(true);
  });

  test("a permission card waits: y, a and n answer nothing here", async () => {
    focusMayMove();
    const s = await openD();
    await asks(s);
    await openDP();
    for (const key of ["y", "a", "n"]) {
      await press(key);
    }
    expect(sent(s, "permission.answer")).toEqual([]);
  });

  test("Tab leaves a dialog on neither side", async () => {
    await openD(morning());
    await tap(button(rx("NT4.undo", nightDay(3)), theNote()));
    for (const backwards of [false, true]) {
      for (let i = 0; i < 6; i += 1) {
        await tabKey(backwards);
        expect(theDialog().contains(focused())).toBe(true);
      }
    }
  });
});

describe("T-D10b-58 the way back between the pages", () => {
  test.each([
    ["Back", back],
    ["Esc", esc],
  ])("from a waiting item to the chat with %s", async (_, leave) => {
    const s = await openD(
      morning(
        { needsYou: [need("rootFull", [WAIT], { scopes: ["p1"] })] },
        {
          pending: new Map([
            ["p1", [waiting(1, { state: "needsYou", learning: HOLD })]],
          ]),
        },
      ),
    );
    await openDP();
    const needs = () => see(w("DP1.needs"), main());
    const helps = () => button(w("DP6.title"), main());
    await tap(helps());
    scroller().scrollTop = 30;
    await tap(button(w("NT2.openMemory"), needs()));
    await tap(button(w("NT3.see"), WLIST()));
    expect(onLRN(HOLD)).toBe(true);
    await leave();
    expect(maybe()).not.toBeNull();
    expect(WLIST().contains(focused())).toBe(true);
    await leave();
    expect(onDP()).toBe(true);
    expect(scroller().scrollTop).toBe(30);
    expect(helps().getAttribute("aria-expanded")).toBe("true");
    expect(needs().contains(focused())).toBe(true);
    await leave();
    inChat("c2", s);
  });

  test("DP, a night, a learning: one Back for each", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await back();
    expect(onPage(rx("DP2.title", nightDay(3)))).toBe(true);
    shows(focused(), titleOf(NEW));
    await back();
    expect(onDP()).toBe(true);
    await back();
    inChat("c2", s);
  });

  test("DP, Compare, a memory's page", async () => {
    const s = await openD(
      morning({ needsYou: [need("conflict", [NEW, TESTS])] }),
    );
    await openDP();
    await tap(button(w("NT2.compare"), main()));
    const compare = text(h1());
    await tap(button(new RegExp(titleOf(NEW)), main()));
    expect(onMemory(titleOf(NEW))).toBe(true);
    await back();
    expect(text(h1())).toBe(compare);
    await back();
    expect(onDP()).toBe(true);
    await back();
    inChat("c2", s);
  });

  test("the note and one learning", async () => {
    const s = await openHold();
    await back();
    inChat("c2", s);
    expect(NOTE()).not.toBeNull();
    expect(theNote().contains(focused())).toBe(true);
  });

  test("the sidebar starts a new way", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await openDP();
    await back();
    inChat("c2", s);
    await openLearning(NEW);
    await tap(MEMP("alpha"));
    await back();
    inChat("c2", s);
  });

  test("a link to a chat leaves the pages", async () => {
    const s = await openD(morning());
    await openLearning(NEW);
    await tap(must(buttons(see(w("DP3.sources"), main()))[0]));
    inChat("c1", s);
  });

  test("the chat is deleted elsewhere: the last Back ends where the app has a place", async () => {
    focusMayMove();
    const s = await openD({ chats: [infoOf("c1"), infoOf("c2")] });
    await openDP();
    await send(s, note("chat.deleted", { chatId: "c2" }));
    expect(onDP()).toBe(true);
    await back();
    expect(onDP()).toBe(false);
    expect(s.store.getSnapshot().openChatId).not.toBe("c2");
  });

  test("a memory rejected on its own page isn't opened by Back", async () => {
    const s = await openD();
    await openMem(TESTS);
    await tap(wrong());
    await tap(button(w("NT5.press"), theDialog()));
    expect(onMemory(titleOf(TESTS))).toBe(false);
    for (let i = 0; i < 3 && maybe() !== null; i += 1) {
      await back();
      expect(onMemory(titleOf(TESTS))).toBe(false);
    }
    inChat("c2", s);
  });

  test("a limit that was half typed isn't kept", async () => {
    await openD();
    await openDP();
    const limit = () => field(w("CS3.limit"), see(w("CS3.title"), main()));
    await write(limit(), "12");
    await openMemoryPage();
    await openDP();
    expect(limit().value.replace(/\D/g, "")).toBe("150000");
  });
});
