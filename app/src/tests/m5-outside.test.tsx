// @vitest-environment jsdom
// The card for a change made outside svapna (m5-memory-view-tests.md T-M5-51 to 68, 169 to 173, 191, 192, 194).
import { cleanup, fireEvent } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { MemoryOutsideFileResult } from "../generated/MemoryOutsideFileResult";
import type { MemoryStatus } from "../generated/MemoryStatus";
import { type RelayFailure, note } from "./harness";
import { type CopyId, c } from "./m5-copy";
import {
  A1,
  C1,
  C2,
  CX,
  CY,
  HABS,
  HELD,
  HELD0,
  HFOR,
  OCH,
  OCH_A,
  OFILE,
  OK,
  P1,
  P2,
  POLITE,
  PROB,
  type S5,
  U1,
  UNAV,
  USER,
  accept,
  at,
  bar,
  beside,
  btn,
  card,
  cardFiles,
  dlg,
  drop,
  failing,
  file,
  fileAt,
  files,
  focus,
  foldOf,
  forget,
  h1,
  hides,
  hold,
  inOrder,
  inert,
  inside,
  isOpen,
  memory,
  memoryCalls,
  must,
  named,
  noCard,
  nothingSent,
  off,
  open5,
  openP,
  openUser,
  pathOf,
  plain,
  press,
  push,
  reconnect,
  refuse,
  rowTitles,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  undo,
  useM5Env,
  user,
  working,
} from "./m5-fixtures";
import { click } from "./o9-fixtures";

useM5Env();

type Change = Parameters<typeof OCH>[1];

const decide = () => must(accept().closest<HTMLElement>(".memory-decide"));
const again = () => btn(c("LD-5"), decide());
const checkAgain = (n = 0) => btn(c("HC-17", {}, 1), card(), n);
const showMore = () => btn(c("HC-9b"), card());
const labels = () => Array.from(card().querySelectorAll("h3")).map(text);
const opened = () => cardFiles().filter(isOpen).length;
const names = () => cardFiles().map((f) => text(foldOf(f)));
const block = () => must(card().querySelector<HTMLElement>(".memory-block"));
const count = (words: string) => text(card()).split(words).length - 1;
const HC15 = c("HC-15");
const cy: MemoryStatus = { ...HELD, live: at(CY) };

async function held(o: Parameters<typeof open5>[0] = {}): Promise<S5> {
  const s = await open5({ status: HELD, ...o });
  await openUser();
  return s;
}
const withFiles = (n: number, patch: Change = {}) =>
  held({ world: { change: OCH(files(n), patch) } });

function failsAt(s: S5, n: number, e: RelayFailure): void {
  const { path } = must(s.w.change.files[n]);
  const { diff } = s.w;
  s.w.diff = (p, skip) => {
    if (p === path) {
      throw e;
    }
    return diff(p, skip);
  };
}
function isAccept(words: string): void {
  expect(off(accept())).toBe(true);
  expect(beside()).toBe(words);
}
const revert = async () => {
  if (dlg() === null) {
    await tap(undo());
  }
  await tap(btn(c("HC-29", {}, 1), must(dlg())));
};

describe("T-M5-51 the card's first lines (HC1, HC10)", () => {
  const before = () => must(text(card()).split(titleOf(U1))[0]);

  test("held: three lines before anything from the change", async () => {
    await held();
    expect(before()).toContain(`${c("HC-1")}${c("HC-2")}${c("HC-3")}`);
    hides(card(), c("HC-5"));
  });

  test("nothing accepted yet: HC-5 in place of HC-3", async () => {
    await held({
      status: HELD0,
      world: { change: OCH(OCH_A, { last: null }) },
    });
    expect(before()).toContain(`${c("HC-1")}${c("HC-2")}${c("HC-5")}`);
    hides(card(), c("HC-3"));
  });

  test.each([
    ["absent", HABS, "HC-13"],
    ["foreign", HFOR, "HC-14"],
  ] as const)("no text follows, so no HC-2: %s", async (_, status, id) => {
    await held({ status });
    inOrder(card(), [c("HC-1"), c(id), c("HC-3")]);
    hides(card(), c("HC-2"));
  });

  test("no accented button, and no key answers the card", async () => {
    const s = await held();
    expect(card().querySelector(".primary")).toBeNull();
    expect(bar().querySelector(".primary")).toBeNull();
    (document.activeElement as HTMLElement | null)?.blur();
    for (const k of ["y", "a", "n", "Enter"]) {
      await press(k, {}, document.body);
    }
    nothingSent(s);
  });
});

describe("T-M5-52 what changed (HC2, LO5, ES9)", () => {
  test("by scope, each with its word, its kind and its title", async () => {
    const list = [...OCH_A, file("added", P1, "9z8y7x6w", null)];
    await held({ world: { change: OCH(list) } });
    expect(labels()).toEqual([c("TR-2"), "alpha"]);
    expect(cardFiles()).toHaveLength(7);
    const word = (change: 0 | 1 | 2, kind: string) =>
      `${c("HC-6", {}, change)} · ${kind}`;
    shows(fileAt(0), titleOf(U1), word(1, c("HC-7")));
    shows(fileAt(1), titleOf(A1), word(2, c("HC-7")));
    shows(fileAt(3), c("ND-7"), word(2, c("HC-7", {}, 1)));
    hides(fileAt(3), "root.md");
    expect(text(fileAt(3).querySelector(".stand-in"))).toBe(c("ND-7"));
    shows(fileAt(4), word(0, c("HC-7", {}, 2)));
    shows(fileAt(5), word(0, c("HC-7b")));
    shows(fileAt(6), pathOf(P1, "nodes/9z8y7x6w.md"));
  });

  test("groups and rows stand as the answer has them", async () => {
    await held({
      world: {
        change: OCH([
          file("added", USER, "bbbbbbbb", "Zebra"),
          file("added", USER, "aaaaaaaa", "Apple"),
          file("added", P2, "dddddddd", "Second"),
          file("added", P1, "cccccccc", "First"),
        ]),
      },
    });
    expect(labels()).toEqual([c("TR-2"), "beta", "alpha"]);
    expect(names()).toEqual(["Zebra", "Apple", "Second", "First"]);
  });

  test("while the list is read", async () => {
    const s = await open5({ status: HELD });
    const h = hold(s, "memory.outsideChange");
    await openUser();
    isAccept(c("HC-10"));
    await h.release();
    hides(card(), c("HC-10"));
  });

  const odd = (n: number) =>
    Array.from({ length: n }, (_, i) => ({
      path: `extra/file-${String(i)}.txt`,
      cut: i === 1,
    }));

  test("files that don't belong stand above, path only", async () => {
    const s = await held({
      world: {
        change: OCH(OCH_A, { unexpected: odd(100), unexpectedMore: 4 }),
      },
    });
    inOrder(card(), [
      c("HC-8"),
      "extra/file-0.txt",
      "extra/file-4.txt",
      titleOf(U1),
    ]);
    const all = () => block().querySelectorAll("li");
    expect(all()).toHaveLength(5);
    expect(block().querySelector("li button")).toBeNull();
    shows(block(), c("HC-9", { n: 95 }, 1));
    shows(must(all()[1]), c("HC-32"));
    hides(must(all()[0]), c("HC-32"));
    s.fr.calls.length = 0;
    await tap(btn(c("HC-9b"), block()));
    expect(all()).toHaveLength(100);
    expect(s.fr.calls).toHaveLength(0);
    inOrder(block(), ["extra/file-99.txt", c("HC-9", { n: 4 }, 1)]);
  });

  test("five of them show with no Show more", async () => {
    await held({ world: { change: OCH(OCH_A, { unexpected: odd(5) }) } });
    expect(block().querySelectorAll("li")).toHaveLength(5);
    expect(named(card(), c("HC-9b"))).toHaveLength(0);
  });

  test("a problem whose path was cut says so", async () => {
    await held({
      world: {
        problems: [
          PROB("notCanonical", { pathCut: true }),
          PROB("notCanonical"),
        ],
      },
    });
    const [one, two] = block().querySelectorAll("li");
    shows(must(one), c("HC-32"));
    hides(must(two), c("HC-32"));
  });
});

