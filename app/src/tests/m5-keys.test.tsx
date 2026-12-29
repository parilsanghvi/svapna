// @vitest-environment jsdom
// Keys, focus, announcements and counts across the Memory pages (m5-memory-view-tests.md T-M5-01, 95 to 100, 160, 184, 185).
import { cleanup } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { MemoryStatus } from "../generated/MemoryStatus";
import { M5, c } from "./m5-copy";
import {
  A1,
  A2,
  ASSERT,
  C1,
  C2,
  H1,
  HELD,
  HELD0,
  MEM,
  OCH,
  OCH_A,
  OK,
  P1,
  POLITE,
  PROB,
  REF,
  type S5,
  U1,
  U2,
  UH,
  UNAV,
  accept,
  bar,
  btn,
  card,
  describedBy,
  dlg,
  drop,
  failing,
  files,
  focus,
  forget,
  graph,
  h1,
  hold,
  item,
  maybe,
  memory,
  must,
  named,
  noCard,
  nothingSent,
  open,
  open5,
  openMemory,
  openP,
  openUser,
  press,
  reconnect,
  refuse,
  row,
  rowTitles,
  rows,
  section,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  undo,
  useM5Env,
  working,
  write,
} from "./m5-fixtures";

useM5Env();

const nd1 = (at: number) => c("ND-1", {}, at);
const at = () => document.activeElement;
const deletedList = () => tap(btn(c("TR-14", {}, 3)));
const filterBox = () =>
  must(memory().querySelector<HTMLElement>('[data-focus="memory-filter"]'));
const oldVersion = () =>
  tap(must(section(nd1(7)).querySelectorAll("button")[1]));
const assertiveNow = (): string | null =>
  must(document.querySelector('[aria-live="assertive"]')).textContent;
const checkAgain = () => btn(c("HC-17", {}, 1), card());

type Go = (s: S5) => Promise<void>;
const PAGES: [string, Go][] = [
  ["the user list", () => openUser()],
  ["p1's list", () => openP()],
  [
    "A1's page",
    async () => {
      await openP();
      await openMemory(A1);
    },
  ],
  [
    "an older version",
    async () => {
      await openP();
      await openMemory(A1);
      await oldVersion();
    },
  ],
  [
    "the deleted list",
    async () => {
      await openP();
      await deletedList();
    },
  ],
];

describe("T-M5-95 focus on a page (KB2, LD4)", () => {
  test.each(PAGES)("%s: on its heading", async (_, go) => {
    const s = await open5();
    await go(s);
    expect(at()).toBe(h1());
    expect(document.querySelectorAll("h1")).toHaveLength(1);
  });

  test("a read again leaves it, unless what had it is gone", async () => {
    const s = await open5();
    await openP();
    const r = row(titleOf(A1));
    focus(r);
    await stat(s, OK(C2));
    expect(at()?.getAttribute("data-row")).toBe(r.getAttribute("data-row"));
    s.setGraph(graph(P1, open(H1), [item(H1, "Testing")]));
    await stat(s, OK(C1));
    expect(at()).toBe(h1());
  });

  test.each<[string, MemoryStatus, () => HTMLElement, boolean]>([
    ["Accept, in flight", HELD, accept, true],
    ["Accept", HELD, accept, false],
    ["Undo", HELD, undo, false],
    [
      "Check again, in flight",
      UNAV("ioFailed"),
      () => btn(c("UN-13"), bar()),
      true,
    ],
  ])(
    "the connection drops with focus on %s: the heading",
    async (_, status, button, pressed) => {
      const s = await open5({ status });
      await openUser();
      hold(s, "memory.acknowledge");
      hold(s, "memory.recheck");
      const b = button();
      focus(b);
      if (pressed) {
        await tap(b);
      }
      expect(at()).toBe(b);
      await drop(s);
      expect(b).toHaveProperty("disabled", true);
      expect(at()).toBe(h1());
    },
  );

  test("the connection drops with focus on what stays on: it stays", async () => {
    const s = await open5();
    await openP();
    const r = row(titleOf(A1));
    focus(r);
    await drop(s);
    expect(at()).toBe(r);
    focus(filterBox());
    await reconnect(s);
    expect(at()).toBe(filterBox());
  });

  test("a dialog whose opener is gone: the page's heading", async () => {
    const s = await open5({ status: UNAV("ioFailed") });
    await openUser();
    const opener = btn(c("UN-13", {}, 1), bar());
    focus(opener);
    await tap(opener);
    await stat(s, OK(C1));
    expect(dlg()).toBeNull();
    expect(at()).toBe(h1());
  });
});

