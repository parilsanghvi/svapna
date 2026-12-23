// @vitest-environment jsdom
// M5a's pages, ways in and out, and reading (m5-memory-view-tests.md T-M5-03 to 24, 167, 168, 177, 178).
import { act, cleanup } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { note, rpcError } from "./harness";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  C1,
  C2,
  HABS,
  HELD,
  HELD0,
  HFOR,
  MEM,
  MEMP,
  OCH,
  OK,
  P1,
  P1_GRAPH,
  P2,
  P4,
  P4_ID,
  POLITE,
  REASONS,
  type S5,
  START,
  U1,
  U2,
  UH,
  UNAV,
  USER,
  accept,
  btn,
  card,
  drop,
  failing,
  files,
  focus,
  graph,
  H1,
  h1,
  hides,
  hold,
  inOrder,
  inside,
  item,
  links,
  maybe,
  memory,
  memoryCalls,
  must,
  named,
  noCard,
  nothingSent,
  off,
  open as linkTo,
  open5,
  openMemory,
  openP,
  openRow,
  openUser,
  press,
  push,
  reconnect,
  refuse,
  rest,
  row,
  rowTitles,
  rows,
  section,
  sent,
  shows,
  sidebar,
  stat,
  tap,
  text,
  titleOf,
  toggle,
  undo,
  useM5Env,
  version,
  working,
  write,
} from "./m5-fixtures";
import {
  COPY,
  button,
  chatPane,
  chatRow,
  drafted,
  gear,
  o1Info,
  o9Info,
  pages,
} from "./o9-fixtures";

useM5Env(["notify_waiting", "pick_folder"]);

beforeEach(() => {
  Element.prototype.scrollIntoView = () => undefined;
});

const back = (): Promise<void> => tap(btn(c("PG-7")));
const filterBox = (): HTMLTextAreaElement =>
  must(
    memory().querySelector<HTMLTextAreaElement>('[data-focus="memory-filter"]'),
  );
const scroller = (): HTMLElement =>
  must(memory().querySelector<HTMLElement>(".settings-scroll"));
const openId = (s: S5) => s.store.getSnapshot().openChatId;
const onlyMemory = () => {
  expect(pages()).toHaveLength(1);
  expect(chatPane0()).toBeNull();
};
const chatPane0 = () => document.querySelector("section.chat");
const h1s = () => Array.from(document.querySelectorAll("h1")).map(text);

async function openVersion(at = 1): Promise<void> {
  await tap(must(section(c("ND-1", {}, 7)).querySelectorAll("ul button")[at]));
}
const openDeleted = (): Promise<void> => tap(btn(c("TR-14", {}, 3)));

describe("T-M5-05 two ways in (PG1, PG4)", () => {
  test("the foot's button opens the page for all projects", async () => {
    await open5();
    const last = must(
      Array.from(sidebar().querySelectorAll("[data-chat-id], .chat-row")).at(
        -1,
      ),
    );
    expect(
      last.compareDocumentPosition(MEM()) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    expect(text(MEM())).toBe(c("PG-1"));
    expect(named(sidebar(), c("PG-1"))).toHaveLength(1);
    await openUser();
    expect(text(h1())).toBe(c("PG-3"));
    const lead = must(
      Array.from(memory().querySelectorAll("p")).find(
        (p) => text(p) === c("PG-5"),
      ),
    );
    expect(must(lead.nextElementSibling).contains(btn(c("TR-14", {}, 3)))).toBe(
      true,
    );
  });

  test("each project's head has its own, beside the settings button", async () => {
    await open5();
    for (const name of ["alpha", "beta"]) {
      expect(MEMP(name).parentElement).toBe(gear(name).parentElement);
    }
    await openP();
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
  });

  test.each([
    ["held", HELD],
    ["unavailable", UNAV("ioFailed")],
  ])("no badge on a project's button while %s", async (_, status) => {
    const s = await open5();
    const before = MEMP("alpha").outerHTML;
    await stat(s, status);
    expect(MEMP("alpha").outerHTML).toBe(before);
    expect(MEMP("beta").querySelector(".badge")).toBeNull();
  });
});

describe("T-M5-06 one view at a time (PG2, PG3)", () => {
  test("the page takes the chat's place, and a chat takes the page's", async () => {
    const s = await open5({ open: "c2" });
    await openUser();
    expect(document.querySelector('[data-focus="composer"]')).toBeNull();
    onlyMemory();
    expect(sidebar()).not.toBeNull();
    await tap(chatRow("c2"));
    expect(maybe()).toBeNull();
    expect(openId(s)).toBe("c2");
    await openUser();
    await tap(must(sidebar().querySelector(".new-chat")));
    expect(maybe()).toBeNull();
  });

  test("Memory, settings, another Memory: one main view each time", async () => {
    await open5();
    await openUser();
    onlyMemory();
    await tap(gear("alpha"));
    expect(maybe()).toBeNull();
    expect(h1s()).toEqual([COPY.S1("alpha")]);
    await openP("beta");
    onlyMemory();
    expect(h1s()).toEqual([c("PG-4", { name: "beta" })]);
  });

  test("every page has one heading and one Back", async () => {
    await open5();
    const one = () => {
      expect(memory().querySelectorAll("h1")).toHaveLength(1);
      expect(named(memory(), c("PG-7"))).toHaveLength(1);
    };
    await openP();
    one();
    await openMemory(A1);
    one();
    await openVersion();
    shows(memory(), "This is how the memory was on");
    one();
    await openP();
    await openDeleted();
    expect(text(h1())).toBe(c("DL-1"));
    one();
  });
});

describe("T-M5-07 Back (PG3, KB2)", () => {
  test("each step back shows the page it came from, focus where it was", async () => {
    await open5();
    await openP();
    await openMemory(A1);
    await tap(must(must(links(0)[0]).querySelector("button")));
    expect(text(h1())).toBe(titleOf(UH));
    await tap(must(must(links(0)[0]).querySelector("button")));
    expect(text(h1())).toBe(titleOf(U2));
    await back();
    expect(text(h1())).toBe(titleOf(UH));
    expect(text(document.activeElement)).toBe(titleOf(U2));
    await back();
    expect(text(h1())).toBe(titleOf(A1));
    expect(text(document.activeElement)).toBe(titleOf(UH));
    await back();
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    expect(document.activeElement).toBe(row(titleOf(A1)));
  });

  test("the list is as it was left: branches, filter, scroll", async () => {
    await open5();
    await openP();
    await toggle(titleOf(H1));
    act(() => {
      scroller().scrollTop = 140;
    });
    await openRow(titleOf(A2));
    await back();
    expect(rowTitles()).toEqual([H1, A2, A3, A1, U1].map(titleOf));
    expect(scroller().scrollTop).toBe(140);
    await write(filterBox(), "pnpm");
    await openRow(titleOf(A1));
    await back();
    expect(filterBox().value).toBe("pnpm");
    expect(rowTitles()).toEqual([titleOf(A1)]);
  });

  test("focus from a Linked from entry and from a history line", async () => {
    await open5();
    await openP();
    await openMemory(A2);
    const from = must(must(links(2)[0]).querySelector("button"));
    const name = text(from);
    await tap(from);
    await back();
    expect(text(document.activeElement)).toBe(name);
    await openVersion();
    await back();
    expect(document.activeElement).toBe(
      section(c("ND-1", {}, 7)).querySelectorAll("ul button")[1],
    );
  });

  test("the row is gone when Back shows the list: the heading has focus", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    s.w.status = OK(C2);
    s.setGraph(
      graph(
        P1,
        linkTo(H1, U1),
        P1_GRAPH.items.filter((i) => i.id !== A1),
        P1_GRAPH.linked,
      ),
    );
    await back();
    expect(rowTitles()).not.toContain(titleOf(A1));
    expect(document.activeElement).toBe(h1());
  });
});