// The list in parts of these sizes, as `after` asks for them.
function parts(s: S5, ...counts: number[]): void {
  const total = counts.reduce((a, b) => a + b, 0);
  const all = files(total);
  s.fr.on("memory.outsideChange", (p) => {
    const from =
      typeof p.after === "string"
        ? all.findIndex((f) => f.path === p.after) + 1
        : 0;
    let start = 0;
    for (const n of counts) {
      if (start === from) {
        return OCH(all.slice(from, from + n), { more: total - from - n });
      }
      start += n;
    }
    throw refuse("unknownPath");
  });
}

async function inParts(...counts: number[]): Promise<S5> {
  const s = await open5({ status: HELD });
  parts(s, ...counts);
  await openUser();
  return s;
}

describe("T-M5-53, 194 Show more, and Accept waits for the whole list (HC3, HC6)", () => {
  test("part after part to the last file, then one press accepts", async () => {
    const s = await inParts(60, 40, 7);
    shows(card(), c("HC-9", { n: 47 }));
    isAccept(c("HC-34"));
    hides(card(), HC15);
    expect(off(undo())).toBe(false);
    await tap(accept());
    expect(sent(s, "memory.acknowledge")).toHaveLength(0);
    const heads = labels();
    const h = hold(s, "memory.outsideChange");
    await tap(showMore());
    expect(sent(s, "memory.outsideChange").at(-1)).toEqual({
      after: must(files(60).at(-1)).path,
    });
    expect(off(showMore())).toBe(true);
    await tap(showMore());
    expect(sent(s, "memory.outsideChange")).toHaveLength(2);
    isAccept(c("HC-34"));
    await h.release(OCH(files(40, 60), { more: 7 }));
    expect(cardFiles()).toHaveLength(100);
    expect(labels()).toEqual(heads);
    isAccept(c("HC-34"));
    await tap(showMore());
    expect(names()).toEqual(files(107).map((f) => f.title));
    expect(named(card(), c("HC-9b"))).toHaveLength(0);
    hides(card(), c("HC-34"), "more changes");
    expect(beside()).toBe(HC15);
    expect(off(accept())).toBe(false);
    expect(opened()).toBe(20);
    expect(sent(s, "memory.checkOutside")).toHaveLength(1);
    await tap(accept());
    expect(sent(s, "memory.acknowledge")).toEqual([{ live: at(CX), last: C1 }]);
  });

  test("one more: the singular", async () => {
    await inParts(2, 1);
    shows(card(), "And 1 more change.");
  });

  test("files left out of the unexpected ones have no Show more", async () => {
    await held({
      world: {
        change: OCH(OCH_A, {
          unexpected: [
            { path: "x.txt", cut: false },
            { path: "y.txt", cut: false },
          ],
          unexpectedMore: 4,
        }),
      },
    });
    shows(card(), c("HC-9", { n: 4 }, 1));
    expect(named(card(), c("HC-9b"))).toHaveLength(0);
  });

  test.each([
    ["notReady", refuse("notReady")],
    ["busy", refuse("busy")],
    ["-32603", inside()],
  ])("a part that fails by %s can be asked for again", async (_, e) => {
    const s = await inParts(30, 5);
    failing(s, "memory.outsideChange", e);
    await tap(showMore());
    shows(showMore().parentElement, c("LD-3"));
    expect(cardFiles()).toHaveLength(30);
    isAccept(c("HC-34"));
    expect(named(decide(), c("LD-5"))).toHaveLength(0);
    expect(off(undo())).toBe(false);
    const asked = sent(s, "memory.outsideChange").length;
    parts(s, 30, 5);
    await tap(showMore());
    const all = sent(s, "memory.outsideChange");
    expect(all).toHaveLength(asked + 1);
    expect(all.at(-1)).toEqual(all.at(-2));
    hides(card(), c("LD-3"));
    expect(cardFiles()).toHaveLength(35);
    expect(off(accept())).toBe(false);
  });

  test.each([0, 5])(
    "a part of another change starts the card again, with %i more",
    async (more) => {
      const s = await inParts(30, 10);
      const next = OCH(
        files(3).map((f) => ({ ...f, title: `New ${f.title ?? ""}` })),
        { live: at(CY), more },
      );
      s.fr.on("memory.outsideChange", (p) =>
        typeof p.after === "string" ? { ...next, files: files(10, 30) } : next,
      );
      s.w.status = cy;
      await tap(showMore());
      shows(card(), c("HC-21"));
      expect(names()).toEqual(["New Change 1", "New Change 2", "New Change 3"]);
      expect(off(accept())).toBe(more > 0);
      expect(beside().includes(c("HC-34"))).toBe(more > 0);
    },
  );

  test.each([true, false])(
    "a part of the old change adds nothing (answered before the new list: %s)",
    async (first) => {
      const s = await inParts(30, 10);
      const part = hold(s, "memory.outsideChange");
      await tap(showMore());
      const old = OCH(files(10, 30));
      const next = OCH(files(2), { live: at(CY) });
      const list = hold(s, "memory.outsideChange");
      await stat(s, cy);
      if (first) {
        await part.release(old);
        await list.release(next);
      } else {
        await list.release(next);
        await part.release(old);
      }
      expect(cardFiles()).toHaveLength(2);
      expect(off(accept())).toBe(false);
    },
  );

  test("dropped while a part is read: off until the last part is in", async () => {
    const s = await inParts(30, 10);
    const h = hold(s, "memory.outsideChange");
    await tap(showMore());
    await drop(s);
    expect(off(accept())).toBe(true);
    await h.fail(refuse("cancelled"));
    await reconnect(s);
    isAccept(c("HC-34"));
    await tap(showMore());
    expect(off(accept())).toBe(false);
  });

  test("the last part doesn't lift another cause", async () => {
    const s = await open5({ status: HELD });
    s.w.change = OCH(files(30));
    parts(s, 25, 5);
    failsAt(s, 3, refuse("busy"));
    await openUser();
    isAccept(c("LD-3"));
    await tap(showMore());
    isAccept(c("LD-3"));
  });
});

test("T-M5-54 a change too large to show (HC3, HC6)", async () => {
  const s = await held({
    world: { change: OCH(OCH_A, { capped: "files" as never, more: 3 }) },
  });
  await inert(s, accept(), c("HC-12"));
  expect(beside()).toBe(c("HC-12"));
  expect(sent(s, "memory.checkOutside")).toHaveLength(0);
  expect(off(undo())).toBe(false);
});

describe("T-M5-55, 56 one file's change (HC4, KB6)", () => {
  test("asked for with what the card was drawn from, and drawn as it is", async () => {
    const s = await held({
      world: {
        diff: () =>
          OFILE([
            { op: "same", text: "stays" },
            { op: "del", text: "**old**" },
            { op: "add", text: "<b>new</b>" },
          ]),
      },
    });
    expect(sent(s, "memory.outsideFile")[1]).toEqual({
      live: at(CX),
      last: C1,
      path: must(OCH_A[1]).path,
    });
    for (const f of cardFiles()) {
      shows(f, "- **old**", "+ <b>new</b>");
      plain(must(f.querySelector(".memory-diff")));
    }
  });

  test("not text, and line endings alone", async () => {
    await held({
      world: {
        diff: (p) =>
          p === must(OCH_A[0]).path
            ? OFILE([], { binary: true })
            : p === must(OCH_A[1]).path
              ? OFILE([], { lineEndingsOnly: true })
              : OFILE(),
      },
    });
    shows(fileAt(0), c("HC-24"));
    shows(fileAt(1), c("HC-25"));
    expect(fileAt(0).querySelector(".memory-diff")).toBeNull();
    expect(off(accept())).toBe(false);
  });

  test.each([
    ["unknownPath", refuse("unknownPath")],
    ["notReady", refuse("notReady")],
    ["busy", refuse("busy")],
    ["-32603", inside()],
  ])(
    "one that fails by %s says so in its row, and the next is read",
    async (_, e) => {
      const s = await open5({ status: HELD });
      failsAt(s, 1, e);
      await openUser();
      shows(fileAt(1), c("LD-3"));
      expect(named(fileAt(1), c("LD-5"))).toHaveLength(1);
      shows(fileAt(2), "+ new line");
      expect(named(fileAt(2), c("LD-5"))).toHaveLength(0);
    },
  );

  test("Show more of this change goes on where it stopped", async () => {
    const all = Array.from({ length: 450 }, (_, i) => ({
      op: "add" as const,
      text: `line ${String(i)}`,
    }));
    const s = await held({
      world: {
        change: OCH(files(1)),
        diff: (_, skip): MemoryOutsideFileResult =>
          skip === 0
            ? OFILE(all.slice(0, 400), { cut: true })
            : OFILE(all.slice(skip)),
      },
    });
    shows(fileAt(0), c("HC-23"));
    expect(off(accept())).toBe(false);
    await tap(btn(c("HC-9b", {}, 1)));
    expect(sent(s, "memory.outsideFile").at(-1)).toMatchObject({ skip: 400 });
    inOrder(fileAt(0), ["+ line 399", "+ line 400", "+ line 449"]);
    hides(card(), c("HC-23"));
    expect(named(card(), c("HC-9b", {}, 1))).toHaveLength(0);
  });
});

