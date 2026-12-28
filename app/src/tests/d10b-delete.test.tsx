// @vitest-environment jsdom
// The delete dialog of a chat (d10b-dream-screens-tests.md T-D10b-47 and 48).
import { describe, expect, test } from "vitest";
import type { ChatDeletePreviewResult } from "../generated/ChatDeletePreviewResult";
import type { ChatStays } from "../generated/ChatStays";
import { type WordId, count, w } from "./d10b-copy";
import {
  NEW,
  NO_PREVIEW,
  type OptsD,
  PTR,
  type SD,
  TESTS,
  WAIT,
  askDelete,
  button,
  buttons,
  cdel,
  dch,
  deletes,
  failNext,
  focusOn,
  focused,
  hasButton,
  hides,
  inOrder,
  inside,
  must,
  nameOf,
  off,
  openD,
  press,
  refuseD,
  sent,
  shows,
  tap,
  text,
  theDialog,
  tick,
  ticks,
  titleOf,
  useD10bEnv,
  why,
  works,
  writes,
  hold,
} from "./d10b-fixtures";
import { disconnected } from "./harness";
import { drop, reconnect, stat, OK, C2 } from "./m5-fixtures";
import { gone } from "./m5b-fixtures";

useD10bEnv();

const CONFIRM =
  "Delete this chat? Its messages are removed, and so is its private copy of your repo unless that holds work you haven't brought back.";
const TODAY = `Delete chat${CONFIRM}CancelDelete`;
const STAYS: ChatStays[] = [
  "notTicked",
  "history",
  "startRecords",
  "otherChats",
  "rejections",
  "tombstones",
  "taskRecords",
];
const FOLDED = STAYS.slice(2);
const mem = (id: string, stale = false) => ({
  id,
  scope: id === WAIT ? "user" : "p1",
  title: titleOf(id),
  stale,
});
const FULL: ChatDeletePreviewResult = {
  memories: [mem(NEW), mem(TESTS), mem(WAIT), mem(PTR, true)],
  items: [
    { id: "w0000001", text: "Use tabs." },
    { id: "w0000002", text: "Never force-push." },
  ],
  goes: { candidates: 2, benched: 1, lines: 12 },
  stays: STAYS,
  left: 0,
};
const many = (n: number) =>
  Array.from({ length: n }, (_, i) => ({
    ...mem(NEW),
    id: `many${String(i).padStart(4, "0")}`,
    title: `Memory ${String(i)}`,
  }));
const cancel = (): HTMLButtonElement => button("Cancel", theDialog());
const del = (): HTMLButtonElement =>
  must(buttons(theDialog()).find((b) => text(b) === "Delete"));
const asked = (s: SD) => sent(s, "chat.deletePreview");
const plain = (words: string): string => words.replace(/\s+/g, "");

async function opened(
  preview: Partial<ChatDeletePreviewResult> = FULL,
  o: OptsD = {},
): Promise<SD> {
  const s = await openD({
    ...o,
    world: {
      previews: new Map([["c2", { ...NO_PREVIEW, ...preview }]]),
      ...o.world,
    },
  });
  await askDelete("c2");
  return s;
}

