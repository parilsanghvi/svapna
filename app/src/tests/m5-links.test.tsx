// @vitest-environment jsdom
// Change links, Arrange, Move, Group and the picker (m5-memory-view-tests.md): T-M5-89 and 90 on these forms, 96 and 97 for the picker, 130 to 138, 163 and 183.
import { describe, expect, it } from "vitest";
import type { MemoryRelink } from "../generated/MemoryRelink";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  C1,
  C2,
  H1,
  HELD,
  P1,
  P1_GRAPH,
  PROB,
  type S5,
  U1,
  U2,
  UH,
  UNAV,
  USER,
  btn,
  conflicts,
  describedBy,
  dlg,
  drop,
  focus,
  h1,
  hides,
  hold,
  inert,
  item,
  marksAt,
  memory,
  must,
  open,
  openP,
  openRow,
  openUser,
  pathOf,
  press,
  reconnect,
  refuse,
  row,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  toggle,
  useM5Env,
  write,
  forget,
  POLITE,
} from "./m5-fixtures";
import {
  KEEP,
  RELOAD,
  type SB,
  T,
  besideSave,
  discard,
  drafts,
  elsewhere,
  fill,
  form,
  fromMenu,
  hint,
  noForm,
  notice,
  on,
  only,
  openB,
  pick,
  pickTitle,
  pickTitles,
  picker,
  picks,
  problems,
  save,
  stale,
  store,
  summary,
  title,
  toAdd,
  toArrange,
  toGroup,
  toLinks,
  toMemory,
  toMove,
  toRestore,
  type,
  under,
  unseenBy,
} from "./m5b-fixtures";

useM5Env();

const ADD = T("LN-2", 0);
const UP = T("LN-2", 1);
const DOWN = T("LN-2", 2);
const REMOVE = T("LN-2", 3);
const ELSEWHERE = T("LN-2", 4);

const part = (at: 0 | 1): HTMLElement =>
  must(
    Array.from(form().querySelectorAll<HTMLElement>("section")).find(
      (s) => text(s.querySelector("h2")) === T("ND-6", at),
    ),
  );
const lines = (root: Element = form()): HTMLElement[] =>
  Array.from(root.querySelectorAll<HTMLElement>("li"));
const nameAt = (li: Element): string =>
  text(li.querySelector(".memory-name, .stand-in"));
const names = (root?: Element): string[] => lines(root).map(nameAt);
const line = (name: string, root?: Element): HTMLElement =>
  must(lines(root).find((li) => nameAt(li) === name));
const act1 = (name: string, does: string, root?: Element): HTMLButtonElement =>
  btn(does, line(name, root));
const changes = (s: S5, n = 1): MemoryRelink[] =>
  only(s, "memory.relink", n).changes as MemoryRelink[];
const ticks = (): HTMLInputElement[] =>
  Array.from(
    form().querySelectorAll<HTMLInputElement>('input[type="checkbox"]'),
  );
const tickOf = (name: string): HTMLInputElement =>
  must(ticks().find((t) => nameAt(must(t.closest("label"))) === name));
const many = (n: number, from = 0): string[] =>
  Array.from({ length: n }, (_, i) => `m${String(i + from).padStart(7, "0")}`);
// p1 with these memories besides its own.
function crowd(s: S5, ids: string[], links: Record<string, string[]>): void {
  const g = must(s.w.graphs.get("p1"));
  s.setGraph({
    ...g,
    root: links.root === undefined ? g.root : open(...links.root),
    items: [...g.items, ...ids.map((id) => item(id, `Memory ${id}`))].map(
      (i) =>
        links[i.id] === undefined
          ? i
          : { ...i, links: open(...must(links[i.id])) },
    ),
  });
}