describe("T-M5-08 a project page's path and first line (PG5, SN3)", () => {
  test("the path under the heading, in the part that scrolls, and PG-6 above the buttons", async () => {
    await open5();
    await openP();
    inOrder(memory(), [
      c("PG-4", { name: "alpha" }),
      "C:\\work\\alpha",
      c("PG-6"),
      c("TR-14", {}, 3),
    ]);
    const path = must(memory().querySelector(".memory-path"));
    expect(path.closest("header")).toBeNull();
    expect(scroller().contains(path)).toBe(true);
  });

  test("held: SN-3 first, then the path, and no card", async () => {
    await open5({ status: HELD });
    await openP();
    inOrder(must(memory().querySelector(".settings-inner")), [
      c("SN-3"),
      "C:\\work\\alpha",
      c("PG-6"),
    ]);
    expect(
      text(memory().querySelector(".settings-inner")).startsWith(c("SN-3")),
    ).toBe(true);
    expect(noCard()).toBe(true);
  });

  test("unavailable: SN-4 first, then the path, and nothing more", async () => {
    await open5({ status: UNAV("ioFailed") });
    await openP();
    expect(text(memory().querySelector(".settings-inner"))).toBe(
      `${c("SN-4")} ${c("SN-4", {}, 1)}C:\\work\\alpha`,
    );
    expect(memory().querySelector(".save-bar")).toBeNull();
  });
});

describe("T-M5-09 projects with no chats (PG6)", () => {
  const list = () =>
    Array.from(section(c("PG-8")).querySelectorAll("li")).map(text);

  test("those with something in memory and no group, each as it may be named", async () => {
    await open5();
    await openUser();
    expect(list()).toEqual(["gamma C:\\work\\gamma", `${c("PG-9")} ${P4_ID}`]);
    const p4 = must(section(c("PG-8")).querySelectorAll("li")[1]);
    const words = must(
      Array.from(p4.querySelectorAll("*")).find((e) => text(e) === c("PG-9")),
    );
    expect(words.closest("button")).toBeNull();
    expect(btn(P4_ID, p4).querySelector("code")).not.toBeNull();
    await tap(btn("gamma", section(c("PG-8"))));
    expect(text(h1())).toBe(c("PG-4", { name: "gamma" }));
  });

  test("nothing to list, no section; one with neither memories nor deleted ones isn't listed", async () => {
    const s = await open5();
    s.w.scopes = s.w.scopes
      .slice(0, 4)
      .map((x) =>
        x.projectPath === "C:\\work\\gamma" ? { ...x, memories: 0 } : x,
      );
    await openUser();
    expect(text(memory())).not.toContain(c("PG-8"));
  });

  test.each([5, 1])("more: %i says how many are left out", async (more) => {
    await open5({ world: { scopesMore: more } });
    await openUser();
    shows(section(c("PG-8")), c("PG-10", { n: more }));
    if (more === 1) {
      expect(c("PG-10", { n: 1 })).toBe("And 1 more project.");
    }
  });

  test("a project whose last chat goes joins the list", async () => {
    const s = await open5();
    s.w.scopes = s.w.scopes.map((x) =>
      x.projectPath === "C:\\work\\beta" ? { ...x, memories: 1 } : x,
    );
    await openUser();
    expect(list().some((l) => l.startsWith("beta"))).toBe(false);
    await push(s, [note("chat.deleted", { chatId: "c3" })]);
    await rest();
    expect(list()).toContain("beta C:\\work\\beta");
  });

  test.each([
    ["the card", HELD, () => c("HC-1")],
    ["nothing", OK(C1), () => c("PG-3")],
  ])("the order on the page, with %s first", async (_, status, first) => {
    await open5({ status });
    await openUser();
    inOrder(memory(), [first(), c("PG-5"), titleOf(UH), c("PG-8")]);
  });
});

describe("T-M5-10 the page of a project with no chats (PG7)", () => {
  test("p3's page works like any other", async () => {
    await open5();
    await openUser();
    await tap(btn("gamma"));
    expect(named(sidebar(), c("PG-2", { name: "gamma" }))).toHaveLength(0);
    expect(rowTitles()).toEqual(["Gamma one", "Gamma two"]);
    await openRow("Gamma one");
    expect(text(h1())).toBe("Gamma one");
    await back();
    await openDeleted();
    shows(memory(), "An old rule");
  });

  test("p4's page is headed PG-11 with its id, and its deleted entry opens", async () => {
    const s = await open5();
    await openUser();
    await tap(btn(P4_ID));
    expect(text(h1())).toBe(c("PG-11"));
    shows(memory(), P4_ID);
    await openDeleted();
    expect(sent(s, "memory.deleted").at(-1)).toMatchObject({ scope: P4 });
    const entry = must(
      Array.from(memory().querySelectorAll("li")).find((l) =>
        text(l).includes("An old rule"),
      ),
    );
    const fold = must(entry.querySelector("button"));
    await tap(fold);
    await tap(must(entry.querySelector(".memory-history button")));
    expect(sent(s, "memory.version").at(-1)).toMatchObject({ scope: P4 });
  });
});

