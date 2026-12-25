// @vitest-environment jsdom
// The memory list: tree, marks, code check, filter, keys and names (m5-memory-view-tests.md T-M5-31 to 37, 93, 94, 189, 190).
import { describe, expect, test } from "vitest";
import type { MemoryItem } from "../generated/MemoryItem";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  C1,
  C2,
  H1,
  OK,
  P1,
  P1_GRAPH,
  POLITE,
  REF,
  type S5,
  U1,
  U2,
  UH,
  USER,
  btn,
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
  links,
  marksAt,
  memory,
  memoryCalls,
  must,
  open as linkTo,
  open5,
  openMemory,
  openP,
  openRow,
  openUser,
  press,
  refuse,
  row,
  rowTitles,
  rows,
  sent,
  shows,
  stat,
  tap,
  text,
  titleAt,
  titleOf,
  toggle,
  useM5Env,
  working,
  write,
  open as opens,
} from "./m5-fixtures";

useM5Env();

const filterBox = (): HTMLTextAreaElement =>
  must(
    memory().querySelector<HTMLTextAreaElement>('[data-focus="memory-filter"]'),
  );
const tree = () => memory().querySelector('[role="tree"]');
const expanded = (r: Element) => r.getAttribute("aria-expanded");
const levels = () => rows().map((r) => Number(r.getAttribute("aria-level")));
const titles = (...ids: string[]) => ids.map(titleOf);
const KIND = { index: 0, userPreference: 1, projectConvention: 2 } as const;

const listOf = (items: MemoryItem[], ...root: string[]) =>
  graph(P1, linkTo(...root), items);

describe("T-M5-31 the tree from the top (TR1)", () => {
  test("root's links in order, closed, and each branch's own under it", async () => {
    await open5();
    await openP();
    expect(rowTitles()).toEqual(titles(H1, A1, U1));
    expect(rows().map(expanded)).toEqual(["false", "false", null]);
    await toggle(titleOf(H1));
    expect(rowTitles()).toEqual(titles(H1, A2, A3, A1, U1));
    await toggle(titleOf(A1));
    expect(rowTitles()).toEqual(titles(H1, A2, A3, A1, UH, U1));
    await toggle(titleOf(UH));
    expect(rowTitles()).toEqual(titles(H1, A2, A3, A1, UH, U2, U1));
    expect(levels()).toEqual([1, 2, 2, 1, 2, 3, 1]);
    for (const b of memory().querySelectorAll("button")) {
      expect(text(b)).not.toMatch(/\ball\b|everything|expand/i);
    }
  });

  test("a new order at the top is followed", async () => {
    const s = await open5();
    await openP();
    s.setGraph(graph(P1, linkTo(U1, A1, H1), P1_GRAPH.items, P1_GRAPH.linked));
    await stat(s, OK(C2));
    expect(rowTitles()).toEqual(titles(U1, A1, H1));
  });
});

