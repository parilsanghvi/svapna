// @vitest-environment jsdom
// A memory's page, its versions and the deleted list (m5-memory-view-tests.md T-M5-39 to 47, 49, 50, 174).
import { describe, expect, test, vi } from "vitest";
import type { MemoryRefState } from "../generated/MemoryRefState";
import type { MemoryVersion } from "../generated/MemoryVersion";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  H1,
  NFULL,
  P1,
  P2,
  P3,
  POLITE,
  REF,
  type S5,
  U1,
  UH,
  USER,
  btn,
  dated,
  commit,
  failing,
  focus,
  forget,
  graph,
  h1,
  hides,
  hold,
  inOrder,
  inside,
  item,
  labels,
  links,
  memory,
  must,
  named,
  node,
  nothingSent,
  off,
  open as linkTo,
  open5,
  openMemory,
  openP,
  openUser,
  refuse,
  section,
  sent,
  shows,
  tap,
  text,
  titleOf,
  useM5Env,
  version,
  working,
} from "./m5-fixtures";

useM5Env(["open_url"]);

const nd1 = (at: number) => c("ND-1", {}, at);
const list1 = (root: ParentNode) => must(root.querySelector("ul"));
const back = () => tap(btn(c("PG-7")));
const items = (s: Element): HTMLElement[] =>
  Array.from(list1(s).children) as HTMLElement[];
const history = () => section(nd1(7));
const lines = () => items(history());
const openVersion = (at = 1) =>
  tap(must(must(lines()[at]).querySelector("button")));
const details = async () => {
  const b = btn(nd1(8));
  await tap(b);
  return must(must(b.closest("section")).querySelector("dl"));
};
const facts = (dl: Element): Record<string, string> =>
  Object.fromEntries(
    Array.from(dl.querySelectorAll("dt")).map((dt) => [
      text(dt),
      text(dt.nextElementSibling),
    ]),
  );
const headMarks = () =>
  Array.from(
    must(memory().querySelector("header")).querySelectorAll(".memory-mark"),
  ).map(text);

async function openA1(s: S5): Promise<void> {
  expect(s.w).toBeDefined();
  await openP();
  await openMemory(A1);
}

describe("T-M5-39 every field is on the page (ND1, ND9)", () => {
  test("the order, the labels and the marks", async () => {
    const s = await open5();
    s.w.nodes.set(A1, NFULL);
    await openA1(s);
    expect(labels()).toEqual([0, 1, 2, 3, 4, 6, 7].map(nd1));
    expect(text(h1())).toBe(titleOf(A1));
    inOrder(memory(), [
      titleOf(A1),
      "alpha",
      c("TR-1", {}, 2),
      nd1(0),
      NFULL.summary,
      nd1(1),
      NFULL.openWhen,
      nd1(2),
      "Use pnpm for every install.",
      nd1(3),
      nd1(4),
      "package.json",
      nd1(6),
      "please use pnpm",
      nd1(7),
      nd1(8),
    ]);
    expect(headMarks()[0]).toBe("alpha");
    await openUser();
    await openMemory(U1);
    expect(headMarks()).toEqual([
      c("TR-1", {}, 1),
      c("TR-3"),
      c("TR-4"),
      c("TR-6"),
    ]);
  });

  test("Details, closed at first, holds the rest", async () => {
    const s = await open5();
    await openA1(s);
    hides(memory(), A1, c("ND-15", {}, 0));
    const shown = facts(await details());
    expect(shown).toMatchObject({
      [c("ND-15", {}, 0)]: A1,
      [c("ND-15", {}, 1)]: c("ND-60", {}, 1),
      [c("ND-15", {}, 2)]: c("TR-1", {}, 2),
      [c("ND-15", {}, 3)]: c("ND-59"),
      [c("ND-15", {}, 8)]: c("ND-56"),
    });
    expect(shown[c("ND-15", {}, 6)]).toBe(dated("2026-11-30T22:15"));
    expect(shown[c("ND-15", {}, 7)]).toBe(dated("2026-12-04T17:40"));
    expect(shown).not.toHaveProperty(c("ND-15", {}, 4));
    expect(shown).not.toHaveProperty(c("ND-15", {}, 5));
  });

  test("a memory svapna wrote names its model and dream version; a protected one says why", async () => {
    const s = await open5();
    s.w.nodes.set(A1, NFULL);
    await openA1(s);
    expect(facts(await details())).toMatchObject({
      [c("ND-15", {}, 3)]: c("ND-59", {}, 1),
      [c("ND-15", {}, 4)]: "example-model",
      [c("ND-15", {}, 5)]: "logic-7",
    });
    await openUser();
    await openMemory(U1);
    expect(facts(await details())).toMatchObject({
      [c("ND-15", {}, 1)]: c("ND-60"),
      [c("ND-15", {}, 8)]: c("ND-16"),
    });
  });
});