const READS: [string, (s: S5) => Promise<void>, string[]][] = [
  ["the user list", openUser, ["memory.graph user", "memory.scopes"]],
  ["p1's list", () => openP(), ["memory.graph p1"]],
  [
    "a memory",
    async (s) => {
      await openP();
      s.fr.calls.length = 0;
      await openMemory(A1);
    },
    ["memory.graph p1", `memory.node ${A1}`, `memory.history ${A1}`],
  ],
  [
    "a project memory's older version",
    async (s) => {
      await openP();
      await openMemory(A1);
      s.fr.calls.length = 0;
      await openVersion();
    },
    ["memory.graph p1", "memory.graph user", `memory.version ${A1}`],
  ],
  [
    "a user memory's older version",
    async (s) => {
      await openUser();
      await openMemory(U1);
      s.fr.calls.length = 0;
      await openVersion();
    },
    ["memory.graph user", `memory.version ${U1}`],
  ],
  [
    "the deleted list",
    async (s) => {
      await openP();
      s.fr.calls.length = 0;
      await openDeleted();
    },
    ["memory.deleted p1"],
  ],
];
const named2 = (s: S5): string[] =>
  s.fr.calls
    .filter((x) => x.method?.startsWith("memory."))
    .map((x) => {
      const p = x.params as {
        scope?: { kind: string; projectId?: string };
        id?: string;
      };
      const of = p.id ?? p.scope?.projectId ?? p.scope?.kind;
      return of === undefined ? must(x.method) : `${must(x.method)} ${of}`;
    });

describe("T-M5-11 what each page reads (LD1)", () => {
  test.each(READS)("%s", async (_, go, wanted) => {
    const s = await open5();
    s.fr.calls.length = 0;
    await go(s);
    const all = named2(s).filter((m) => !/checkCodeRefs|cancelCheck/.test(m));
    expect(all[0]).toBe("memory.getStatus");
    expect(all.slice(1).toSorted()).toEqual(wanted.toSorted());
  });

  test.each([START, UNAV("ioFailed")])(
    "none of them follows $state",
    async (status) => {
      const s = await open5({ status });
      s.fr.calls.length = 0;
      await openP();
      expect(memoryCalls(s)).toEqual(["memory.getStatus"]);
    },
  );

  test("getStatus comes alone", async () => {
    const s = await open5();
    const h = hold(s, "memory.getStatus");
    s.fr.calls.length = 0;
    await openUser();
    expect(memoryCalls(s)).toEqual(["memory.getStatus"]);
    await h.release();
    expect(memoryCalls(s).length).toBeGreaterThan(1);
  });

  test("a version is asked for at its own commit", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    await openVersion(1);
    expect(sent(s, "memory.version")).toEqual([
      expect.objectContaining({ id: A1, commit: version("a1").commit }),
    ]);
  });
});

describe("T-M5-12 the checks wait for the first paint (LD2)", () => {
  test("a project's list asks once its rows show", async () => {
    const s = await open5();
    const h = hold(s, "memory.graph");
    await openP();
    expect(sent(s, "memory.checkCodeRefs")).toHaveLength(0);
    await h.release();
    expect(rows().length).toBeGreaterThan(0);
    const asked = sent(s, "memory.checkCodeRefs");
    expect(asked).toHaveLength(1);
    expect(asked[0]).toMatchObject({ projectId: "p1", commit: C1 });
    expect(asked[0]).not.toHaveProperty("id");
    expect(must(asked[0]).checkId).toMatch(/^[A-Za-z0-9-]{1,64}$/);
  });

  test("none on the user page, on a list with no references, or on such a memory", async () => {
    const s = await open5();
    await openUser();
    await tap(btn("gamma"));
    expect(sent(s, "memory.checkCodeRefs")).toHaveLength(0);
    await openP();
    s.fr.calls.length = 0;
    await openMemory(A3);
    expect(sent(s, "memory.checkCodeRefs")).toHaveLength(0);
  });

  test("a memory's page asks for its own, under another name each time", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    await back();
    const asked = sent(s, "memory.checkCodeRefs");
    expect(asked[1]).toMatchObject({ id: A1 });
    expect(new Set(asked.map((a) => a.checkId)).size).toBe(asked.length);
    expect(asked.length).toBeGreaterThan(1);
  });
});

describe("T-M5-13 one commit on a page (LD3)", () => {
  const both = (s: S5, at: () => string, at2: () => string) => {
    s.fr.on("memory.graph", (p) => ({
      ...(s.answer("memory.graph", p) as object),
      commit: at(),
    }));
    s.fr.on("memory.node", (p) => ({
      ...(s.answer("memory.node", p) as object),
      commit: at2(),
    }));
    s.fr.on("memory.history", (p) => ({
      ...(s.answer("memory.history", p) as object),
      commit: at2(),
    }));
  };

  test("answers of two commits are read again until they agree", async () => {
    const s = await open5();
    await openP();
    let graphs = 0;
    both(
      s,
      () => (++graphs === 1 ? C1 : C2),
      () => C2,
    );
    s.fr.on("memory.graph", (p) => {
      graphs += 1;
      const g = s.answer("memory.graph", p) as object;
      return graphs === 1
        ? { ...g, commit: C1, items: [item(A2, "Title at the old commit")] }
        : { ...g, commit: C2 };
    });
    await openMemory(A1);
    expect(graphs).toBe(2);
    expect(text(h1())).toBe(titleOf(A1));
    shows(must(links(1)[0]), titleOf(A2));
    hides(memory(), "Title at the old commit");
  });

  test("three tries, then LD-4 with Try again, which starts over", async () => {
    const s = await open5();
    await openP();
    both(
      s,
      () => C1,
      () => C2,
    );
    s.fr.calls.length = 0;
    await openMemory(A1);
    expect(sent(s, "memory.node")).toHaveLength(3);
    shows(memory(), c("LD-4"));
    working(s, "memory.graph");
    working(s, "memory.node");
    working(s, "memory.history");
    await tap(btn(c("LD-5")));
    hides(memory(), c("LD-4"));
    shows(memory(), "Installs run through pnpm.");
  });

  test("an older version's two graphs follow the same rule", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    s.fr.on("memory.graph", (p) => ({
      ...(s.answer("memory.graph", p) as object),
      commit: (p.scope as { kind: string }).kind === "user" ? C2 : C1,
    }));
    s.fr.calls.length = 0;
    await openVersion();
    expect(sent(s, "memory.graph")).toHaveLength(6);
    shows(memory(), c("LD-4"));
  });
});