test("T-M5-57 diffs take turns (HC4)", async () => {
  const s = await withFiles(25);
  expect(sent(s, "memory.outsideFile")).toHaveLength(20);
  const holds = Array.from({ length: 5 }, () => hold(s, "memory.outsideFile"));
  for (let i = 20; i < 25; i += 1) {
    await tap(foldOf(fileAt(i)));
  }
  for (const [i, h] of holds.entries()) {
    expect(sent(s, "memory.outsideFile")).toHaveLength(21 + i);
    await h.release();
  }
  for (let i = 20; i < 25; i += 1) {
    shows(fileAt(i), "+ new line");
  }
});

describe("T-M5-58 the check of the change (HC5, HC6)", () => {
  test("sent once, for this change; while it runs", async () => {
    const s = await open5({ status: HELD });
    const h = hold(s, "memory.checkOutside");
    await openUser();
    const asked = sent(s, "memory.checkOutside");
    expect(asked).toHaveLength(1);
    expect(asked[0]).toMatchObject({ live: at(CX), last: C1 });
    expect(must(asked[0]).checkId).toMatch(/^[A-Za-z0-9-]{1,64}$/);
    await inert(s, accept(), c("HC-18"));
    expect(off(undo())).toBe(false);
    await h.release();
    expect(beside()).toBe(HC15);
    expect(off(accept())).toBe(false);
    expect(count(HC15)).toBe(1);
  });

  test("problems: above the changes, each with what it is about, and Accept off", async () => {
    const problems = [
      PROB("codeRefNotFound", {
        title: titleOf(A1),
        result: "pathMissing" as never,
      }),
      PROB("notCanonical", { path: pathOf(P1, "nodes/zz.md") }),
    ];
    const s = await held({ world: { problems, problemsMore: 3 } });
    inOrder(card(), [
      c("HC-16"),
      `"${titleOf(A1)}"`,
      pathOf(P1, "nodes/zz.md"),
      titleOf(U1),
    ]);
    shows(block(), c("PB-60", { n: 3 }));
    expect(named(block(), c("HC-17", {}, 1))).toHaveLength(1);
    hides(card(), HC15);
    await inert(s, accept(), c("HC-16"));
    expect(beside()).toContain(`"${titleOf(A1)}"`);
    expect(beside()).toContain(c("PB-60", { n: 4 }));
    expect(named(card(), c("PB-29"))).toHaveLength(0);
    expect(block().querySelector("li button, li a")).toBeNull();
  });

  test.each(["timedOut", "gitFailed", "noCheckout", "partialClone"])(
    "a reference left unchecked by %s is a problem in PB-24b's words",
    async (cause) => {
      await held({
        world: {
          problems: [
            PROB("codeRefNotFound", {
              title: titleOf(A1),
              result: "unchecked" as never,
              cause: cause as never,
            }),
          ],
        },
      });
      shows(block(), c("PB-24b"));
      expect(beside()).toContain(c("PB-24b"));
      hides(memory(), c("PB-24"), c("HC-17"));
      expect(off(accept())).toBe(true);
    },
  );

  test.each([
    ["notReady", refuse("notReady")],
    ["busy", refuse("busy")],
    ["secretsUnavailable", refuse("secretsUnavailable")],
    ["-32603", inside()],
    ["an unknown reason", refuse("somethingNew")],
  ])("it couldn't run (%s): said twice, and Accept is on", async (_, e) => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", e);
    await openUser();
    expect(count(c("HC-17"))).toBe(2);
    const top = Array.from(card().querySelectorAll("strong")).find((b) =>
      text(b).includes(c("HC-17")),
    );
    expect(
      must(top).compareDocumentPosition(fileAt(0)) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    expect(off(accept())).toBe(false);
    expect(beside()).toBe(c("HC-17"));
    expect(named(card(), c("HC-17", {}, 1))).toHaveLength(2);
  });

  test("it couldn't run, and Accept is off for another cause: only the top one stays", async () => {
    const s = await open5({ status: HELD });
    parts(s, 21, 2);
    failing(s, "memory.checkOutside", refuse("busy"));
    await openUser();
    isAccept(c("HC-34"));
    expect(count(c("HC-17"))).toBe(1);
    expect(named(card(), c("HC-17", {}, 1))).toHaveLength(1);
    await tap(showMore());
    expect(count(c("HC-17"))).toBe(2);
    expect(beside()).toBe(c("HC-17"));
  });

  const X = "user/nodes/x.md";
  test.each([
    ["outsideUnreadable", { path: X }, c("PB-86", { path: X })],
    ["outsideUnreadable", {}, c("PB-86b")],
    ["outsideNewer", { path: X }, c("PB-87", { path: X })],
  ])("%s %o: its own words, and off", async (reason, extra, words) => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", refuse(reason, extra));
    await openUser();
    await inert(s, accept(), words);
    expect(count(words)).toBe(2);
    hides(card(), c("HC-17"), HC15);
  });

  test("the hold ended: the page as it now is", async () => {
    const s = await open5({ status: HELD });
    s.fr.on("memory.checkOutside", () => {
      s.w.status = OK(C2);
      throw refuse("notHeld", { status: OK(C2) });
    });
    await openUser();
    expect(noCard()).toBe(true);
    expect(rowTitles().length).toBeGreaterThan(0);
  });

  test("Check this change again asks anew for the same change", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", refuse("busy"));
    await openUser();
    working(s, "memory.checkOutside");
    const h = hold(s, "memory.checkOutside");
    await tap(checkAgain());
    const [one, two] = sent(s, "memory.checkOutside");
    expect(must(two).checkId).not.toBe(must(one).checkId);
    expect(two).toMatchObject({ live: at(CX), last: C1 });
    isAccept(c("HC-18"));
    await h.release();
    expect(beside()).toBe(HC15);
  });

  test("a problem about the top level names it in svapna's own words", async () => {
    await held({
      world: {
        problems: [
          PROB("rootTooLarge", {
            path: pathOf(P1, "root.md"),
            scope: P1,
            id: "root",
          }),
        ],
      },
    });
    const li = must(block().querySelector("li"));
    expect(text(li.querySelector(".stand-in"))).toBe(c("ND-7"));
    hides(li, `"${c("ND-7")}"`, "root.md");
    expect(beside()).toContain(c("ND-7"));
    expect(beside()).not.toContain("root.md");
  });
});

