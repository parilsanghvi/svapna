// @vitest-environment jsdom
// How often finished tasks used a memory (m5-memory-view-tests.md T-M5-12, 38, 48, 166, 190).
import { describe, expect, test } from "vitest";
import type { MemoryCountsResult } from "../generated/MemoryCountsResult";
import type { MemoryScope } from "../generated/MemoryScope";
import { RelayFailure } from "./harness";
import { M5, c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  C2,
  COUNT,
  COUNTS,
  H1,
  NFULL,
  OK,
  type Opts5,
  P1,
  POLITE,
  type S5,
  U1,
  UH,
  USER,
  btn,
  drop,
  graph,
  hides,
  hold,
  item,
  labels,
  marksAt,
  memory,
  must,
  open as linkTo,
  open5,
  openMemory,
  openP,
  openRow,
  openUser,
  P1_GRAPH,
  reconnect,
  refuse,
  row,
  rows,
  section,
  sent,
  shows,
  stat,
  tap,
  text,
  titleAt,
  titleOf,
  toggle,
  useM5Env,
  write,
} from "./m5-fixtures";

useM5Env();

const OWN = COUNTS(
  37,
  COUNT(A1, { shown: 11, listed: 6, opened: 4, declared: 2 }),
  COUNT(U1, { shown: 5, listed: 5, opened: 3, declared: 2 }),
);
const ALL = COUNTS(
  50,
  COUNT(U1, { shown: 21, listed: 13, opened: 9, declared: 1 }),
  COUNT(A1, { shown: 8, listed: 8, opened: 8, declared: 8 }),
);
const counted = (
  own: MemoryCountsResult = OWN,
  all: MemoryCountsResult = ALL,
): Opts5 => ({
  world: {
    counts: new Map([
      ["", all],
      ["p1", own],
    ]),
  },
});

const fill = (words: string, ...all: number[]): string =>
  all.reduce((w, n) => w.replace("<n>", String(n)), words);
const used = (opened: number, declared: number): string =>
  fill(must(M5["TR-11"].split(" · ")[1]), opened, declared);
const above = (n: number): string => c("TR-11", { n });
const inAll = (n: number): string => c("TR-11", { n }, 2);
const inUse = (...five: number[]): string => fill(M5["ND-13"], ...five);

const numbers1 = (r: Element): string =>
  marksAt(r)
    .filter((m) => /opened|declared|tasks/.test(m))
    .join(" ");
const numbers = (id: string): string => numbers1(row(titleOf(id)));
const none = (): void => {
  hides(memory(), "declared", "finished task", "in all projects");
  for (const r of rows()) {
    expect(r.getAttribute("aria-label")).not.toMatch(/opened|declared|\d/);
  }
};
const scopes = (s: S5): MemoryScope[] =>
  sent(s, "memory.counts").map((p) => p.scope as MemoryScope);
const failsFor =
  (which: "user" | "project", error = refuse("busy")) =>
  (w: S5["w"]) => ({
    "memory.counts": (p: Record<string, unknown>) => {
      const scope = p.scope as MemoryScope;
      if (scope.kind === which) {
        throw error;
      }
      return w.counts.get(scope.kind === "user" ? "" : scope.projectId);
    },
  });

// Each scope's answer waits until the case lets it go.
async function waiting(o: Opts5 = counted()): Promise<{
  s: S5;
  answers: (which: "user" | "project", failure?: RelayFailure) => Promise<void>;
}> {
  const held = new Map<string, [() => void, (e: RelayFailure) => void]>();
  const s = await open5({
    ...o,
    more: (w) => ({
      "memory.counts": (p) => {
        const scope = p.scope as MemoryScope;
        return new Promise((resolve, reject) => {
          held.set(scope.kind, [
            () => {
              resolve(w.counts.get(scope.kind === "user" ? "" : "p1"));
            },
            reject,
          ]);
        });
      },
    }),
  });
  return {
    s,
    answers: async (which, failure) => {
      const [give, refuse1] = must(held.get(which));
      if (failure === undefined) {
        give();
      } else {
        refuse1(failure);
      }
      await stat(s, s.w.status);
    },
  };
}