const formatted = () => btn(c("ND-2"));
const written = () => btn(c("ND-2", {}, 1));
const isOn = (b: Element) => b.getAttribute("aria-pressed") === "true";
const block = () => memory().querySelector("pre.memory-written");

describe("T-M5-40 the body and its switch (ND2)", () => {
  test("Formatted first; As written is the stored text", async () => {
    const s = await open5();
    const body = "One **two**\n\n- three\n  - four\n";
    s.w.nodes.set(A1, node(A1, { body }));
    await openA1(s);
    expect([isOn(formatted()), isOn(written())]).toEqual([true, false]);
    expect(memory().querySelector(".memory-body strong")).not.toBeNull();
    await tap(written());
    expect([isOn(formatted()), isOn(written())]).toEqual([false, true]);
    expect(must(block()).textContent).toBe(body);
    await tap(formatted());
    expect(block()).toBeNull();
  });

  test("an empty body says so, with no switch", async () => {
    const s = await open5();
    s.w.nodes.set(A1, node(A1, { body: "" }));
    await openA1(s);
    shows(section(nd1(2)), c("ND-5"));
    expect(named(memory(), c("ND-2"))).toHaveLength(0);
  });

  test("one that can't be formatted opens as written, right after one that could", async () => {
    const s = await open5();
    s.w.nodes.set(UH, node(UH, { body: "<b>raw</b>\n" }));
    await openA1(s);
    expect(block()).toBeNull();
    await tap(must(must(links(0)[0]).querySelector("button")));
    expect(must(block()).textContent).toBe("<b>raw</b>\n");
    expect(off(formatted())).toBe(true);
    shows(section(nd1(2)), c("ND-4"));
  });
});

describe("T-M5-41 links both ways (ND3, ES9)", () => {
  test("the three lists", async () => {
    const s = await open5();
    await openA1(s);
    expect(links(0).map(text)).toEqual([titleOf(UH)]);
    expect(links(1).map(text)).toEqual([titleOf(A2)]);
    await tap(must(must(links(1)[0]).querySelector("button")));
    const from = links(2).map(text);
    expect(from).toHaveLength(2);
    expect(from.find((t) => t.startsWith(titleOf(H1)))).toContain(c("ND-57"));
    expect(from.find((t) => t.startsWith(titleOf(A1)))).toContain(
      c("ND-57", {}, 1),
    );
    expect(headMarks()).not.toContain(c("TR-6"));
    const conflicts = must(
      Array.from(memory().querySelectorAll("h3")).find(
        (h) => text(h) === c("ND-6", {}, 1),
      ),
    ).nextElementSibling;
    expect(text(conflicts)).toBe(c("ND-8"));
  });

  test("each root is svapna's own words, with its project's name", async () => {
    const s = await open5();
    s.w.linkedFrom.set(U1, [
      { from: { scope: USER, id: "root" }, rel: "open" },
      {
        from: { scope: P1, id: "root", projectPath: "C:\\work\\alpha" },
        rel: "open",
      },
      {
        from: { scope: P2, id: "root", projectPath: "C:\\work\\beta" },
        rel: "open",
      },
    ]);
    await openUser();
    await openMemory(U1);
    const all = links(2);
    expect(all).toHaveLength(3);
    for (const li of all) {
      expect(text(li).startsWith(c("ND-7"))).toBe(true);
      expect(li.querySelector("button")).toBeNull();
      expect(text(li.querySelector(".stand-in"))).toBe(c("ND-7"));
    }
    hides(must(all[0]), "alpha", "beta");
    shows(must(all[1]), "alpha");
    shows(must(all[2]), "beta");
    expect(headMarks()).toContain(c("TR-6"));
  });

  test("a link from another project opens there; one with no folder shows PG-9", async () => {
    const s = await open5();
    s.w.linkedFrom.set(U1, [
      {
        from: {
          scope: P3,
          id: "4g6h8j2k",
          title: "Gamma one",
          projectPath: "C:\\work\\gamma",
        },
        rel: "open",
      },
      {
        from: {
          scope: { kind: "project", projectId: "p9" },
          id: "5m7n9p3q",
          title: "Lost",
        },
        rel: "conflicts",
      },
    ]);
    await openUser();
    await openMemory(U1);
    expect(headMarks()).not.toContain(c("TR-6"));
    shows(must(links(2)[0]), "gamma");
    shows(must(links(2)[1]), c("PG-9"));
    await tap(btn("Gamma one"));
    expect(sent(s, "memory.node").at(-1)).toEqual({
      scope: P3,
      id: "4g6h8j2k",
    });
    expect(headMarks()[0]).toBe("gamma");
  });
});

