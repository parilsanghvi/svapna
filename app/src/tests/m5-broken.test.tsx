// @vitest-environment jsdom
// Memory isn't working, and starting fresh (m5-memory-view-tests.md T-M5-69 to 75, 195 to 197).
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { MemoryProblem } from "../generated/MemoryProblem";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { RelayFailure } from "./harness";
import { type CopyId, c } from "./m5-copy";
import {
  A1,
  ASSERT,
  C1,
  C2,
  HELD,
  HELD0,
  HOME,
  HS,
  OK,
  P1,
  POLITE,
  PROB,
  REASONS,
  START,
  UNAV,
  bar,
  btn,
  card,
  dlg,
  esc1,
  failing,
  forget,
  focus,
  h1,
  hides,
  hold,
  inOrder,
  inside,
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
  refuse,
  rowTitles,
  sent,
  shows,
  stat,
  tap,
  text,
  useM5Env,
  user,
  working,
} from "./m5-fixtures";
import { click } from "./o9-fixtures";

useM5Env(["open_diagnostics_log"]);

// Every element that was asked to come into view, in order.
const into: Element[] = [];
beforeEach(() => {
  into.length = 0;
  Element.prototype.scrollIntoView = function (this: Element) {
    into.push(this);
  };
});

const again = () =>
  must([c("UN-13"), c("UN-14")].flatMap((words) => named(bar(), words))[0]);
const fresh = () => btn(c("UN-13", {}, 1), bar());
const log = () => named(memory(), c("UN-13", {}, 2));
const start = () => btn(c("UN-20", {}, 1), must(dlg()));
const cancel = () => btn(c("UN-20"), must(dlg()));
const broken = async (status: MemoryStatus) => {
  const s = await open5({ status });
  await openUser();
  return s;
};
const listed = () => {
  expect(noCard()).toBe(true);
  hides(memory(), c("UN-1"));
  expect(rowTitles().length).toBeGreaterThan(0);
};

const FOUND = [c("UN-5a"), c("UN-5b"), c("UN-5c"), c("UN-5d")];

describe("T-M5-69 why (UN1)", () => {
  test.each<[string, object, CopyId, boolean]>([
    ["gitMissing", {}, "UN-3", false],
    ["gitTooOld", {}, "UN-4", false],
    ["guardFailed", { check: "refsCheck" }, "UN-5", true],
    ["repoMissing", {}, "UN-6", false],
    ["newerFormat", { path: `${HOME}\\memory` }, "UN-7", false],
    ["corruptObject", {}, "UN-8", true],
    ["readerFailed", {}, "UN-9", true],
    ["startCheckFailed", {}, "UN-10", false],
    ["ioFailed", {}, "UN-11", true],
    ["somethingNew", {}, "UN-12", true],
  ])("%s", async (kind, extra, id, withLog) => {
    const s = await broken(UNAV(kind, extra));
    inOrder(memory(), [c("UN-1"), c("UN-2"), c(id)]);
    for (const other of REASONS.keys()) {
      const line = c(`UN-${String(other + 3)}` as CopyId);
      if (line !== c(id)) {
        hides(memory(), line);
      }
    }
    hides(memory(), "refsCheck");
    expect(off(again())).toBe(false);
    const git = kind === "gitMissing" || kind === "gitTooOld";
    expect(named(bar(), c("UN-13", {}, 1))).toHaveLength(git ? 0 : 1);
    expect(log()).toHaveLength(withLog ? 1 : 0);
    if (withLog) {
      expect(must(log()[0]).closest(".save-bar")).toBe(bar());
      await tap(must(log()[0]));
      expect(s.fr.commands("open_diagnostics_log")).toHaveLength(1);
    }
    if (kind === "newerFormat") {
      shows(memory(), `${HOME}\\memory`);
    }
    const copies = kind === "newerFormat" ? 1 : 0;
    expect(named(memory(), "Copy")).toHaveLength(copies);
    hides(memory(), ...FOUND);
  });
});

const PATH = `${HOME}\\memory.git\\notes-old`;
const guard = (found: string, extra: object = {}): MemoryStatus =>
  UNAV("guardFailed", { check: "3", found, path: PATH, ...extra });