describe("T-M5-96 dialogs (KB3)", () => {
  const OPENERS: [string, MemoryStatus, () => HTMLButtonElement][] = [
    ["undo", HELD, undo],
    ["start fresh", UNAV("ioFailed"), () => btn(c("UN-13", {}, 1), bar())],
  ];

  test.each(OPENERS)(
    "%s: Cancel first, Escape back to the opener, Enter only on a button",
    async (_, status, opener) => {
      const s = await open5({ status });
      await openUser();
      focus(opener());
      await tap(opener());
      const d = must(dlg());
      const [first] = d.querySelectorAll("button");
      expect(text(must(first))).toBe("Cancel");
      expect(at()).toBe(first);
      await press("Enter", {}, d);
      expect(dlg()).toBe(d);
      nothingSent(s);
      await press("Escape");
      expect(dlg()).toBeNull();
      expect(at()).toBe(opener());
      nothingSent(s);
    },
  );
});

describe("T-M5-97 Escape goes back (KB4, KB2, PG3, TR4)", () => {
  const where = () => ({
    shown: maybe() === null ? null : text(memory()),
    focus: at()?.getAttribute("data-from") ?? text(at()),
  });

  test.each(PAGES)("%s: as Back does", async (_, go) => {
    const s = await open5({ open: "c2" });
    await go(s);
    await tap(btn(c("PG-7")));
    const want = where();
    for (const from of [
      () => h1(),
      () => must(memory().querySelector("button:not([disabled])")),
    ]) {
      while (maybe() !== null) {
        await tap(btn(c("PG-7")));
      }
      await go(s);
      focus(from());
      await press("Escape");
      expect(where()).toEqual(want);
    }
    expect(sent(s, "chat.cancel")).toHaveLength(0);
    nothingSent(s);
  });

  test("the undo and start fresh dialogs: closed first, then back", async () => {
    const s = await open5({ status: HELD, open: "c2" });
    await openUser();
    await tap(undo());
    await press("Escape");
    expect(dlg()).toBeNull();
    expect(noCard()).toBe(false);
    await press("Escape");
    expect(maybe()).toBeNull();
    nothingSent(s);
  });

  test("the filter: clears its text, and does nothing when empty", async () => {
    await open5();
    await openP();
    const box = filterBox();
    focus(box);
    await write(box, "plain");
    await press("Escape");
    expect((box as HTMLInputElement).value).toBe("");
    await press("Escape");
    expect(maybe()).not.toBeNull();
    expect(at()).toBe(box);
  });
});

describe("T-M5-98 announced politely (KB5)", () => {
  test("a list's own memories, with the filter counting them all", async () => {
    await open5();
    forget();
    await openUser();
    expect(POLITE()).toEqual([c("TR-9", { n: 3 })]);
    forget();
    await openP();
    expect(POLITE()).toEqual([c("TR-9", { n: 4 })]);
    forget();
    await write(filterBox(), "i");
    expect(rowTitles()).toContain(titleOf(U1));
    expect(POLITE()).toEqual([c("TR-9", { n: rows().length })]);
    await write(filterBox(), "");
  });

  test("any other page: its heading", async () => {
    await open5();
    await openP();
    forget();
    await openMemory(A1);
    expect(POLITE()).toEqual([titleOf(A1)]);
    forget();
    await oldVersion();
    expect(POLITE()).toEqual([titleOf(A1)]);
    await openP();
    forget();
    await deletedList();
    expect(POLITE()).toEqual([c("DL-1")]);
  });

  test("the end of the card's check", async () => {
    const s = await open5({ status: HELD });
    const h = hold(s, "memory.checkOutside");
    await openUser();
    forget();
    await h.release();
    expect(POLITE()).toEqual([c("HC-15")]);
    expect(ASSERT()).toEqual([]);
  });

  test("a change of state, once each, with no page open", async () => {
    const s = await open5();
    for (const [status, said] of [
      [HELD, c("HC-1")],
      [OK(C1), c("HC-22", {}, 2)],
      [UNAV("ioFailed"), c("UN-1")],
      [OK(C1), c("UN-16")],
    ] as [MemoryStatus, string][]) {
      forget();
      await stat(s, status);
      await stat(s, { ...status });
      expect(POLITE()).toEqual([said]);
    }
    forget();
    await stat(s, OK(C1));
    expect(POLITE()).toEqual([]);
  });

  test("a pressed check of code references says its end, once", async () => {
    const s = await open5({
      world: { refs: [REF(A1, 0, { stale: true }), REF(A1, 1)] },
    });
    failing(s, "memory.checkCodeRefs", refuse("busy"));
    await openP();
    expect(POLITE().join(" ")).not.toContain("Code references checked");
    working(s, "memory.checkCodeRefs");
    forget();
    await tap(btn(c("TR-13", {}, 1)));
    expect(POLITE()).toEqual([c("TR-13b", { n: 1 }, 1)]);
  });
});