const refs = () => items(section(nd1(4)));
const states = (at: number): string[] =>
  Array.from(must(refs()[at]).querySelectorAll(".memory-state")).map(text);

type Row = [string, Partial<MemoryRefState>, string[], 0 | 1];
const main = { branch: "main" };
const ROWS: Row[] = [
  ["found at the tip", {}, [c("ND-21", main)], 0],
  ["found at the tip, with its symbol", {}, [c("ND-21", main)], 1],
  [
    "no tip, found at its commit",
    { tip: null, atTip: "none" },
    [c("ND-21", {}, 1)],
    0,
  ],
  [
    "no tip, its symbol found",
    { tip: null, atTip: "none" },
    [c("ND-21", {}, 1)],
    1,
  ],
  [
    "no tip, and not at its commit",
    { tip: null, atTip: "none", atCommit: "pathMissing" },
    [c("ND-22", {}, 1)],
    0,
  ],
  [
    "gone from the tip",
    { stale: true, atTip: "pathMissing" },
    [c("ND-22", main)],
    0,
  ],
  [
    "its symbol gone from the tip",
    { stale: true, symbol: "missing" },
    [c("ND-23", { ...main, name: "Run-Tests" })],
    1,
  ],
  [
    "no tip, its symbol gone",
    { stale: true, tip: null, atTip: "none", symbol: "missing" },
    [c("ND-23", { name: "Run-Tests" }, 1)],
    1,
  ],
  [
    "commit gone, and gone from the tip",
    {
      stale: true,
      commitGone: true,
      atCommit: "commitMissing",
      atTip: "pathMissing",
    },
    [c("ND-22", main), c("ND-24")],
    0,
  ],
  [
    "commit gone, found at the tip",
    { commitGone: true, atCommit: "commitMissing" },
    [c("ND-21", main), c("ND-24")],
    0,
  ],
  [
    "commit gone, no tip",
    {
      commitGone: true,
      tip: null,
      atTip: "none",
      atCommit: "commitMissing",
    },
    [c("ND-24")],
    0,
  ],
  [
    "commit gone, no tip, with a symbol",
    {
      commitGone: true,
      tip: null,
      atTip: "none",
      atCommit: "commitMissing",
      symbol: "unchecked",
      cause: "commitMissing",
    },
    [c("ND-24")],
    1,
  ],
];
const unchecked = (cause: string, patch: Partial<MemoryRefState> = {}) => ({
  atCommit: "unchecked" as const,
  atTip: "unchecked" as const,
  symbol: "unchecked" as const,
  cause: cause as never,
  ...patch,
});
const CAUSES: [string, string][] = [
  ["noCheckout", c("ND-25")],
  ["mismatched", c("ND-25")],
  ["notGit", c("ND-26")],
  ["gitMissing", c("ND-27")],
  ["gitTooOld", c("ND-27")],
  ["partialClone", c("ND-28")],
  ["noDefaultBranch", c("ND-29")],
  ["timedOut", c("ND-30")],
  ["cancelled", c("ND-30")],
  ["gitFailed", c("ND-30")],
  ["somethingNew", c("ND-30")],
  ["invalid", c("ND-31")],
];