describe("T-M5-123 what each problem says on the card (PB2)", () => {
  const n = { actual: 9, limit: 7 };
  const self = { id: A1, title: "One" };
  const where = "This memory";
  const REFS: [string, string][] = [
    ["commitMissing", c("PB-20")],
    ["pathMissing", c("PB-21")],
    ["symbolMissing", c("PB-22")],
    ["symbolOnFolder", c("PB-23")],
    ["unchecked", c("PB-24b")],
  ];
  const all = (codes: string[], id: CopyId): [string, object, string][] =>
    codes.map((code) => [code, self, c(id, { where })]);
  test.each<[string, object, string]>([
    ["empty", self, c("PB-1")],
    ["tooLong", { ...self, ...n }, c("PB-2", n)],
    ["tooMany", { ...self, ...n }, c("PB-3", { ...n, where })],
    [
      "badCharacter",
      { ...self, codePoint: 0x202e },
      c("PB-4", { mark: "<U+202E>" }),
    ],
    ["duplicateTitle", self, c("PB-5", { title: "One" })],
    ["duplicateTitle", { path: "p.md" }, c("PB-5", { path: "p.md" }, 1)],
    ["rootTooLarge", { id: "root" }, c("PB-6")],
    ["openOutputTooLarge", self, c("PB-7", { where })],
    ["orphan", self, c("PB-8", { title: "One" })],
    ["orphan", { path: "p.md" }, c("PB-8", { path: "p.md" }, 1)],
    ["rootMissing", { id: "root" }, c("PB-9")],
    ["rootRemoved", { id: "root" }, c("PB-9")],
    ...all(["linkTargetMissing", "linkToTombstone", "linkToBench"], "PB-10"),
    ["linkToOtherProject", self, c("PB-11", { where })],
    [
      "linkTargetMissing",
      { id: "root" },
      c("PB-10", { where: "The top level" }),
    ],
    ["userLinksToProject", self, c("PB-12")],
    ...all(
      ["linkToRoot", "selfLink", "duplicateLink", "rootLinkKind"],
      "PB-13",
    ),
    ...REFS.map(
      ([result, words]) =>
        ["codeRefNotFound", { ...self, result }, words] as [
          string,
          object,
          string,
        ],
    ),
    ["badRefPath", self, c("PB-25")],
    ["secretRefPath", self, c("PB-26")],
    ["badRefCommit", self, c("PB-27")],
    ["badRefBranch", self, c("PB-27", {}, 1)],
    ["duplicateRef", self, c("PB-28")],
    ["codeRefOnUserNode", self, c("PB-28", {}, 1)],
    [
      "secret",
      { ...self, name: "EXAMPLE_KEY" },
      c("PB-30", { name: "EXAMPLE_KEY" }),
    ],
    ["secret", { ...self, name: "private key" }, c("PB-30", {}, 1)],
    ["secret", { ...self, name: "svapna key" }, c("PB-30", {}, 2)],
    ...all(
      [
        "duplicateId",
        "idVanished",
        "idMoved",
        "tombstoneMismatch",
        "tombstoneChanged",
        "dreamChangedText",
        "dreamTouchedKept",
        "dreamWroteOther",
      ],
      "PB-40",
    ),
    ...all(
      [
        "wrongScope",
        "foreignEvidence",
        "evidenceMissing",
        "evidenceKind",
        "statedNeedsUser",
        "holdsNotAllowed",
        "userScopeNeedsUser",
        "reservedField",
      ],
      "PB-41",
    ),
    ...all(
      ["notCanonical", "invalidPath", "tooLarge", "unreadable", "newerFormat"],
      "PB-42",
    ),
    ["notCanonical", { path: "p.md" }, c("PB-42", { where: "p.md" })],
    ["somethingNew", self, c("PB-59", { where })],
  ])("%s %o", async (code, patch, words) => {
    await held({ world: { problems: [PROB(code, patch)] } });
    shows(block().querySelector("li"), words);
    expect(beside()).toContain(words);
  });
});

describe("T-M5-59 when no check is sent (HC5)", () => {
  test.each<[string, MemoryStatus, Change]>([
    [
      "files that don't belong",
      HELD,
      { unexpected: [{ path: "x.txt", cut: false }] },
    ],
    ["a change that is too large", HELD, { capped: "files" as never }],
    ["one that can't be accepted", { ...HELD, canAcknowledge: false }, {}],
    ["no version", HABS, {}],
    ["one svapna can't read", HFOR, {}],
  ])("%s", async (_, status, patch) => {
    const s = await held({ status, world: { change: OCH(OCH_A, patch) } });
    expect(sent(s, "memory.checkOutside")).toHaveLength(0);
    hides(memory(), HC15, c("HC-17"), c("HC-18"));
  });

  test("the list couldn't be read", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.outsideChange", refuse("notReady"));
    await openUser();
    expect(sent(s, "memory.checkOutside")).toHaveLength(0);
    hides(memory(), HC15, c("HC-17"), c("HC-18"));
  });
});

interface Cause {
  id: string;
  line: string;
  put: (s: S5) => void;
  never?: string[];
}
function change(s: S5, patch: Change): void {
  s.w.change = { ...s.w.change, ...patch };
}
const forever = () => new Promise(() => undefined);

// In HC6's order; `never` names the later causes that can't hold together with one.
const CAUSES: Cause[] = [
  {
    id: "too large",
    line: c("HC-12"),
    put: (s) => {
      change(s, { capped: "files" as never });
    },
    never: ["problems", "checking"],
  },
  {
    id: "files that don't belong",
    line: c("HC-26"),
    put: (s) => {
      change(s, { unexpected: [{ path: "x.txt", cut: false }] });
    },
    never: ["problems", "checking"],
  },
  {
    id: "an unreadable part",
    line: c("PB-86", { path: "user/x.md" }),
    put: (s) => {
      failsAt(s, 0, refuse("outsideUnreadable", { path: "user/x.md" }));
    },
  },
  {
    id: "problems",
    line: c("HC-16"),
    put: (s) => {
      s.w.problems = [PROB("notCanonical")];
    },
    never: ["can't be accepted", "checking"],
  },
  {
    id: "can't be accepted",
    line: c("HC-30"),
    put: (s) => {
      s.w.status = { ...HELD, canAcknowledge: false };
    },
    never: ["checking"],
  },
  {
    id: "one failed",
    line: c("LD-3"),
    put: (s) => {
      failsAt(s, 1, refuse("busy"));
    },
  },
  {
    id: "more to list",
    line: c("HC-34"),
    put: (s) => {
      change(s, { more: 3 });
    },
  },
  {
    id: "reading",
    line: c("HC-10"),
    put: (s) => {
      s.fr.on("memory.outsideFile", (p) =>
        p.path === must(s.w.change.files[2]).path
          ? forever()
          : s.answer("memory.outsideFile", p),
      );
    },
  },
  {
    id: "checking",
    line: c("HC-18"),
    put: (s) => {
      s.fr.on("memory.checkOutside", forever);
    },
  },
];

describe("T-M5-60 Accept is off, and the card says why (HC6)", () => {
  test.each(CAUSES.map((x) => [x.id, x] as const))(
    "%s, alone",
    async (_, cause) => {
      const s = await open5({ status: HELD });
      cause.put(s);
      await openUser();
      await inert(s, accept(), cause.line);
      expect(beside().startsWith(cause.line)).toBe(true);
      hides(card(), HC15);
    },
  );

  const pairs = CAUSES.flatMap((one, i) =>
    CAUSES.slice(i + 1)
      .filter((two) => !(one.never ?? []).includes(two.id))
      .map((two) => [one.id, two.id, one, two] as const),
  );
  test.each(pairs)("%s comes before %s", async (_one, _two, one, two) => {
    const s = await open5({ status: HELD });
    one.put(s);
    two.put(s);
    await openUser();
    expect(off(accept())).toBe(true);
    expect(beside().startsWith(one.line), beside()).toBe(true);
    expect(beside()).not.toContain(two.line);
    expect(named(decide(), c("LD-5"))).toHaveLength(
      one.id === "one failed" ? 1 : 0,
    );
  });

  test("the first cause ends, and the other's line takes its place", async () => {
    const s = await open5({ status: HELD });
    failsAt(s, 1, refuse("busy"));
    const h = hold(s, "memory.checkOutside");
    await openUser();
    isAccept(c("LD-3"));
    s.w.diff = () => OFILE();
    await tap(again());
    isAccept(c("HC-18"));
    await h.release();
    expect(beside()).toBe(HC15);
  });

  test("on only after a check: a card that was never checked is off", async () => {
    const s = await held();
    const { acceptLine, NO_OUTSIDE_CHECK } = await import("../model/memory");
    const ready = must(s.store.getSnapshot().memory.card);
    expect(acceptLine(ready, true).on).toBe(true);
    const line = acceptLine({ ...ready, check: NO_OUTSIDE_CHECK }, true);
    expect(line.on).toBe(false);
    expect(line.words).toEqual([c("HC-18")]);
  });
});