describe("T-M5-99 announced at once (KB5, PB1)", () => {
  test("an error line of the page", async () => {
    const s = await open5();
    failing(s, "memory.graph", refuse("busy"));
    await openP();
    expect(ASSERT()).toEqual([c("LD-3")]);
    expect(assertiveNow()).toBe(c("LD-3"));
    working(s, "memory.graph");
    await tap(btn(c("LD-5")));
    expect(assertiveNow()).toBe("");
  });

  test.each([
    [2, 0],
    [1, 0],
    [2, 7],
  ])(
    "the card's own check with %i problems and %i more: their count, and focus stays",
    async (n, more) => {
      const s = await open5({
        status: HELD,
        world: {
          problems: files(n).map(({ path }) => PROB("notCanonical", { path })),
          problemsMore: more,
        },
      });
      const h = hold(s, "memory.checkOutside");
      await openUser();
      focus(btn(c("PG-7")));
      forget();
      await h.release();
      expect(ASSERT()).toEqual([
        c("PB-60b", { n: n + more }, n + more === 1 ? 1 : 0),
      ]);
      expect(POLITE()).toEqual([]);
      expect(at()).toBe(btn(c("PG-7")));
    },
  );

  test("after a press of Check this change again: focus on the first problem", async () => {
    const s = await open5({
      status: HELD,
      world: { problems: [PROB("notCanonical"), PROB("notCanonical")] },
    });
    await openUser();
    focus(checkAgain());
    await tap(checkAgain());
    const first = must(card().querySelector(".memory-block li"));
    expect(first.contains(at())).toBe(true);
    expect(sent(s, "memory.checkOutside")).toHaveLength(2);
  });

  test("or it stays where it was, when nothing is wrong or it couldn't run", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.checkOutside", refuse("busy"));
    await openUser();
    focus(checkAgain());
    await tap(checkAgain());
    expect(at()).toBe(checkAgain());
    working(s, "memory.checkOutside");
    await tap(checkAgain());
    expect(at()).not.toBe(document.body);
    expect(memory().contains(at())).toBe(true);
  });
});

describe("T-M5-100 words, labels and groups (KB6)", () => {
  test("every box has a visible label, and every group a name", async () => {
    const s = await open5();
    for (const [, go] of PAGES) {
      await go(s);
      for (const box of memory().querySelectorAll<HTMLInputElement>(
        "input, textarea",
      )) {
        expect(text(must(box.labels)[0] ?? null)).not.toBe("");
      }
      for (const g of memory().querySelectorAll(
        "[role=group]:not([role=tree] *)",
      )) {
        const label =
          g.getAttribute("aria-label") ??
          text(
            document.getElementById(g.getAttribute("aria-labelledby") ?? ""),
          );
        expect(label).not.toBe("");
      }
      for (const b of memory().querySelectorAll("button")) {
        expect(b.getAttribute("aria-label") ?? text(b)).not.toBe("");
      }
    }
  });

  test("a disabled Accept names its reason", async () => {
    await open5({ status: HELD, world: { change: OCH(OCH_A, { more: 3 }) } });
    await openUser();
    expect(describedBy(accept())).toBe(c("HC-34"));
  });
});

test("T-M5-160 singular at exactly 1", () => {
  for (const [id, one, more] of [
    ["PG-10", "And 1 more project.", "And 2 more projects."],
    ["TR-9", "1 memory", "2 memories"],
    ["HC-9", "And 1 more change.", "And 2 more changes."],
    ["PB-60", "And 1 more problem.", "And 2 more problems."],
  ] as const) {
    expect(M5[id]).toContain("<n>");
    expect([c(id, { n: 1 }), c(id, { n: 2 })]).toEqual([one, more]);
  }
});

describe("T-M5-160 counts on screen", () => {
  test.each([1, 2])("%i more", async (n) => {
    const s = await open5({
      status: HELD,
      world: {
        change: OCH(OCH_A, {
          more: n,
        }),
        scopesMore: n,
        problems: [PROB("notCanonical")],
        problemsMore: n,
      },
    });
    await openUser();
    shows(memory(), c("HC-9", { n }), c("PB-60", { n }), c("PG-10", { n }));
    s.w.change = OCH(OCH_A, {
      unexpected: [{ path: "x.txt", cut: false }],
      unexpectedMore: n,
      last: C2,
    });
    await stat(s, { ...HELD, commit: C2 });
    shows(memory(), c("HC-9", { n }, 1));
    s.setGraph(
      graph(
        P1,
        open(...[A1, A2].slice(0, n)),
        [A1, A2].slice(0, n).map((id) => item(id, titleOf(id))),
      ),
    );
    forget();
    await openP();
    expect(POLITE()).toContain(c("TR-9", { n }));
  });
});