describe("T-M5-42 a code reference's state (ND4)", () => {
  test("its path, name, branch and commit, and a copy button that opens nothing", async () => {
    const s = await open5();
    await openA1(s);
    const wrote = vi.fn(() => Promise.resolve());
    Object.assign(navigator, { clipboard: { writeText: wrote } });
    inOrder(must(refs()[0]), [
      c("ND-9"),
      "package.json",
      c("ND-9", {}, 2),
      "main",
      c("ND-9", {}, 3),
      "9d36957",
    ]);
    hides(must(refs()[0]), "9d36957a", c("ND-9", {}, 1));
    inOrder(must(refs()[1]), [c("ND-9", {}, 1), "Run-Tests"]);
    const before = s.fr.calls.length;
    await tap(must(must(refs()[1]).querySelector("button")));
    expect(wrote).toHaveBeenCalledWith("scripts/ci.ps1");
    expect(s.fr.calls).toHaveLength(before);
  });

  test("while it is checked", async () => {
    const s = await open5();
    await openP();
    const h = hold(s, "memory.checkCodeRefs");
    await openMemory(A1);
    expect([states(0), states(1)]).toEqual([[c("ND-20")], [c("ND-20")]]);
    await h.release();
    expect(states(0)).toEqual([c("ND-21", main)]);
  });

  test.each(ROWS)("%s", async (_, patch, wanted, at) => {
    const s = await open5();
    s.w.refs = [REF(A1, 0), REF(A1, 1)];
    s.w.refs[at] = REF(A1, at, patch);
    await openA1(s);
    expect(states(at)).toEqual(wanted);
    expect(states(1 - at)).toEqual([c("ND-21", main)]);
  });

  test.each(CAUSES)(
    "unchecked by %s, and with its commit gone",
    async (cause, words) => {
      const s = await open5();
      s.w.refs = [
        REF(A1, 0, unchecked(cause)),
        REF(A1, 1, unchecked(cause, { commitGone: true })),
      ];
      await openA1(s);
      expect(states(0)).toEqual([words]);
      expect(states(1)).toEqual([words, c("ND-24")]);
      expect(named(memory(), c("ND-30", {}, 1))).toHaveLength(
        words === c("ND-30") ? 1 : 0,
      );
    },
  );

  test.each([
    ["timedOut", c("ND-30")],
    ["partialClone", c("ND-28")],
  ])(
    "the file is there and its name unchecked by %s: never found",
    async (cause, words) => {
      const s = await open5();
      s.w.refs = [
        REF(A1, 0),
        REF(A1, 1, { symbol: "unchecked", cause: cause as never }),
      ];
      await openA1(s);
      expect(states(1)).toEqual([words]);
    },
  );

  test("not checked yet reads as not checked this time", async () => {
    const s = await open5();
    s.w.refs = [REF(A1, 0), REF(A1, 1, { symbol: "notCheckedYet" })];
    await openA1(s);
    expect(states(1)).toEqual([c("ND-30")]);
  });

  test.each([
    ["refs/heads/feat/x", "feat/x"],
    ["refs/remotes/origin/main", "origin/main"],
  ])("the branch is the one checked: %s", async (ref, shown) => {
    const s = await open5();
    s.w.tips = [{ ref, commit: commit("7b") }];
    await openA1(s);
    expect(states(0)).toEqual([c("ND-21", { branch: shown })]);
    hides(memory(), "refs/");
  });

  test("states go by index, in any order", async () => {
    const s = await open5();
    s.w.refs = [REF(A1, 1, { stale: true, symbol: "missing" }), REF(A1, 0)];
    await openA1(s);
    expect(states(0)).toEqual([c("ND-21", main)]);
    expect(states(1)).toEqual([c("ND-23", { ...main, name: "Run-Tests" })]);
  });
});