describe("T-M5-14 a change elsewhere is read in place (LD4)", () => {
  const changed = (s: S5) => {
    s.setGraph(
      graph(
        P1,
        P1_GRAPH.root,
        P1_GRAPH.items.map((i) =>
          i.id === A3 ? { ...i, title: "CI runs on two systems" } : i,
        ),
        P1_GRAPH.linked,
      ),
    );
  };

  test("branches, focus and scroll stay, and the old list until the new one is in", async () => {
    const s = await open5();
    await openP();
    await toggle(titleOf(H1));
    act(() => {
      scroller().scrollTop = 90;
    });
    focus(row(titleOf(A2)));
    changed(s);
    const h = hold(s, "memory.graph");
    await stat(s, OK(C2));
    expect(rowTitles()).toContain(titleOf(A3));
    hides(memory(), c("LD-1"));
    await h.release();
    expect(rowTitles()).toEqual([
      titleOf(H1),
      titleOf(A2),
      "CI runs on two systems",
      titleOf(A1),
      titleOf(U1),
    ]);
    expect(document.activeElement).toBe(row(titleOf(A2)));
    expect(scroller().scrollTop).toBe(90);
  });

  test("a filter stays typed, with focus in its box", async () => {
    const s = await open5();
    await openP();
    focus(filterBox());
    await write(filterBox(), "two systems");
    expect(rows()).toHaveLength(0);
    changed(s);
    await stat(s, OK(C2));
    expect(filterBox().value).toBe("two systems");
    expect(document.activeElement).toBe(filterBox());
    expect(rowTitles()).toEqual(["CI runs on two systems"]);
  });

  test("the same commit reads nothing; of two, the second's content shows", async () => {
    const s = await open5();
    await openP();
    s.fr.calls.length = 0;
    await stat(s, OK(C1));
    expect(memoryCalls(s)).toEqual([]);
    const h = hold(s, "memory.graph");
    await stat(s, OK(C2));
    changed(s);
    await stat(s, OK("c3".repeat(20)));
    await h.release({
      ...P1_GRAPH,
      root: [],
      items: [],
      linked: [],
      commit: C2,
    });
    await toggle(titleOf(H1));
    expect(rowTitles()).toContain("CI runs on two systems");
  });

  test("the row with focus is gone: focus is on the heading", async () => {
    const s = await open5();
    await openP();
    focus(row(titleOf(A1)));
    s.setGraph(
      graph(
        P1,
        linkTo(H1, U1),
        P1_GRAPH.items.filter((i) => i.id !== A1),
        P1_GRAPH.linked,
      ),
    );
    await stat(s, OK(C2));
    expect(document.activeElement).toBe(h1());
  });
});

describe("T-M5-15 the open memory is deleted elsewhere (LD4, LD7)", () => {
  const gone = (s: S5) => {
    failing(s, "memory.node", refuse("deletedMemory"));
    failing(s, "memory.history", refuse("deletedMemory"));
    s.w.deleted = [
      { id: A1, title: titleOf(A1), deleted: "2026-12-05T10:00:00Z" },
      ...s.w.deleted,
    ];
  };

  test("LD-6, and the way to its entry", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    gone(s);
    await stat(s, OK(C2));
    shows(memory(), c("LD-6"));
    await tap(btn(c("LD-6b")));
    expect(text(h1())).toBe(c("DL-1"));
    expect(text(must(document.activeElement).closest("li"))).toContain(
      titleOf(A1),
    );
  });

  test("not in the deleted list either: LD-6 alone", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    failing(s, "memory.node", refuse("unknownMemory"));
    failing(s, "memory.history", refuse("unknownMemory"));
    s.w.deleted = [];
    await stat(s, OK(C2));
    shows(memory(), c("LD-6"));
    expect(named(memory(), c("LD-6b"))).toHaveLength(0);
  });

  test("a deleted memory opened from a link is shown in the deleted list, and Back goes past it", async () => {
    const s = await open5();
    await openP();
    await openMemory(A2);
    gone(s);
    await tap(must(must(links(2)[1] ?? links(2)[0]).querySelector("button")));
    expect(text(h1())).toBe(c("DL-1"));
    working(s, "memory.node");
    working(s, "memory.history");
    await back();
    expect(text(h1())).toBe(titleOf(A2));
  });
});

describe("T-M5-16 leaving a page (LD5)", () => {
  test("a running check is cancelled once, by its name, and says nothing after", async () => {
    const s = await open5();
    const h = hold(s, "memory.checkCodeRefs");
    await openP();
    const { checkId } = must(sent(s, "memory.checkCodeRefs")[0]);
    await openUser();
    expect(sent(s, "memory.cancelCheck")).toEqual([{ checkId }]);
    const before = text(document.body);
    const said = POLITE().length;
    await h.fail(refuse("cancelled"));
    expect(text(document.body)).toBe(before);
    expect(POLITE()).toHaveLength(said);
  });

  test("the outside change's check too; with none running nothing is sent", async () => {
    const s = await open5({ status: HELD });
    const h = hold(s, "memory.checkOutside");
    await openUser();
    const { checkId } = must(sent(s, "memory.checkOutside")[0]);
    await openP();
    expect(sent(s, "memory.cancelCheck")).toEqual([{ checkId }]);
    await h.fail(refuse("cancelled"));
    await openUser();
    await openP("beta");
    expect(sent(s, "memory.cancelCheck")).toHaveLength(1);
  });

  test("a late answer for the page before is dropped", async () => {
    const s = await open5();
    await openP();
    const h = hold(s, "memory.node");
    await openMemory(A1);
    await back();
    await openMemory(A2);
    const old = s.answer("memory.node", { id: A1 });
    await h.release(old);
    expect(text(h1())).toBe(titleOf(A2));
    hides(memory(), "Installs run through pnpm.");
    const g = hold(s, "memory.graph");
    await openP("beta");
    await openP();
    await g.release({ ...graph(P2, [], []), commit: C1 });
    expect(rowTitles()).toContain(titleOf(A1));
  });

  test("a late version and a late change too", async () => {
    const s = await open5({ status: HELD });
    await openP();
    await openMemory(A1);
    const v = hold(s, "memory.version");
    await openVersion();
    await back();
    await v.release();
    hides(memory(), "Use npm.");
    const f = hold(s, "memory.outsideFile");
    await openUser();
    await openP();
    await f.release();
    expect(noCard()).toBe(true);
    expect(rowTitles()).toContain(titleOf(A1));
  });
});