describe("T-M5-130 Change links", () => {
  it("sends H1's whole list in its new order", async () => {
    const s = await openB();
    await toLinks(H1);
    expect(text(h1())).toBe(c("LN-1", { title: titleOf(H1) }, 0));
    expect(names(part(0))).toEqual([titleOf(A2), titleOf(A3)]);
    expect(names(part(1))).toEqual([]);
    shows(part(1), T("ND-8"));
    await tap(act1(titleOf(A2), DOWN));
    await pick(btn(ADD, part(0)), titleOf(A1));
    await tap(save());
    expect(only(s, "memory.relink")).toEqual({
      base: C1,
      changes: [{ scope: P1, id: H1, links: open(A3, A2, A1) }],
    });
    expect(noForm()).toBe(true);
    expect(text(h1())).toBe(titleOf(H1));
  });

  it("removes and adds a conflict", async () => {
    const s = await openB();
    await toLinks(A1);
    await tap(act1(titleOf(A2), REMOVE, part(1)));
    await tap(save());
    expect(changes(s)).toEqual([{ scope: P1, id: A1, links: open(UH) }]);
    await tap(btn(T("ND-53", 4)));
    await pick(btn(ADD, part(1)), titleOf(A3));
    await tap(save());
    expect(changes(s, 2)).toEqual([
      { scope: P1, id: A1, links: [...open(UH), ...conflicts(A3)] },
    ]);
  });

  it("keeps the ends still, and the focus on the moved one", async () => {
    await openB();
    await toLinks(H1);
    expect(on(act1(titleOf(A2), UP))).toBe(false);
    expect(on(act1(titleOf(A3), DOWN))).toBe(false);
    focus(act1(titleOf(A2), DOWN));
    await tap(act1(titleOf(A2), DOWN));
    expect(names(part(0))).toEqual([titleOf(A3), titleOf(A2)]);
    expect(
      line(titleOf(A2)).contains(document.activeElement),
      "the moved entry",
    ).toBe(true);
    await tap(act1(titleOf(A2), UP));
    expect(names(part(0))).toEqual([titleOf(A2), titleOf(A3)]);
    expect(line(titleOf(A2)).contains(document.activeElement)).toBe(true);
  });

  it("keeps the focus on the button that was pressed", async () => {
    await openB();
    await toArrange();
    const [top, middle, last] = names();
    expect([top, middle, last]).toEqual([H1, A1, U1].map(titleOf));
    for (const [name, way] of [
      [titleOf(H1), DOWN],
      [titleOf(U1), UP],
    ] as const) {
      focus(act1(name, way));
      await tap(act1(name, way));
      expect(document.activeElement).toBe(act1(name, way));
    }
  });

  it("sends a memory that is in both parts twice", async () => {
    const s = await openB();
    store(s.w, A1, { links: [...open(A2), ...conflicts(A2)] });
    await toLinks(A1);
    expect(names(part(0))).toEqual([titleOf(A2)]);
    expect(names(part(1))).toEqual([titleOf(A2)]);
    await pick(btn(ADD, part(0)), titleOf(A3));
    await tap(save());
    expect(changes(s)[0]?.links).toEqual([...open(A2, A3), ...conflicts(A2)]);
  });
});

describe("T-M5-131 Arrange the top level", () => {
  it("sends p1's root", async () => {
    const s = await openB();
    await toArrange();
    expect(text(h1())).toBe(T("LN-1", 1));
    expect(names()).toEqual([titleOf(H1), titleOf(A1), titleOf(U1)]);
    hides(form(), T("ND-6", 1));
    await tap(act1(titleOf(U1), UP));
    await tap(save());
    expect(changes(s)).toEqual([
      { scope: P1, id: "root", links: open(H1, U1, A1) },
    ]);
  });

  it("sends the user's root from the user page", async () => {
    const s = await openB();
    await openUser();
    await tap(btn(T("TR-14", 1)));
    await tap(act1(titleOf(U1), UP));
    await tap(save());
    expect(changes(s)).toEqual([
      { scope: USER, id: "root", links: open(U1, UH) },
    ]);
  });
});