describe("T-M5-32 linked twice, and a cycle (TR2, TR5)", () => {
  test("a memory with two parents shows under each, marked, and opens apart", async () => {
    await open5();
    await openP();
    await toggle(titleOf(H1));
    await toggle(titleOf(A2));
    const twice = rows().filter((r) => titleAt(r).textContent === titleOf(A3));
    expect(twice).toHaveLength(2);
    for (const r of twice) {
      expect(marksAt(r)).toContain(c("TR-6"));
      expect(marksAt(r)).not.toContain(c("TR-7"));
    }
    expect(marksAt(row(titleOf(A1)))).not.toContain(c("TR-6"));
  });

  test("a branch stops at a memory above it, whose page still opens", async () => {
    await open5();
    await openP();
    await toggle(titleOf(H1));
    await toggle(titleOf(A2));
    const again = row(titleOf(H1), 1);
    expect(marksAt(again)).toContain(c("TR-7"));
    expect(expanded(again)).toBeNull();
    expect(again.querySelector("[role=group], .tree-toggle svg")).toBeNull();
    focus(again);
    await press("Enter");
    expect(text(h1())).toBe(titleOf(H1));
  });

  test("the same memory's other row stays as it was", async () => {
    const s = await open5();
    const items = [
      item("aaaaaaa1", "First", { links: linkTo("aaaaaaa3") }),
      item("aaaaaaa2", "Second", { links: linkTo("aaaaaaa3") }),
      item("aaaaaaa3", "Both", { links: linkTo("aaaaaaa4") }),
      item("aaaaaaa4", "Under both"),
    ];
    s.setGraph(listOf(items, "aaaaaaa1", "aaaaaaa2"));
    await openP();
    await toggle("First");
    await toggle("Second");
    await toggle("Both", 0);
    expect(rowTitles()).toEqual([
      "First",
      "Both",
      "Under both",
      "Second",
      "Both",
    ]);
  });

  test("every memory can be reached", async () => {
    await open5();
    await openP();
    const seen = new Set<string>();
    for (;;) {
      for (const r of rows()) {
        seen.add(titleAt(r).textContent);
      }
      const closed = rows().find((r) => expanded(r) === "false");
      if (closed === undefined) {
        break;
      }
      await tap(must(closed.querySelector(".tree-toggle")));
    }
    expect([...seen].toSorted()).toEqual(
      titles(A1, A2, A3, H1, U1, U2, UH).toSorted(),
    );
  });

  test("random graphs with cycles: opening ends, all are reached, no row under itself unmarked", async () => {
    let seed = 0x5a5;
    const roll = (n: number) => {
      seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
      return (seed >> 8) % n;
    };
    const { treeRows, flatRows } = await import("../model/memory");
    for (let run = 0; run < 500; run += 1) {
      const n = 1 + roll(run % 10 === 0 ? 60 : 12);
      const id = (i: number) => String(i).padStart(8, "0");
      const to: string[][] = Array.from({ length: n }, () => []);
      for (let i = 1; i < n; i += 1) {
        must(to[roll(i)]).push(id(i));
      }
      for (let extra = roll(4); extra > 0; extra -= 1) {
        const from = must(to[roll(n)]);
        const target = id(roll(n));
        if (!from.includes(target)) {
          from.push(target);
        }
      }
      const items = to.map((l, i) =>
        item(id(i), id(i), { links: linkTo(...l) }),
      );
      const g = listOf(items, id(0));
      const opened = new Set<string>();
      const seen = new Set<string>();
      let left = 3000;
      for (;;) {
        const flat = flatRows(treeRows(g, opened));
        const closed = flat.filter((r) => r.state === "closed");
        for (const r of flat) {
          seen.add(r.item.id);
          const above = r.key.split(/[^0-9a-z]+/i).slice(0, -1);
          expect(above.includes(r.item.id)).toBe(r.state === "above");
        }
        left -= closed.length;
        if (closed.length === 0 || left < 0) {
          break;
        }
        for (const r of closed) {
          opened.add(r.key);
        }
      }
      expect(left < 0 || seen.size === n).toBe(true);
    }
  });
});

describe("T-M5-33 a row's marks (TR3, KB6)", () => {
  test("on a project's page and on the user page", async () => {
    await open5();
    await openP();
    expect(marksAt(row(titleOf(U1)))).toEqual([
      c("TR-1", {}, KIND.userPreference),
      c("TR-2"),
      c("TR-3"),
      c("TR-4"),
    ]);
    await toggle(titleOf(H1));
    expect(marksAt(row(titleOf(H1)))[0]).toBe(c("TR-1", {}, KIND.index));
    expect(marksAt(row(titleOf(A2)))).toEqual([
      c("TR-1", {}, KIND.projectConvention),
      c("TR-3"),
    ]);
    expect(marksAt(row(titleOf(A3)))).toEqual([c("TR-1", {}, 3), c("TR-6")]);
    await openUser();
    expect(marksAt(row(titleOf(U1)))).toEqual([
      c("TR-1", {}, KIND.userPreference),
      c("TR-3"),
      c("TR-4"),
    ]);
  });

  test.each([
    ["behavior", 4],
    ["aiFailure", 5],
  ])("a dream's own kind %s has its name (T-D3-67)", async (kind, at) => {
    const s = await open5();
    s.setGraph(listOf([item(A3, "By a dream", { kind: kind as never })], A3));
    await openP();
    expect(marksAt(row("By a dream"))[0]).toBe(c("TR-1", {}, at));
    hides(memory(), kind);
  });

  test("an unknown kind shows no raw name", async () => {
    const s = await open5();
    s.setGraph(
      listOf([item(A3, "Odd one", { kind: "somethingNew" as never })], A3),
    );
    await openP();
    hides(memory(), "somethingNew");
    shows(memory(), "Odd one");
  });

  test("a user memory's row opens it in the user scope, and Back is on that row", async () => {
    const s = await open5();
    await openP();
    await openMemory(U1);
    expect(sent(s, "memory.node").at(-1)).toEqual({ scope: USER, id: U1 });
    await tap(btn(c("PG-7")));
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    expect(document.activeElement).toBe(row(titleOf(U1)));
  });
});

