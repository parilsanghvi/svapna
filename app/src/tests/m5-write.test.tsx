// @vitest-environment jsdom
// What adding and editing put on every page (m5-memory-view-tests.md): the M5b parts of T-M5-01, 03, 04, 06, 10, 17, 22, 37, 43, 77, 80, 88, 171, 177, 184, 185 and 190, and T-M5-97, 101 and 178.
import { cleanup } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { AllowedMethod } from "../relay/types";
import { type CopyId, c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  C1,
  C2,
  H1,
  HELD,
  HL,
  MEM,
  OK,
  P1_GRAPH,
  P3,
  type S5,
  U1,
  UNAV,
  WRITES,
  btn,
  describedBy,
  dlg,
  drop,
  esc1,
  focus,
  graph,
  h1,
  hold,
  inert,
  inside,
  item,
  labels,
  marksAt,
  maybe,
  memory,
  must,
  named,
  node,
  nothingSent,
  off,
  open,
  openP,
  openRow,
  openUser,
  press,
  reconnect,
  refuse,
  rest,
  row,
  rowTitles,
  section,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import { paa } from "./a4-fixtures";
import { appTimerCount, ev, push, stateChanged } from "./harness";
import {
  type SB,
  T,
  back,
  body,
  discard,
  drafts,
  entry,
  fill,
  form,
  formBar,
  fromMenu,
  menuButton,
  menuItems,
  noForm,
  on,
  only,
  openB,
  pick,
  picker,
  save,
  store,
  summary,
  title,
  toAdd,
  toArrange,
  toDelete,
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

useM5Env(["pick_folder"]);

const LIST = c("PG-4", { name: "alpha" });
const REMOVE = T("LN-2", 3);
const act1 = (s: S5): void => {
  s.fr.calls.length = 0;
};

interface Form {
  name: string;
  opens: () => Promise<void>;
  change: () => Promise<void>;
  heading: string;
}
const tick = (): Promise<void> =>
  tap(must(form().querySelector('input[type="checkbox"]')));
const FORMS: Form[] = [
  {
    name: "Add",
    opens: toAdd,
    change: () => fill(),
    heading: T("FM-1"),
  },
  {
    name: "Add for all projects",
    opens: toUserAdd,
    change: () => fill(),
    heading: T("FM-1"),
  },
  {
    name: "Edit",
    opens: () => toEdit(A1),
    change: () => type(summary(), "Typed."),
    heading: c("FM-1", { title: titleOf(A1) }, 1),
  },
  {
    name: "Restore",
    opens: () => toRestore(),
    change: async () => {
      await type(summary(), "Typed.");
      await pick(under(), T("ND-7"));
    },
    heading: c("FM-1", { title: titleOf(A1) }, 2),
  },
  {
    name: "Change links",
    opens: () => toLinks(H1),
    change: () => tap(must(named(form(), REMOVE)[0])),
    heading: c("LN-1", { title: titleOf(H1) }, 0),
  },
  {
    name: "Move",
    opens: () => toMove(A3),
    change: () => tap(must(named(form(), REMOVE)[0])),
    heading: c("LN-1", { title: titleOf(A3) }, 2),
  },
  {
    name: "Arrange",
    opens: toArrange,
    change: () => tap(must(named(form(), REMOVE)[0])),
    heading: T("LN-1", 1),
  },
  {
    name: "Group",
    opens: toGroup,
    change: async () => {
      await fill();
      await tick();
    },
    heading: T("LN-1", 3),
  },
];
const EACH = FORMS.map((f) => [f.name, f] as const);

describe("T-M5-06 One view at a time, on the forms", () => {
  it.each(EACH)("%s: one heading and one Back", async (_, f) => {
    await openB();
    await f.opens();
    expect(document.querySelectorAll("h1")).toHaveLength(1);
    expect(text(h1())).toBe(f.heading);
    expect(named(memory(), T("PG-7"))).toHaveLength(1);
    expect(document.querySelector("section.chat")).toBeNull();
  });
});

describe("T-M5-01 and 03 Nothing runs, is stored or is timed", () => {
  it("sends memory's methods only", async () => {
    const s = await openB();
    act1(s);
    for (const f of FORMS) {
      await f.opens();
    }
    await toDelete(A1);
    for (const x of s.fr.calls) {
      if (x.cmd === "daemon_request") {
        expect(x.method).toMatch(
          /^memory\.|^(projectConfig\.get|rules\.list|project\.preferences|pending\.list|dream\.marks)$/,
        );
      }
    }
    nothingSent(s);
  });

  it("sets no timer and stores no draft", async () => {
    const kept = () => [localStorage.length, sessionStorage.length];
    const before = kept();
    const s = await openB();
    await openP();
    const count = async (): Promise<number> => {
      vi.useFakeTimers();
      const n = await appTimerCount();
      vi.useRealTimers();
      return n;
    };
    const timers = await count();
    await toEdit(A1);
    await type(summary(), "Typed.");
    hold(s, "memory.edit");
    await tap(save());
    expect(await count()).toBe(timers);
    expect(kept()).toEqual(before);
  });

  it("knows no draft of another window's", async () => {
    await openB();
    await toEdit(A1);
    await type(summary(), "Typed.");
    cleanup();
    await openB();
    await openP();
    expect(drafts()).toHaveLength(0);
  });
});

describe("T-M5-04 A refused write isn't sent again", () => {
  const PRESS: [AllowedMethod, Form][] = [
    ["memory.create", must(FORMS[0])],
    ["memory.edit", must(FORMS[2])],
    ["memory.restore", must(FORMS[3])],
    ["memory.relink", must(FORMS[4])],
    ["memory.group", must(FORMS[7])],
  ];
  const REASONS = [
    ["busy", refuse("busy")],
    ["staleBase", refuse("staleBase", { commit: C2 })],
    ["notReady", refuse("notReady")],
    ["-32603", inside()],
  ] as const;
  const once = async (
    s: SB,
    method: AllowedMethod,
    presses: () => Promise<void>,
    error: (typeof REASONS)[number][1],
  ): Promise<void> => {
    s.fr.on(method, () => {
      s.w.status = OK(C2);
      throw error;
    });
    await presses();
    await rest();
    await stat(s, OK(C2));
    await rest();
    for (const m of WRITES) {
      expect(sent(s, m), m).toHaveLength(m === method ? 1 : 0);
    }
  };

  describe.each(REASONS)("%s", (_, error) => {
    it.each(PRESS)("%s", async (method, f) => {
      const s = await openB();
      await f.opens();
      await f.change();
      await once(s, method, () => tap(save()), error);
    });
    it("memory.pin", async () => {
      const s = await openB();
      await toMemory(A1);
      await once(s, "memory.pin", () => tap(btn(T("ND-53", 1))), error);
    });
    it("memory.delete", async () => {
      const s = await openB();
      await toDelete(A1);
      await once(
        s,
        "memory.delete",
        () => tap(btn(T("DR-7", 1), must(dlg()))),
        error,
      );
    });
  });
});

describe("T-M5-10 A project with no chats", () => {
  it("adds in its own scope", async () => {
    const s = await openB();
    await openUser();
    await tap(btn("gamma"));
    await tap(btn(T("TR-14", 0)));
    await fill();
    await tap(save());
    expect(only(s, "memory.create")).toMatchObject({
      scope: P3,
      parent: "root",
    });
  });
});

describe("T-M5-17 Disconnected, with a draft", () => {
  it.each(EACH)("%s", async (_, f) => {
    const s = await openB();
    await f.opens();
    await f.change();
    const values = () =>
      Array.from(form().querySelectorAll("textarea, input")).map((e) =>
        e instanceof HTMLInputElement
          ? e.checked
          : (e as HTMLTextAreaElement).value,
      );
    const before = [
      values(),
      Array.from(form().querySelectorAll("li")).map(text),
    ];
    expect(on(save())).toBe(true);
    await drop(s);
    await inert(s, save(), text(document.getElementById("reconnecting")));
    expect(on(discard())).toBe(true);
    await reconnect(s);
    expect([
      values(),
      Array.from(form().querySelectorAll("li")).map(text),
    ]).toEqual(before);
    expect(on(save())).toBe(true);
    nothingSent(s);
  });
});

const buttons = (...names: string[]) => names.map((n) => btn(n));
type Place = [string, () => Promise<void>, () => HTMLButtonElement[]];
const PLACES: Place[] = [
  [
    "a list",
    () => openP(),
    () => buttons(T("TR-14", 0), T("TR-14", 1), T("TR-14", 2)),
  ],
  [
    "a memory's page",
    () => toMemory(A3),
    () => buttons(...[0, 1, 3, 4].map((at) => T("ND-53", at))),
  ],
  [
    "an older version",
    async () => {
      await toMemory(A1);
      await tap(must(section(T("ND-1", 7)).querySelectorAll("ul button")[1]));
    },
    () => buttons(T("ND-53", 8)),
  ],
  [
    "a deleted entry",
    async () => {
      await toDeleted();
      await tap(
        must(entry("An old rule").querySelector("button[aria-expanded]")),
      );
    },
    () => buttons(T("DL-5", 1)),
  ],
];
const banner = () => text(document.getElementById("reconnecting"));
const CAUSES: [string, MemoryStatus | "drop" | "write", () => string][] = [
  ["held", HELD, () => first3("SN-3")],
  ["disconnected", "drop", banner],
  ["disconnected and held", "drop", banner],
  ["a write is running", "write", () => T("LD-10")],
];
const first3 = (id: CopyId): string => T(id, 0);

describe("T-M5-22 What is disabled, and why", () => {
  describe.each(CAUSES)("%s", (name, cause, reason) => {
    it.each(PLACES)("%s", async (_, go, all) => {
      const s = await openB();
      if (cause === "write") {
        await toMemory(A1);
        const w = hold(s, "memory.pin");
        await tap(btn(T("ND-53", 1)));
        await go();
        for (const b of all()) {
          await inert(s, b, reason());
        }
        await w.release();
      } else {
        await go();
        if (cause === "drop") {
          if (name.endsWith("held")) {
            await stat(s, HELD);
          }
          await drop(s);
        } else {
          await stat(s, cause);
        }
        expect(reason()).not.toBe("");
        for (const b of all()) {
          await inert(s, b, reason());
        }
        if (cause === "drop") {
          s.w.status = OK(C1);
          await reconnect(s);
        }
        await stat(s, OK(C2));
      }
      await rest();
      for (const b of all()) {
        expect(off(b), text(b)).toBe(false);
      }
    });
  });

  it("the menu's items are off, and it still opens", async () => {
    const s = await openB();
    await toMemory(H1);
    await stat(s, HELD);
    expect(off(menuButton())).toBe(false);
    await tap(menuButton());
    expect(menuItems()).toHaveLength(3);
    for (const i of menuItems()) {
      await inert(s, i, T("SN-3"));
    }
  });

  it("the user page while held names HC-3", async () => {
    const s = await openB({ status: HELD });
    await openUser();
    for (const at of [0, 1, 2]) {
      await inert(s, btn(T("TR-14", at)), T("HC-3"));
    }
  });

  it.each([
    ["held", HELD, "SN-3"],
    ["not working", UNAV("ioFailed"), "SN-4"],
    ["disconnected", null, null],
  ] as const)("every form keeps its draft while %s", async (_, status, id) => {
    const s = await openB();
    for (const f of FORMS) {
      await f.opens();
      await f.change();
      if (status === null) {
        await drop(s);
      } else {
        await stat(s, status);
      }
      act1(s);
      for (const b of form().querySelectorAll("textarea")) {
        expect(b.disabled, f.name).toBe(false);
      }
      expect(off(save()), f.name).toBe(true);
      expect(describedBy(save()), f.name).toContain(
        id === null ? banner() : T(id),
      );
      expect(on(discard()), f.name).toBe(true);
      nothingSent(s);
      s.w.status = OK(C1);
      if (status === null) {
        await reconnect(s);
      } else {
        await stat(s, OK(C1));
      }
      await tap(discard());
      expect(noForm(), f.name).toBe(true);
    }
  });

  it.each([
    ["held", HELD],
    ["disconnected", null],
  ])("Edit opens a draft of its own while %s", async (_, status) => {
    const s = await openB();
    await toEdit(A1);
    await type(body(), "Typed text.\n");
    await back();
    await (status === null ? drop(s) : stat(s, status));
    act1(s);
    const edit = btn(T("ND-53", 0));
    expect(off(edit)).toBe(false);
    await tap(edit);
    expect(body().value).toBe("Typed text.\n");
    expect(body().disabled).toBe(false);
    expect(off(save())).toBe(true);
    nothingSent(s);
  });
});

describe("T-M5-37 and 177 The buttons above the list", () => {
  it.each([
    [0, T("FM-1")],
    [1, T("LN-1", 1)],
    [2, T("LN-1", 3)],
    [3, T("DL-1")],
  ])("%i opens its page", async (at, heading) => {
    await openB();
    await openP();
    await tap(btn(T("TR-14", at)));
    expect(text(h1())).toBe(heading);
  });

  it("Arrange and Group are off with an empty top level", async () => {
    const s = await openB();
    s.setGraph({ ...P1_GRAPH, root: [] });
    await openP();
    expect(off(btn(T("TR-14", 0)))).toBe(false);
    expect(off(btn(T("TR-14", 1)))).toBe(true);
    expect(off(btn(T("TR-14", 2)))).toBe(true);
    expect(off(btn(T("TR-14", 3)))).toBe(false);
  });

  const above = () =>
    Array.from(memory().querySelectorAll("button"))
      .map(text)
      .filter((t) => [0, 1, 2, 3].some((at) => t === T("TR-14", at)));

  it("has two with no memories, and four with the first", async () => {
    const s = await openB();
    await openP("beta");
    shows(memory(), T("LD-7"));
    expect(above()).toEqual([T("TR-14", 0), T("TR-14", 3)]);
    await tap(btn(T("TR-14", 0)));
    await fill();
    await tap(save());
    await back();
    expect(rowTitles()).toEqual(["New rule"]);
    expect(above()).toHaveLength(4);
    await openRow("New rule");
    await fromMenu(T("ND-53", 7));
    await tap(btn(T("DR-7", 1), must(dlg())));
    expect(above()).toEqual([T("TR-14", 0), T("TR-14", 3)]);
    s.setGraph(
      graph(
        s.w.graphs.get("p2")?.scope ?? P3,
        open(U1),
        [],
        [item(U1, titleOf(U1), { scope: { kind: "user" } })],
      ),
    );
    await stat(s, OK("d5".repeat(20)));
    expect(above()).toHaveLength(4);
  });
});

describe("T-M5-43 The page's check never blocks a change", () => {
  it("Edit, Pin and Save are on while it runs", async () => {
    const s = await openB();
    hold(s, "memory.checkCodeRefs");
    await toMemory(A1);
    expect(off(btn(T("ND-53", 0)))).toBe(false);
    await tap(btn(T("ND-53", 1)));
    expect(sent(s, "memory.pin")).toHaveLength(1);
    await tap(btn(T("ND-53", 0)));
    await type(summary(), "Typed.");
    await tap(save());
    expect(sent(s, "memory.edit")).toHaveLength(1);
  });
});

describe("T-M5-77, 80 and 88 Text from memory on the forms", () => {
  const nameOfBar = () => formBar().getAttribute("aria-label");
  const named1 = (d: Element) =>
    d.getAttribute("aria-label") ??
    text(document.getElementById(d.getAttribute("aria-labelledby") ?? "none"));

  it("escapes the names", async () => {
    const s = await openB();
    store(s.w, A1, { title: HL });
    await openP();
    await tap(must(row(shown(HL)).querySelector(".memory-name")));
    expect(menuButton().getAttribute("aria-label")).toContain(esc1(HL));
    await tap(btn(T("ND-53", 0)));
    expect(nameOfBar()).toContain(esc1(HL));
    await back();
    await tap(btn(T("ND-53", 3)));
    expect(nameOfBar()).toContain(esc1(HL));
    await back();
    await fromMenu(T("ND-53", 7));
    expect(named1(must(dlg()))).toBe(T("DR-1"));
    shows(must(dlg()), shown(HL));
  });

  const MD = "**b** # h [x](https://example.invalid) <b>y</b>";
  it("formats nothing on a form, in the picker or in the dialog", async () => {
    const s = await openB({
      changes: {
        preview: {
          orphans: [{ scope: P1_GRAPH.scope, id: A2, title: MD }],
          keepUnder: A1,
        },
      },
    });
    store(s.w, A1, { title: MD, summary: MD, openWhen: MD });
    store(s.w, H1, { title: `H ${MD}` });
    const clean = (root: Element) => {
      shows(root, MD);
      expect(root.querySelectorAll("a, b, em, strong, h3, img")).toHaveLength(
        0,
      );
    };
    await openP();
    await openRow(MD);
    await tap(btn(T("ND-53", 0)));
    clean(memory());
    expect(summary().value).toBe(MD);
    await back();
    await tap(btn(T("ND-53", 3)));
    await tap(btn(T("LN-2", 4), form()));
    clean(picker());
    await press("Escape");
    await back();
    await toArrange();
    clean(form());
    await openP();
    await openRow(`H ${MD}`);
    await fromMenu(T("ND-53", 7));
    clean(must(dlg()));
  });

  it("edits a memory with an object's name", async () => {
    const s = await openB();
    store(s.w, A1, { title: "__proto__", body: "javascript:\n" });
    await openP();
    await openRow("__proto__");
    await tap(btn(T("ND-53", 0)));
    expect(title().value).toBe("__proto__");
    expect(body().value).toBe("javascript:\n");
    await type(title(), "constructor");
    await tap(save());
    expect(text(h1())).toBe("constructor");
    await back();
    expect(marksAt(row("constructor"))).not.toContain(T("TR-15"));
  });

  it("puts no value in an attribute that acts", async () => {
    const s = await openB();
    for (const id of [A1, H1]) {
      store(s.w, id, { title: `ZZ${id}`, summary: "ZZs", openWhen: "ZZh" });
    }
    s.w.nodes.set(
      A1,
      node(A1, {
        ...must(s.w.nodes.get(A1)),
        codeRefs: [{ path: "ZZp", commit: C1 }],
      }),
    );
    const clean = () => {
      for (const el of document.querySelectorAll("*")) {
        for (const { name, value } of Array.from(el.attributes)) {
          if (/^(class|id|href|style|data-.*)$/.test(name)) {
            expect(value, name).not.toContain("ZZ");
          }
        }
      }
    };
    await openP();
    await openRow(`ZZ${A1}`);
    for (const at of [0, 3, 4]) {
      await tap(btn(T("ND-53", at)));
      clean();
      await back();
    }
    await fromMenu(T("ND-53", 7));
    clean();
    await press("Escape");
    await toArrange();
    clean();
  });
});
const shown = (t: string): string => esc1(t).replace(/\s+/g, " ").trim();

describe("T-M5-97 Escape goes back from a form", () => {
  const where = () => ({
    shown: text(memory()),
    focus:
      document.activeElement?.getAttribute("data-from") ??
      text(document.activeElement),
  });

  it.each(EACH)("%s: as Back does", async (_, f) => {
    const s = await openB();
    await f.opens();
    await back();
    const want = where();
    for (const from of [
      () => h1(),
      () => must(memory().querySelector<HTMLElement>("button:not([disabled])")),
    ]) {
      await f.opens();
      focus(from());
      await press("Escape");
      expect(where()).toEqual(want);
    }
    nothingSent(s);
  });

  it.each(EACH)("%s: not from a box, and its draft stays", async (_, f) => {
    const s = await openB();
    await f.opens();
    await f.change();
    for (const box of form().querySelectorAll("textarea")) {
      for (const value of ["", "Some text."]) {
        await type(box, value);
        focus(box);
        await press("Escape");
        expect(noForm()).toBe(false);
        expect(box.value).toBe(value);
        expect(document.activeElement).toBe(box);
      }
    }
    const inputs = form().querySelectorAll<HTMLInputElement>(
      'input[type="radio"], input[type="checkbox"]',
    ).length;
    const values = Array.from(form().querySelectorAll("textarea")).map(
      (b) => b.value,
    );
    for (let i = 0; i < inputs; i += 1) {
      focus(
        must(
          form().querySelectorAll<HTMLElement>(
            'input[type="radio"], input[type="checkbox"]',
          )[i],
        ),
      );
      await press("Escape");
      expect(noForm()).toBe(true);
      await openP();
      if (f.name.endsWith("all projects")) {
        await openUser();
      }
      expect(drafts()).toHaveLength(1);
      await tap(must(drafts()[0]));
      expect(
        Array.from(form().querySelectorAll("textarea")).map((b) => b.value),
      ).toEqual(values);
    }
    focus(h1());
    await press("Escape");
    expect(noForm()).toBe(true);
    nothingSent(s);
    expect(sent(s, "chat.cancel")).toHaveLength(0);
  });

  it("closes the menu, the picker and the dialog first", async () => {
    const s = await openB();
    await toMemory(A1);
    focus(menuButton());
    await tap(menuButton());
    await press("Escape");
    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement).toBe(menuButton());
    expect(text(h1())).toBe(titleOf(A1));
    await fromMenu(T("ND-53", 7));
    await press("Escape");
    expect(dlg()).toBeNull();
    expect(text(h1())).toBe(titleOf(A1));
    await press("Escape");
    expect(text(h1())).toBe(LIST);
    await toAdd();
    const opener = under();
    focus(opener);
    await tap(opener);
    await press("Escape");
    expect(dlg()).toBeNull();
    expect(noForm()).toBe(false);
    expect(document.activeElement).toBe(under());
    await press("Escape");
    expect(text(h1())).toBe(LIST);
    nothingSent(s);
  });

  it("closes the dialog from one of its choices", async () => {
    await openB({
      changes: {
        preview: {
          orphans: [{ scope: P1_GRAPH.scope, id: A2, title: titleOf(A2) }],
          keepUnder: "root",
        },
      },
    });
    await toDelete(H1);
    focus(must(must(dlg()).querySelector<HTMLElement>('input[type="radio"]')));
    await press("Escape");
    expect(dlg()).toBeNull();
    expect(text(h1())).toBe(titleOf(H1));
  });
});

describe("T-M5-101 The app's shortcuts", () => {
  it.each([
    ["Ctrl+N", "n", false],
    ["Ctrl+Shift+N", "N", true],
    ["Ctrl+J", "j", false],
  ])("%s does what it does today", async (_, key, shiftKey) => {
    const s = await openB({ open: "c2" });
    await toEdit(A1);
    await type(summary(), "Typed.");
    s.fr.on("chat.create", () => ({ chatId: "c3", projectId: "p1" }));
    await push(s, [stateChanged("c3", "running", 17, true)]);
    act1(s);
    await press(key, { ctrlKey: true, shiftKey }, document.body);
    expect(sent(s, "chat.create")).toHaveLength(key === "j" ? 0 : 1);
    expect(s.store.getSnapshot().openChatId).toBe("c3");
    expect(maybe()).toBeNull();
    await toMemory(A1);
    shows(must(h1().parentElement), T("TR-15"));
    await tap(btn(T("ND-53", 0)));
    expect(summary().value).toBe("Typed.");
    nothingSent(s);
  });
});

describe("T-M5-101 A card that waits in the chat", () => {
  it("isn't answered from a Memory page", async () => {
    const inView = vi
      .spyOn(Element.prototype, "getBoundingClientRect")
      .mockReturnValue(new DOMRect(0, 10, 100, 40));
    const s = await openB({ open: "c2" });
    await push(
      s,
      paa().map((e, i) => ev("c2", 17 + i, e)),
    );
    const go = async (): Promise<void> => {
      act1(s);
      for (const k of ["y", "a", "n"]) {
        await press(k, {}, document.body);
      }
      expect(s.fr.calls).toHaveLength(0);
    };
    await openP();
    await go();
    await toEdit(A1);
    await go();
    await back();
    await back();
    await back();
    expect(maybe()).toBeNull();
    act1(s);
    await press("y", {}, document.body);
    inView.mockRestore();
    expect(s.fr.calls.length).toBeGreaterThan(0);
  });
});

describe("T-M5-171 The bottom bar of a form", () => {
  it.each(EACH)("%s: named by its heading", async (name, f) => {
    await openB();
    await f.opens();
    expect(formBar().getAttribute("role")).toBe("group");
    expect(formBar().getAttribute("aria-label")).toBe(f.heading);
    expect(Array.from(formBar().querySelectorAll("button")).map(text)).toEqual([
      T("FM-11", name === "Restore" ? 2 : 0),
      T("FM-11", 1),
    ]);
  });
});

describe("T-M5-178 The buttons of a memory's page", () => {
  const inOrder = (els: Element[]) => {
    els.slice(1).forEach((el, i) => {
      expect(
        must(els[i]).compareDocumentPosition(el) &
          Node.DOCUMENT_POSITION_FOLLOWING,
      ).not.toBe(0);
    });
  };

  it("has each of the seven once", async () => {
    await openB();
    await toMemory(H1);
    const top = [btn(T("ND-53", 0)), btn(T("ND-53", 1)), menuButton()];
    inOrder([h1(), ...top, section(T("ND-1", 0))]);
    expect(menuButton().getAttribute("aria-label")).toContain("More");
    expect(menuButton().getAttribute("aria-label")).toContain(titleOf(H1));
    for (const at of [0, 1, 3, 4]) {
      expect(named(memory(), T("ND-53", at)), T("ND-53", at)).toHaveLength(1);
    }
    await tap(menuButton());
    expect(menuItems().map(text)).toEqual(
      [5, 6, 7].map((at) => T("ND-53", at)),
    );
  });

  it("has no Group where nothing is linked", async () => {
    await openB();
    await toMemory(A3);
    await tap(menuButton());
    expect(menuItems().map(text)).toEqual([5, 7].map((at) => T("ND-53", at)));
  });

  it("puts Change links and Move beside what they change", async () => {
    await openB();
    await toMemory(H1);
    const at = labels().indexOf(T("ND-1", 3));
    expect(at).toBeGreaterThan(-1);
    const own = section(T("ND-1", 3));
    expect(must(own.parentElement).contains(btn(T("ND-53", 4)))).toBe(true);
    const move = btn(T("ND-53", 3));
    const head = must(move.closest(".memory-section-head"));
    shows(head, T("ND-6", 2));
    expect(must(btn(T("ND-53", 4)).closest(".memory-section-head"))).not.toBe(
      head,
    );
  });

  it("says Unpin for U1", async () => {
    await openB();
    await openUser();
    await openRow(titleOf(U1));
    expect(named(memory(), T("ND-53", 2))).toHaveLength(1);
    expect(named(memory(), T("ND-53", 1))).toHaveLength(0);
  });

  it("opens the menu by keyboard", async () => {
    await openB();
    await toMemory(A1);
    focus(menuButton());
    await press("Enter");
    expect(menuItems().length).toBeGreaterThan(0);
    expect(menuItems()).toContain(document.activeElement);
    await press("ArrowDown");
    expect(document.activeElement).toBe(menuItems()[1]);
    await press("Escape");
    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement).toBe(menuButton());
  });
});

