// @vitest-environment jsdom
// Where drafts are found again, and what this window's own writes do to them (m5-memory-view-tests.md): T-M5-162, 165, 180 and the M5b part of 90.
import { describe, expect, it } from "vitest";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  C2,
  H1,
  HELD,
  HELD0,
  UNAV,
  btn,
  dlg,
  drop,
  esc,
  forget,
  h1,
  hides,
  inOrder,
  marksAt,
  maybe,
  memory,
  must,
  named,
  node,
  open,
  openP,
  openRow,
  openUser,
  row,
  rowTitles,
  shows,
  stat,
  tap,
  text,
  titleOf,
  toggle,
  useM5Env,
  write,
} from "./m5-fixtures";
import {
  LABEL,
  type SB,
  T,
  back,
  besideSave,
  deleteElsewhere,
  discard,
  draftNames,
  draftOf,
  drafts,
  elsewhere,
  entry,
  fill,
  form,
  fromMenu,
  hasField,
  noForm,
  notice,
  on,
  only,
  openB,
  pick,
  save,
  savedNow,
  summary,
  title,
  toAdd,
  toArrange,
  toDeleted,
  toEdit,
  toGroup,
  toLinks,
  toMemory,
  toMove,
  toRestore,
  toUserAdd,
  type,
  under,
} from "./m5b-fixtures";

useM5Env();

const EDIT = (t: string): string => c("FM-1", { title: t }, 1);
const RESTORE = (t: string): string => c("FM-1", { title: t }, 2);
const LINKS = (t: string): string => c("LN-1", { title: t }, 0);
const MOVE = (t: string): string => c("LN-1", { title: t }, 2);
const firstNamed = (name: string): HTMLButtonElement =>
  must(named(form(), name)[0]);
const follows = (a: Element, b: Element): void => {
  expect(
    a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).not.toBe(0);
};
const list = (): Element => must(memory().querySelector(".memory-drafts"));
const editA2 = async (): Promise<void> => {
  await openP();
  if (!rowTitles().includes(titleOf(A2))) {
    await toggle(titleOf(H1));
  }
  await openRow(titleOf(A2));
  await tap(btn(T("ND-53", 0)));
};
const deleteHere = async (id: string): Promise<void> => {
  if (id === A3) {
    await openP();
    if (!rowTitles().includes(titleOf(A3))) {
      await toggle(titleOf(H1));
    }
    await openRow(titleOf(A3));
  } else {
    await toMemory(id);
  }
  await fromMenu(T("ND-53", 7));
  await tap(btn(T("DR-7", 1), must(dlg())));
};