describe("T-D10b-47 what the dialog says", () => {
  const PLAIN: [string, Partial<ChatDeletePreviewResult>][] = [
    ["a: nothing rests on it", { stays: STAYS }],
    [
      "e: only lines",
      { goes: { candidates: 0, benched: 0, lines: 40 }, stays: STAYS },
    ],
  ];
  test.each(PLAIN)("%s: today's dialog", async (_, preview) => {
    const s = await opened(preview);
    expect(asked(s)).toEqual([{ chatId: "c2" }]);
    const shown = plain(text(theDialog()));
    expect([plain(TODAY), plain(TODAY.slice("Delete chat".length))]).toContain(
      shown,
    );
    expect(ticks(theDialog())).toEqual([]);
    expect(focused()).toBe(cancel());
    await tap(del());
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [], items: [] }]);
  });

  test("b: one memory", async () => {
    await opened({ memories: [mem(NEW)], stays: ["notTicked"] });
    shows(theDialog(), w("DD1.lead"), w("DD1.memories"), titleOf(NEW));
    hides(theDialog(), w("DD1.items"));
    expect(ticks(theDialog())).toHaveLength(1);
  });

  test("c: both lists, what goes anyway, and what stays", async () => {
    const s = await opened();
    inOrder(
      theDialog(),
      CONFIRM,
      w("DD1.lead"),
      w("DD1.memories"),
      titleOf(NEW),
      titleOf(PTR),
      w("DD1.items"),
      "Use tabs.",
      count("DD1.goes.checked", 1),
      count("DD1.goes.collected", 2),
      w("DD1.stays.notTicked"),
      w("DD1.stays.history"),
      w("DD1.stays.title"),
      "Cancel",
      "Delete",
    );
    expect(ticks(theDialog())).toHaveLength(6);
    const stale = must(tick(titleOf(PTR), theDialog()).closest("li, label"));
    shows(stale, w("MP3.stale"));
    expect(focused()).toBe(cancel());
    const every = /^(select|tick|check|choose)?\s*(all|both)\b/i;
    expect(hasButton(every, theDialog())).toBe(false);
    expect(ticks(theDialog()).filter((t) => every.test(nameOf(t)))).toEqual([]);
    expect(writes(s)).toEqual([]);
  });

  test("d: no lists, but things that go", async () => {
    await opened({
      goes: { candidates: 3, benched: 2, lines: 0 },
      stays: ["history", "taskRecords"],
    });
    hides(theDialog(), w("DD1.lead"), w("DD1.memories"), w("DD1.items"));
    shows(
      theDialog(),
      w("DD1.goes.checked", 2),
      w("DD1.goes.collected", 3),
      w("DD1.stays.history"),
    );
    hides(theDialog(), w("DD1.stays.notTicked"));
  });

  test.each([
    ["f", 60, 0],
    ["g", 200, 30],
  ])("%s: %s boxes, %s not listed", async (_, n, left) => {
    await opened({ memories: many(n), left, stays: ["notTicked"] });
    expect(ticks(theDialog())).toHaveLength(n);
    expect(text(theDialog()).includes(w("DD1.notListed", 30))).toBe(left > 0);
    expect(focused()).toBe(cancel());
  });

  test("every box is empty, also after a tick, Cancel and a second opening", async () => {
    const s = await opened();
    const none = () => ticks(theDialog()).every((t) => !t.checked);
    expect(none()).toBe(true);
    await tap(tick(titleOf(NEW), theDialog()));
    expect(ticks(theDialog()).filter((t) => t.checked)).toHaveLength(1);
    await tap(cancel());
    expect(cdel()).toBeNull();
    await askDelete("c2");
    expect(none()).toBe(true);
    await press("Escape");
    expect(cdel()).toBeNull();
    expect(deletes(s)).toEqual([]);
  });

  test.each(STAYS)("what stays: %s, and no other", async (word) => {
    await opened({ memories: [mem(NEW)], stays: [word] });
    const id = (x: ChatStays): string => w(`DD1.stays.${x}` as WordId);
    const fold = FOLDED.includes(word);
    expect(hasButton(w("DD1.stays.title"), theDialog())).toBe(fold);
    if (fold) {
      hides(theDialog(), id(word));
      await tap(button(w("DD1.stays.title"), theDialog()));
    }
    shows(theDialog(), id(word));
    hides(theDialog(), ...STAYS.filter((x) => x !== word).map(id));
  });

  test("the fold opens with a click, Enter and Space", async () => {
    await opened();
    const fold = () => button(w("DD1.stays.title"), theDialog());
    const open1 = () => fold().getAttribute("aria-expanded");
    expect(open1()).toBe("false");
    await tap(fold());
    expect(open1()).toBe("true");
    await tap(fold());
    for (const key of ["Enter", " "]) {
      await focusOn(fold());
      await press(key, {}, fold());
      expect(open1(), key).toBe("true");
      await tap(fold());
    }
  });

  test("one memory and one item ticked: they go, and no other", async () => {
    const s = await opened();
    const one = tick(titleOf(NEW), theDialog());
    expect(nameOf(one)).toContain("alpha");
    await focusOn(one);
    await press(" ", {}, one);
    expect(one.checked).toBe(true);
    const two = tick("Use tabs.", theDialog());
    await tap(must(two.closest("label")));
    expect(two.checked).toBe(true);
    await tap(del());
    expect(deletes(s)).toEqual([
      { chatId: "c2", memories: [NEW], items: ["w0000001"] },
    ]);
    expect(cdel()).toBeNull();
  });

  test("nothing ticked: both lists are empty", async () => {
    const s = await opened();
    await tap(del());
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [], items: [] }]);
  });
});

