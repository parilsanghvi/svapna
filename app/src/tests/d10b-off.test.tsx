// @vitest-environment jsdom
// The app before dreams are switched on (d10b-dream-screens-tests.md T-D10b-57).
import { describe, expect, test } from "vitest";
import { type WordId, w } from "./d10b-copy";
import {
  CARD,
  DREAMS,
  HOLD,
  N3,
  NOTE,
  OWN,
  type OptsD,
  SET_ASK,
  TESTS,
  WLIST,
  askDelete,
  box,
  boxPart,
  button,
  buttons,
  clock,
  dch,
  dst,
  front,
  hasButton,
  hides,
  nameOf,
  need,
  openD,
  openMem,
  openMemoryPage,
  openSettings,
  press,
  rowOf,
  rowsIn,
  say,
  sent,
  shows,
  tap,
  text,
  ticks,
  theDialog,
  useD10bEnv,
  waiting,
  works,
  writes,
  quoted,
  rx,
} from "./d10b-fixtures";
import { ASSERT, POLITE, forget } from "./m5-fixtures";

useD10bEnv();

const offWorld = (): OptsD => ({
  dreams: false,
  world: {
    settings: SET_ASK,
    notes: [N3()],
    needs: [
      need("accept", [HOLD]),
      need("notWorking", [TESTS]),
      need("belowLine", [OWN]),
    ],
  },
});
const silent = (): void => {
  expect(DREAMS()).toBeNull();
  expect(CARD()).toBeNull();
  expect(NOTE()).toBeNull();
  expect(text(document.body)).not.toMatch(/dream/i);
  for (const el of document.querySelectorAll("[aria-label], [title]")) {
    expect(nameOf(el)).not.toMatch(/dream/i);
  }
  expect([...POLITE(), ...ASSERT()].join(" ")).not.toMatch(/dream/i);
};
const options = (): string[] =>
  Array.from(document.querySelectorAll('[role="option"]')).map(text);

describe("T-D10b-57 before the switch-on", () => {
  test.each([
    ["a chat", "c2"],
    ["the new-chat view", "c1"],
    ["the start screen", null],
  ])("%s: no card, no note, no entry, nothing announced", async (_, open) => {
    const s = await openD({ ...offWorld(), open });
    silent();
    await front(false);
    clock("2026-12-27T00:00:00Z");
    await front();
    silent();
    await dch(s);
    await dst(s, { state: "running", step: "read" });
    await dst(s, {});
    silent();
    expect(writes(s)).toEqual([]);
  });

  test("the command list doesn't know /dream now", async () => {
    await openD(offWorld());
    await say("/");
    shows(document.querySelector('[role="option"]'), w("CP1.remember"));
    expect(options().join(" ")).not.toMatch(/dream/i);
    await say("/dr");
    expect(options()).toEqual([]);
  });

  test("/dream now is text like any other", async () => {
    const s = await openD(offWorld());
    await say("/dream now", true);
    const chat = [...sent(s, "chat.send"), ...sent(s, "chat.queue")];
    expect(chat).toHaveLength(1);
    expect(JSON.stringify(chat[0])).toContain("/dream now");
    expect(sent(s, "dream.now")).toEqual([]);
  });

  test("and is queued like any other while an answer runs", async () => {
    const s = await openD(offWorld());
    await works(s);
    await say("/dream now", true);
    expect(sent(s, "dream.now")).toEqual([]);
    expect(writes(s)).toHaveLength(1);
    expect(box().value).toBe("");
  });

  test("/remember notes, and leads to the list", async () => {
    const s = await openD(offWorld());
    forget();
    await say("/remember Use tabs.", true);
    expect(sent(s, "pending.add")).toHaveLength(1);
    shows(document.body, rx("CP2.noted", quoted("Use tabs.")));
    hides(document.body, w("CP2.dreamsOff"));
    expect(hasButton(w("CP2.see"))).toBe(true);
    silent();
    await tap(button(w("CP2.see")));
    expect(document.querySelector("section.memory")).not.toBeNull();
    silent();
  });

  test("a waiting item, and one that nothing looked at", async () => {
    const s = await openD({
      ...offWorld(),
      world: {
        ...offWorld().world,
        pending: new Map([
          [
            "p1",
            [
              waiting(1),
              waiting(2, { shown: false, hiddenWhy: "notLookedAt" }),
            ],
          ],
        ]),
      },
    });
    await openMemoryPage();
    const rows = rowsIn(WLIST());
    expect(rows).toHaveLength(2);
    for (const r of rows) {
      shows(r, w("WL2.other"));
    }
    shows(rows[1] ?? null, w("WL2.hidden.notLookedAt.off"));
    hides(
      WLIST(),
      ...(
        ["WL2.waiting", "WL2.waitingOff", "WL2.hidden.notLookedAt"] as WordId[]
      ).map((id) => w(id)),
    );
    silent();
    await tap(button(w("WL2.remove"), rowOf("Waiting item 1.", WLIST())));
    expect(sent(s, "pending.drop")).toHaveLength(1);
    expect(rowsIn(WLIST())).toHaveLength(1);
  });

  test("the box says nothing of it", async () => {
    await openD(offWorld());
    await openSettings();
    shows(boxPart(), w("PB1.title"));
    hides(document.body, w("CP2.dreamsOff"));
    silent();
  });

  test("no key and no button opens a page of dreams", async () => {
    const s = await openD(offWorld());
    for (const key of ["Escape", "d", "D"]) {
      await press(key, {}, document.body);
      silent();
    }
    expect(buttons().filter((b) => /dream/i.test(nameOf(b)))).toEqual([]);
    for (const m of ["dream.notes", "dream.runs", "dream.report"] as const) {
      expect(sent(s, m), m).toEqual([]);
    }
  });

  test("the delete dialog and the score follow the daemon", async () => {
    const s = await openD(offWorld());
    await askDelete("c2");
    expect(ticks(theDialog())).toEqual([]);
    expect(sent(s, "chat.deletePreview")).toHaveLength(1);
    await press("Escape");
    await openMem(TESTS);
    shows(document.body, w("MP1.score", 40));
    expect(hasButton(w("NT5.button"))).toBe(true);
  });
});