describe("T-M5-162 Unsaved drafts can always be reached", () => {
  async function several(): Promise<SB> {
    const s = await openB();
    s.w.version = node(A1, { title: "Old name" });
    await toAdd();
    await fill("Added");
    await toEdit(A1);
    await type(summary(), "A1 typed");
    await toRestore();
    await pick(under(), T("ND-7"));
    await type(title(), "Restored title");
    await editA2();
    await type(summary(), "A2 typed");
    await openP();
    deleteElsewhere(s, A1);
    await elsewhere(s);
    return s;
  }
  const NAMES = [
    '"Added"',
    EDIT(titleOf(A1)),
    RESTORE("Old name"),
    EDIT(titleOf(A2)),
  ];

  it("lists each, and opens each with its text", async () => {
    await several();
    expect(draftNames()).toEqual(NAMES);
    await toggle(titleOf(H1));
    expect(marksAt(row(titleOf(A2)))).toContain(T("TR-15"));
    follows(list(), must(memory().querySelector('[role="tree"]')));
    for (const [i, value] of [
      "Added",
      titleOf(A1),
      "Restored title",
      titleOf(A2),
    ].entries()) {
      await tap(must(drafts()[i]));
      expect(title().value).toBe(value);
      await back();
    }
  });

  it("doesn't change with branches or the filter", async () => {
    await several();
    expect(rowTitles()).not.toContain(titleOf(A2));
    expect(draftNames()).toEqual(NAMES);
    await toggle(titleOf(H1));
    expect(draftNames()).toEqual(NAMES);
    await write(
      must(memory().querySelector('[data-focus="memory-filter"]')),
      "Windows",
    );
    expect(rowTitles()).toEqual([titleOf(A3)]);
    expect(draftNames()).toEqual(NAMES);
    await openUser();
    hides(memory(), T("TR-16"));
  });

  it("marks Add, the entry and the row of a links draft", async () => {
    await openB();
    await toAdd();
    await fill("Added");
    await toRestore();
    await pick(under(), T("ND-7"));
    await toLinks(H1);
    await tap(firstNamed(T("LN-2", 2)));
    await openP();
    shows(must(btn(T("TR-14", 0)).parentElement), T("TR-15"));
    expect(marksAt(row(titleOf(H1)))).toContain(T("TR-15"));
    expect(draftNames()).toContain(LINKS(titleOf(H1)));
    await toDeleted();
    shows(entry("An old rule"), T("TR-15"));
    hides(entry("Another one"), T("TR-15"));
  });

  it("takes out what was saved or discarded", async () => {
    await openB();
    await toAdd();
    await fill("Added");
    await toEdit(H1);
    await type(title(), "Tests");
    await openP();
    expect(drafts()).toHaveLength(2);
    await tap(must(drafts()[1]));
    await tap(discard());
    expect(draftNames()).toEqual(['"Added"']);
    await tap(must(drafts()[0]));
    await tap(save());
    await openP();
    hides(memory(), T("TR-16"));
  });

  it.each([
    ["held", HELD],
    ["not working", UNAV("ioFailed")],
    ["held with nothing accepted", HELD0],
  ])("opens them while %s, with Save off", async (_, status) => {
    const s = await openB();
    await toAdd();
    await fill("Added");
    await toUserAdd();
    await fill("For all");
    await openP();
    await stat(s, status);
    expect(draftNames()).toEqual(['"Added"']);
    follows(must(document.getElementById("memory-sign")), list());
    await tap(must(drafts()[0]));
    expect(title().value).toBe("Added");
    expect(on(save())).toBe(false);
    await openUser();
    expect(draftNames()).toEqual(['"For all"']);
    inOrder(memory(), [
      status.state === "held" ? T("HC-1") : T("UN-1"),
      T("TR-16"),
    ]);
    await tap(must(drafts()[0]));
    expect(title().value).toBe("For all");
    expect(on(save())).toBe(false);
  });

  it.each(["stays open", "is opened"])(
    "opens them while dropped, on a list that %s",
    async (how) => {
      const s = await openB();
      await toAdd();
      await fill("Added");
      await openP(how === "is opened" ? "beta" : "alpha");
      await drop(s);
      if (how === "is opened") {
        await openP();
      }
      expect(draftNames()).toEqual(['"Added"']);
      await tap(must(drafts()[0]));
      expect(title().value).toBe("Added");
      expect(on(save())).toBe(false);
    },
  );

  it.each([UNAV("ioFailed"), HELD0])(
    "has no list there with no drafts",
    async (status) => {
      const s = await openB();
      await openP();
      await stat(s, status);
      hides(memory(), T("TR-16"));
      await openUser();
      hides(memory(), T("TR-16"));
    },
  );

  it.each(["", "  \t"])("names an untitled Add %j by TR-17", async (blank) => {
    await openB();
    await toAdd();
    await fill(blank);
    await openP();
    const own = must(drafts()[0]);
    expect(text(own)).toBe(T("TR-17"));
    expect(own.querySelector(".stand-in")).not.toBeNull();
    await tap(own);
    expect(summary().value).toBe("What it says.");
    await type(title(), "Now \u202Etitled");
    await openP();
    shows(must(drafts()[0]), esc("Now \u202Etitled"));
    expect(must(drafts()[0]).querySelector(".stand-in")).toBeNull();
  });

  it.each(["", "  ", "Other words"])(
    "names an Edit and a Restore by the stored title over %j",
    async (typed) => {
      const s = await openB();
      const stored = "Rule \u202Eone";
      s.w.nodes.set(A1, node(A1, { title: stored }));
      s.w.version = node(A1, { title: "Old name" });
      await toEdit(A1);
      await type(summary(), "Typed.");
      await type(title(), typed);
      await toRestore();
      await pick(under(), T("ND-7"));
      await type(title(), typed);
      await openP();
      deleteElsewhere(s, A1);
      await elsewhere(s);
      expect(draftNames()).toEqual([EDIT(esc(stored)), RESTORE("Old name")]);
      for (const own of drafts()) {
        expect(own.querySelector(".stand-in")).toBeNull();
        expect(own.querySelector(".memory-name")).not.toBeNull();
      }
      await tap(must(drafts()[0]));
      expect(title().value).toBe(typed);
    },
  );

  it.each([UNAV("ioFailed"), HELD0])(
    "names four drafts of one memory by their forms",
    async (status) => {
      const s = await openB();
      await toEdit(A1);
      await type(title(), "Box");
      await toLinks(A1);
      await tap(firstNamed(T("LN-2", 3)));
      await toMove(A1);
      await pick(btn(T("LN-2", 4), form()), titleOf(H1));
      await toMemory(A1);
      await tap(btn(T("ND-42")));
      await tap(btn(T("ND-53", 8)));
      await type(title(), "Box");
      await openP();
      const names = [
        EDIT(titleOf(A1)),
        LINKS(titleOf(A1)),
        MOVE(titleOf(A1)),
        RESTORE(titleOf(A1)),
      ];
      await stat(s, status);
      expect(draftNames()).toEqual(names);
      for (const [i, name] of names.entries()) {
        expect(must(drafts()[i]).querySelector(".memory-name")).not.toBeNull();
        await tap(must(drafts()[i]));
        expect(text(h1())).toBe(name);
        await back();
      }
    },
  );

  it("keeps the links drafts of a memory deleted elsewhere", async () => {
    const s = await openB();
    await toLinks(A3);
    await pick(btn(T("LN-2", 0), form()), titleOf(A1));
    await openP();
    await toggle(titleOf(H1));
    await openRow(titleOf(A3));
    await tap(btn(T("ND-53", 3)));
    await pick(btn(T("LN-2", 4), form()), titleOf(A1));
    await openP();
    deleteElsewhere(s, A3);
    await elsewhere(s);
    expect(draftNames()).toEqual([LINKS(titleOf(A3)), MOVE(titleOf(A3))]);
  });
});