const block = () => memory().querySelector(".memory-found");
const pathShown = () => must(block()?.querySelector("code.memory-path"));
const copy = () => btn("Copy");

const KINDS: [string, CopyId, CopyId | null][] = [
  ["extra", "UN-5", "UN-5a"],
  ["link", "UN-5", "UN-5b"],
  ["shared", "UN-5c", "UN-5d"],
];

describe("T-M5-195 a file svapna can name (UN1)", () => {
  test.each<[string, CopyId, CopyId | null]>([
    ...KINDS,
    ["somethingNew", "UN-5", null],
    ["toString", "UN-5", null],
  ])("%s", async (found, id, then) => {
    const s = await broken(guard(found));
    const last = then === null ? [] : [c(then)];
    const all = [c("UN-1"), c("UN-2"), c(id), PATH, "Copy", ...last];
    inOrder(memory(), all);
    const said = [c(id), ...last];
    for (const other of [c("UN-5"), ...FOUND]) {
      if (!said.includes(other)) {
        hides(memory(), other);
      }
    }
    expect(text(pathShown())).toBe(PATH);
    expect(text(block())).toBe(`${PATH}Copy`);
    for (const p of memory().querySelectorAll("p:not(.memory-found)")) {
      hides(p, PATH);
    }
    for (const el of memory().querySelectorAll("*")) {
      for (const a of Array.from(el.attributes)) {
        expect(a.value).not.toMatch(/refsCheck|somethingNew|toString/);
      }
    }
    hides(memory(), "refsCheck", "toString", "`");
    expect([off(again()), off(fresh())]).toEqual([false, false]);
    expect(log()).toHaveLength(1);
    await tap(again());
    expect(sent(s, "memory.recheck")).toHaveLength(1);
    inOrder(memory(), [...all, c("UN-15")]);
    await openP();
    shows(memory(), c("SN-4").replace(/ · .*/, ""));
    expect(block()).toBeNull();
    hides(memory(), PATH, c("UN-5"), ...FOUND);
  });
});

describe("T-M5-196 the path a guard found (ES1, ES2, MX2, KB2)", () => {
  const raw = `${HOME}\\memory.git\\${HS.replaceAll("/", "")}\none\tmore`;

  test("it is shown escaped, and copied as sent", async () => {
    const s = await broken(guard("extra", { path: raw }));
    const wrote = vi.fn(() => Promise.resolve());
    Object.assign(navigator, { clipboard: { writeText: wrote } });
    expect(pathShown().textContent).toBe(esc1(raw));
    plain(must(block()));
    const before = s.fr.calls.length;
    await tap(pathShown());
    await tap(copy());
    expect(wrote.mock.calls).toEqual([[raw]]);
    expect(s.fr.calls).toHaveLength(before);
  });

  const inMemory = (name: string) => `${HOME}\\memory.git\\${name}`;
  const long = (bytes: number, end = "a") =>
    inMemory("").padEnd(bytes - new TextEncoder().encode(end).length, "a") +
    end;

  test.each([
    ["at 1,024 bytes", long(1024), true],
    ["a byte before a letter of two", long(1023), true],
    ["three bytes before a letter of four", long(1021), true],
    ["after a letter of four", long(1024, "\u{1F600}"), true],
    ["for a name that isn't text", inMemory("a\uFFFDb"), false],
  ])("cut %s: no Copy, and HC-32 only for its length", async (_, path, cut) => {
    const s = await broken(guard("link", { path }));
    hides(memory(), c("HC-32"));
    focus(copy());
    await stat(s, guard("link", { path, pathCut: true }));
    expect(pathShown().textContent).toBe(path);
    expect(named(memory(), "Copy")).toEqual([]);
    const under = cut ? [c("HC-32")] : [];
    inOrder(memory(), [c("UN-5"), path, ...under, c("UN-5b")]);
    if (!cut) {
      hides(memory(), c("HC-32"));
    }
    expect(document.activeElement).toBe(h1());
    await stat(s, guard("link"));
    hides(memory(), c("HC-32"));
    expect(named(memory(), "Copy")).toHaveLength(1);
  });

  test("HC-32 stands under a word svapna doesn't know, and is never said", async () => {
    const s = await broken(guard("somethingNew"));
    forget();
    await stat(s, guard("somethingNew", { path: long(1024), pathCut: true }));
    inOrder(memory(), [c("UN-5"), long(1024), c("HC-32")]);
    await tap(again());
    inOrder(memory(), [long(1024), c("HC-32"), c("UN-15")]);
    for (const said of [...POLITE(), ...ASSERT()]) {
      expect(said).not.toContain(c("HC-32"));
    }
  });

  test("several spaces in a row are kept", async () => {
    const path = inMemory("two  or   three ");
    await broken(guard("extra", { path }));
    expect(pathShown().textContent).toBe(path);
  });
});