const notChecked = () => text(memory()).includes(c("TR-13"));
const again = () => btn(c("TR-13", {}, 1));

describe("T-M5-34 out of date, and the check's line (TR3, TR8, KB5)", () => {
  test("while it runs, and with one reference stale", async () => {
    const s = await open5();
    const h = hold(s, "memory.checkCodeRefs");
    await openP();
    expect(text(memory()).split(c("TR-12"))).toHaveLength(2);
    hides(memory(), c("TR-5"));
    s.w.refs = [REF(A1, 0), REF(A1, 1, { stale: true, symbol: "missing" })];
    await h.release();
    hides(memory(), c("TR-12"), c("TR-13"));
    expect(rows().filter((r) => marksAt(r).includes(c("TR-5")))).toEqual([
      row(titleOf(A1)),
    ]);
  });

  test("nothing stale: no mark, no line; a gone commit alone is no mark", async () => {
    await open5({ world: { refs: [REF(A1, 0, { commitGone: true })] } });
    await openP();
    hides(memory(), c("TR-12"), c("TR-13"), c("TR-5"));
  });

  test.each([
    ["notReady", refuse("notReady")],
    ["busy", refuse("busy")],
    ["-32603", inside()],
  ])(
    "the check answers %s: TR-13 and a new check on the press",
    async (_, e) => {
      const s = await open5();
      failing(s, "memory.checkCodeRefs", e);
      await openP();
      expect(notChecked()).toBe(true);
      hides(memory(), c("TR-5"));
      working(s, "memory.checkCodeRefs");
      await tap(again());
      const asked = sent(s, "memory.checkCodeRefs");
      expect(asked).toHaveLength(2);
      expect(must(asked[1]).checkId).not.toBe(must(asked[0]).checkId);
      expect(notChecked()).toBe(false);
    },
  );

  test.each([
    "noCheckout",
    "mismatched",
    "notGit",
    "gitMissing",
    "gitTooOld",
    "partialClone",
    "noDefaultBranch",
    "timedOut",
    "cancelled",
    "gitFailed",
    "invalid",
  ])(
    "one reference unchecked by %s: TR-13 beside the others' marks",
    async (cause) => {
      await open5({
        world: {
          refs: [
            REF(A1, 0, { stale: true, atTip: "pathMissing" }),
            REF(A1, 1, {
              atCommit: "unchecked",
              atTip: "unchecked",
              symbol: "unchecked",
              cause: cause as never,
            }),
          ],
        },
      });
      await openP();
      expect(notChecked()).toBe(true);
      expect(marksAt(row(titleOf(A1)))).toContain(c("TR-5"));
    },
  );

  test("not checked yet is the only cause: no line", async () => {
    await open5({
      world: {
        refs: [REF(A1, 0), REF(A1, 1, { symbol: "notCheckedYet" })],
      },
    });
    await openP();
    expect(notChecked()).toBe(false);
  });

  const GONE = REF(A1, 0, {
    atCommit: "commitMissing",
    atTip: "none",
    symbol: "unchecked",
    cause: "commitMissing",
    commitGone: true,
  });
  test.each([
    ["alone", [GONE], false],
    [
      "beside one not checked yet",
      [GONE, REF(A1, 1, { symbol: "notCheckedYet" })],
      false,
    ],
    [
      "beside one that timed out",
      [GONE, REF(A1, 1, { atTip: "unchecked", cause: "timedOut" })],
      true,
    ],
  ])("a commit that is gone, %s", async (_, refs, line) => {
    const s = await open5({ world: { refs } });
    await openP();
    expect(notChecked()).toBe(line);
    hides(memory(), c("TR-5"));
    failing(s, "memory.checkCodeRefs", refuse("busy"));
    await stat(s, OK(C2));
    working(s, "memory.checkCodeRefs");
    s.w.refs = refs;
    forget();
    await tap(again());
    expect(POLITE()).toEqual([line ? c("TR-13") : c("TR-13b")]);
  });

  test("the user page has neither line", async () => {
    await open5();
    await openUser();
    hides(memory(), c("TR-12"), c("TR-13"));
  });

  test.each([0, 1])(
    "after a press its end is said once, with %i out of date",
    async (stale) => {
      const s = await open5();
      failing(s, "memory.checkCodeRefs", refuse("busy"));
      await openP();
      working(s, "memory.checkCodeRefs");
      s.w.refs = [
        REF(A1, 0, stale === 1 ? { stale: true, atTip: "pathMissing" } : {}),
        REF(A1, 1, stale === 1 ? { stale: true, symbol: "missing" } : {}),
      ];
      forget();
      const b = again();
      focus(b);
      await tap(b);
      expect(POLITE()).toEqual([
        stale === 0 ? c("TR-13b") : c("TR-13b", { n: 1 }, 1),
      ]);
      expect(document.activeElement).toBe(h1());
    },
  );

  test("by itself it says nothing; a pressed one that fails again says TR-13", async () => {
    const s = await open5();
    await openP();
    expect(POLITE()).toEqual([c("TR-9", { n: 4 })]);
    failing(s, "memory.checkCodeRefs", refuse("busy"));
    await stat(s, OK(C2));
    forget();
    focus(again());
    await tap(again());
    expect(POLITE()).toEqual([c("TR-13")]);
    expect(document.activeElement).toBe(again());
  });
});