describe("T-M5-90 TR-17's words as a title", () => {
  it("mutes only the untitled one", async () => {
    await openB();
    await toAdd();
    await fill(T("TR-17"));
    await toUserAdd();
    await fill("");
    await openUser();
    expect(must(drafts()[0]).querySelector(".stand-in")).not.toBeNull();
    await openP();
    expect(must(drafts()[0]).querySelector(".stand-in")).toBeNull();
    expect(draftNames()).toEqual([`"${T("TR-17")}"`]);
  });
});

describe("T-M5-165 Other drafts after this window's own write", () => {
  it("takes the commit of a save that didn't touch it", async () => {
    const s = await openB();
    await editA2();
    await type(summary(), "A2 typed");
    await toEdit(A1);
    await type(summary(), "A1 typed");
    forget();
    await tap(save());
    await openP();
    await tap(must(drafts()[0]));
    expect(summary().value).toBe("A2 typed");
    expect(notice()).toBeNull();
    expect(besideSave()).toBe("");
    expect(ASSERT()).toEqual([]);
    await tap(save());
    expect(only(s, "memory.edit", 2).base).toBe(C2);
  });

  it("tells a links draft what a delete here changed", async () => {
    const s = await openB();
    await toLinks(H1);
    await tap(firstNamed(T("LN-2", 2)));
    await deleteHere(A3);
    expect(only(s, "memory.delete").id).toBe(A3);
    await tap(must(drafts()[0]));
    shows(notice(), T("FM-15"));
  });

  it("tells an Edit draft of a pin set here", async () => {
    await openB();
    await toEdit(A1);
    await type(summary(), "A1 typed");
    await toMemory(A1);
    await tap(btn(T("ND-53", 1)));
    await tap(btn(T("ND-53", 0)));
    shows(notice(), T("FM-15"));
    shows(form(), savedNow("Pinned"));
  });

  it("says nothing of links saved here, and sends them", async () => {
    const s = await openB();
    await toEdit(H1);
    await type(summary(), "H1 typed");
    await toLinks(H1);
    await tap(firstNamed(T("LN-2", 2)));
    await tap(save());
    await openP();
    await tap(must(drafts()[0]));
    expect(notice()).toBeNull();
    await tap(save());
    expect(draftOf(only(s, "memory.edit")).links).toEqual(open(A3, A2));
  });

  it("moves an Add whose parent was deleted here", async () => {
    const s = await openB();
    await toAdd();
    await fill("Added");
    await pick(under(), titleOf(H1));
    await deleteHere(H1);
    expect(only(s, "memory.delete").id).toBe(H1);
    await tap(must(drafts()[0]));
    expect(text(under())).toBe(T("ND-7"));
    shows(form(), T("FM-17"));
  });
});