describe("T-M5-61 Accept (HC6, HC8, FM8)", () => {
  test("one press, one request, no question", async () => {
    const s = await held();
    expect(text(accept())).toBe(c("HC-19"));
    const h = hold(s, "memory.acknowledge");
    forget();
    await user(async () => {
      const b = accept();
      await click(b);
      await click(b);
    });
    expect(dlg()).toBeNull();
    expect(sent(s, "memory.acknowledge")).toEqual([{ live: at(CX), last: C1 }]);
    expect(text(accept())).toBe(c("HC-31"));
    expect(off(accept())).toBe(true);
    expect(off(undo())).toBe(true);
    shows(decide(), HC15);
    await push(s, [note("memory.status", OK(CX))]);
    expect(noCard()).toBe(false);
    await h.release();
    expect(noCard()).toBe(true);
    expect(rowTitles().length).toBeGreaterThan(0);
    expect(document.activeElement).toBe(h1());
    expect(POLITE().filter((t) => t.includes(c("HC-22")))).toHaveLength(1);
    await stat(s, OK(CX));
    expect(POLITE().join(" ")).not.toContain(c("HC-22", {}, 2));
    expect(sent(s, "memory.acknowledge")).toHaveLength(1);
  });

  test("a held Enter sends one", async () => {
    const s = await held();
    const h = hold(s, "memory.acknowledge");
    focus(accept());
    await press("Enter");
    for (let i = 0; i < 5; i += 1) {
      await press("Enter", { repeat: true }, accept());
    }
    expect(sent(s, "memory.acknowledge")).toHaveLength(1);
    await h.release();
  });

  test("HC-17 stays beside it too while it is sent", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", refuse("busy"));
    await openUser();
    const h = hold(s, "memory.acknowledge");
    await tap(accept());
    shows(decide(), c("HC-17"));
    await h.release();
  });

  test("checkFailed shows its problems as the check does", async () => {
    const s = await held();
    const problems = [
      PROB("codeRefNotFound", {
        title: titleOf(A1),
        result: "unchecked" as never,
        cause: "timedOut",
      }),
    ];
    failing(
      s,
      "memory.acknowledge",
      refuse("checkFailed", { problems, more: 2 }),
    );
    await tap(accept());
    shows(block(), c("HC-16"), c("PB-24b"), c("PB-60", { n: 2 }));
    expect(off(accept())).toBe(true);
    expect(off(undo())).toBe(false);
    expect(sent(s, "memory.acknowledge")).toHaveLength(1);
  });

  test("a refusal that turns Accept off leaves focus on the line that says why", async () => {
    const s = await held();
    const h = hold(s, "memory.acknowledge");
    focus(accept());
    await press("Enter");
    await h.fail(refuse("outsideUnreadable", { path: "user/x.md" }));
    expect(off(accept())).toBe(true);
    const at = must(document.activeElement);
    expect(text(at)).toContain(c("PB-86", { path: "user/x.md" }));
    expect(at.id).toBe(accept().getAttribute("aria-describedby"));
    expect(card().contains(at)).toBe(true);
  });

  test("one with problems takes it to the first of them", async () => {
    const s = await held();
    const h = hold(s, "memory.acknowledge");
    focus(accept());
    await press("Enter");
    const problems = [PROB("notCanonical"), PROB("notCanonical")];
    await h.fail(refuse("checkFailed", { problems, more: 0 }));
    expect(
      must(block().querySelector("li")).contains(document.activeElement),
    ).toBe(true);
  });

  test.each([
    ["secretsUnavailable", refuse("secretsUnavailable"), "PB-88b"],
    ["-32603", inside(), "PB-80"],
    ["busy", refuse("busy"), "PB-81"],
  ] as const)(
    "%s: its words, still held, nothing sent again",
    async (_, e, id) => {
      const s = await held();
      focus(accept());
      const h = hold(s, "memory.acknowledge");
      await press("Enter");
      expect(document.activeElement).toBe(accept());
      await press("Enter");
      await h.fail(e);
      shows(card(), c(id));
      expect(document.activeElement).toBe(accept());
      expect(off(undo())).toBe(false);
      expect(sent(s, "memory.acknowledge")).toHaveLength(1);
    },
  );
});

describe("T-M5-62 Undo asks once (HC7, KB3)", () => {
  test("the safe button first, and nothing sent by leaving", async () => {
    const s = await held();
    inOrder(bar(), [c("HC-20"), c("HC-19", {}, 1)]);
    for (const leave of [
      () => tap(btn(c("HC-29"), must(dlg()))),
      () => press("Enter"),
      () => press("Escape"),
    ]) {
      focus(undo());
      await tap(undo());
      const d = must(dlg());
      inOrder(d, [c("HC-27"), c("HC-28"), c("HC-29"), c("HC-29", {}, 1)]);
      expect(document.activeElement).toBe(btn(c("HC-29"), d));
      await leave();
      expect(dlg()).toBeNull();
      expect(document.activeElement).toBe(undo());
    }
    nothingSent(s);
  });

  test("the second press undoes, once", async () => {
    const s = await held();
    await tap(undo());
    const h = hold(s, "memory.revert");
    const b = btn(c("HC-29", {}, 1), must(dlg()));
    await user(async () => {
      await click(b);
      await click(b);
    });
    expect(sent(s, "memory.revert")).toEqual([{ live: at(CX), last: C1 }]);
    shows(document.body, c("HC-31", {}, 1));
    forget();
    await h.release();
    expect(noCard()).toBe(true);
    expect(dlg()).toBeNull();
    expect(POLITE().filter((t) => t.includes(c("HC-22", {}, 1)))).toHaveLength(
      1,
    );
  });

  test("refused: its words, with the dialog open or closed meanwhile", async () => {
    const s = await held();
    failing(s, "memory.revert", refuse("busy"));
    await tap(undo());
    focus(btn(c("HC-29", {}, 1), must(dlg())));
    await press("Enter");
    shows(must(dlg()), c("PB-81"));
    expect(document.activeElement).toBe(btn(c("HC-29", {}, 1), must(dlg())));
    await tap(btn(c("HC-29"), must(dlg())));
    const h = hold(s, "memory.revert");
    await revert();
    if (dlg() !== null) {
      await tap(btn(c("HC-29"), must(dlg())));
    }
    await h.fail(refuse("busy"));
    shows(memory(), c("PB-81"));
  });
});