describe("T-M5-43 the page's check never blocks anything (ND4, PB5, KB5)", () => {
  test.each([
    ["notReady", refuse("notReady")],
    ["busy", refuse("busy")],
    ["-32603", inside()],
  ])(
    "fails as a whole by %s: each says so, and one press asks again",
    async (_, e) => {
      const s = await open5();
      await openP();
      failing(s, "memory.checkCodeRefs", e);
      await openMemory(A1);
      expect([states(0), states(1)]).toEqual([[c("ND-30")], [c("ND-30")]]);
      await tap(btn(c("ND-2", {}, 1)));
      expect(block()).not.toBeNull();
      working(s, "memory.checkCodeRefs");
      s.fr.calls.length = 0;
      await tap(btn(c("ND-30", {}, 1)));
      expect(sent(s, "memory.checkCodeRefs")).toEqual([
        expect.objectContaining({ id: A1 }),
      ]);
      expect(states(0)).toEqual([c("ND-21", main)]);
    },
  );

  test.each([
    ["found", {}, c("TR-13b")],
    [
      "one out of date",
      { stale: true, atTip: "pathMissing" },
      c("TR-13b", { n: 1 }, 1),
    ],
    [
      "one gone with no branch",
      { tip: null, atTip: "none", atCommit: "pathMissing" },
      c("TR-13b", { n: 1 }, 1),
    ],
    ["one still unchecked", unchecked("timedOut"), c("TR-13")],
    ["one with nothing to check", unchecked("partialClone"), c("TR-13")],
  ])("after a press its end is said once: %s", async (_, patch, said) => {
    const s = await open5();
    await openP();
    failing(s, "memory.checkCodeRefs", refuse("busy"));
    await openMemory(A1);
    working(s, "memory.checkCodeRefs");
    s.w.refs = [REF(A1, 0, patch as never), REF(A1, 1)];
    forget();
    const b = btn(c("ND-30", {}, 1));
    focus(b);
    await tap(b);
    expect(POLITE()).toEqual([said]);
    expect(ASSERT()).toEqual([]);
    const still = named(memory(), c("ND-30", {}, 1))[0];
    expect(document.activeElement).toBe(still ?? h1());
  });

  test("by itself it says nothing", async () => {
    const s = await open5();
    s.w.refs = [REF(A1, 0, { stale: true, atTip: "pathMissing" }), REF(A1, 1)];
    await openP();
    forget();
    await openMemory(A1);
    expect(POLITE()).toEqual([titleOf(A1)]);
  });
});

const WORDS: [Partial<MemoryVersion>, string][] = [
  [{ state: "unreadable" }, c("ND-52")],
  [{ state: "unreadable", outside: true }, c("ND-52")],
  [{ outside: true }, c("ND-40")],
  [{ outside: true, state: "removed" }, c("ND-41")],
  [{ actor: "dream" }, c("ND-51")],
  [{ actor: "svapna" }, c("ND-51")],
  [{ actor: "somethingNew" as never }, c("ND-51")],
  [{ action: "create" }, c("ND-42")],
  [{ action: "create", own: false }, c("ND-43")],
  [{ action: "edit" }, c("ND-44")],
  [{ action: "pin" }, c("ND-45")],
  [{ action: "relink" }, c("ND-46")],
  [{ action: "delete", state: "removed" }, c("ND-47")],
  [{ action: "delete", own: false }, c("ND-48")],
  [{ action: "restore" }, c("ND-49")],
  [{ action: "restore", own: false }, c("ND-50")],
  [{ action: "acknowledge" }, c("ND-58")],
  [{ actor: "dream", action: "dream" }, c("ND-51")],
  [{ action: "undo" }, c("ND-58")],
  [{ action: "somethingNew" as never }, c("ND-58")],
];