describe("T-M5-180 Where Discard lands, and drafts of Arrange and Group", () => {
  const LIST = c("PG-4", { name: "alpha" });
  const groupH1 = async () => {
    await toMemory(H1);
    await fromMenu(T("ND-53", 6));
  };
  const opener = (name: string) => () => btn(name);
  const more = () => must(memory().querySelector('[aria-haspopup="menu"]'));

  it.each<[string, () => Promise<void>, string, () => Element]>([
    ["Edit", () => toEdit(A1), titleOf(A1), opener(T("ND-53", 0))],
    ["Change links", () => toLinks(A1), titleOf(A1), opener(T("ND-53", 4))],
    ["Move", () => toMove(A1), titleOf(A1), opener(T("ND-53", 3))],
    ["Add", toAdd, LIST, opener(T("TR-14", 0))],
    ["Arrange", toArrange, LIST, opener(T("TR-14", 1))],
    [
      "Restore",
      () => toRestore(),
      T("DL-1"),
      () => btn(T("DL-5", 1), entry("An old rule")),
    ],
    ["Group from a memory", groupH1, titleOf(H1), more],
  ])("takes %s back to where it was opened", async (name, opens, to, from) => {
    await openB();
    await opens();
    if (hasField(LABEL.title)) {
      await type(title(), "Typed");
    } else if (name === "Move") {
      await pick(btn(T("LN-2", 4), form()), titleOf(H1));
    } else {
      await tap(firstNamed(T("LN-2", 3)));
    }
    await tap(discard());
    expect(noForm()).toBe(true);
    expect(text(h1())).toBe(to);
    expect(document.activeElement).toBe(from());
    for (let i = 0; i < 4 && maybe() !== null; i += 1) {
      hides(memory(), T("TR-16"));
      await back();
      expect(noForm()).toBe(true);
    }
    expect(maybe()).toBeNull();
  });

  it("goes to the list from an entry of Unsaved drafts", async () => {
    await openB();
    await toEdit(A1);
    await type(title(), "Typed");
    await openP();
    await tap(must(drafts()[0]));
    await tap(discard());
    expect(text(h1())).toBe(LIST);
    hides(memory(), T("TR-16"));
  });

  it("lists Arrange and both Groups, each its own", async () => {
    await openB();
    await toArrange();
    await tap(firstNamed(T("LN-2", 2)));
    await toGroup();
    await fill("From the top");
    await groupH1();
    await fill("From Testing");
    await openP();
    expect(draftNames()).toEqual([
      T("LN-1", 1),
      `${T("LN-1", 3)} ${T("LN-8", 0)}`,
      `${T("LN-1", 3)} ${c("LN-8", { title: titleOf(H1) }, 1)}`,
    ]);
    expect(
      Array.from(memory().querySelectorAll(".memory-drafts .memory-note")).map(
        text,
      ),
    ).toEqual([T("LN-8", 0), c("LN-8", { title: titleOf(H1) }, 1)]);
    await tap(must(drafts()[1]));
    expect(title().value).toBe("From the top");
    await back();
    await tap(must(drafts()[2]));
    expect(title().value).toBe("From Testing");
    await back();
    await tap(must(drafts()[0]));
    expect(on(save())).toBe(true);
  });
});