describe("T-M5-12 the counts wait for the first paint (LD2)", () => {
  test("a project's list asks for both scopes, once its rows show", async () => {
    const s = await open5(counted());
    const h = hold(s, "memory.graph");
    await openP();
    expect(scopes(s)).toEqual([]);
    await h.release();
    expect(rows().length).toBeGreaterThan(0);
    expect(scopes(s)).toHaveLength(2);
    expect(scopes(s)).toEqual(expect.arrayContaining([P1, USER]));
  });

  test("with no user memory on it, for the project only", async () => {
    const s = await open5({
      world: {
        graphs: new Map([
          [
            "p1",
            graph(
              P1,
              linkTo(H1),
              P1_GRAPH.items.filter((i) => i.id === H1),
            ),
          ],
        ]),
      },
    });
    await openP();
    expect(scopes(s)).toEqual([P1]);
  });

  test("the user page and a memory's page ask for their own scope", async () => {
    const s = await open5(counted());
    await openUser();
    expect(scopes(s)).toEqual([USER]);
    s.fr.calls.length = 0;
    await openRow(titleOf(U1));
    expect(scopes(s)).toEqual([USER]);
    await openP();
    s.fr.calls.length = 0;
    await openMemory(A1);
    expect(scopes(s)).toEqual([P1]);
  });

  test("the deleted list asks for none", async () => {
    const s = await open5(counted());
    await openP();
    s.fr.calls.length = 0;
    await tap(btn(c("TR-14", {}, 3)));
    expect(scopes(s)).toEqual([]);
  });
});