describe("T-M5-63 the change moved again (HC8)", () => {
  test.each<[string, MemoryStatus, Change]>([
    ["another live", cy, { live: at(CY) }],
    ["another commit", { ...HELD, commit: C2 }, { last: C2 }],
  ])(
    "%s: read again from the top, checked again, said twice",
    async (_, status, patch) => {
      const s = await withFiles(22);
      await tap(foldOf(fileAt(21)));
      const old = hold(s, "memory.outsideFile");
      await tap(foldOf(fileAt(20)));
      s.w.change = OCH(files(22), patch);
      s.w.diff = () => OFILE([{ op: "add", text: "what it says" }]);
      const check = hold(s, "memory.checkOutside");
      s.fr.calls.length = 0;
      await stat(s, status);
      await old.release(OFILE([{ op: "add", text: "what it said" }]));
      expect(count(c("HC-21"))).toBe(2);
      expect(opened()).toBe(20);
      hides(card(), "what it said", "new line");
      const moved = { live: s.w.change.live, last: s.w.change.last };
      expect(sent(s, "memory.checkOutside")).toEqual([
        expect.objectContaining(moved),
      ]);
      for (const p of sent(s, "memory.outsideFile")) {
        expect(p).toMatchObject(moved);
      }
      isAccept(`${c("HC-21")}${c("HC-18")}`);
      await check.release();
      expect(off(accept())).toBe(false);
      expect(beside()).toBe(`${c("HC-21")}${HC15}`);
    },
  );

  test("a late check of the old change says nothing about the new one", async () => {
    const s = await open5({ status: HELD });
    const old = hold(s, "memory.checkOutside");
    await openUser();
    const now = hold(s, "memory.checkOutside");
    s.w.change = OCH(OCH_A, { live: at(CY) });
    await stat(s, cy);
    await old.release({ problems: [PROB("notCanonical")], more: 0 });
    isAccept(`${c("HC-21")}${c("HC-18")}`);
    hides(card(), c("HC-16"));
    await now.release();
    expect(off(accept())).toBe(false);
  });

  const move = (s: S5) => () => {
    s.w.status = cy;
    s.w.change = OCH(OCH_A, { live: at(CY) });
    throw refuse("staleChange", { status: cy });
  };

  test("Accept refused as stale: the card as it is now, and only a new press sends", async () => {
    const s = await held();
    s.fr.on("memory.acknowledge", move(s));
    await tap(accept());
    shows(card(), c("HC-21"));
    expect(sent(s, "memory.acknowledge")).toHaveLength(1);
    working(s, "memory.acknowledge");
    await tap(accept());
    expect(sent(s, "memory.acknowledge")[1]).toEqual({
      live: at(CY),
      last: C1,
    });
  });

  test("Undo refused as stale: the same", async () => {
    const s = await held();
    s.fr.on("memory.revert", move(s));
    await revert();
    shows(card(), c("HC-21"));
    expect(sent(s, "memory.revert")).toHaveLength(1);
    working(s, "memory.revert");
    await revert();
    expect(sent(s, "memory.revert")[1]).toEqual({ live: at(CY), last: C1 });
  });

  test.each(["notHeld", "noLast"])(
    "%s: the page by the status that came with it",
    async (reason) => {
      const s = await held();
      failing(s, "memory.acknowledge", refuse(reason, { status: OK(C2) }));
      s.w.status = OK(C2);
      await tap(accept());
      expect(noCard()).toBe(true);
      expect(rowTitles().length).toBeGreaterThan(0);
    },
  );

  test("with the undo dialog open: nothing is sent for a change not in view", async () => {
    const s = await held();
    await tap(undo());
    s.w.change = OCH(OCH_A, { live: at(CY) });
    await stat(s, cy);
    if (dlg() !== null) {
      await tap(btn(c("HC-29", {}, 1), must(dlg())));
    }
    for (const p of sent(s, "memory.revert")) {
      expect(p).toMatchObject({ live: at(CY) });
    }
  });

  test("the same change again: nothing is read, nothing said", async () => {
    const s = await held();
    s.fr.calls.length = 0;
    await stat(s, { ...HELD });
    expect(memoryCalls(s)).toEqual([]);
    hides(card(), c("HC-21"));
  });
});

describe("T-M5-64 the hold ends elsewhere (HC8, KB2, KB5)", () => {
  test("accepted in another window: the list, said, focus on the heading", async () => {
    const s = await held();
    focus(accept());
    forget();
    await stat(s, OK(CX));
    expect(noCard()).toBe(true);
    expect(rowTitles().length).toBeGreaterThan(0);
    expect(POLITE()).toContain(c("HC-22", {}, 2));
    expect(document.activeElement).toBe(h1());
  });

  test("it stopped working instead", async () => {
    const s = await held();
    forget();
    await stat(s, UNAV("ioFailed"));
    expect(noCard()).toBe(true);
    shows(memory(), c("UN-1"), c("UN-11"));
    expect(POLITE().join(" ")).not.toContain(c("HC-22", {}, 2));
  });

  test.each([
    ["ok", OK(CX)],
    ["unavailable", UNAV("ioFailed")],
  ])("the undo dialog goes with it: %s", async (_, status) => {
    const s = await held();
    await tap(undo());
    expect(dlg()).not.toBeNull();
    await stat(s, status);
    expect(dlg()).toBeNull();
    expect(document.activeElement).toBe(h1());
    expect(sent(s, "memory.revert")).toHaveLength(0);
  });
});

describe("T-M5-65 Undo works when every read fails (HC7, HC9)", () => {
  test.each([
    ["the time limit", refuse("notReady"), c("HC-11", {}, 1)],
    ["busy", refuse("busy"), c("LD-3")],
    ["-32603", inside(), c("PB-80")],
  ])("the list by %s", async (_, e, words) => {
    const s = await open5({ status: HELD });
    failing(s, "memory.outsideChange", e);
    failing(s, "memory.graph", refuse("notReady"));
    failing(s, "memory.scopes", refuse("notReady"));
    await openUser();
    isAccept(words);
    inOrder(card(), [c("HC-3"), words]);
    expect(named(card(), c("LD-5")).length).toBeGreaterThan(0);
    await revert();
    expect(sent(s, "memory.revert")).toEqual([{ live: at(CX), last: C1 }]);
  });

  test("Try again reads the list again", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.outsideChange", refuse("notReady"));
    await openUser();
    working(s, "memory.outsideChange");
    await tap(btn(c("LD-5"), card()));
    expect(cardFiles()).toHaveLength(OCH_A.length);
    expect(off(accept())).toBe(false);
  });

  test("the list loads, and every change and the check fail", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.outsideFile", refuse("busy"));
    failing(s, "memory.checkOutside", refuse("busy"));
    await openUser();
    await revert();
    expect(sent(s, "memory.revert")).toEqual([{ live: at(CX), last: C1 }]);
  });

  test("nothing to go back to: HC-11's first form, and no Undo", async () => {
    const s = await open5({ status: HELD0 });
    failing(s, "memory.outsideChange", refuse("notReady"));
    await openUser();
    isAccept(c("HC-11"));
    expect(named(memory(), c("HC-19", {}, 1))).toHaveLength(0);
  });

  test("a change that can't be read at all: its path when there is one", async () => {
    for (const [extra, words] of [
      [{ path: "user/root.md" }, c("PB-86", { path: "user/root.md" })],
      [{}, c("PB-86b")],
    ] as const) {
      const s = await open5({ status: HELD });
      failing(s, "memory.outsideChange", refuse("outsideUnreadable", extra));
      await openUser();
      isAccept(words);
      expect(off(undo())).toBe(false);
      cleanup();
    }
  });
});

describe("T-M5-66, 67 nothing to show, and nothing accepted yet (HC9, HC10)", () => {
  const fresh = () => named(memory(), c("UN-13", {}, 1));

  test.each([
    ["absent", HABS],
    ["foreign", HFOR],
  ] as const)("%s: only Undo is offered", async (kind, status) => {
    const s = await held({ status });
    expect(cardFiles()).toHaveLength(0);
    expect(card().querySelector("[data-accept]")).toBeNull();
    expect(named(memory(), c("HC-33"))).toHaveLength(0);
    await revert();
    expect(sent(s, "memory.revert")).toEqual([{ live: { kind }, last: C1 }]);
  });

  test.each(["absent", "foreign"] as const)(
    "%s with nothing accepted: only a fresh start",
    async (kind) => {
      await held({
        status: { ...HELD0, live: { kind }, canAcknowledge: false },
      });
      inOrder(card(), [
        c("HC-1"),
        c(kind === "absent" ? "HC-13" : "HC-14"),
        c("HC-5"),
      ]);
      hides(memory(), c("HC-3"), c("HC-20"));
      expect(card().querySelector("[data-accept]")).toBeNull();
      expect(named(memory(), c("HC-19", {}, 1))).toHaveLength(0);
      expect(fresh()).toEqual([btn(c("UN-13", {}, 1), bar())]);
      expect(named(memory(), c("HC-33"))).toHaveLength(0);
    },
  );

  const start = () =>
    held({
      status: HELD0,
      world: { change: OCH(files(3), { last: null }) },
    });

  test("a list and nothing accepted: a fresh start in the bar", async () => {
    const s = await start();
    hides(memory(), c("HC-20"));
    expect(named(memory(), c("HC-19", {}, 1))).toHaveLength(0);
    expect(opened()).toBe(3);
    expect(fresh()).toEqual([btn(c("UN-13", {}, 1), bar())]);
    await tap(must(fresh()[0]));
    await tap(btn(c("UN-20", {}, 1), must(dlg())));
    expect(sent(s, "memory.startFresh")).toEqual([{ seen: { state: "held" } }]);
    expect(noCard()).toBe(true);
  });

  test("Accept with nothing accepted names no last", async () => {
    const s = await start();
    await tap(accept());
    const p = must(sent(s, "memory.acknowledge")[0]);
    expect(p).toMatchObject({ live: at(CX) });
    expect(p.last ?? null).toBeNull();
  });
});