describe("T-M5-197 what is said about a file a guard found (UN1, KB5)", () => {
  const nothingOfIt = () => {
    for (const said of [...POLITE(), ...ASSERT()]) {
      for (const words of [PATH, "notes-old", c("UN-5"), ...FOUND]) {
        expect(said).not.toContain(words);
      }
    }
  };

  test.each(KINDS)("%s: UN-1 alone, and once", async (found, first, then) => {
    const s = await open5();
    await openUser();
    forget();
    await stat(s, guard(found));
    expect(POLITE()).toEqual([c("UN-1")]);
    expect(ASSERT()).toEqual([]);
    forget();
    const was = memory().innerHTML;
    await stat(s, guard(found));
    expect([...POLITE(), ...ASSERT()]).toEqual([]);
    expect(memory().innerHTML).toBe(was);
    shows(memory(), c(first), c(must(then)));
  });

  test("another path, another word, none, and one again", async () => {
    const s = await broken(guard("extra"));
    focus(again());
    forget();
    const before = s.fr.calls.length;
    const other = `${HOME}\\memory.git\\other`;
    await stat(s, guard("extra", { path: other }));
    expect(text(pathShown())).toBe(other);
    hides(memory(), PATH);
    await stat(s, guard("shared", { path: other }));
    inOrder(memory(), [c("UN-5c"), other, c("UN-5d")]);
    hides(memory(), c("UN-5"), c("UN-5a"));
    await stat(s, UNAV("guardFailed", { check: "3" }));
    expect(block()).toBeNull();
    shows(memory(), c("UN-5"));
    hides(memory(), other, ...FOUND);
    for (const p of memory().querySelectorAll("p")) {
      expect(text(p)).not.toBe("");
    }
    await stat(s, guard("extra"));
    inOrder(memory(), [c("UN-5"), PATH, c("UN-5a")]);
    expect(document.activeElement).toBe(again());
    expect(memoryCalls(s, before)).toEqual([]);
    nothingOfIt();
  });

  test("Check again finds another", async () => {
    const s = await broken(guard("extra"));
    s.w.status = guard("link");
    forget();
    focus(again());
    await tap(again());
    inOrder(memory(), [c("UN-5"), PATH, c("UN-5b"), c("UN-15")]);
    hides(memory(), c("UN-5a"));
    expect(document.activeElement).toBe(again());
    nothingOfIt();
  });
});

const problems = (n: number): MemoryProblem[] =>
  Array.from({ length: n }, (_, i) =>
    PROB("notCanonical", { path: `user/nodes/p${String(i)}.md` }),
  );