describe("T-M5-35 a check that meets another commit (PB5)", () => {
  test("the page is read again, and the check asked at the new commit", async () => {
    const s = await open5();
    let first = true;
    s.fr.on("memory.checkCodeRefs", (p) => {
      if (first) {
        first = false;
        s.w.status = OK(C2);
        throw refuse("staleView", { commit: C2 });
      }
      return s.answer("memory.checkCodeRefs", p);
    });
    await openP();
    expect(sent(s, "memory.checkCodeRefs").map((p) => p.commit)).toEqual([
      C1,
      C2,
    ]);
    expect(notChecked()).toBe(false);
  });

  test("asked again at most 3 times: TR-13 on the list, ND-30 on the memory's page", async () => {
    const s = await open5();
    failing(s, "memory.checkCodeRefs", refuse("staleView", { commit: C2 }));
    await openP();
    expect(sent(s, "memory.checkCodeRefs")).toHaveLength(4);
    expect(notChecked()).toBe(true);
    await openMemory(A1);
    expect(sent(s, "memory.checkCodeRefs")).toHaveLength(8);
    shows(memory(), c("ND-30"));
  });
});

describe("T-M5-36 the filter (TR4, KB5)", () => {
  test("a flat list in title order, titles only, and the tree back after", async () => {
    const s = await open5();
    await openP();
    await toggle(titleOf(H1));
    const label = must(
      memory().querySelector(`label[for="${filterBox().id}"]`),
    );
    expect(text(label)).toBe(c("TR-8"));
    s.fr.calls.length = 0;
    forget();
    await write(filterBox(), "TEST");
    expect(rowTitles()).toEqual([titleOf(A2), titleOf(H1)]);
    expect(levels()).toEqual([1, 1]);
    expect(
      memory().querySelector("[role=group]:has([role=treeitem])"),
    ).toBeNull();
    await write(filterBox(), "plain");
    expect(rowTitles()).toEqual([titleOf(U1)]);
    expect(POLITE()).toEqual([c("TR-9", { n: 2 }), c("TR-9", { n: 1 })]);
    expect(c("TR-9", { n: 1 })).toBe("1 memory");
    for (const word of ["through", "Before installing", "every install"]) {
      await write(filterBox(), word);
      expect(rows()).toHaveLength(0);
    }
    await write(filterBox(), "");
    expect(rowTitles()).toEqual(titles(H1, A2, A3, A1, U1));
    expect(s.fr.calls).toHaveLength(0);
  });

  test("title order isn't the order of the ids or of the answer", async () => {
    const s = await open5();
    const names = ["b", "a", "c"];
    s.setGraph(
      graph(
        P1,
        opens(A1, A2, A3),
        [A1, A2, A3].map((id, i) => item(id, `Same ${String(names[i])}`)),
      ),
    );
    await openP();
    await write(filterBox(), "same");
    expect(rowTitles()).toEqual(["Same a", "Same b", "Same c"]);
  });

  test("no match shows what was typed", async () => {
    await open5();
    await openP();
    await write(filterBox(), "no\u202Ene");
    inOrder(memory(), [
      c("TR-14", {}, 3),
      c("TR-8"),
      c("TR-10", { text: "no<U+202E>ne" }),
    ]);
    expect(POLITE().at(-1)).toBe(c("TR-9", { n: 0 }));
    expect(tree()).toBeNull();
    await write(filterBox(), "");
  });

  test("Escape in the box clears it", async () => {
    await open5();
    await openP();
    await write(filterBox(), "pnpm");
    focus(filterBox());
    await press("Escape");
    expect(filterBox().value).toBe("");
    expect(rowTitles()).toEqual(titles(H1, A1, U1));
  });

  test("a pattern matches only its own characters", async () => {
    const s = await open5();
    s.setGraph(
      listOf(
        [item(A1, "Files like .* stay"), item(A2, "Plain [one] \\ two")],
        A1,
        A2,
      ),
    );
    await openP();
    for (const [typed, found] of [
      [".*", "Files like .* stay"],
      ["[", "Plain [one] \\ two"],
      ["\\", "Plain [one] \\ two"],
    ] as const) {
      await write(filterBox(), typed);
      expect(rowTitles()).toEqual([found]);
    }
  });
});