describe("T-M5-68 the connection drops during a press (LD6, LD8, FM9)", () => {
  test.each([
    ["memory.acknowledge", () => tap(accept())],
    ["memory.revert", revert],
  ] as const)("%s", async (method, does) => {
    const s = await held();
    hold(s, method);
    await does();
    await drop(s);
    expect(noCard()).toBe(false);
    expect(cardFiles()).toHaveLength(OCH_A.length);
    expect(off(accept())).toBe(true);
    expect(off(undo())).toBe(true);
    await reconnect(s);
    shows(memory(), c("FM-18"));
    expect(off(accept())).toBe(false);
    expect(off(undo())).toBe(false);
    expect(sent(s, method)).toHaveLength(1);
  });

  test("it worked after all: the list, and nothing claimed", async () => {
    const s = await held();
    hold(s, "memory.acknowledge");
    await tap(accept());
    await drop(s);
    s.w.status = OK(CX);
    forget();
    await reconnect(s);
    expect(noCard()).toBe(true);
    shows(memory(), c("FM-18"));
    expect(rowTitles().length).toBeGreaterThan(0);
    expect(POLITE().join(" ")).not.toContain(c("HC-22"));
  });
});

const paths = (s: S5) => sent(s, "memory.outsideFile").map((p) => p.path);

describe("T-M5-169 the first 20 changes open by themselves (HC4)", () => {
  test("as listed, one after another, and the rest when the user opens them", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(25)) } });
    const h = hold(s, "memory.outsideFile");
    await openUser();
    expect(paths(s)).toHaveLength(1);
    await h.release();
    expect(paths(s)).toEqual(files(20).map((f) => f.path));
    expect(cardFiles().map(isOpen)).toEqual(
      Array.from({ length: 25 }, (_, i) => i < 20),
    );
    await tap(foldOf(fileAt(22)));
    expect(paths(s)).toHaveLength(21);
    expect(paths(s).at(-1)).toBe(must(files(25)[22]).path);
  });

  test("three files: all three", async () => {
    await withFiles(3);
    expect(opened()).toBe(3);
  });

  test("one that fails: the next is read, and its Try again reads it alone", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(25)) } });
    failsAt(s, 4, refuse("busy"));
    await openUser();
    expect(paths(s)).toHaveLength(20);
    shows(fileAt(5), "+ new line");
    s.w.diff = () => OFILE();
    s.fr.calls.length = 0;
    await tap(btn(c("LD-5"), fileAt(4)));
    expect(paths(s)).toEqual([must(files(25)[4]).path]);
    shows(fileAt(4), "+ new line");
  });

  test("rows that Show more adds stay closed until opened", async () => {
    const s = await inParts(5, 4);
    await tap(showMore());
    expect(cardFiles()).toHaveLength(9);
    expect(opened()).toBe(5);
    expect(paths(s)).toHaveLength(5);
    await tap(foldOf(fileAt(7)));
    expect(paths(s)).toHaveLength(6);
  });

  test.each<[string, (s: S5) => Promise<void>, (s: S5) => Promise<void>]>([
    ["leaving the page", () => openP(), () => openUser()],
    ["a dropped connection", drop, reconnect],
  ])(
    "%s stops the reading, and coming back goes on to all 20",
    async (_, leave, back) => {
      const s = await open5({
        status: HELD,
        world: { change: OCH(files(25)) },
      });
      const holds = Array.from({ length: 5 }, () =>
        hold(s, "memory.outsideFile"),
      );
      await openUser();
      for (const h of holds.slice(0, 4)) {
        await h.release();
      }
      expect(paths(s)).toHaveLength(5);
      await leave(s);
      await must(holds[4]).release();
      expect(paths(s)).toHaveLength(5);
      await back(s);
      expect(opened()).toBe(20);
      for (let i = 0; i < 20; i += 1) {
        shows(fileAt(i), "+ new line");
      }
      expect(off(accept())).toBe(false);
    },
  );

  test("a new change stops it until its list is in", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(25)) } });
    const first = hold(s, "memory.outsideFile");
    await openUser();
    const list = hold(s, "memory.outsideChange");
    await stat(s, cy);
    await first.release();
    expect(paths(s)).toHaveLength(1);
    await list.release(OCH(files(4), { live: at(CY) }));
    expect(opened()).toBe(4);
    expect(sent(s, "memory.outsideFile").at(-1)).toMatchObject({
      live: at(CY),
    });
  });
});

describe("T-M5-170 Accept waits for the first 20 (HC6)", () => {
  test("until the last of them is in", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(3)) } });
    const holds = [1, 2, 3].map(() => hold(s, "memory.outsideFile"));
    await openUser();
    for (const h of holds) {
      isAccept(c("HC-10"));
      await h.release();
    }
    expect(beside()).toBe(HC15);
    expect(off(accept())).toBe(false);
    nothingSent(s);
  });

  test("two fail: Try again beside Accept reads those two, in turn", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(22)) } });
    failsAt(s, 3, refuse("notReady"));
    failsAt(s, 7, refuse("busy"));
    await openUser();
    isAccept(c("LD-3"));
    expect(off(undo())).toBe(false);
    const both = [3, 7].map((i) => must(files(22)[i]).path);
    s.w.diff = (p) => {
      if (p === both[1]) {
        throw refuse("busy");
      }
      return OFILE();
    };
    s.fr.calls.length = 0;
    const h = hold(s, "memory.outsideFile");
    await tap(again());
    expect(paths(s)).toHaveLength(1);
    await h.release();
    expect(paths(s)).toEqual(both);
    isAccept(c("LD-3"));
    s.w.diff = () => OFILE();
    await tap(btn(c("LD-5"), fileAt(7)));
    expect(off(accept())).toBe(false);
    nothingSent(s);
  });

  test("a new change lifts it, once its own are in", async () => {
    const s = await open5({ status: HELD });
    failsAt(s, 1, refuse("busy"));
    await openUser();
    s.w.diff = () => OFILE();
    s.w.change = OCH(OCH_A, { live: at(CY) });
    await stat(s, cy);
    expect(off(accept())).toBe(false);
  });

  test("a later change that fails doesn't turn it off", async () => {
    const s = await withFiles(23);
    failsAt(s, 21, refuse("busy"));
    await tap(foldOf(fileAt(21)));
    shows(fileAt(21), c("LD-3"));
    expect(off(accept())).toBe(false);
  });
});

describe("T-M5-171 where things stand on the card (LO2, LO5)", () => {
  test("in the order of the page", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", refuse("busy"));
    await openUser();
    s.w.change = OCH(OCH_A, { live: at(CY) });
    await stat(s, cy);
    inOrder(card(), [
      c("HC-1"),
      c("HC-21"),
      c("HC-2"),
      c("HC-3"),
      c("HC-17"),
      titleOf(U1),
      "Tried and set aside",
      c("HC-21"),
      c("HC-17"),
      c("HC-19"),
      c("HC-17", {}, 1),
    ]);
    expect(text(card()).endsWith(`${c("HC-19")}${c("HC-17", {}, 1)}`)).toBe(
      true,
    );
  });

  test("the bar at the bottom is a named group", async () => {
    const s = await held();
    expect(bar().getAttribute("role")).toBe("group");
    expect(bar().getAttribute("aria-label")).toBe(c("HC-1"));
    await stat(s, UNAV("ioFailed"));
    expect(bar().getAttribute("role")).toBe("group");
    expect(bar().getAttribute("aria-label")).toBe(c("UN-1"));
    inOrder(
      bar(),
      [0, 1, 2].map((n) => c("UN-13", {}, n)),
    );
  });

  const eight = Array.from({ length: 8 }, (_, i) =>
    PROB("notCanonical", { path: `user/nodes/p${String(i)}.md` }),
  );
  test.each([0, 7])(
    "eight problems and %i more: five, then the rest in place",
    async (more) => {
      const s = await held({ world: { problems: eight, problemsMore: more } });
      expect(block().querySelectorAll("li")).toHaveLength(5);
      shows(block(), c("PB-60", { n: 3 }));
      expect(beside()).toContain(c("PB-60", { n: 7 + more }));
      s.fr.calls.length = 0;
      await tap(btn(c("HC-9b"), block()));
      expect(block().querySelectorAll("li")).toHaveLength(8);
      expect(s.fr.calls).toHaveLength(0);
      expect(named(block(), c("HC-9b"))).toHaveLength(0);
      if (more > 0) {
        inOrder(block(), ["p7.md", c("PB-60", { n: more })]);
      } else {
        hides(block(), "more problem");
      }
      expect(beside()).toContain(c("PB-60", { n: 7 + more }));
    },
  );
});

