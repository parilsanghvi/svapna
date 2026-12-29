// @vitest-environment jsdom
// The waiting list on a project's Memory page (d10b-dream-screens-tests.md T-D10b-14 to 16).
import { describe, expect, test } from "vitest";
import { count, w } from "./d10b-copy";
import {
  HOLD,
  NEW,
  SET_ASK,
  SET_OFF,
  type SD,
  WAIT,
  type Waiting,
  WLIST,
  acts,
  back,
  before,
  button,
  buttons,
  failNext,
  focused,
  h1,
  hasButton,
  heading,
  heads,
  hides,
  main,
  maybeRow,
  must,
  nameOf,
  openD,
  openMemoryPage,
  pch,
  refuseD,
  refuseP,
  rowOf,
  rowsIn,
  sent,
  shows,
  tap,
  text,
  titleOf,
  useD10bEnv,
  waiting,
  writes,
  hold,
  IDX,
  openMem,
} from "./d10b-fixtures";
import {
  ASSERT,
  HELD,
  HELD0,
  POLITE,
  UNAV,
  forget,
  maybe,
  openUser,
  row,
} from "./m5-fixtures";

useD10bEnv();

const three = (): Waiting[] => [waiting(1), waiting(2), waiting(3)];
const listed = (items: Waiting[]) => ({
  world: { pending: new Map([["p1", items]]) },
});
const itemTexts = (): string[] => rowsIn(WLIST()).map(text);
const asked = (s: SD) => sent(s, "pending.list");

describe("T-D10b-14 where it is, and when", () => {
  test("open, with its count, above the tree", async () => {
    const s = await openD(listed(three()));
    await openMemoryPage();
    const list = WLIST();
    shows(list, w("WL1.title"), "3");
    expect(rowsIn(list)).toHaveLength(3);
    expect(before(list, row(titleOf(IDX)))).toBe(true);
    expect(before(h1(), list)).toBe(true);
    expect(asked(s)).toEqual([{ projectId: "p1" }]);
  });

  test("with nothing noted it is a heading and says so, with nothing to press", async () => {
    await openD();
    await openMemoryPage();
    shows(WLIST(), w("WL1.empty"));
    expect(rowsIn(WLIST())).toEqual([]);
    expect(buttons(WLIST())).toEqual([]);
  });

  test("only on a project's own page, and only its items", async () => {
    const s = await openD({
      world: {
        pending: new Map([
          ["p1", three()],
          ["p2", [waiting(7, { text: "Only beta." })]],
        ]),
      },
    });
    await openMemoryPage("beta");
    shows(WLIST(), "Only beta.");
    hides(WLIST(), "Waiting item 1.");
    await openUser();
    hides(maybe(), w("WL1.title"));
    await openMemoryPage();
    await openMem(NEW);
    hides(maybe(), w("WL1.title"));
    expect(new Set(asked(s).map((p) => p.projectId))).toEqual(
      new Set(["p1", "p2"]),
    );
  });

  test("the tree doesn't wait for it", async () => {
    const s = await openD(listed(three()));
    const list = hold(s, "pending.list");
    await openMemoryPage();
    expect(row(titleOf(IDX))).toBeDefined();
    shows(WLIST(), w("RU3.loading"));
    await list.release();
    expect(rowsIn(WLIST())).toHaveLength(3);
  });

  test("fifty items are all there", async () => {
    const many = Array.from({ length: 50 }, (_, i) => waiting(i + 1));
    await openD(listed(many));
    await openMemoryPage();
    expect(rowsIn(WLIST())).toHaveLength(50);
  });

  test.each([
    ["held", HELD],
    ["held without a tree", HELD0],
    ["unavailable", UNAV("ioFailed")],
  ])("memory %s: the list shows and Remove works", async (_, memory) => {
    const s = await openD({ ...listed(three()), memory });
    await openMemoryPage();
    expect(rowsIn(WLIST())).toHaveLength(3);
    await tap(button(w("WL2.remove"), rowOf("Waiting item 1.", WLIST())));
    expect(sent(s, "pending.drop")).toEqual([{ itemId: "w0000001" }]);
    expect(rowsIn(WLIST())).toHaveLength(2);
  });

  test("dream files can't be read: a line there, and the tree as always", async () => {
    await openD({
      ...listed(three()),
      before: (d) => (d.fault = { why: "damaged" }),
    });
    await openMemoryPage();
    shows(WLIST(), w("RU3.dreamStateUnavailable"));
    expect(row(titleOf(IDX))).toBeDefined();
  });

  test("a failed read has Try again, and repeats that read only", async () => {
    const s = await openD(listed(three()));
    failNext(s, "pending.list", refuseP("someNewReason"));
    await openMemoryPage();
    shows(WLIST(), w("RU3.failed"));
    const graphs = sent(s, "memory.graph").length;
    await tap(button(w("RU3.tryAgain"), WLIST()));
    expect(asked(s)).toHaveLength(2);
    expect(sent(s, "memory.graph")).toHaveLength(graphs);
    expect(rowsIn(WLIST())).toHaveLength(3);
  });
});