describe("T-M5-70 the start check's problems (UN1, PB1, LO5, KB5)", () => {
  test("each by its path, a root in svapna's words, counted aloud after the heading", async () => {
    const s = await open5({ status: START });
    await openUser();
    forget();
    await stat(
      s,
      UNAV("startCheckFailed", {
        problems: [
          PROB("notCanonical", { path: pathOf(P1, "nodes/aa.md") }),
          PROB("rootTooLarge", {
            path: pathOf(P1, "root.md"),
            scope: P1,
            id: "root",
          }),
          PROB("notCanonical", { path: pathOf(P1, `nodes/${A1}.md`) }),
        ],
        more: 7,
      }),
    );
    inOrder(memory(), [
      c("UN-1"),
      c("UN-2"),
      c("UN-10"),
      pathOf(P1, "nodes/aa.md"),
      c("ND-7"),
      pathOf(P1, `nodes/${A1}.md`),
      c("PB-60", { n: 7 }),
    ]);
    const roots = Array.from(memory().querySelectorAll("li .stand-in"));
    expect(roots.map(text)).toEqual([c("ND-7")]);
    hides(memory(), "root.md");
    expect(memory().querySelector("li a, li button")).toBeNull();
    const said = POLITE().filter((t) => t.includes(c("UN-1")));
    expect(said).toHaveLength(1);
    expect(said[0]).toMatch(
      new RegExp(`^${c("UN-1")}.*${c("PB-60b", { n: 10 })}$`),
    );
    expect(ASSERT().join(" ")).not.toContain("problem");
  });

  test("one problem: the singular", async () => {
    const s = await open5({ status: START });
    forget();
    await stat(s, UNAV("startCheckFailed", { problems: problems(1), more: 0 }));
    expect(POLITE()).toHaveLength(1);
    expect(POLITE()[0]).toContain("1 problem");
    expect(POLITE()[0]).not.toContain("problems");
  });

  test("the same problems again say nothing", async () => {
    const status = UNAV("startCheckFailed", { problems: problems(2), more: 0 });
    const s = await broken(status);
    forget();
    await stat(s, structuredClone(status));
    expect(POLITE()).toEqual([]);
  });

  test("eight and seven more: five, then the rest in place, unannounced", async () => {
    const s = await broken(
      UNAV("startCheckFailed", { problems: problems(8), more: 7 }),
    );
    const items = () => memory().querySelectorAll("li");
    expect(items()).toHaveLength(5);
    shows(memory(), c("PB-60", { n: 3 }));
    s.fr.calls.length = 0;
    forget();
    await tap(btn(c("HC-9b")));
    expect(items()).toHaveLength(8);
    expect(memoryCalls(s)).toEqual([]);
    inOrder(memory(), ["p7.md", c("PB-60", { n: 7 })]);
    expect(POLITE()).toEqual([]);
    expect(ASSERT()).toEqual([]);
  });
});

describe("T-M5-71 Check again (UN2, UN3, LD8, KB5)", () => {
  const still = () => into.filter((el) => text(el) === c("UN-15"));

  test.each([
    ["with a file named", guard("extra")],
    ["with problems", UNAV("startCheckFailed", { problems: problems(2) })],
    ["with another reason", UNAV("ioFailed")],
  ])("UN-15 comes into view as it appears, %s", async (_, status) => {
    const s = await broken(UNAV("corruptObject"));
    s.w.status = status;
    focus(again());
    await tap(again());
    shows(memory(), c("UN-15"));
    expect(still()).toHaveLength(1);
    expect(document.activeElement).toBe(again());
    await stat(s, status);
    expect(still()).toHaveLength(1);
    await tap(again());
    expect(still()).toHaveLength(2);
  });

  test("nothing comes into view for a check that worked or was refused", async () => {
    const s = await broken(UNAV("corruptObject"));
    failing(s, "memory.recheck", refuse("busy"));
    await tap(again());
    expect(still()).toEqual([]);
    hides(memory(), c("UN-15"));
  });

  test("one press, one request, and everything that writes is off meanwhile", async () => {
    const s = await broken(UNAV("corruptObject"));
    focus(again());
    const h = hold(s, "memory.recheck");
    await user(async () => {
      const b = again();
      await click(b);
      await click(b);
    });
    expect(sent(s, "memory.recheck")).toEqual([{}]);
    expect(text(again())).toBe(c("UN-14"));
    expect(off(again())).toBe(true);
    expect(off(fresh())).toBe(true);
    expect(off(must(log()[0]))).toBe(false);
    expect(document.activeElement).toBe(again());
    await tap(again());
    await press("Enter");
    expect(sent(s, "memory.recheck")).toHaveLength(1);
    await h.release();
    expect(text(again())).toBe(c("UN-13"));
    expect(off(again())).toBe(false);
  });

  test("it works: the list, announced once", async () => {
    const s = await broken(UNAV("corruptObject"));
    s.w.status = OK(C1);
    forget();
    const h = hold(s, "memory.getStatus");
    await tap(again());
    await h.release();
    listed();
    expect(POLITE().filter((t) => t.includes(c("UN-16")))).toHaveLength(1);
  });

  test("held: the card, announced", async () => {
    const s = await broken(UNAV("corruptObject"));
    s.w.status = HELD;
    forget();
    const h = hold(s, "memory.getStatus");
    await tap(again());
    await h.release();
    shows(card(), c("HC-1"));
    expect(POLITE().join(" ")).toContain(c("HC-1"));
  });

  test.each<[string, MemoryStatus, CopyId, string]>([
    ["the same reason", UNAV("corruptObject"), "UN-8", c("UN-15")],
    ["another", UNAV("ioFailed"), "UN-11", c("UN-15")],
    [
      "one with problems",
      UNAV("startCheckFailed", { problems: problems(2), more: 0 }),
      "UN-10",
      `${c("UN-15")} ${c("PB-60b", { n: 2 })}`,
    ],
  ])("still not working, %s", async (_, status, id, said) => {
    const s = await broken(UNAV("corruptObject"));
    s.w.status = status;
    focus(again());
    forget();
    await tap(again());
    shows(memory(), c("UN-1"), c(id), c("UN-15"));
    expect(POLITE().filter((t) => t.includes(c("UN-15")))).toEqual([said]);
    expect(document.activeElement).toBe(again());
  });

  test.each([...REASONS, "somethingNew"])("offered for %s", async (kind) => {
    await broken(UNAV(kind));
    expect(off(again())).toBe(false);
  });

  test.each<[string, RelayFailure, CopyId]>([
    ["busy", refuse("busy"), "LD-3"],
    ["notReady", refuse("notReady"), "LD-3"],
    ["-32603", inside(), "PB-80"],
  ])(
    "refused with %s: a plain line, gone at the next press",
    async (_, e, id) => {
      const s = await broken(UNAV("corruptObject"));
      failing(s, "memory.recheck", e);
      await tap(again());
      shows(memory(), c(id));
      expect(named(memory(), c("LD-5"))).toHaveLength(0);
      expect(off(again())).toBe(false);
      working(s, "memory.recheck");
      const h = hold(s, "memory.recheck");
      await tap(again());
      hides(memory(), c(id));
      await h.release();
    },
  );
});