describe("T-M5-17 disconnected (LD6, LD8)", () => {
  test("what is on screen stays, and it starts again after", async () => {
    const s = await open5();
    const h = hold(s, "memory.checkCodeRefs");
    await openP();
    const { checkId } = must(sent(s, "memory.checkCodeRefs")[0]);
    const before = rowTitles();
    await drop(s);
    expect(rowTitles()).toEqual(before);
    shows(document.body, "Reconnecting");
    s.fr.calls.length = 0;
    await reconnect(s);
    await h.fail(refuse("cancelled"));
    expect(memoryCalls(s)).toEqual([
      "memory.getStatus",
      "memory.graph",
      "memory.checkCodeRefs",
    ]);
    expect(must(sent(s, "memory.checkCodeRefs")[0]).checkId).not.toBe(checkId);
  });

  test("Accept, Undo and Try again are off", async () => {
    const s = await open5({ status: HELD });
    failing(s, "memory.graph", refuse("busy"));
    await openUser();
    expect(off(accept())).toBe(false);
    await drop(s);
    expect(off(accept())).toBe(true);
    expect(off(undo())).toBe(true);
    expect(off(btn(c("LD-5")))).toBe(true);
  });

  test("Start memory fresh and Check again are off", async () => {
    const s = await open5({ status: UNAV("ioFailed") });
    await openUser();
    await drop(s);
    expect(off(btn(c("UN-13")))).toBe(true);
    expect(off(btn(c("UN-13", {}, 1)))).toBe(true);
  });

  test("Show more, where it asks the daemon, is off", async () => {
    const s = await open5({
      status: HELD,
      world: {
        diff: () =>
          ({
            entries: [{ op: "add", text: "one" }],
            cut: true,
            next: 1,
            binary: false,
            lineEndingsOnly: false,
          }) as never,
      },
    });
    await openUser();
    const more = btn(c("HC-9b", {}, 1));
    expect(off(more)).toBe(false);
    await drop(s);
    expect(off(btn(c("HC-9b", {}, 1)))).toBe(true);
  });

  test("Back and a row still work: the page opens loading, and reads after", async () => {
    const s = await open5();
    await openP();
    await drop(s);
    s.fr.calls.length = 0;
    await openRow(titleOf(A1));
    shows(memory(), c("LD-1"));
    expect(s.fr.calls).toHaveLength(0);
    await back();
    await openUser();
    shows(memory(), c("LD-1"));
    expect(memoryCalls(s)).toEqual([]);
    await reconnect(s);
    expect(memoryCalls(s)[0]).toBe("memory.getStatus");
    expect(rowTitles()).toEqual([UH, U1].map(titleOf));
  });

  test("a link on a memory's page too", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    await drop(s);
    s.fr.calls.length = 0;
    await tap(must(must(links(0)[0]).querySelector("button")));
    shows(memory(), c("LD-1"));
    expect(s.fr.calls).toHaveLength(0);
    await reconnect(s);
    expect(text(h1())).toBe(titleOf(UH));
    shows(memory(), `Summary of ${UH}.`);
  });
});

describe("T-M5-18 loading, starting and empty (LD7)", () => {
  const ways: [string, () => Promise<void>, () => Promise<void>][] = [
    ["the list", () => Promise.resolve(), () => openP()],
    ["a memory", () => openP(), () => openRow(titleOf(A1))],
    [
      "an older version",
      async () => {
        await openP();
        await openMemory(A1);
      },
      () => openVersion(),
    ],
    ["the deleted list", () => openP(), openDeleted],
  ];
  test.each(ways)(
    "%s: LD-1, then LD-2 while it starts, then its content",
    async (_, before, go) => {
      const s = await open5();
      await before();
      const h = hold(s, "memory.getStatus");
      await go();
      shows(memory(), c("LD-1"));
      s.w.status = START;
      await h.release();
      shows(memory(), c("LD-2"));
      hides(memory(), c("LD-1"));
      s.fr.calls.length = 0;
      await stat(s, OK(C1));
      hides(memory(), c("LD-2"), c("LD-1"));
      expect(memoryCalls(s).length).toBeGreaterThan(0);
      expect(text(memory()).length).toBeGreaterThan(60);
    },
  );

  test("nothing there: LD-8, LD-7 and DL-2", async () => {
    const s = await open5({ world: { deleted: [] } });
    s.setGraph(graph(USER, [], []));
    await openUser();
    inOrder(memory(), [c("PG-5"), c("TR-14", {}, 3), c("LD-8")]);
    await openP("beta");
    inOrder(memory(), [c("PG-6"), c("TR-14", {}, 3), c("LD-7")]);
    await openDeleted();
    shows(memory(), c("DL-2"));
  });
});

const REFUSALS: [string, ReturnType<typeof refuse>, "LD-3" | "PB-80"][] = [
  ["notReady", refuse("notReady"), "LD-3"],
  ["busy", refuse("busy"), "LD-3"],
  ["-32603", inside(), "PB-80"],
  ["an unknown reason", refuse("somethingNew"), "PB-80"],
  ["a plain -32602", rpcError(-32602), "PB-80"],
];

describe("T-M5-19 reads that fail (LD7, PB5)", () => {
  const pagesOf: [
    string,
    (
      | "memory.graph"
      | "memory.scopes"
      | "memory.node"
      | "memory.history"
      | "memory.deleted"
      | "memory.version"
      | "memory.getStatus"
    ),
    (s: S5) => Promise<void>,
  ][] = [
    ["getStatus", "memory.getStatus", () => openP()],
    ["the list", "memory.graph", () => openP()],
    ["the scopes", "memory.scopes", () => openUser()],
    [
      "the deleted list",
      "memory.deleted",
      async () => {
        await openP();
        await openDeleted();
      },
    ],
    [
      "a memory",
      "memory.node",
      async () => {
        await openP();
        await openMemory(A1);
      },
    ],
    [
      "its history",
      "memory.history",
      async () => {
        await openP();
        await openMemory(A1);
      },
    ],
    [
      "an older version",
      "memory.version",
      async () => {
        await openP();
        await openMemory(A1);
        await openVersion();
      },
    ],
  ];

  test.each(pagesOf)(
    "%s: each refusal's words, and Try again",
    async (_, method, go) => {
      for (const [name, error, id] of REFUSALS) {
        const s = await open5();
        failing(s, method, error);
        await go(s);
        expect(text(memory()), name).toContain(c(id));
        working(s, method);
        await tap(btn(c("LD-5")));
        expect(text(memory()), name).not.toContain(c(id));
        cleanup();
      }
    },
  );

  const WHOLE: Record<string, string[]> = {
    "memory.graph": ["memory.graph"],
    "memory.scopes": ["memory.graph", "memory.scopes"],
    "memory.deleted": ["memory.deleted"],
    "memory.node": ["memory.graph", "memory.history", "memory.node"],
    "memory.history": ["memory.graph", "memory.history", "memory.node"],
    "memory.version": ["memory.graph", "memory.graph", "memory.version"],
  };
  test.each(pagesOf.slice(1))(
    "%s: Try again reads the page again, each read once",
    async (_, method, go) => {
      const s = await open5();
      failing(s, method, refuse("busy"));
      await go(s);
      working(s, method);
      s.fr.calls.length = 0;
      await tap(btn(c("LD-5")));
      const all = memoryCalls(s).filter((m) => m !== "memory.checkCodeRefs");
      expect(all[0]).toBe("memory.getStatus");
      expect(all.slice(1).toSorted()).toEqual(WHOLE[method]);
    },
  );

  test("a deleted entry's history is read again alone", async () => {
    const s = await open5();
    await openP();
    await openDeleted();
    failing(s, "memory.history", refuse("busy"));
    await tap(must(memory().querySelector("li button")));
    shows(memory(), c("LD-3"));
    working(s, "memory.history");
    s.fr.calls.length = 0;
    await tap(btn(c("LD-5")));
    expect(memoryCalls(s)).toEqual(["memory.history"]);
    hides(memory(), c("LD-3"));
  });

  test("a re-read that fails leaves the old content beside the error", async () => {
    const s = await open5();
    await openP();
    failing(s, "memory.graph", refuse("busy"));
    await stat(s, OK(C2));
    shows(memory(), c("LD-3"), titleOf(A1));
  });

  test("shutting down shows today's line", async () => {
    const s = await open5();
    failing(s, "memory.graph", rpcError(-32004, "shuttingDown"));
    await openP();
    shows(memory(), "shutting down");
  });
});