test("T-M5-37 the buttons above the list (TR7)", async () => {
  const s = await open5();
  await openP();
  const above = Array.from(memory().querySelectorAll("button")).filter(
    (b) => text(b) !== c("PG-7"),
  );
  expect(above.map(text)).toEqual([0, 1, 2, 3].map((at) => c("TR-14", {}, at)));
  await tap(must(above[3]));
  expect(text(h1())).toBe(c("DL-1"));
  expect(memoryCalls(s).at(-1)).toBe("memory.deleted");
});

describe("T-M5-93 the tree by keyboard (KB1)", () => {
  const at = () => text(titleAt(must(document.activeElement)));
  const keys = async (...all: [string, string][]) => {
    for (const [k, title] of all) {
      await press(k);
      expect(at(), k).toBe(title);
    }
  };

  test("arrows, Home and End", async () => {
    await open5();
    await openP();
    expect(rows().map((r) => r.tabIndex)).toEqual([0, -1, -1]);
    focus(row(titleOf(H1)));
    await keys(["ArrowUp", titleOf(H1)], ["ArrowRight", titleOf(H1)]);
    expect(expanded(row(titleOf(H1)))).toBe("true");
    await keys(
      ["ArrowRight", titleOf(A2)],
      ["ArrowDown", titleOf(A3)],
      ["ArrowRight", titleOf(A3)],
      ["ArrowLeft", titleOf(H1)],
      ["ArrowLeft", titleOf(H1)],
    );
    expect(expanded(row(titleOf(H1)))).toBe("false");
    await keys(
      ["ArrowDown", titleOf(A1)],
      ["End", titleOf(U1)],
      ["ArrowDown", titleOf(U1)],
      ["Home", titleOf(H1)],
    );
  });

  test("Right on a row above itself opens nothing; Enter opens a page", async () => {
    await open5();
    await openP();
    await toggle(titleOf(H1));
    await toggle(titleOf(A2));
    focus(row(titleOf(H1), 1));
    const before = rowTitles();
    await press("ArrowRight");
    expect(rowTitles()).toEqual(before);
    focus(row(titleOf(A3)));
    await press("Enter");
    expect(text(h1())).toBe(titleOf(A3));
  });

  test("one stop for Tab, the row last used", async () => {
    await open5();
    await openP();
    focus(row(titleOf(A1)));
    expect(rows().filter((r) => r.tabIndex === 0)).toEqual([row(titleOf(A1))]);
    focus(btn(c("PG-7")));
    expect(rows().filter((r) => r.tabIndex === 0)).toEqual([row(titleOf(A1))]);
  });
});