describe("T-D10b-15 each state, its mark and its one action", () => {
  const HIDDEN = [
    w("WL2.hidden.notLookedAt"),
    w("WL2.hidden.noRoom"),
    w("WL2.hidden.needsYou"),
  ];
  const ROWS: [string, Partial<Waiting>, string, string | null, string][] = [
    ["waiting", {}, w("WL2.waiting"), null, w("WL2.remove")],
    [
      "eight days old",
      { shown: false, hiddenWhy: "notLookedAt", at: "2026-12-18T02:30:00Z" },
      w("WL2.waiting"),
      w("WL2.hidden.notLookedAt"),
      w("WL2.remove"),
    ],
    [
      "no room",
      { shown: false, hiddenWhy: "noRoom" },
      w("WL2.waiting"),
      w("WL2.hidden.noRoom"),
      w("WL2.remove"),
    ],
    [
      "looked at",
      { state: "lookedAt" },
      w("WL2.lookedAt"),
      null,
      w("WL2.remove"),
    ],
    [
      "being checked",
      { state: "beingChecked", learning: WAIT },
      w("WL2.beingChecked"),
      null,
      w("NT5.button"),
    ],
    [
      "needs you",
      {
        state: "needsYou",
        shown: false,
        hiddenWhy: "needsYou",
        learning: HOLD,
      },
      w("WL2.needsYou"),
      w("WL2.hidden.needsYou"),
      w("NT3.see"),
    ],
    [
      "unknown",
      { state: "somethingNew" },
      w("WL2.other"),
      null,
      w("WL2.remove"),
    ],
  ];
  test.each(ROWS)("%s", async (_, patch, words, markOf, action) => {
    await openD(listed([waiting(1, patch)]));
    await openMemoryPage();
    const one = must(rowsIn(WLIST())[0]);
    expect(text(one).startsWith("Waiting item 1.")).toBe(true);
    shows(one, words);
    for (const mark of HIDDEN) {
      if (mark === markOf) {
        shows(one, mark);
      } else {
        hides(one, mark);
      }
    }
    expect(buttons(one)).toHaveLength(1);
    expect(acts(action, one)).toHaveLength(1);
    expect(nameOf(must(buttons(one)[0]))).toContain("Waiting item 1.");
  });

  test.each([
    ["off", SET_OFF],
    ["unanswered", SET_ASK],
  ])("dreams %s", async (_, settings) => {
    await openD({
      world: { settings, pending: new Map([["p1", [waiting(1)]]]) },
    });
    await openMemoryPage();
    shows(WLIST(), w("WL2.waitingOff"));
    hides(WLIST(), w("WL2.waiting"));
  });

  test("This is wrong and See it open the learning's page and send nothing", async () => {
    const s = await openD(
      listed([
        waiting(1, { state: "beingChecked", learning: WAIT }),
        waiting(2, {
          state: "needsYou",
          shown: false,
          hiddenWhy: "needsYou",
          learning: HOLD,
        }),
      ]),
    );
    await openMemoryPage();
    await tap(button(w("NT5.button"), rowOf("Waiting item 1.", WLIST())));
    expect(document.querySelector("dialog[open]")).toBeNull();
    shows(main(), titleOf(WAIT));
    await back();
    await tap(button(w("NT3.see"), rowOf("Waiting item 2.", WLIST())));
    shows(main(), titleOf(HOLD));
    expect(hasButton(w("NT3.accept"), main())).toBe(true);
    expect(writes(s)).toEqual([]);
  });
});