describe("T-M5-20 things that aren't there (LD7)", () => {
  test("unknownMemory: LD-6 alone", async () => {
    const s = await open5();
    await openP();
    failing(s, "memory.node", refuse("unknownMemory"));
    failing(s, "memory.history", refuse("unknownMemory"));
    await openMemory(A1);
    shows(memory(), c("LD-6"));
    expect(named(memory(), c("LD-6b"))).toHaveLength(0);
  });

  test.each([true, false])(
    "unknownVersion: LD-6, and LD-6b only with an entry (%s)",
    async (entry) => {
      const s = await open5();
      await openP();
      await openMemory(A1);
      failing(s, "memory.version", refuse("unknownVersion"));
      s.w.deleted = entry
        ? [{ id: A1, title: titleOf(A1), deleted: "2026-12-05T10:00:00Z" }]
        : [];
      await openVersion();
      shows(memory(), c("LD-6"));
      expect(named(memory(), c("LD-6b"))).toHaveLength(entry ? 1 : 0);
    },
  );

  test("unknownProject: LD-9 on each of its pages, asked once", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    await back();
    const e = rpcError(-32602, "unknownProject");
    for (const m of [
      "memory.graph",
      "memory.node",
      "memory.history",
      "memory.deleted",
      "memory.version",
    ] as const) {
      failing(s, m, e);
    }
    s.fr.calls.length = 0;
    await openRow(titleOf(A1));
    shows(memory(), c("LD-9"));
    expect(sent(s, "memory.node").length).toBeLessThanOrEqual(1);
    await openP();
    shows(memory(), c("LD-9"));
    expect(named(memory(), c("LD-5"))).toHaveLength(0);
    working(s, "memory.graph");
    await openP();
    await openDeleted();
    shows(memory(), c("LD-9"));
  });
});

describe("T-M5-21 held and unavailable, page by page (LD7, SN3)", () => {
  const inner = () => text(memory().querySelector(".settings-inner"));
  const states: [
    string,
    ReturnType<typeof OK>,
    "held" | "nothing" | "unavailable",
  ][] = [
    ["held", HELD, "held"],
    ["held with nothing accepted", HELD0, "nothing"],
    ["unavailable", UNAV("ioFailed"), "unavailable"],
    ["git missing", UNAV("gitMissing"), "unavailable"],
  ];

  test.each(states)(
    "%s: the user list, opened and already open",
    async (_, status, kind) => {
      const s = await open5({ status });
      await openUser();
      const opened = inner();
      expect(noCard()).toBe(kind === "unavailable");
      expect(opened.includes(c("PG-5"))).toBe(kind === "held");
      expect(rowTitles()).toEqual(kind === "held" ? [UH, U1].map(titleOf) : []);
      hides(memory(), c("SN-3"), c("SN-4"));
      await stat(s, OK(C1));
      shows(memory(), c("PG-5"));
      await stat(s, status);
      expect(inner()).toBe(opened);
    },
  );

  test.each(states)(
    "%s: p1's list, opened and already open",
    async (_, status, kind) => {
      const s = await open5({ status });
      await openP();
      const opened = inner();
      const sign = kind === "unavailable" ? "SN-4" : "SN-3";
      const head = `${c(sign)} ${c(sign, {}, 1)}C:\\work\\alpha`;
      if (kind === "held") {
        expect(opened.startsWith(`${head}${c("PG-6")}`)).toBe(true);
        expect(rowTitles()).toEqual([H1, A1, U1].map(titleOf));
      } else {
        expect(opened).toBe(head);
      }
      await stat(s, OK(C1));
      shows(memory(), c("PG-6"));
      await stat(s, status);
      expect(inner()).toBe(opened);
    },
  );

  test.each(states)(
    "%s: a memory, a version and the deleted list",
    async (_, status, kind) => {
      const sign = kind === "unavailable" ? "SN-4" : "SN-3";
      const only = `${c(sign)} ${c(sign, {}, 1)}`;
      const s = await open5();
      await openP();
      await openMemory(A1);
      await stat(s, status);
      expect(inner().startsWith(only)).toBe(true);
      expect(inner() === only).toBe(kind !== "held");
      await stat(s, OK(C1));
      await openVersion();
      await stat(s, status);
      expect(inner() === only).toBe(kind !== "held");
      await stat(s, OK(C1));
      await openP();
      await openDeleted();
      await stat(s, status);
      expect(inner() === only).toBe(kind !== "held");
      if (kind === "held") {
        shows(memory(), "An old rule");
      }
      expect(noCard()).toBe(true);
      await tap(btn(c(sign, {}, 1)));
      expect(text(h1())).toBe(c("PG-3"));
    },
  );

  test("none of the outside text shows anywhere but in the card", async () => {
    await open5({
      status: HELD,
      world: {
        diff: () => ({
          entries: [{ op: "add", text: "words from outside" }],
          cut: false,
          binary: false,
          lineEndingsOnly: false,
        }),
      },
    });
    await openUser();
    shows(card(), "words from outside");
    await openP();
    await openMemory(A1);
    hides(document.body, "words from outside", "Where the deploy script lives");
  });
});

