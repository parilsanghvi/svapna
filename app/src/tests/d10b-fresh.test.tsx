// @vitest-environment jsdom
// "Start dreams fresh" (d10b-dream-screens-tests.md T-D10b-55).
import { describe, expect, test } from "vitest";
import { w } from "./d10b-copy";
import {
  CARD,
  NEW,
  type SD,
  button,
  buttons,
  dch,
  failNext,
  field,
  focused,
  h1,
  hasButton,
  hides,
  inOrder,
  inside,
  main,
  openD,
  openDP,
  openMemoryPage,
  openSettings,
  part,
  prefs,
  press,
  refuseD,
  rowsIn,
  see,
  sent,
  shows,
  tap,
  text,
  theDialog,
  titleOf,
  twice,
  useD10bEnv,
  writes,
  off,
  must,
  hold,
} from "./d10b-fixtures";
import { disconnected, spans } from "./harness";
import {
  POLITE,
  dlg,
  drop,
  forget,
  reconnect,
  refuse,
  rowTitles,
} from "./m5-fixtures";

useD10bEnv();

const fresh = (): HTMLButtonElement => button(w("RU3.fresh"), main());
const doIt = (): HTMLButtonElement => button(w("RU6.press"), theDialog());
const starts = (s: SD) => sent(s, "dream.startFresh");
const nothing = async (does: () => void): Promise<void> => {
  does();
  await Promise.resolve();
};

async function broken(why = "damaged"): Promise<SD> {
  const s = await openD({
    world: {
      boxes: new Map([["p1", spans(["Short answers.", "typed"])]]),
    },
  });
  s.d.fault = why === "guardFailed" ? { why, path: "C:\\x" } : { why };
  await openDP();
  return s;
}

describe("T-D10b-55 Start dreams fresh", () => {
  test("only where dream files are damaged or too new", async () => {
    await broken("guardFailed");
    expect(hasButton(w("RU3.fresh"), main())).toBe(false);
  });

  test("not while they can be read", async () => {
    await openD();
    await openDP();
    expect(hasButton(w("RU3.fresh"))).toBe(false);
  });

  test("what goes, what stays, and the safe button first", async () => {
    const s = await broken();
    await tap(fresh());
    inOrder(
      theDialog(),
      w("RU6.title"),
      w("RU6.goes"),
      w("RU6.stays"),
      w("RU6.files"),
      w("RU6.tonight"),
    );
    const safe = must(buttons(theDialog())[0]);
    expect(text(safe)).toBe("Cancel");
    for (const leave of [
      () => tap(must(buttons(theDialog())[0])),
      () => press("Escape"),
      () => press("Enter"),
    ]) {
      if (dlg() === null) {
        await tap(fresh());
      }
      expect(focused()).toBe(buttons(theDialog())[0]);
      await leave();
      expect(dlg()).toBeNull();
      expect(focused()).toBe(fresh());
    }
    expect(writes(s)).toEqual([]);
  });

  test.each(["damaged", "newerFormat"])(
    "%s: one request with the reason that was shown",
    async (seen) => {
      const s = await broken(seen);
      await tap(fresh());
      const answer = hold(s, "dream.startFresh");
      await twice(doIt());
      expect(starts(s)).toEqual([{ seen }]);
      for (const b of buttons(theDialog())) {
        expect(off(b)).toBe(true);
      }
      forget();
      await answer.release();
      expect(dlg()).toBeNull();
      expect(POLITE()).toContain(w("RU6.done"));
      expect(focused()).toBe(h1());
      expect(writes(s)).toEqual(["dream.startFresh"]);
    },
  );

  test("the page after it", async () => {
    const s = await broken();
    await tap(fresh());
    await tap(doIt());
    expect(part(w("DP1.needs"), main())).toBeNull();
    expect(part(w("DP1.nights"), main())).toBeNull();
    shows(main(), w("DP5.what.1"));
    expect(CARD()).toBeNull();
    const foot = see(w("CS3.title"), main());
    shows(foot, w("CS1.isOn"));
    expect(field(w("CS3.limit"), foot).value).toBe("150,000");
    s.fr.on("dream.now", () => ({ started: false, why: "capUsed" }));
    await tap(button(w("DP5.now"), main()));
    shows(main(), w("RU3.capUsed"));
    await tap(button(w("DP6.title"), main()));
    shows(main(), w("DP6.none"));
    await openMemoryPage();
    expect(rowTitles().length).toBeGreaterThan(1);
    await openSettings();
    expect(prefs().value).toBe("Short answers.");
    expect(titleOf(NEW)).toBe("Use pnpm");
  });

  test("not allowed any more: the page says what is true, and nothing is sent again", async () => {
    const s = await broken();
    await tap(fresh());
    s.d.fault = null;
    failNext(s, "dream.startFresh", refuseD("notAllowed"));
    await tap(doIt());
    expect(dlg()).toBeNull();
    expect(starts(s)).toHaveLength(1);
    expect(hasButton(w("RU3.fresh"), main())).toBe(false);
    expect(rowsIn(see(w("DP1.nights"), main()))).toHaveLength(3);
  });

  test("not allowed, since it is another reason by now", async () => {
    const s = await broken();
    await tap(fresh());
    s.d.fault = { why: "newerFormat" };
    failNext(s, "dream.startFresh", refuseD("notAllowed"));
    await tap(doIt());
    expect(dlg()).toBeNull();
    await tap(fresh());
    await tap(doIt());
    expect(starts(s)).toEqual([{ seen: "damaged" }, { seen: "newerFormat" }]);
  });

  test.each([
    ["busy", refuseD("busy"), w("RU3.busy")],
    ["held", refuse("held"), w("RU3.failed")],
    ["notReady", refuse("notReady"), w("RU3.failed")],
    ["no reason", inside(), w("RU3.failed")],
  ])("%s: the line in the dialog, which stays", async (_, e, words) => {
    const s = await broken();
    await tap(fresh());
    failNext(s, "dream.startFresh", e);
    await tap(doIt());
    shows(theDialog(), words);
    await tap(doIt());
    expect(starts(s)).toHaveLength(2);
    expect(dlg()).toBeNull();
  });

  test("the connection goes after the press: not sent again", async () => {
    const s = await broken();
    await tap(fresh());
    const answer = hold(s, "dream.startFresh");
    await tap(doIt());
    await drop(s);
    await answer.fail(disconnected());
    s.d.fault = null;
    await reconnect(s);
    expect(starts(s)).toHaveLength(1);
    hides(main(), w("RU3.dreamStateUnavailable"));
  });

  test("a push while it is open changes nothing in it", async () => {
    const s = await broken();
    await tap(fresh());
    const was = text(theDialog());
    await nothing(() => {
      s.d.fault = { why: "newerFormat" };
    });
    await dch(s);
    expect(text(theDialog())).toBe(was);
    await tap(doIt());
    expect(starts(s)).toEqual([{ seen: "damaged" }]);
  });
});