describe("T-M5-132 Too many links", () => {
  it("stops Leads to at 20, on its own", async () => {
    const s = await openB();
    crowd(s, many(21), { [H1]: many(19) });
    await toLinks(H1);
    expect(on(btn(ADD, part(0)))).toBe(true);
    hides(form(), T("LN-7"));
    await pick(btn(ADD, part(0)), "Memory m0000019");
    await inert(s, btn(ADD, part(0)), T("LN-7"));
    expect(on(btn(ADD, part(1)))).toBe(true);
    await tap(act1("Memory m0000003", REMOVE));
    expect(on(btn(ADD, part(0)))).toBe(true);
  });

  it("stops May conflict with at 10", async () => {
    const s = await openB();
    crowd(s, many(11), {});
    store(s.w, H1, { links: conflicts(...many(9)) });
    await toLinks(H1);
    expect(on(btn(ADD, part(1)))).toBe(true);
    await pick(btn(ADD, part(1)), "Memory m0000009");
    await inert(s, btn(ADD, part(1)), T("LN-7"));
    expect(on(btn(ADD, part(0)))).toBe(true);
    await tap(act1("Memory m0000009", REMOVE));
    expect(on(btn(ADD, part(1)))).toBe(true);
  });

  it("stops the top level at 20", async () => {
    const s = await openB();
    crowd(s, many(20), { root: many(20) });
    await toArrange();
    await inert(s, btn(ADD, form()), T("LN-7"));
  });

  it("moves at most 50 parents at once", async () => {
    const s = await openB();
    const all = many(52);
    crowd(s, all, Object.fromEntries(all.map((id) => [id, [A1]])));
    await toMove(A1);
    for (let i = 0; i < 50; i += 1) {
      await tap(act1(`Memory ${must(all[i])}`, REMOVE));
    }
    expect(on(save())).toBe(true);
    await tap(act1(`Memory ${must(all[50])}`, REMOVE));
    await inert(s, save(), T("PB-85"));
    await pick(btn(ELSEWHERE, form()), `Memory ${must(all[50])}`);
    await tap(save());
    expect(changes(s)).toHaveLength(50);
  }, 30_000);

  it("shows the daemon's tooMany of a full parent", async () => {
    const s = await openB();
    crowd(s, many(20), { [H1]: many(20) });
    await toMove(A1);
    await pick(btn(ELSEWHERE, form()), titleOf(H1));
    s.fr.on("memory.relink", () => {
      throw refuse("checkFailed", {
        problems: [
          PROB("tooMany", {
            path: pathOf(P1, `nodes/${H1}.md`),
            scope: P1,
            id: H1,
            title: titleOf(H1),
            actual: 21,
            limit: 20,
          }),
        ],
        more: 0,
      });
    });
    await tap(save());
    shows(
      problems(),
      titleOf(H1),
      "has too many items: 21, and the limit is 20.",
    );
    expect(names()).toContain(titleOf(H1));
  });
});

describe("T-M5-133 Move", () => {
  it("sends one item for each parent that changed", async () => {
    const s = await openB();
    await toMove(A3);
    expect(text(h1())).toBe(c("LN-1", { title: titleOf(A3) }, 2));
    shows(form(), T("LN-3"));
    expect(names().toSorted()).toEqual([titleOf(A2), titleOf(H1)].toSorted());
    await tap(act1(titleOf(A2), REMOVE));
    await pick(btn(ELSEWHERE, form()), titleOf(A1));
    await tap(save());
    expect(changes(s)).toEqual([
      { scope: P1, id: A2, links: open(H1) },
      {
        scope: P1,
        id: A1,
        links: [...open(UH), ...conflicts(A2), ...open(A3)],
      },
    ]);
  });

  it("leaves a conflict with the same memory alone", async () => {
    const s = await openB();
    store(s.w, A2, { links: [...open(H1, A3), ...conflicts(A3)] });
    await toMove(A3);
    await tap(act1(titleOf(A2), REMOVE));
    await tap(save());
    expect(changes(s)).toEqual([
      { scope: P1, id: A2, links: [...open(H1), ...conflicts(A3)] },
    ]);
  });

  it("leaves out one that was taken away and put back", async () => {
    const s = await openB();
    await toMove(A3);
    await tap(act1(titleOf(A2), REMOVE));
    await pick(btn(ELSEWHERE, form()), titleOf(A2));
    expect(on(save())).toBe(false);
    await pick(btn(ELSEWHERE, form()), titleOf(A1));
    await tap(save());
    expect(changes(s).map((x) => x.id)).toEqual([A1]);
  });

  it("keeps the last place", async () => {
    const s = await openB();
    await toMove(A1);
    expect(names()).toEqual([T("ND-7")]);
    await inert(s, act1(T("ND-7"), REMOVE), T("LN-4"));
    await pick(btn(ELSEWHERE, form()), titleOf(H1));
    expect(on(act1(T("ND-7"), REMOVE))).toBe(true);
    hides(form(), T("LN-4"));
  });

  it("shows a user memory's places in its own scope", async () => {
    await openB();
    await toMove(U1);
    expect(names()).toEqual([T("ND-7")]);
    shows(must(h1().parentElement), T("TR-2"));
    await tap(btn(ELSEWHERE, form()));
    expect(pickTitles()).toEqual([titleOf(U2), titleOf(UH)]);
  });
});