describe("T-M5-22 what is disabled, and why (LD8)", () => {
  test.each([
    ["held", HELD],
    ["disconnected", null],
  ])("%s: everything that only reads still works", async (_, status) => {
    const s = await open5();
    await openP();
    if (status === null) {
      await drop(s);
    } else {
      await stat(s, status);
    }
    await toggle(titleOf(H1));
    expect(rowTitles()).toContain(titleOf(A2));
    await write(filterBox(), "ci");
    expect(rowTitles()).toEqual([titleOf(A3)]);
    expect(off(btn(c("TR-14", {}, 3)))).toBe(false);
  });

  test("held: the switch, the copy buttons and Details of a memory", async () => {
    const s = await open5();
    await openP();
    await openMemory(A1);
    await stat(s, HELD);
    for (const b of memory().querySelectorAll<HTMLButtonElement>("button")) {
      expect(off(b), text(b)).toBe(false);
    }
  });

  test.each([
    ["accept", "memory.acknowledge", () => accept(), HELD],
    ["check again", "memory.recheck", () => btn(c("UN-13")), UNAV("ioFailed")],
  ] as const)(
    "while %s runs, every press that writes is off",
    async (_, method, press1, status) => {
      const s = await open5({ status });
      await openUser();
      const h = hold(s, method);
      await tap(press1());
      for (const b of [
        ...memory().querySelectorAll<HTMLButtonElement>(
          "[data-accept], .save-bar button",
        ),
      ]) {
        if (![c("HC-33"), c("UN-13", {}, 2)].includes(text(b))) {
          expect(off(b), text(b)).toBe(true);
        }
      }
      expect(sent(s, method)).toHaveLength(1);
      await h.release();
    },
  );

  test("they work while held or unavailable, and come back after", async () => {
    const s = await open5({ status: HELD });
    await openUser();
    expect(off(accept())).toBe(false);
    expect(off(undo())).toBe(false);
    await stat(s, UNAV("ioFailed"));
    expect(off(btn(c("UN-13")))).toBe(false);
    expect(off(btn(c("UN-13", {}, 1)))).toBe(false);
    await drop(s);
    expect(off(btn(c("UN-13")))).toBe(true);
    await reconnect(s);
    expect(off(btn(c("UN-13")))).toBe(false);
  });
});

describe("T-M5-23 every cut list says so (LD7)", () => {
  test.each([true, false])(
    "the history and the deleted list (%s)",
    async (more) => {
      await open5({
        world: {
          historyMore: more,
          deletedMore: more,
          linkedFromMore: more ? 12 : 0,
        },
      });
      await openP();
      await openMemory(A1);
      expect(text(memory()).includes(c("ND-19"))).toBe(more);
      expect(text(memory()).includes(c("ND-12", { n: 12 }))).toBe(more);
      await back();
      await openDeleted();
      expect(text(memory()).includes(c("DL-3"))).toBe(more);
    },
  );
});

describe("T-M5-24 at most 6 requests (LD1)", () => {
  test("a big change, half read, and on to other pages", async () => {
    const s = await open5({ status: HELD, world: { change: OCH(files(28)) } });
    const held = Array.from({ length: 28 }, () =>
      hold(s, "memory.outsideFile"),
    );
    await openUser();
    await openP();
    await openMemory(A1);
    await back();
    for (const h of held) {
      await h.release();
    }
    expect(rowTitles()).toContain(titleOf(A1));
    await openUser();
    expect(sent(s, "memory.outsideFile").length).toBeGreaterThanOrEqual(20);
    expect(off(accept())).toBe(false);
  });
});

const settingsOf = (name: string) => tap(gear(name));

describe("T-M5-167 Back from a list opened in the sidebar (PG1, PG3)", () => {
  test.each([
    ["the user page", openUser],
    ["p1's page", () => openP()],
  ])(
    "%s: the chat, the settings page, the form and the start screen",
    async (_, open1) => {
      const s = await open5({
        chats: [o9Info("c1"), o9Info("c2"), o9Info("c3"), o1Info()],
        stored: { o1: drafted() },
        open: "c2",
      });
      await open1();
      await back();
      expect(openId(s)).toBe("c2");
      expect(maybe()).toBeNull();
      await settingsOf("alpha");
      await open1();
      await back();
      expect(h1s()).toEqual([COPY.S1("alpha")]);
      await tap(chatRow("o1"));
      await tap(button(chatPane(), COPY.B5));
      await open1();
      await back();
      expect(h1s()).toEqual([COPY.F1("alpha")]);
    },
  );

  test("the start screen, also when what was open is gone", async () => {
    const s = await open5({ open: null });
    const start = h1s();
    await openUser();
    await back();
    expect(h1s()).toEqual(start);
    await tap(chatRow("c2"));
    await openUser();
    await push(s, [note("chat.deleted", { chatId: "c2" })]);
    await rest();
    await back();
    expect(h1s()).toEqual(start);
  });

  test("a sidebar button starts afresh, and its Back is what was open before Memory", async () => {
    const s = await open5({ open: "c2" });
    await openP();
    await toggle(titleOf(H1));
    act(() => {
      scroller().scrollTop = 70;
    });
    await write(filterBox(), "pnpm");
    await openRow(titleOf(A1));
    await openP();
    expect(rowTitles()).toEqual([H1, A1, U1].map(titleOf));
    expect(filterBox().value).toBe("");
    expect(scroller().scrollTop).toBe(0);
    await openMemory(A1);
    await openUser();
    await back();
    expect(maybe()).toBeNull();
    expect(openId(s)).toBe("c2");
  });

  test("the ways in from inside lead back to where they stand", async () => {
    const s = await open5({ status: HELD });
    await tap(button(chatPane(), c("SN-5", {}, 1)));
    expect(text(h1())).toBe(c("PG-3"));
    await back();
    expect(openId(s)).toBe("c1");
    await openP();
    await openMemory(A1);
    await tap(btn(c("SN-3", {}, 1)));
    await tap(btn("gamma"));
    await back();
    expect(text(h1())).toBe(c("PG-3"));
    await back();
    expect(text(h1())).toBe(titleOf(A1));
  });

  test("settings opened over a memory page go back to it, as it was left", async () => {
    const s = await open5({ open: "c2" });
    await openP();
    await toggle(titleOf(H1));
    await openRow(titleOf(A2));
    await settingsOf("alpha");
    await tap(button(must(pages()[0]), COPY.SP1));
    expect(text(h1())).toBe(titleOf(A2));
    await back();
    expect(rowTitles()).toEqual([H1, A2, A3, A1, U1].map(titleOf));
    await back();
    expect(openId(s)).toBe("c2");
    expect(maybe()).toBeNull();
  });

  test("Memory, settings, Memory: each Back is one step", async () => {
    const s = await open5({ open: "c2" });
    await openUser();
    await settingsOf("alpha");
    await openP();
    await back();
    expect(h1s()).toEqual([COPY.S1("alpha")]);
    await tap(button(must(pages()[0]), COPY.SP1));
    expect(text(h1())).toBe(c("PG-3"));
    await back();
    expect(openId(s)).toBe("c2");
    expect(maybe()).toBeNull();
  });

  test.each(["alpha", "beta"])(
    "a settings button (%s) on a list that leads to settings adds no step",
    async (name) => {
      const s = await open5({ open: "c2" });
      await openUser();
      await settingsOf("alpha");
      await openP();
      await settingsOf(name);
      expect(h1s()).toEqual([COPY.S1(name)]);
      await tap(button(must(pages()[0]), COPY.SP1));
      expect(text(h1())).toBe(c("PG-3"));
      await back();
      expect(openId(s)).toBe("c2");
    },
  );

  test("the two buttons pressed in turn never make a long way out", async () => {
    const s = await open5({ open: "c2" });
    for (let i = 0; i < 10; i += 1) {
      await openUser();
      await settingsOf("alpha");
    }
    let steps = 0;
    while (pages().length > 0) {
      steps += 1;
      expect(steps).toBeLessThanOrEqual(3);
      await tap(button(must(pages()[0]), COPY.SP1));
    }
    expect(openId(s)).toBe("c2");
  });
});