describe("T-M5-94 what a screen reader gets (KB1, ES9)", () => {
  test("roles, levels and expanded, and nothing else to focus in a row", async () => {
    await open5();
    await openP();
    await toggle(titleOf(H1));
    await toggle(titleOf(A2));
    expect(must(tree()).getAttribute("aria-label")).not.toBeNull();
    expect(levels()).toEqual([1, 2, 3, 3, 2, 1, 1]);
    expect(expanded(row(titleOf(H1)))).toBe("true");
    expect(expanded(row(titleOf(A1)))).toBe("false");
    expect(expanded(row(titleOf(A3)))).toBeNull();
    for (const r of rows()) {
      expect(r.parentElement?.getAttribute("role")).toMatch(/^(tree|group)$/);
      expect(
        must(r.querySelector(".tree-row")).querySelectorAll(
          "button, a, input, [tabindex]",
        ),
      ).toHaveLength(0);
    }
  });

  test("a name is the marks, then the title", async () => {
    await open5();
    await openP();
    const name = must(row(titleOf(U1)).getAttribute("aria-label"));
    const wanted = [
      c("TR-1", {}, 1),
      c("TR-2"),
      c("TR-3"),
      c("TR-4"),
      titleOf(U1),
    ];
    expect(name.split(", ")).toEqual(wanted);
  });
});

test("T-M5-189 a deep tree goes on counting (LO4)", async () => {
  const s = await open5();
  const id = (i: number) => `d${String(i).padStart(7, "0")}`;
  const items = Array.from({ length: 12 }, (_, i) =>
    item(id(i), `Level ${String(i + 1)}`, {
      links: i < 11 ? linkTo(id(i + 1)) : [],
    }),
  );
  s.setGraph(listOf(items, id(0)));
  await openP();
  for (let i = 1; i < 12; i += 1) {
    await toggle(`Level ${String(i)}`);
  }
  expect(levels()).toEqual(Array.from({ length: 12 }, (_, i) => i + 1));
});

describe("T-M5-190 a title can't pass for a mark (LO3, ES9)", () => {
  const words = [
    ...[0, 1, 2, 3].map((n) => c("TR-1", {}, n)),
    ...(["TR-2", "TR-3", "TR-4", "TR-5", "TR-6", "TR-7", "TR-15"] as const).map(
      (id) => c(id),
    ),
    "opened 9, declared 1",
  ];
  const id = (i: number) => `e${String(i).padStart(7, "0")}`;
  const kindOf = (w: string) =>
    w === c("TR-1", {}, 2) ? "projectPointer" : "projectConvention";

  async function named12(): Promise<S5> {
    const s = await open5();
    s.setGraph(
      listOf(
        words.map((w, i) => item(id(i), w, { kind: kindOf(w) })),
        ...words.map((_, i) => id(i)),
      ),
    );
    await openP();
    return s;
  }

  const only = (r: Element, w: string) => {
    const holds = Array.from(r.querySelectorAll("*")).filter(
      (e) => e.children.length === 0 && text(e).includes(w),
    );
    expect(holds.length).toBeGreaterThan(0);
    for (const e of holds) {
      expect(e.closest(".memory-name, h1")).not.toBeNull();
    }
  };

  test("on a row and in its name", async () => {
    await named12();
    words.forEach((w, i) => {
      const r = must(rows()[i]);
      expect(text(titleAt(r))).toBe(w);
      only(r, w);
      expect(marksAt(r)).toEqual([
        c("TR-1", {}, kindOf(w) === "projectPointer" ? 3 : 2),
      ]);
      expect(must(r.getAttribute("aria-label")).endsWith(`, ${w}`)).toBe(true);
    });
    await write(filterBox(), c("TR-3"));
    only(must(rows()[0]), c("TR-3"));
  });

  test("on the memory's page", async () => {
    await named12();
    await openRow(c("TR-3"));
    expect(text(h1())).toBe(c("TR-3"));
    for (const m of memory().querySelectorAll(".memory-mark")) {
      expect(text(m)).not.toBe(c("TR-3"));
      expect(m.closest("h1, .memory-name")).toBeNull();
    }
    expect(links(0)).toHaveLength(0);
  });
});