describe("T-M5-134 A refusal names what would be lost", () => {
  it("names each by title, with the list kept", async () => {
    const s = await openB();
    await toArrange();
    await tap(act1(titleOf(H1), REMOVE));
    s.fr.on("memory.relink", () => {
      throw refuse("checkFailed", {
        problems: [H1, A2, A3].map((id) =>
          PROB("orphan", {
            path: pathOf(P1, `nodes/${id}.md`),
            scope: P1,
            id,
            title: titleOf(id),
          }),
        ),
        more: 0,
      });
    });
    await tap(save());
    expect(sent(s, "memory.relink")).toHaveLength(1);
    shows(
      problems(),
      ...[H1, A2, A3].map((id) => c("PB-8", { title: titleOf(id) })),
    );
    expect(names(must(form().querySelector("section")))).toEqual([
      titleOf(A1),
      titleOf(U1),
    ]);
  });
});

const fromH1 = async (): Promise<void> => {
  await toMemory(H1);
  await fromMenu(T("ND-53", 6));
};

describe("T-M5-135 Group under a new heading", () => {
  it("moves the chosen ones of the top level", async () => {
    const s = await openB();
    await toGroup();
    shows(form(), T("LN-5"));
    expect(
      ticks().map((t) => [nameAt(must(t.closest("label"))), t.checked]),
    ).toEqual([
      [titleOf(H1), false],
      [titleOf(A1), false],
      [titleOf(U1), false],
    ]);
    await tap(tickOf(titleOf(U1)));
    await tap(tickOf(titleOf(H1)));
    await fill("Group", "Its summary.", "Its hint.");
    await tap(save());
    const p = only(s, "memory.group");
    expect(p.entries).toEqual([H1, U1]);
    expect({ ...p, entries: [] }).toEqual({
      base: C1,
      scope: P1,
      from: "root",
      title: "Group",
      summary: "Its summary.",
      openWhen: "Its hint.",
      entries: [],
    });
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    shows(memory(), "Group");
  });

  it("sends them in the order they have by then", async () => {
    const s = await openB();
    await toGroup();
    for (const id of [U1, A1, H1]) {
      await tap(tickOf(titleOf(id)));
    }
    await fill("Group", "Its summary.", "Its hint.");
    await elsewhere(s, () => {
      s.setGraph({ ...P1_GRAPH, root: open(A1, U1, H1) });
    });
    await tap(save());
    expect(only(s, "memory.group").entries).toEqual([A1, U1, H1]);
  });

  it("offers H1's open links from its page", async () => {
    const s = await openB();
    await fromH1();
    await fill();
    await tap(tickOf(titleOf(A3)));
    expect(ticks()).toHaveLength(2);
    await tap(save());
    expect(only(s, "memory.group")).toMatchObject({ from: H1, entries: [A3] });
  });

  it("offers no conflicts", async () => {
    await openB();
    await toMemory(A1);
    await fromMenu(T("ND-53", 6));
    expect(ticks().map((t) => nameAt(must(t.closest("label"))))).toEqual([
      titleOf(UH),
    ]);
  });

  it("sends 20", async () => {
    const s = await openB();
    crowd(s, many(21), { [H1]: many(21) });
    await fromH1();
    await fill();
    for (const t of ticks().slice(0, 20)) {
      await tap(t);
    }
    expect(on(save())).toBe(true);
    await tap(must(ticks()[20]));
    expect(on(save())).toBe(false);
    await tap(must(ticks()[0]));
    await tap(save());
    expect(only(s, "memory.group").entries).toEqual(many(21).slice(1));
  }, 30_000);
});