describe("T-M5-184 The number of presses", () => {
  let presses = 0;
  const go = async (el: Element): Promise<void> => {
    presses += 1;
    await tap(el);
  };
  const u1 = () => must(row(titleOf(U1)).querySelector(".memory-name"));

  it("corrects U1's summary in 4", async () => {
    const s = await openB({ open: "c2" });
    presses = 0;
    await go(MEM());
    await go(u1());
    await go(btn(T("ND-53", 0)));
    await type(summary(), "Typed.");
    await go(save());
    expect([sent(s, "memory.edit").length, presses]).toEqual([1, 4]);
  });

  it("adds a user memory in 3", async () => {
    const s = await openB({ open: "c2" });
    presses = 0;
    await go(MEM());
    await go(btn(T("TR-14", 0)));
    await fill();
    await go(save());
    expect([sent(s, "memory.create").length, presses]).toEqual([1, 3]);
  });

  it("deletes U1 in 5", async () => {
    const s = await openB({ open: "c2" });
    presses = 0;
    await go(MEM());
    await go(u1());
    await go(menuButton());
    await go(must(menuItems().at(-1)));
    await go(btn(T("DR-7", 1), must(dlg())));
    expect([sent(s, "memory.delete").length, presses]).toEqual([1, 5]);
  });
});