describe("T-M5-38 use counts on the list (TR6)", () => {
  test("the line above, and each row's own numbers", async () => {
    await open5(counted());
    await openP();
    shows(memory(), above(37));
    expect(numbers(A1)).toBe(used(4, 2));
    expect(numbers(H1)).toBe(used(0, 0));
    expect(numbers(U1)).toBe(`${used(9, 1)} ${inAll(50)}`);
    const list = must(memory().querySelector('[role="tree"]'));
    const line = must(
      Array.from(memory().querySelectorAll("p")).find(
        (p) => text(p) === above(37),
      ),
    );
    expect(line.compareDocumentPosition(list)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
  });

  test("the last two numbers aren't on a row, and nothing judges a memory", async () => {
    await open5(counted());
    await openP();
    for (const r of rows()) {
      expect(text(r)).not.toMatch(/shown|listed|\b(11|6|21|13)\b/);
      expect(text(r)).not.toMatch(/\b(un|never |not )used\b|\b(good|bad)\b/i);
      for (const m of r.querySelectorAll(".memory-mark")) {
        if (text(m).includes("opened")) {
          expect(m.className).toBe("memory-mark");
        }
      }
    }
  });

  test("rows in the filter and in a branch have them too", async () => {
    await open5(counted(COUNTS(37, COUNT(A2, { opened: 7, declared: 5 }))));
    await openP();
    await toggle(titleOf(H1));
    expect(numbers(A2)).toBe(used(7, 5));
    expect(numbers(A3)).toBe(used(0, 0));
    await write(
      must(memory().querySelector("textarea")),
      titleOf(A2).slice(0, 8),
    );
    expect(numbers(A2)).toBe(used(7, 5));
    shows(memory(), above(37));
  });

  test("on the way, and after an error: absent, and nothing else changes", async () => {
    const { s, answers } = await waiting();
    await openP();
    const before = rows().map(text);
    none();
    await answers("project", refuse("busy"));
    await answers("user", new RelayFailure(-32603, "LEAK"));
    none();
    expect(rows().map(text)).toEqual(before);
    expect(memory().querySelectorAll("p.memory-use")).toHaveLength(1);
    for (const r of rows()) {
      expect(r.querySelectorAll(".memory-mark-room")).toHaveLength(1);
    }
    hides(memory(), c("LD-3"), c("PB-80"), c("LD-5"));
    expect([...POLITE(), ...ASSERT()].join(" ")).not.toMatch(/declared|LEAK/);
    expect(scopes(s)).toHaveLength(2);
  });

  test("one scope failing leaves the other's numbers", async () => {
    await open5({ ...counted(), more: failsFor("project") });
    await openP();
    expect(numbers(U1)).toBe(`${used(9, 1)} ${inAll(50)}`);
    expect(numbers(A1)).toBe("");
    hides(memory(), above(37));
  });

  test("a project with no finished task has no numbers and no line", async () => {
    await open5(counted(COUNTS(0), COUNTS(4, COUNT(U1, { opened: 3 }))));
    await openP();
    hides(memory(), "finished task");
    for (const id of [A1, H1]) {
      expect(numbers(id)).toBe("");
      expect(
        must(row(titleOf(id)).getAttribute("aria-label")).endsWith(titleOf(id)),
      ).toBe(true);
    }
    expect(numbers(U1)).toBe(`${used(3, 0)} ${inAll(4)}`);
  });

  test("a user scope with none: only the project's", async () => {
    await open5(counted(OWN, COUNTS(0)));
    await openP();
    shows(memory(), above(37));
    expect(numbers(A1)).toBe(used(4, 2));
    expect(numbers(U1)).toBe("");
  });

  test("the first finished task brings them, on the next page", async () => {
    const s = await open5(counted(COUNTS(0), COUNTS(0)));
    await openP();
    none();
    s.w.counts.set("p1", COUNTS(1, COUNT(A1, { opened: 1 })));
    s.w.counts.set("", COUNTS(2));
    await openUser();
    expect(numbers(U1)).toBe(used(0, 0));
    await openP();
    expect(numbers(A1)).toBe(used(1, 0));
    expect(numbers(U1)).toBe(`${used(0, 0)} ${inAll(2)}`);
    await openUser();
    hold(s, "memory.counts");
    await openP();
    expect(memory().querySelector("p.memory-use")).not.toBeNull();
    expect(row(titleOf(A1)).querySelector(".memory-mark-room")).not.toBeNull();
  });

  test("one task is said in the singular", async () => {
    await open5(counted(COUNTS(1), COUNTS(1)));
    await openP();
    shows(memory(), above(1).replace("tasks", "task"));
    expect(numbers(A1)).toBe(used(0, 0));
    expect(numbers(U1)).toMatch(
      /^opened 0, declared 0 in the last 1 task in all projects$/,
    );
    hides(memory(), "1 tasks", "1 finished tasks");
  });

  test("the user page: the user scope's for every row", async () => {
    await open5(counted());
    await openUser();
    shows(memory(), above(50));
    expect(numbers(U1)).toBe(used(9, 1));
    expect(numbers(UH)).toBe(used(0, 0));
    hides(memory(), "in all projects");
  });

  test("an answer that comes after the user left is dropped (LD5)", async () => {
    const { answers } = await waiting();
    await openP();
    await openUser();
    await answers("project");
    none();
    await answers("user");
    expect(numbers(U1)).toBe(used(9, 1));
  });

  test("another commit asks again, and the old numbers aren't mixed in", async () => {
    const s = await open5(counted());
    await openP();
    s.w.counts.set("p1", COUNTS(38, COUNT(A1, { opened: 5, declared: 3 })));
    await stat(s, OK(C2));
    shows(memory(), above(38));
    expect(numbers(A1)).toBe(used(5, 3));
    await drop(s);
    s.w.counts.set("p1", COUNTS(39, COUNT(A1, { opened: 6, declared: 3 })));
    await reconnect(s);
    shows(memory(), above(39));
    expect(numbers(A1)).toBe(used(6, 3));
  });
});

describe("T-M5-48 use on a memory's page (ND5)", () => {
  const USE = c("ND-1", {}, 5);
  const full = { nodes: new Map([[A1, NFULL]]) };
  const opened = async (o: Opts5, id = A1): Promise<S5> => {
    const s = await open5({ ...o, world: { ...full, ...o.world } });
    await openP();
    await openMemory(id);
    return s;
  };
  const room = () => memory().querySelector(".memory-use-room");
  const noUse = () => {
    expect(labels()).not.toContain(USE);
    hides(memory(), "finished task", "declared in", c("ND-14"));
  };

  test("its four numbers in order, between the references and the evidence", async () => {
    await opened(counted());
    expect(text(section(USE))).toBe(`${USE}${inUse(37, 11, 6, 4, 2)}`);
    const at = labels().indexOf(USE);
    expect(labels()[at - 1]).toContain(c("ND-1", {}, 4));
    expect(labels()[at + 1]).toContain(c("ND-1", {}, 6));
    hides(memory(), c("ND-14"));
  });

  test("not in the answer: four zeros", async () => {
    await opened(counted(COUNTS(37)));
    shows(section(USE), inUse(37, 0, 0, 0, 0));
  });

  test("a user memory: the user scope's, counted in all projects, from either list", async () => {
    await opened(counted(), U1);
    const wanted = `${USE}${inUse(50, 21, 13, 9, 1)} ${c("ND-14")}`;
    expect(text(section(USE))).toBe(wanted);
    await openUser();
    await openRow(titleOf(U1));
    expect(text(section(USE))).toBe(wanted);
  });

  test("on the way: absent, with no error", async () => {
    const { answers } = await waiting({
      world: { ...counted().world, ...full },
    });
    await openP();
    await openMemory(A1);
    noUse();
    expect(room()).not.toBeNull();
    await answers("project");
    shows(section(USE), inUse(37, 11, 6, 4, 2));
    expect(room()).toBeNull();
  });

  test("a failed answer: the section and its room are gone, with no error", async () => {
    await opened({ ...counted(), more: failsFor("project") });
    noUse();
    expect(room()).toBeNull();
    hides(memory(), c("LD-3"), c("PB-80"), c("LD-5"));
  });

  test("no finished task: no section, by the memory's own scope", async () => {
    await opened(counted(COUNTS(0)));
    noUse();
    await openP();
    await openMemory(U1);
    shows(section(USE), inUse(50, 21, 13, 9, 1), c("ND-14"));
  });

  test("no finished task in any project", async () => {
    await opened(counted(OWN, COUNTS(0)), U1);
    noUse();
  });

  test("an older version has none", async () => {
    await opened(counted());
    await tap(
      must(
        section(c("ND-1", {}, 7)).querySelectorAll<HTMLButtonElement>(
          "li button",
        )[1],
      ),
    );
    shows(memory(), "This is how the memory was on");
    noUse();
    expect(room()).toBeNull();
  });
});

describe("T-M5-190 a title that reads like the numbers (LO3, ES9, TR3)", () => {
  test("a title that says opened and declared is only a title", async () => {
    const like = used(9, 1);
    const s = await open5(counted());
    s.setGraph(
      graph(
        P1,
        linkTo(H1, A1),
        [
          item(H1, "Heading", { links: linkTo(A1) }),
          item(A1, like, { pinned: true }),
        ],
        [],
      ),
    );
    await openP();
    const r = row(like);
    expect(titleAt(r).textContent).toBe(like);
    expect(numbers1(r)).toBe(used(4, 2));
    for (const m of r.querySelectorAll(".memory-mark")) {
      expect(titleAt(r).contains(m)).toBe(false);
    }
    const name = must(r.getAttribute("aria-label"));
    expect(name.indexOf(c("TR-3"))).toBeLessThan(name.indexOf(like));
    expect(name.endsWith(`${like}, ${used(4, 2)}`)).toBe(true);
  });
});

describe("T-M5-166 a user memory that a project's tasks opened (TR6)", () => {
  test.each([
    ["project", "user"],
    ["user", "project"],
  ] as const)("the same when %s's answer comes first", async (one, two) => {
    const { answers } = await waiting();
    await openP();
    await answers(one);
    await answers(two);
    expect(numbers(U1)).toBe(`${used(9, 1)} ${inAll(50)}`);
    expect(numbers(A1)).toBe(used(4, 2));
    shows(memory(), above(37));
  });

  test("the user scope's answer on its way: A1 has its own, U1 none", async () => {
    const { answers } = await waiting();
    await openP();
    await answers("project");
    expect(numbers(A1)).toBe(used(4, 2));
    shows(memory(), above(37));
    expect(numbers(U1)).toBe("");
    hides(memory(), "in all projects");
  });

  test("the project's answer on its way: U1 has its own, A1 none", async () => {
    const { answers } = await waiting();
    await openP();
    await answers("user");
    expect(numbers(U1)).toBe(`${used(9, 1)} ${inAll(50)}`);
    expect(numbers(A1)).toBe("");
  });

  test("the user scope's failed: A1 has its own", async () => {
    await open5({ ...counted(), more: failsFor("user") });
    await openP();
    expect(numbers(A1)).toBe(used(4, 2));
    expect(numbers(U1)).toBe("");
    shows(memory(), above(37));
  });

  test("the user scope's answer leaves it out: zeros, of 50", async () => {
    await open5(counted(OWN, COUNTS(50)));
    await openP();
    expect(numbers(U1)).toBe(`${used(0, 0)} ${inAll(50)}`);
  });

  test("the user scope's numbers for a project's memory are ignored", async () => {
    await open5(counted(COUNTS(37)));
    await openP();
    expect(numbers(A1)).toBe(used(0, 0));
    await openRow(titleOf(A1));
    shows(memory(), inUse(37, 0, 0, 0, 0));
  });
});