describe("T-M5-136 The picker", () => {
  it("offers a project's links both scopes, less what is there", async () => {
    await openB();
    await toLinks(A1);
    await tap(btn(ADD, part(0)));
    expect(pickTitles().toSorted()).toEqual(
      [H1, A2, A3, U1, U2].map(titleOf).toSorted(),
    );
    for (const p of picks()) {
      const user = [U1, U2].map(titleOf).includes(pickTitle(p));
      expect(text(p).includes(T("TR-2"))).toBe(user);
    }
    await press("Escape");
    await tap(btn(ADD, part(1)));
    expect(pickTitles()).not.toContain(titleOf(A2));
    expect(pickTitles()).not.toContain(titleOf(A1));
    expect(pickTitles()).toContain(titleOf(UH));
  });

  it("offers a user memory's links user memories only", async () => {
    await openB();
    await openUser();
    await openRow(titleOf(U1));
    await tap(btn(T("ND-53", 4)));
    await tap(btn(ADD, part(0)));
    expect(pickTitles()).toEqual([titleOf(U2), titleOf(UH)]);
    hides(picker(), T("TR-2"));
  });

  it("offers a parent the top level first, then its own scope", async () => {
    await openB();
    await toMove(A3);
    await tap(btn(ELSEWHERE, form()));
    expect(pickTitles()).toEqual([T("ND-7"), titleOf(A1)]);
    expect(must(picks()[0]).querySelector(".stand-in")).not.toBeNull();
    await press("Escape");
    await toRestore();
    await tap(under());
    expect(pickTitles()).toEqual([
      T("ND-7"),
      ...[A1, A2, A3, H1].map(titleOf).toSorted(),
    ]);
  });

  it("stands for no place in the muted style, and Restore names it", async () => {
    const s = await openB();
    store(s.w, A3, { title: T("LN-6") });
    await toRestore();
    expect(text(under())).toBe(T("LN-6"));
    expect(under().querySelector(".stand-in")).not.toBeNull();
    expect(on(save())).toBe(false);
    expect(describedBy(save())).toContain(T("LN-6"));
    await pick(under(), T("LN-6"));
    expect(text(under())).toBe(T("LN-6"));
    expect(under().querySelector(".stand-in")).toBeNull();
    expect(under().querySelector(".memory-name")).not.toBeNull();
    expect(on(save())).toBe(true);
  });

  it("filters, counts, and leaves the form alone on Escape", async () => {
    await openB();
    await toAdd();
    await fill();
    await tap(under());
    const box = must(picker().querySelector("textarea"));
    expect(document.activeElement).toBe(box);
    expect(text(picker().querySelector("label"))).toBe(T("TR-8"));
    forget();
    await write(box, "TEST");
    expect(pickTitles()).toEqual([titleOf(A2), titleOf(H1)]);
    expect(POLITE()).toEqual([c("TR-9", { n: 2 })]);
    await press("Enter", {}, box);
    expect(picks()).toHaveLength(2);
    await write(box, "windows");
    await press("Enter", {}, box);
    expect(pickTitles()).toEqual([titleOf(A3)]);
    await write(box, "nothing here");
    shows(picker(), c("TR-10", { text: "nothing here" }));
    await press("Escape", {}, box);
    expect(dlg()).not.toBeNull();
    expect(box.value).toBe("");
    await press("Escape", {}, box);
    expect(dlg()).toBeNull();
    expect(text(under())).toBe(T("ND-7"));
    expect(title().value).toBe("New rule");
    const all = () => Array.from(picker().querySelectorAll("button"));
    await tap(under());
    expect(text(all().at(-1) ?? null)).toBe(T("FM-11", 3));
    await write(must(picker().querySelector("textarea")), "TEST");
    focus(must(all().at(-1)));
    await press("Escape");
    expect(dlg()).toBeNull();
  });

  it("offers nothing from two commits", async () => {
    const s = await openB();
    await toMemory(H1);
    let reads = 0;
    s.fr.on("memory.graph", (p) => {
      const g = s.answer("memory.graph", p) as object;
      reads += 1;
      return reads === 1 ? { ...g, commit: C2 } : g;
    });
    await tap(btn(T("ND-53", 4)));
    expect(reads).toBeGreaterThan(2);
    await tap(btn(ADD, part(0)));
    expect(pickTitles()).toContain(titleOf(U1));
  });
});