describe("T-M5-72 it works again by itself (UN3, KB5)", () => {
  test("the list, and UN-16 once", async () => {
    const s = await broken(UNAV("ioFailed"));
    forget();
    await stat(s, OK(C1));
    listed();
    await stat(s, OK(C1));
    expect(POLITE().filter((t) => t.includes(c("UN-16")))).toHaveLength(1);
  });

  test("the first OK after starting says nothing of the kind", async () => {
    const s = await broken(START);
    await stat(s, OK(C1));
    expect(POLITE().join(" ")).not.toContain(c("UN-16"));
  });
});

describe("T-M5-73 Start memory fresh: the dialog (UN4, KB3, LD8)", () => {
  test("what it says, its safe button first, and nothing sent by leaving", async () => {
    const s = await broken(UNAV("corruptObject"));
    for (const leave of [
      () => tap(cancel()),
      () => press("Escape"),
      () => press("Enter"),
    ]) {
      focus(fresh());
      await tap(fresh());
      inOrder(must(dlg()), [
        c("UN-18"),
        c("UN-19", { "data folder": HOME }),
        c("UN-20"),
        c("UN-20", {}, 1),
      ]);
      expect(document.activeElement).toBe(cancel());
      await leave();
      expect(dlg()).toBeNull();
      expect(document.activeElement).toBe(fresh());
    }
    nothingSent(s);
  });

  test("with no folder: svapna's data folder, and no path", async () => {
    await broken(UNAV("corruptObject", {}, { dataFolder: null }));
    await tap(fresh());
    shows(must(dlg()), "svapna's data folder");
    hides(must(dlg()), "undefined", "null", "C:\\", "<", "in .");
  });

  test("Start fresh sends what the dialog's status said, once, and the empty list shows", async () => {
    const s = await broken(UNAV("corruptObject"));
    await tap(fresh());
    const h = hold(s, "memory.startFresh");
    const b = start();
    await user(async () => {
      await click(b);
      await click(b);
    });
    expect(sent(s, "memory.startFresh")).toEqual([
      { seen: { state: "unavailable", reasonKind: "corruptObject" } },
    ]);
    shows(must(dlg()), c("UN-22"));
    await h.release();
    expect(dlg()).toBeNull();
    shows(memory(), c("LD-8"));
  });

  test("not offered when it can't", async () => {
    await broken(UNAV("corruptObject", {}, { canStartFresh: false }));
    expect(named(memory(), c("UN-13", {}, 1))).toHaveLength(0);
  });
});