describe("T-M5-44, 45 what happened, in words, and which open (ND6, ND7a)", () => {
  test("each version's words, with its time", async () => {
    const versions = WORDS.map(([patch], i) =>
      version(String(10 + i), {
        at: `2026-11-${String(28 - i).padStart(2, "0")}T18:00:00Z`,
        ...patch,
      }),
    );
    const s = await open5({ world: { history: versions } });
    await openA1(s);
    await tap(btn(c("HC-9b"), history()));
    expect(lines()).toHaveLength(WORDS.length);
    WORDS.forEach(([patch, words], i) => {
      const li = must(lines()[i]);
      expect(text(li)).toContain(
        dated(`2026-11-${String(28 - i).padStart(2, "0")}T13:00`),
      );
      expect(text(li).endsWith(words), text(li)).toBe(true);
      expect(li.querySelector("button") !== null).toBe(
        (patch.state ?? "present") === "present",
      );
      if (patch.own === false) {
        for (const id of ["ND-42", "ND-47", "ND-49"] as const) {
          expect(text(li)).not.toContain(c(id));
        }
      }
      if (patch.outside === true) {
        expect(text(li)).not.toMatch(/\bYou\b/);
      }
    });
  });

  test("a version with no time says only that it can't be read", async () => {
    const bare: MemoryVersion = {
      commit: commit("b2"),
      own: true,
      outside: false,
      state: "unreadable",
    };
    const s = await open5({
      world: { history: [version("b3"), bare, version("b1")] },
    });
    await openA1(s);
    expect(text(must(lines()[1]))).toBe(c("ND-52"));
    hides(history(), "1970", "Invalid");
  });
});

const many = (n: number) =>
  Array.from({ length: n }, (_, i) => version(String(100 + i).slice(1)));

describe("T-M5-174 long lists on a memory's page (LO5)", () => {
  const show = c("HC-9b");
  async function leading(n: number): Promise<S5> {
    const s = await open5();
    const id = (i: number) => `f${String(i).padStart(7, "0")}`;
    const all = Array.from({ length: n }, (_, i) =>
      item(id(i), `Under ${String(i)}`),
    );
    const top = item(H1, "Top", {
      kind: "index",
      links: linkTo(...all.map((x) => x.id)),
    });
    s.setGraph(graph(P1, linkTo(H1), [top, ...all]));
    await openP();
    await openMemory2("Top");
    return s;
  }
  const openMemory2 = async (title: string) => {
    const r = must(
      Array.from(memory().querySelectorAll(".tree-row .memory-name")).find(
        (e) => text(e) === title,
      ),
    );
    await tap(r);
  };

  test.each([
    [20, 10],
    [11, 1],
  ])("Leads to with %i: ten, then the rest in place", async (n, more) => {
    const s = await leading(n);
    expect(links(0)).toHaveLength(10);
    const b = btn(show, section(nd1(3)));
    shows(must(b.parentElement), c("ND-12", { n: more }));
    s.fr.calls.length = 0;
    await tap(b);
    expect(links(0)).toHaveLength(n);
    expect(named(memory(), show)).toHaveLength(0);
    hides(memory(), c("ND-12", { n: more }));
    expect(s.fr.calls).toHaveLength(0);
  });

  test("ten: no button", async () => {
    await leading(10);
    expect(links(0)).toHaveLength(10);
    expect(named(memory(), show)).toHaveLength(0);
  });

  test("Linked from counts what the press reveals, then what the daemon left out", async () => {
    const s = await open5({ world: { linkedFromMore: 12 } });
    s.w.linkedFrom.set(
      A1,
      Array.from({ length: 200 }, (_, i) => ({
        from: {
          scope: P1,
          id: `g${String(i).padStart(7, "0")}`,
          title: `From ${String(i)}`,
        },
        rel: "open" as const,
      })),
    );
    await openA1(s);
    expect(links(2)).toHaveLength(10);
    shows(memory(), c("ND-12", { n: 190 }));
    hides(memory(), c("ND-12", { n: 202 }), c("ND-12", { n: 12 }));
    await tap(btn(show, section(nd1(3))));
    expect(links(2)).toHaveLength(200);
    inOrder(section(nd1(3)), ["From 199", c("ND-12", { n: 12 })]);
  });

  test.each([
    [25, false, 15],
    [11, false, 1],
    [200, true, 190],
  ])("history with %i, more %s", async (n, more, left) => {
    const s = await open5({ world: { history: many(n), historyMore: more } });
    await openA1(s);
    expect(lines()).toHaveLength(10);
    shows(history(), c("ND-12", { n: left }));
    hides(history(), c("ND-19"));
    await tap(btn(show, history()));
    expect(lines()).toHaveLength(n);
    expect(named(history(), show)).toHaveLength(0);
    expect(text(history()).endsWith(c("ND-19"))).toBe(more);
  });
});