describe("T-M5-137 Link drafts", () => {
  it("keeps the order and what was added", async () => {
    await openB();
    await toLinks(H1);
    await tap(act1(titleOf(A2), DOWN));
    await pick(btn(ADD, part(0)), titleOf(A1));
    await openP();
    expect(marksAt(row(titleOf(H1)))).toContain(T("TR-15"));
    await openRow(titleOf(H1));
    shows(must(h1().parentElement), T("TR-15"));
    await tap(btn(T("ND-53", 4)));
    expect(names(part(0))).toEqual([titleOf(A3), titleOf(A2), titleOf(A1)]);
    await tap(discard());
    hides(memory(), T("TR-15"));
    await tap(btn(T("ND-53", 4)));
    expect(names(part(0))).toEqual([titleOf(A2), titleOf(A3)]);
  });

  it("keeps a Move's places", async () => {
    await openB();
    await toMove(A3);
    await pick(btn(ELSEWHERE, form()), titleOf(A1));
    await openP();
    await toggle(titleOf(H1));
    expect(marksAt(row(titleOf(A3)))).toContain(T("TR-15"));
    await openRow(titleOf(A3));
    await tap(btn(T("ND-53", 3)));
    expect(names()).toContain(titleOf(A1));
  });

  it("locks while it saves", async () => {
    const s = await openB();
    await toLinks(H1);
    await tap(act1(titleOf(A2), DOWN));
    const relink = hold(s, "memory.relink");
    await tap(save());
    expect(text(save())).toBe(T("FM-12"));
    for (const b of form().querySelectorAll("button")) {
      expect(b.disabled, text(b)).toBe(true);
    }
    await relink.release();
    expect(noForm()).toBe(true);
  });
});