describe("T-D10b-48 the dialog when reading fails or things move", () => {
  test("a: while it is read", async () => {
    const s = await openD({ world: { previews: new Map([["c2", FULL]]) } });
    const read = hold(s, "chat.deletePreview");
    await askDelete("c2");
    shows(theDialog(), w("RU3.loading"));
    await tap(del());
    expect(deletes(s)).toEqual([]);
    expect(off(del())).toBe(true);
    expect(off(cancel())).toBe(false);
    await read.release();
    expect(off(del())).toBe(false);
    expect(ticks(theDialog())).toHaveLength(6);
  });

  test("b: dream files can't be read", async () => {
    const s = await openD({ world: { fault: { why: "damaged" } } });
    await askDelete("c2");
    shows(theDialog(), w("DD1.listMissing"));
    await tap(del());
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [], items: [] }]);
  });

  test.each([
    ["no reason", inside()],
    ["busy", refuseD("busy")],
  ])("c: %s: said so, and it can be tried again", async (_, e) => {
    const s = await openD({ world: { previews: new Map([["c2", FULL]]) } });
    failNext(s, "chat.deletePreview", e);
    await askDelete("c2");
    shows(theDialog(), w("DD1.listFailed"));
    expect(off(del())).toBe(false);
    await tap(button(w("RU3.tryAgain"), theDialog()));
    expect(asked(s)).toHaveLength(2);
    expect(ticks(theDialog())).toHaveLength(6);
    expect(ticks(theDialog()).some((t) => t.checked)).toBe(false);
    hides(theDialog(), w("DD1.listFailed"));
  });

  test("c: deleted without the list", async () => {
    const s = await openD();
    failNext(s, "chat.deletePreview", inside());
    await askDelete("c2");
    await tap(del());
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [], items: [] }]);
  });

  test("d: the list comes after Cancel", async () => {
    const s = await openD({ world: { previews: new Map([["c2", FULL]]) } });
    const read = hold(s, "chat.deletePreview");
    await askDelete("c2");
    await tap(cancel());
    await read.release();
    expect(cdel()).toBeNull();
    expect(deletes(s)).toEqual([]);
  });

  test("e: a night ends meanwhile: the lists stay as drawn", async () => {
    const s = await opened({ memories: [mem(NEW)], stays: STAYS });
    await tap(tick(titleOf(NEW), theDialog()));
    const was = text(theDialog());
    s.d.previews.set("c2", FULL);
    await dch(s);
    await stat(s, OK(C2));
    expect(text(theDialog())).toBe(was);
    expect(tick(titleOf(NEW), theDialog()).checked).toBe(true);
    expect(asked(s)).toHaveLength(1);
  });

  test("f: a ticked memory went elsewhere", async () => {
    const s = await opened();
    await tap(tick(titleOf(NEW), theDialog()));
    gone(s.w, NEW);
    await dch(s);
    await tap(del());
    expect(deletes(s)).toEqual([{ chatId: "c2", memories: [NEW], items: [] }]);
    expect(cdel()).toBeNull();
    hides(document.body, w("RU3.failed"));
  });

  test("g: refused: the dialog stays with its ticks", async () => {
    const s = await opened();
    await tap(tick(titleOf(NEW), theDialog()));
    failNext(s, "chat.delete", inside());
    await tap(del());
    expect(tick(titleOf(NEW), theDialog()).checked).toBe(true);
    expect(deletes(s)).toHaveLength(1);
    await tap(del());
    expect(deletes(s)).toHaveLength(2);
    expect(cdel()).toBeNull();
  });

  test("h: a chat at work: today's rule", async () => {
    const s = await openD();
    await works(s, "c2");
    const at = document.querySelector('[data-chat="c2"] .chat-row');
    expect(at).not.toBeNull();
    await askDelete("c2");
    if (cdel() !== null) {
      failNext(s, "chat.delete", refuseD("chatBusy"));
      await tap(del());
      expect(cdel()).toBeNull();
      shows(
        document.body,
        "This chat is running. Stop it first, then delete it.",
      );
    }
    expect(document.querySelector('[data-chat="c2"]')).not.toBeNull();
  });

  test("i: the connection drops: off, and the ticks are kept", async () => {
    const s = await opened();
    await tap(tick(titleOf(NEW), theDialog()));
    await tap(tick("Use tabs.", theDialog()));
    await drop(s);
    expect(off(del())).toBe(true);
    expect(why(del())).not.toBe("");
    await tap(del());
    expect(deletes(s)).toEqual([]);
    await reconnect(s);
    expect(
      ticks(theDialog())
        .filter((t) => t.checked)
        .map(nameOf),
    ).toHaveLength(2);
    expect(off(del())).toBe(false);
    expect(deletes(s)).toEqual([]);
  });

  test("the answer is lost: not sent again by itself", async () => {
    const s = await opened();
    const answer = hold(s, "chat.delete");
    await tap(del());
    await drop(s);
    await answer.fail(disconnected());
    await reconnect(s);
    expect(deletes(s)).toHaveLength(1);
  });
});