describe("T-M5-46 an older version (ND7)", () => {
  test("its text at its commit, its time, and nothing about now", async () => {
    const s = await open5();
    s.w.version = NFULL;
    await openA1(s);
    s.fr.calls.length = 0;
    await openVersion();
    expect(sent(s, "memory.version")).toEqual([
      { scope: P1, id: A1, commit: commit("a1") },
    ]);
    expect(sent(s, "memory.checkCodeRefs")).toHaveLength(0);
    const when = c("ND-17", { time: "" }).replace(/\.$/, "").trim();
    inOrder(memory(), [when, dated("2026-11-30T22:15"), nd1(0)]);
    expect(labels()).toEqual([0, 1, 2, 3, 4, 6].map(nd1));
    hides(memory(), c("ND-6", {}, 2), c("ND-20"), c("ND-21", main));
    expect(facts(await details())).toMatchObject({
      [c("ND-15", {}, 4)]: "example-model",
      [c("ND-15", {}, 5)]: "logic-7",
    });
    shows(section(nd1(6)), "please use pnpm");
    nothingSent(s);
  });

  test("a link in either graph has its title; one in neither says so", async () => {
    const s = await open5();
    s.w.version = node(A1, { links: linkTo(A3, U1, "zzzzzzz9") });
    await openA1(s);
    await openVersion();
    expect(links(0).map(text)).toEqual([titleOf(A3), titleOf(U1), c("ND-18")]);
    expect(must(links(0)[2]).querySelector("button")).toBeNull();
  });

  test.each([
    ["one that would format", "plain words\n", true],
    ["one that formatting would cut", "<b>raw</b>\n", false],
  ])("a version from outside opens as written: %s", async (_, body, can) => {
    const s = await open5({
      world: {
        history: [
          version("a2"),
          version("a1", { outside: true, actor: "outside" as never }),
        ],
      },
    });
    s.w.version = node(A1, { body });
    await openA1(s);
    await openVersion();
    const at = section(nd1(2));
    if (can) {
      shows(at, c("ND-3"));
    } else {
      inOrder(at, [c("ND-3", {}, 1), c("ND-4")]);
    }
    expect(text(memory()).split("shown as written")).toHaveLength(2);
    expect(must(block()).textContent).toBe(body);
    expect(off(formatted())).toBe(!can);
    expect(text(at).includes(c("ND-4"))).toBe(!can);
    if (can) {
      await tap(formatted());
      expect(block()).toBeNull();
      shows(section(nd1(2)), c("ND-3"));
    }
  });

  test("one from outside with no text still says whose it is", async () => {
    const s = await open5({
      world: { history: [version("a2"), version("a1", { outside: true })] },
    });
    s.w.version = node(A1, { body: "" });
    await openA1(s);
    await openVersion();
    shows(section(nd1(2)), c("ND-5"), "Not written by svapna");
  });
});

test.each([
  ["userTyped", c("ND-55")],
  ["userPasted", c("ND-55", {}, 1)],
  ["repo", c("ND-55", {}, 2)],
  ["toolOutput", c("ND-55", {}, 3)],
  ["somethingNew", c("ND-55", {}, 4)],
  ["userReply", c("ND-55", {}, 5)],
  ["harnessFact", c("ND-55", {}, 6)],
])("T-M5-47 evidence from %s (ND8)", async (source, words) => {
  const s = await open5();
  s.w.nodes.set(A1, {
    ...NFULL,
    evidence: NFULL.evidence.map((e) => ({ ...e, source: source as never })),
  });
  await openA1(s);
  const shown = facts(must(section(nd1(6)).querySelector("dl")));
  expect(shown).toEqual({
    [c("ND-54")]: dated("2026-11-30"),
    [c("ND-54", {}, 1)]: words,
    [c("ND-54", {}, 2)]: "alpha",
    [c("ND-54", {}, 3)]: "please use pnpm",
    [c("ND-54", {}, 4)]: "f".repeat(64),
  });
});