describe("T-M5-138 A link list and a moved base", () => {
  async function moved(): Promise<SB> {
    const s = await openB();
    await toLinks(H1);
    await pick(btn(ADD, part(0)), titleOf(A1));
    return s;
  }

  it("goes on quietly when another text changed", async () => {
    const s = await moved();
    await elsewhere(s, (w) => {
      store(w, A1, { body: "Other.\n" });
    });
    expect(notice()).toBeNull();
    stale(s, "memory.relink", unseenBy(s));
    await tap(save());
    expect(besideSave()).toBe(T("FM-14", 0));
  });

  it.each([RELOAD, KEEP])("asks when its order changed: %s", async (way) => {
    const s = await moved();
    await elsewhere(s, (w) => {
      store(w, H1, { links: open(A3, A2) });
    });
    shows(notice(), T("FM-15"));
    expect(on(save())).toBe(false);
    expect(
      Array.from(part(0).querySelectorAll(".field-saved .memory-name")).map(
        text,
      ),
    ).toEqual([titleOf(A3), titleOf(A2)]);
    await tap(btn(way, form()));
    if (way === RELOAD) {
      expect(names(part(0))).toEqual([titleOf(A3), titleOf(A2)]);
      expect(on(save())).toBe(false);
    } else {
      await tap(save());
      expect(only(s, "memory.relink")).toEqual({
        base: C2,
        changes: [{ scope: P1, id: H1, links: open(A2, A3, A1) }],
      });
    }
  });

  it.each(["status", "badEntries"])("unticks what is gone: %s", async (way) => {
    const s = await openB();
    await toGroup();
    await fill("Group");
    await tap(tickOf(titleOf(U1)));
    await tap(tickOf(titleOf(H1)));
    const go = (): void => {
      const g = must(s.w.graphs.get("p1"));
      s.setGraph({ ...g, root: open(A1, U1) });
    };
    if (way === "status") {
      await elsewhere(s, go);
    } else {
      s.fr.on("memory.group", () => {
        unseenBy(s, go);
        throw refuse("badEntries");
      });
      await tap(save());
    }
    shows(form(), T("PB-83"));
    expect(
      ticks().map((t) => [nameAt(must(t.closest("label"))), t.checked]),
    ).toEqual([
      [titleOf(A1), false],
      [titleOf(U1), true],
    ]);
    expect(title().value).toBe("Group");
  });
});

describe("T-M5-163 Save on the link and Group forms", () => {
  it.each([
    ["Change links", () => toLinks(H1), titleOf(A2)],
    ["Arrange", toArrange, titleOf(H1)],
  ])("%s needs a change", async (_, opens, name) => {
    const s = await openB();
    await opens();
    expect(on(save())).toBe(false);
    await tap(save());
    await tap(act1(name, DOWN));
    expect(on(save())).toBe(true);
    await tap(act1(name, UP));
    expect(on(save())).toBe(false);
    await tap(save());
    expect(sent(s, "memory.relink")).toEqual([]);
  });

  it("Move needs a change", async () => {
    await openB();
    await toMove(A3);
    expect(on(save())).toBe(false);
    await tap(act1(titleOf(A2), REMOVE));
    expect(on(save())).toBe(true);
    await pick(btn(ELSEWHERE, form()), titleOf(A2));
    expect(on(save())).toBe(false);
  });

  it("Group needs its three texts and 1 to 20 ticks", async () => {
    await openB();
    await toGroup();
    expect(on(save())).toBe(false);
    await fill();
    expect(on(save())).toBe(false);
    await tap(tickOf(titleOf(H1)));
    expect(on(save())).toBe(true);
    for (const box of [title, summary, hint]) {
      const was = box().value;
      await type(box(), " \u00a0");
      expect(on(save())).toBe(false);
      await type(box(), was);
      expect(on(save())).toBe(true);
    }
    await tap(tickOf(titleOf(H1)));
    expect(on(save())).toBe(false);
  });

  it.each([
    ["held", "SN-3"],
    ["unavailable", "SN-4"],
    ["dropped", null],
    ["writing", "LD-10"],
  ] as const)("is off for all while %s", async (how, id) => {
    const s = await openB();
    await toLinks(H1);
    await tap(act1(titleOf(A2), DOWN));
    await toMove(A1);
    await pick(btn(ELSEWHERE, form()), titleOf(H1));
    await toArrange();
    await tap(act1(titleOf(H1), DOWN));
    await toGroup();
    await fill();
    await tap(tickOf(titleOf(H1)));
    if (how === "writing") {
      await toMemory(A1);
      hold(s, "memory.pin");
      await tap(btn(T("ND-53", 1)));
    }
    if (how === "held") {
      await stat(s, HELD);
    } else if (how === "unavailable") {
      await stat(s, UNAV("ioFailed"));
    }
    await openP();
    const n = drafts().length;
    expect(n).toBe(4);
    if (how === "dropped") {
      await drop(s);
    }
    for (let i = 0; i < n; i += 1) {
      await tap(must(drafts()[i]));
      const reason =
        id === null ? text(document.getElementById("reconnecting")) : T(id);
      await inert(s, save(), reason);
      await tap(btn(T("PG-7")));
    }
    if (how === "dropped") {
      await reconnect(s);
    }
  });
});