describe("T-M5-185 One primary button, and red, on the forms", () => {
  it.each(EACH)("%s", async (_, f) => {
    await openB();
    await f.opens();
    expect(Array.from(memory().querySelectorAll(".primary"))).toEqual([save()]);
    expect(document.querySelectorAll("button.danger")).toHaveLength(0);
  });

  it("the delete dialog's Delete is red, and what opens it isn't", async () => {
    await openB();
    await toMemory(A1);
    await tap(menuButton());
    expect(document.querySelectorAll("button.danger")).toHaveLength(0);
    await tap(must(menuItems().at(-1)));
    expect(Array.from(document.querySelectorAll("button.danger"))).toEqual([
      btn(T("DR-7", 1), must(dlg())),
    ]);
  });
});

describe("T-M5-190 A draft's mark and a title of its words", () => {
  it("stands outside the title, and first in the row's name", async () => {
    const s = await openB();
    store(s.w, A1, { title: T("TR-15") });
    store(s.w, A2, { title: "Plain" });
    const s1 = must(s.w.graphs.get("p1"));
    s.setGraph({ ...s1, root: open(A1, A2) });
    await openP();
    expect(marksAt(row(T("TR-15")))).not.toContain(T("TR-15"));
    await openRow("Plain");
    await tap(btn(T("ND-53", 0)));
    await type(summary(), "Typed.");
    await openP();
    expect(marksAt(row(T("TR-15")))).not.toContain(T("TR-15"));
    const r = row("Plain");
    expect(marksAt(r)).toContain(T("TR-15"));
    expect(must(r.querySelector(".memory-name")).textContent).toBe("Plain");
    const name = must(r.getAttribute("aria-label"));
    expect(name).toContain(T("TR-15"));
    expect(name.endsWith(", Plain")).toBe(true);
    await openRow("Plain");
    const mark = Array.from(memory().querySelectorAll(".memory-mark")).find(
      (m) => text(m) === T("TR-15"),
    );
    expect(must(mark).closest("h1, .memory-name")).toBeNull();
  });
});