test("T-M5-47 no evidence, no label", async () => {
  const s = await open5();
  await openA1(s);
  expect(labels()).not.toContain(nd1(6));
});

const openDeleted = () => tap(btn(c("TR-14", {}, 3)));
const entries = () => items(must(memory().querySelector(".settings-inner")));
const foldAt = (at: number) =>
  must(must(entries()[at]).querySelector("button"));

describe("T-M5-49, 50 the deleted list (DL)", () => {
  test("its entries, each opening on its history, and a version from there", async () => {
    const s = await open5({
      world: {
        deleted: [
          { id: "3f5g7h9j", title: "Same", deleted: "2026-12-04T02:00:00Z" },
          { id: "6q8r2s4t", title: "Same", deleted: "2026-12-02T10:00:00Z" },
        ],
      },
    });
    await openP();
    await openDeleted();
    inOrder(memory(), [c("DL-1"), c("DL-4"), "Same", "Same"]);
    expect(entries()).toHaveLength(2);
    shows(must(entries()[0]), c("DL-5", { date: dated("2026-12-03") }));
    expect(foldAt(0).getAttribute("aria-expanded")).toBe("false");
    s.fr.calls.length = 0;
    await tap(foldAt(0));
    expect(sent(s, "memory.history")).toEqual([{ scope: P1, id: "3f5g7h9j" }]);
    shows(must(entries()[0]), c("ND-42"));
    expect(foldAt(1).getAttribute("aria-expanded")).toBe("false");
    expect(named(memory(), c("DL-5", { date: "" }, 1))).toHaveLength(1);
    await tap(must(must(entries()[0]).querySelector(".memory-history button")));
    expect(sent(s, "memory.version").at(-1)).toMatchObject({ id: "3f5g7h9j" });
    expect(named(memory(), c("ND-53", {}, 8))).toHaveLength(1);
    await back();
    expect(text(h1())).toBe(c("DL-1"));
    expect(foldAt(0).getAttribute("aria-expanded")).toBe("true");
  });

  const gone = (s: S5) => {
    failing(s, "memory.node", refuse("deletedMemory"));
    failing(s, "memory.history", refuse("deletedMemory"));
  };
  const entry = { id: A1, title: titleOf(A1), deleted: "2026-12-05T10:00:00Z" };

  async function byLink(s: S5): Promise<void> {
    await openP();
    await openMemory(A2);
    gone(s);
    working(s, "memory.history");
    s.fr.calls.length = 0;
    await tap(btn(titleOf(A1)));
  }

  test("opened by a link: that entry alone is open, with focus", async () => {
    const s = await open5();
    s.w.deleted = [...s.w.deleted, entry];
    await byLink(s);
    expect(entries()).toHaveLength(3);
    expect(
      [0, 1, 2].map((i) => foldAt(i).getAttribute("aria-expanded")),
    ).toEqual(["false", "false", "true"]);
    expect(document.activeElement).toBe(foldAt(2));
    expect(sent(s, "memory.deleted")).toHaveLength(1);
  });

  test("the list was cut: it is asked for by its id", async () => {
    const s = await open5({ world: { deletedMore: true } });
    const known = s.w.deleted;
    s.fr.on("memory.deleted", (p) => ({
      commit: s.w.status.commit,
      items: p.id === undefined ? known : [entry],
      more: p.id === undefined,
    }));
    await byLink(s);
    expect(sent(s, "memory.deleted").at(-1)).toEqual({ scope: P1, id: A1 });
    expect(sent(s, "memory.deleted")).toHaveLength(2);
    expect(text(must(document.activeElement).closest("li"))).toContain(
      titleOf(A1),
    );
    shows(memory(), c("DL-3"));
  });

  test("no entry at all: LD-6 alone", async () => {
    const s = await open5();
    await byLink(s);
    shows(memory(), c("LD-6"));
    expect(named(memory(), c("LD-6b"))).toHaveLength(0);
  });
});