describe("T-M5-183 Where a new heading goes, and user memories in link lists", () => {
  const under1 = () => must(h1().parentElement);

  it("says so with the stand-in or the title", async () => {
    await openB();
    await toGroup();
    const mark = must(
      Array.from(under1().querySelectorAll(".memory-mark")).find((m) =>
        text(m).startsWith("Under"),
      ),
    );
    expect(text(mark)).toBe(T("LN-8", 0));
    expect(mark.querySelector(".quoted")).toBeNull();
    await fromH1();
    shows(under1(), c("LN-8", { title: titleOf(H1) }, 1));
    expect(text(under1().querySelector(".quoted"))).toBe(`"${titleOf(H1)}"`);
  });

  const isUser = (name: string): boolean =>
    [U1, U2, UH].map(titleOf).includes(name);
  const marked = (el: Element): boolean =>
    Array.from(el.querySelectorAll(".memory-note")).some(
      (m) => text(m) === T("TR-2"),
    );

  it("marks every user memory and no other", async () => {
    await openB();
    await toArrange();
    for (const li of lines()) {
      expect(marked(li), nameAt(li)).toBe(isUser(nameAt(li)));
    }
    await toLinks(A1);
    expect(lines()).toHaveLength(2);
    for (const li of lines()) {
      expect(marked(li), nameAt(li)).toBe(isUser(nameAt(li)));
    }
    await tap(btn(ADD, part(0)));
    for (const p of picks()) {
      expect(marked(p)).toBe(isUser(pickTitle(p)));
    }
    await press("Escape");
    await toGroup();
    for (const t of ticks()) {
      const label = must(t.closest("label"));
      expect(marked(label)).toBe(isUser(nameAt(label)));
    }
    await openUser();
    await tap(btn(T("TR-14", 1)));
    for (const li of lines()) {
      expect(marked(li)).toBe(false);
    }
  });

  it("tells a title of the mark's words from the mark", async () => {
    const s = await openB();
    store(s.w, H1, { title: T("TR-2") });
    await toArrange();
    const li = line(T("TR-2"));
    expect(marked(li)).toBe(false);
    expect(must(li.querySelector(".memory-name")).className).not.toContain(
      "memory-note",
    );
  });
});

describe("T-M5-89 and 90 Titles in the links' own sentences", () => {
  const BAD = 'x" any more. Saved. "';

  it("keeps LN-1 and LN-8 whole", async () => {
    const s = await openB();
    store(s.w, H1, { title: BAD });
    await openP();
    await openRow(BAD);
    await tap(btn(T("ND-53", 4)));
    expect(text(h1())).toBe(c("LN-1", { title: BAD }, 0));
    expect(text(h1().querySelector(".quoted"))).toBe(`"${BAD}"`);
    await tap(btn(T("PG-7")));
    await fromMenu(T("ND-53", 6));
    shows(must(h1().parentElement), c("LN-8", { title: BAD }, 1));
    await tap(btn(T("PG-7")));
    await tap(btn(T("ND-53", 3)));
    expect(text(h1())).toBe(c("LN-1", { title: BAD }, 2));
  });

  it("tells a memory titled Top level from the top level", async () => {
    const s = await openB();
    store(s.w, H1, { title: T("ND-7") });
    await toAdd();
    await tap(under());
    const tops = picks().filter((p) => pickTitle(p) === T("ND-7"));
    expect(tops).toHaveLength(2);
    expect(must(tops[0]).querySelector(".stand-in")).not.toBeNull();
    expect(must(tops[1]).querySelector(".stand-in")).toBeNull();
    await tap(must(tops[1]));
    expect(text(under())).toBe(T("ND-7"));
    expect(under().querySelector(".stand-in")).toBeNull();
    await fill();
    await tap(save());
    expect(only(s, "memory.create").parent).toBe(H1);
  });
});