describe("T-D10b-16 Remove, and changes from elsewhere", () => {
  const remove = (n: number) =>
    button(w("WL2.remove"), rowOf(`Waiting item ${String(n)}.`, WLIST()));

  test("the second of three, then the rest", async () => {
    const s = await openD(listed(three()));
    await openMemoryPage();
    forget();
    const answer = hold(s, "pending.drop");
    await tap(remove(2));
    expect(sent(s, "pending.drop")).toEqual([{ itemId: "w0000002" }]);
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(rowsIn(WLIST())).toHaveLength(3);
    await answer.release();
    expect(itemTexts()).toHaveLength(2);
    expect(focused()).toBe(remove(3));
    expect(POLITE().filter((t) => t === w("WL2.removed"))).toHaveLength(1);
    await tap(remove(3));
    expect(focused()).toBe(remove(1));
    await tap(remove(1));
    shows(WLIST(), w("WL1.empty"));
    const at = must(focused());
    expect(text(at)).toContain(w("WL1.title"));
    expect(heading(at) || heads(WLIST()).some((h) => h.contains(at))).toBe(
      true,
    );
  });

  test("busy: the row stays, and the next press asks again", async () => {
    const s = await openD(listed(three()));
    await openMemoryPage();
    forget();
    failNext(s, "pending.drop", refuseD("dreamStateBusy"));
    await tap(remove(2));
    shows(rowOf("Waiting item 2.", WLIST()), w("RU3.busy"));
    expect(ASSERT().join(" ")).toContain(w("RU3.busy"));
    await tap(remove(2));
    expect(sent(s, "pending.drop")).toHaveLength(2);
    expect(maybeRow("Waiting item 2.", WLIST())).toBeNull();
  });

  test("another window removes one", async () => {
    const s = await openD(listed(three()));
    await openMemoryPage();
    const reads = asked(s).length;
    s.d.pending.set("p1", [waiting(1), waiting(3)]);
    await pch(s);
    expect(asked(s)).toHaveLength(reads + 1);
    expect(maybeRow("Waiting item 2.", WLIST())).toBeNull();
    await pch(s, "p2");
    expect(asked(s)).toHaveLength(reads + 1);
  });

  test("the press does what the button said", async () => {
    const s = await openD(listed([waiting(1, { state: "lookedAt" })]));
    await openMemoryPage();
    const old = remove(1);
    const now = waiting(1, { state: "beingChecked", learning: WAIT });
    s.d.pending.set("p1", [now]);
    s.fr.on("pending.drop", () => {
      s.fr.push([
        {
          kind: "notification",
          method: "pending.changed",
          params: { projectId: "p1" },
        },
      ]);
      return {};
    });
    await tap(old);
    expect(sent(s, "pending.drop")).toEqual([{ itemId: "w0000001" }]);
    shows(rowOf("Waiting item 1.", WLIST()), w("WL2.beingChecked"));
    expect(hasButton(w("NT5.button"), WLIST())).toBe(true);
  });
});

test("T-D10b-02 a count in the list's heading", async () => {
  await openD(listed([waiting(1)]));
  await openMemoryPage();
  expect(text(WLIST())).toContain(count("WL1.title", 1));
  shows(WLIST(), "1");
});