describe("T-M5-168 going back never stops an answer (KB4)", () => {
  async function running(open: "c2" = "c2"): Promise<S5> {
    const s = await open5({ open });
    await push(s, [
      note("chat.event", {
        chatId: open,
        seq: 17,
        event: { type: "taskState", taskId: "t9", state: "running" },
      }),
      note("chat.stateChanged", {
        chatId: open,
        state: "running",
        lastSeq: 17,
        pendingAsk: false,
      }),
    ]);
    return s;
  }
  const repeats = async (times = 20) => {
    for (let i = 0; i < times; i += 1) {
      await press("Escape", { repeat: true });
    }
  };

  test("one Escape shows the chat, its answer still going", async () => {
    const s = await running();
    await openP();
    focus(h1());
    await press("Escape");
    expect(maybe()).toBeNull();
    expect(openId(s)).toBe("c2");
    expect(sent(s, "chat.cancel")).toHaveLength(0);
    await press("Escape");
    expect(sent(s, "chat.cancel")).toHaveLength(1);
  });

  test("a held key is one press", async () => {
    const s = await running();
    await openP();
    await openMemory(A1);
    await tap(must(must(links(0)[0]).querySelector("button")));
    await tap(must(must(links(0)[0]).querySelector("button")));
    await press("Escape");
    await repeats();
    expect(text(h1())).toBe(titleOf(UH));
    await openP();
    await press("Escape");
    await repeats();
    expect(maybe()).toBeNull();
    expect(sent(s, "chat.cancel")).toHaveLength(0);
  });
});

describe("T-M5-177 with no memories at all (TR7)", () => {
  test("only Deleted memories, until there is something", async () => {
    const s = await open5();
    await openP("beta");
    expect(
      memory().querySelector('[data-focus="memory-filter"], [role="tree"]'),
    ).toBeNull();
    btn(c("TR-14", {}, 3));
    s.setGraph(
      graph(P2, linkTo(U1), [], [item(U1, titleOf(U1), { scope: USER })]),
    );
    await stat(s, OK(C2));
    expect(filterBox()).not.toBeNull();
    expect(rowTitles()).toEqual([titleOf(U1)]);
    s.setGraph(graph(P2, [], []));
    await stat(s, OK("c3".repeat(20)));
    expect(
      memory().querySelector('[data-focus="memory-filter"], [role="tree"]'),
    ).toBeNull();
    shows(memory(), c("LD-7"));
  });
});

test("T-M5-178 M5a has none of the buttons that change a memory (ND10)", async () => {
  await open5();
  await openP();
  await openMemory(A1);
  const words = Array.from(document.querySelectorAll(".memory button")).map(
    (b) => b.getAttribute("aria-label") ?? text(b),
  );
  for (const w of words) {
    expect(w).not.toMatch(
      /^(Edit|Pin|Unpin|More|Move|Change links|Delete|Add|Group|Arrange)/,
    );
  }
});

describe("T-M5-04 nothing is written without a press (MX1)", () => {
  test("every status, a dropped connection and every page", async () => {
    const s = await open5({ status: HELD, open: "c2" });
    await openUser();
    for (const status of [
      OK(C1),
      HELD,
      HELD0,
      HABS,
      HFOR,
      START,
      ...REASONS.map((r) => UNAV(r)),
      UNAV("somethingNew"),
      OK(C2),
    ]) {
      await stat(s, status);
      await drop(s);
      await reconnect(s);
    }
    await openP();
    await openMemory(A1);
    await openVersion();
    nothingSent(s);
  });

  test.each([
    ["memory.acknowledge", HELD],
    ["memory.revert", HELD],
    ["memory.recheck", UNAV("ioFailed")],
    ["memory.startFresh", UNAV("ioFailed")],
  ] as const)(
    "%s, refused, isn't sent again by itself",
    async (method, status) => {
      for (const e of [
        refuse("busy"),
        refuse("staleChange"),
        refuse("notReady"),
        inside(),
      ]) {
        const s = await open5({ status });
        await openUser();
        failing(s, method, e);
        if (method === "memory.acknowledge") {
          await tap(accept());
        } else if (method === "memory.recheck") {
          await tap(btn(c("UN-13")));
        } else {
          await tap(
            method === "memory.revert" ? undo() : btn(c("UN-13", {}, 1)),
          );
          const d = must(document.querySelector("dialog[open]"));
          await tap(
            btn(
              method === "memory.revert"
                ? c("HC-29", {}, 1)
                : c("UN-20", {}, 1),
              d,
            ),
          );
        }
        await stat(s, { ...status });
        expect(sent(s, method)).toHaveLength(1);
        cleanup();
      }
    },
  );
});

describe("T-M5-03 nothing is stored, polled or timed", () => {
  test("an hour on the open page asks nothing, and nothing is kept", async () => {
    const keys = () => [localStorage.length, sessionStorage.length];
    const before = keys();
    const s = await open5({ status: HELD });
    await openUser();
    vi.useFakeTimers();
    s.fr.calls.length = 0;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3_600_000);
    });
    vi.useRealTimers();
    expect(memoryCalls(s)).toEqual([]);
    expect(keys()).toEqual(before);
  });
});