describe("T-M5-184 the number of presses (PG1, HC7)", () => {
  let presses = 0;
  const go = async (el: Element) => {
    presses += 1;
    await tap(el);
  };
  const title = (t: string) =>
    must(row(t).querySelector(".memory-name, .tree-main"));
  const start = async (status: MemoryStatus = OK(C1)) => {
    presses = 0;
    return open5({ status, open: "c2" });
  };
  test("read U1, and U2 under a closed heading", async () => {
    await start();
    await go(MEM());
    await go(title(titleOf(U1)));
    expect([text(h1()), presses]).toEqual([titleOf(U1), 2]);
    while (maybe() !== null) {
      await press("Escape");
    }
    presses = 0;
    await go(MEM());
    await go(must(row(titleOf(UH)).querySelector(".tree-toggle")));
    await go(title(titleOf(U2)));
    expect([text(h1()), presses]).toEqual([titleOf(U2), 3]);
  });

  test("undo a change made outside", async () => {
    const s = await start(HELD);
    await go(MEM());
    await go(undo());
    await go(btn(c("HC-29", {}, 1), must(dlg())));
    expect([sent(s, "memory.revert").length, presses]).toEqual([1, 3]);
  });

  test("accept one", async () => {
    const s = await start(HELD);
    await go(MEM());
    await go(accept());
    expect([sent(s, "memory.acknowledge").length, presses]).toEqual([1, 2]);
  });
});

describe("T-M5-185 one primary button, and red (LO2, KB3)", () => {
  const primary = () => memory().querySelectorAll(".primary");
  const red = () => document.querySelectorAll("button.danger");

  test.each<[string, MemoryStatus, Go]>([
    ...PAGES.map(([n, go]) => [n, OK(C1), go] as [string, MemoryStatus, Go]),
    ["held", HELD, () => openUser()],
    ["held with nothing accepted", HELD0, () => openUser()],
    ["not working", UNAV("ioFailed"), () => openUser()],
  ])("%s: at most one, and nothing red", async (_, status, go) => {
    const s = await open5({ status });
    await go(s);
    expect(primary().length).toBeLessThanOrEqual(1);
    expect(red()).toHaveLength(0);
  });

  test.each<[string, MemoryStatus | null]>([
    ["ok", OK(C1)],
    ["held", HELD],
    ["not working", UNAV("ioFailed")],
    ["disconnected", null],
  ])("the page's own button keeps the style: %s", async (_, status) => {
    for (const [at, name] of [
      [1, c("TR-14")],
      [2, c("ND-53")],
      [3, c("ND-53", {}, 8)],
    ] as const) {
      const s = await open5();
      await must(PAGES[at])[1](s);
      await (status === null ? drop(s) : stat(s, status));
      const own = named(memory(), name);
      expect(Array.from(primary())).toEqual(own);
      expect(own).toHaveLength(status?.state === "unavailable" ? 0 : 1);
      cleanup();
    }
  });

  test("the undo dialog: one primary button, not red", async () => {
    await open5({ status: HELD });
    await openUser();
    await tap(undo());
    expect(
      Array.from(must(dlg()).querySelectorAll(".primary")).map(text),
    ).toEqual([c("HC-29", {}, 1)]);
    expect(red()).toHaveLength(0);
  });

  test("the start fresh dialog: its button is the red one", async () => {
    await open5({ status: UNAV("ioFailed") });
    await openUser();
    await tap(btn(c("UN-13", {}, 1), bar()));
    expect(Array.from(red()).map(text)).toEqual([c("UN-20", {}, 1)]);
  });
});

test("T-M5-01 a walk through every page starts no run", async () => {
  const s = await open5({ open: "c2" });
  s.fr.calls.length = 0;
  for (const [, go] of PAGES) {
    await go(s);
  }
  for (const status of [HELD, UNAV("ioFailed"), OK(C1)]) {
    await stat(s, status);
    await openUser();
  }
  const methods = new Set(
    s.fr.calls.filter((x) => x.cmd === "daemon_request").map((x) => x.method),
  );
  for (const m of methods) {
    expect(m).toMatch(
      /^memory\.|^(projectConfig\.get|rules\.list|project\.preferences|pending\.list|dream\.marks)$/,
    );
  }
});