describe("T-M5-74 the dialog closes when the state moves (UN4)", () => {
  test.each<[string, MemoryStatus, () => void]>([
    ["it works", OK(C1), listed],
    [
      "held",
      HELD0,
      () => {
        shows(card(), c("HC-1"));
      },
    ],
    [
      "another reason",
      UNAV("corruptObject"),
      () => {
        shows(memory(), c("UN-8"));
      },
    ],
  ])("%s", async (_, status, shown) => {
    const s = await broken(UNAV("ioFailed"));
    await tap(fresh());
    await stat(s, status);
    expect(dlg()).toBeNull();
    shown();
    nothingSent(s);
  });

  test("the same state and reason leave it open, with its focus", async () => {
    const s = await broken(UNAV("ioFailed"));
    await tap(fresh());
    focus(start());
    await stat(s, UNAV("ioFailed"));
    expect(document.activeElement).toBe(start());
  });

  test.each([
    ["Cancel", cancel],
    ["Start fresh", start],
  ])("another file found leaves it open, focus on %s", async (_, on) => {
    const s = await broken(guard("extra"));
    await tap(fresh());
    focus(on());
    const other = `${HOME}\\memory.git\\other`;
    for (const [status, words] of [
      [guard("extra", { path: other }), c("UN-5a")],
      [guard("shared", { path: other }), c("UN-5d")],
      [UNAV("guardFailed", { check: "3" }), c("UN-5")],
    ] as const) {
      await stat(s, status);
      expect(document.activeElement).toBe(on());
      shows(memory(), words);
      nothingSent(s);
    }
    await stat(s, guard("shared", { path: other }));
    shows(memory(), other);
    const h = hold(s, "memory.startFresh");
    await tap(start());
    expect(sent(s, "memory.startFresh")).toEqual([
      { seen: { state: "unavailable", reasonKind: "guardFailed" } },
    ]);
    await h.release();
  });

  test("from a file found, another reason closes it", async () => {
    const s = await broken(guard("extra"));
    await tap(fresh());
    await stat(s, UNAV("ioFailed"));
    expect(dlg()).toBeNull();
    nothingSent(s);
  });
});

describe("T-M5-75 when starting fresh fails (UN5, PB5)", () => {
  test("notAllowed: the dialog closes, and the page as it now is", async () => {
    const s = await broken(UNAV("corruptObject"));
    s.fr.on("memory.startFresh", () => {
      s.w.status = OK(C2);
      throw refuse("notAllowed", { status: OK(C2) });
    });
    await tap(fresh());
    await tap(start());
    expect(dlg()).toBeNull();
    listed();
  });

  test("a failure inside: said in the dialog, and only a new press sends again", async () => {
    const s = await broken(UNAV("corruptObject"));
    failing(s, "memory.startFresh", inside());
    await tap(fresh());
    focus(start());
    await press("Enter");
    expect(document.activeElement).toBe(start());
    shows(must(dlg()), c("UN-21"));
    expect(sent(s, "memory.startFresh")).toHaveLength(1);
    await tap(start());
    expect(sent(s, "memory.startFresh")).toHaveLength(2);
  });

  test.each<[string, MemoryStatus]>([
    ["not working", UNAV("corruptObject")],
    ["held", HELD0],
  ])(
    "refused after its dialog was closed, on the page while %s: said there",
    async (_, status) => {
      const s = await broken(status);
      await tap(fresh());
      const h = hold(s, "memory.startFresh");
      await tap(start());
      await press("Escape");
      expect(dlg()).toBeNull();
      await h.fail(inside());
      shows(memory(), c("UN-21"));
      expect(off(fresh())).toBe(false);
      expect(sent(s, "memory.startFresh")).toHaveLength(1);
    },
  );
});