describe("T-M5-172 to the end of the change (HC7, HC9, HC10)", () => {
  let top = 5000;
  function layout(): void {
    top = 5000;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
      function (this: Element) {
        const is = this.matches("[data-accept]");
        return new DOMRect(0, is ? top : 0, 600, is ? 30 : 700);
      },
    );
  }
  const toEnd = () => named(memory(), c("HC-33"));
  const scroll = (to: number) =>
    user(() => {
      top = to;
      fireEvent.scroll(must(memory().querySelector(".settings-scroll")));
    });

  test("it stands beside Undo while Accept is further down, and accepts nothing", async () => {
    layout();
    const s = await held();
    expect(must(toEnd()[0]).closest(".save-bar")).toBe(bar());
    for (const [to, there] of [
      [300, 0],
      [-900, 0],
      [300, 0],
      [5000, 1],
    ] as const) {
      await scroll(to);
      expect(toEnd(), String(to)).toHaveLength(there);
    }
    const went = vi.fn();
    Element.prototype.scrollIntoView = went;
    focus(h1());
    const b = must(toEnd()[0]);
    await user(() => {
      fireEvent.click(b, { detail: 1 });
    });
    expect(went).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(h1());
    focus(b);
    await press("Enter");
    expect(went).toHaveBeenCalledTimes(2);
    expect(card().contains(document.activeElement)).toBe(true);
    expect(document.activeElement).not.toBe(accept());
    await press("Enter");
    nothingSent(s);
  });

  test("with Accept off too, and beside a fresh start", async () => {
    layout();
    await held({ world: { problems: [PROB("notCanonical")] } });
    expect(toEnd()).toHaveLength(1);
    cleanup();
    await held({
      status: HELD0,
      world: { change: OCH(files(3), { last: null }) },
    });
    expect(must(toEnd()[0]).parentElement).toBe(
      btn(c("UN-13", {}, 1), bar()).parentElement,
    );
  });
});

test("T-M5-173 an added line that starts with a sign keeps its own (HC4)", async () => {
  await held({
    world: {
      change: OCH(files(1)),
      diff: () => OFILE([{ op: "add", text: "- old" }]),
    },
  });
  expect(text(fileAt(0).querySelector(".memory-diff"))).toBe("+ - old");
});

describe("T-M5-191 a change that can't be read at all (HC4, HC6)", () => {
  const PATH = must(files(25)[4]).path;
  const words = c("PB-86", { path: PATH });
  async function fifth(): Promise<S5> {
    const s = await open5({ status: HELD, world: { change: OCH(files(25)) } });
    failsAt(s, 4, refuse("outsideUnreadable", { path: PATH }));
    return s;
  }

  test("its row says so with no Try again, and Accept stays off", async () => {
    const s = await fifth();
    await openUser();
    shows(fileAt(4), words);
    hides(fileAt(4), c("LD-3"));
    expect(named(fileAt(4), c("LD-5"))).toHaveLength(0);
    shows(fileAt(5), "+ new line");
    isAccept(words);
    expect(named(decide(), c("LD-5"))).toHaveLength(0);
    expect(off(undo())).toBe(false);
    await tap(foldOf(fileAt(4)));
    await tap(foldOf(fileAt(4)));
    isAccept(words);
    s.w.diff = () => OFILE();
    s.w.change = OCH(files(25), { live: at(CY) });
    await stat(s, cy);
    expect(off(accept())).toBe(false);
  });

  test("another one busy: only that one can be read again", async () => {
    const s = await fifth();
    failsAt(s, 6, refuse("busy"));
    await openUser();
    isAccept(words);
    expect(named(decide(), c("LD-5"))).toHaveLength(0);
    s.w.diff = () => OFILE();
    s.fr.calls.length = 0;
    await tap(btn(c("LD-5"), fileAt(6)));
    expect(paths(s)).toHaveLength(1);
    isAccept(words);
  });

  test("a later one turns Accept off when opened, and a new check doesn't bring it back", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(25)) } });
    failing(s, "memory.checkOutside", refuse("busy"));
    const { path } = must(files(25)[22]);
    failsAt(s, 22, refuse("outsideUnreadable", { path }));
    await openUser();
    expect(off(accept())).toBe(false);
    await tap(foldOf(fileAt(22)));
    isAccept(c("PB-86", { path }));
    working(s, "memory.checkOutside");
    await tap(checkAgain());
    isAccept(c("PB-86", { path }));
  });

  test("one that Show more added does too", async () => {
    const s = await open5({ status: HELD });
    s.w.change = OCH(files(23));
    parts(s, 21, 2);
    const { path } = must(files(23)[22]);
    failsAt(s, 22, refuse("outsideUnreadable", { path }));
    await openUser();
    await tap(showMore());
    expect(off(accept())).toBe(false);
    await tap(foldOf(fileAt(22)));
    isAccept(c("PB-86", { path }));
  });
});

describe("T-M5-192 the check doesn't wait for the changes (HC5, HC6)", () => {
  test("it goes out once the list is on screen, and never before", async () => {
    const s = await open5({ status: HELD });
    const list = hold(s, "memory.outsideChange");
    const first = hold(s, "memory.outsideFile");
    await openUser();
    expect(sent(s, "memory.checkOutside")).toHaveLength(0);
    expect(paths(s)).toHaveLength(0);
    await list.release();
    expect(sent(s, "memory.checkOutside")).toHaveLength(1);
    isAccept(c("HC-10"));
    hides(card(), HC15);
    await first.release();
    expect(beside()).toBe(HC15);
    expect(off(accept())).toBe(false);
  });

  test("it couldn't run while the changes are read: said at the top alone", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", refuse("busy"));
    const first = hold(s, "memory.outsideFile");
    await openUser();
    isAccept(c("HC-10"));
    expect(count(c("HC-17"))).toBe(1);
    await first.release();
    expect(beside()).toBe(c("HC-17"));
    expect(count(c("HC-17"))).toBe(2);
  });

  test("problems show at once, and the reading goes on", async () => {
    const s = await open5({
      status: HELD,
      world: { problems: [PROB("notCanonical")] },
    });
    const first = hold(s, "memory.outsideFile");
    await openUser();
    shows(card(), c("HC-16"));
    await first.release();
    expect(paths(s)).toHaveLength(OCH_A.length);
  });

  test("a change that was cut counts as read; more of it turns Accept off only when it can't be read", async () => {
    const s = await held({
      world: { diff: () => OFILE(undefined, { cut: true }) },
    });
    shows(fileAt(0), c("HC-23"));
    expect(off(accept())).toBe(false);
    const more = () => btn(c("HC-9b", {}, 1), fileAt(0));
    const h = hold(s, "memory.outsideFile");
    await tap(more());
    expect(off(accept())).toBe(false);
    await h.fail(refuse("busy"));
    expect(off(accept())).toBe(false);
    const { path } = must(OCH_A[0]);
    failing(s, "memory.outsideFile", refuse("outsideUnreadable", { path }));
    await tap(more());
    isAccept(c("PB-86", { path }));
  });
});
