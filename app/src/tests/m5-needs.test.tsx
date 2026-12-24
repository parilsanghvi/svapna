// @vitest-environment jsdom
// Why Save is off while a box is blank (m5-memory-view-tests.md): T-M5-198 to 200.
import { afterEach, describe, expect, it } from "vitest";
import {
  A1,
  ASSERT,
  C1,
  H1,
  HELD,
  OK,
  P1,
  POLITE,
  UNAV,
  btn,
  describedBy,
  drop,
  focus,
  h1,
  hold,
  inside,
  must,
  named,
  node,
  nothingSent,
  open,
  openP,
  press,
  reconnect,
  refuse,
  section,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import {
  KEEP,
  RELOAD,
  type SB,
  T,
  addRef,
  back,
  besideSave,
  body,
  born,
  change,
  deleteElsewhere,
  discard,
  drafts,
  elsewhere,
  fill,
  first,
  form,
  formBar,
  fromMenu,
  hint,
  into,
  kind,
  needs,
  needsLine,
  noForm,
  on,
  openB,
  pick,
  pinned,
  save,
  store,
  summary,
  title,
  toAdd,
  toArrange,
  toEdit,
  toGroup,
  toLinks,
  toMemory,
  toMove,
  toRestore,
  toUserAdd,
  type,
  under,
  where,
} from "./m5b-fixtures";

useM5Env(["pick_folder"]);

afterEach(() => {
  for (const said of [...POLITE(), ...ASSERT()]) {
    expect(said).not.toMatch(/ needs (a |when )/);
  }
});

const ALL = [0, 1, 2];
const SETS = [[0], [1], [2], [0, 1], [0, 2], [1, 2], ALL];
const BLANKS = ["", " ", "\t", "\u00a0", "\u3000", "  ", ""];
const RESTORE = T("FM-11", 2);
const boxes = () => [title(), summary(), hint()];
const line = (): string | null => {
  const p = needsLine();
  return p === null ? null : text(p);
};
const none = (): void => {
  expect(line()).toBeNull();
};
const toC2 = (): Promise<void> =>
  tap(must(document.querySelector(".chat-row button, .chat-row")));
const tick = (): Promise<void> =>
  tap(must(form().querySelector('input[type="checkbox"]')));
const toOlder = async (): Promise<void> => {
  await toMemory(A1);
  const list = must(section(T("ND-1", 7)).querySelector("ul"));
  await tap(must(list.querySelectorAll("button")[1]));
  await tap(btn(T("ND-53", 8)));
};
const toUnder = async (): Promise<void> => {
  await toMemory(H1);
  await fromMenu(T("ND-53", 5));
};

const FORMS: [string, () => Promise<void>, string][] = [
  ["Add", toAdd, T("FM-11")],
  ["Edit", () => toEdit(A1), T("FM-11")],
  [
    "Restore of a deleted memory",
    async () => {
      await toRestore();
      await pick(under(), T("ND-7"));
    },
    RESTORE,
  ],
  ["Restore of an older version", toOlder, RESTORE],
  ["Group", toGroup, T("FM-11")],
];

describe.each(FORMS)("T-M5-198 Which box is blank: %s", (_, opens, button) => {
  it("names each, and only those", async () => {
    const s = await openB();
    await opens();
    await fill();
    none();
    for (const [n, set] of SETS.entries()) {
      for (const [at, el] of boxes().entries()) {
        const blank = set.includes(at);
        await type(el, blank ? must(BLANKS[n]) : "Some words");
      }
      expect(line()).toBe(needs(set, button));
      expect(besideSave()).toBe(needs(set, button));
      expect(on(save())).toBe(false);
    }
    for (const [at, left] of [[1, 2], [2], []].entries()) {
      await type(must(boxes()[at]), "Some words");
      expect(line()).toBe(left.length === 0 ? null : needs(left, button));
    }
    expect(besideSave()).toBe("");
    nothingSent(s);
  });

  it("leads to each box", async () => {
    const s = await openB();
    await opens();
    await fill("", "", "");
    if (line() === null) {
      await type(title(), "x");
      await type(title(), "");
    }
    const words = [needs([0]), needs([1]), needs([2])].map((w) =>
      w.replace(/^Save needs |\.$/g, ""),
    );
    const names = () =>
      Array.from(must(needsLine()).querySelectorAll("button"));
    expect(names().map(text)).toEqual(words);
    const before = s.fr.calls.length;
    for (const at of ALL) {
      for (const way of ["click", "Enter"]) {
        into.length = 0;
        const link = must(names()[at]);
        if (way === "click") {
          await tap(link);
        } else {
          await press("Enter", {}, link);
        }
        expect(document.activeElement).toBe(boxes()[at]);
        expect(into.some((el) => el.contains(must(boxes()[at])))).toBe(true);
      }
    }
    expect(boxes().map((b) => b.value)).toEqual(["", "", ""]);
    expect(s.fr.calls).toHaveLength(before);
    await back();
    expect(noForm()).toBe(true);
  });
});

describe("T-M5-198 What isn't named", () => {
  it("an empty text and a long title", async () => {
    await openB();
    await toAdd();
    await fill("t".repeat(200), "s", "h");
    await type(body(), "");
    none();
    await type(summary(), " ");
    expect(line()).toBe(needs([1]));
  });
});

describe("T-M5-199 From the first change, as long as the draft lives", () => {
  it.each<[string, () => Promise<void>]>([
    ["Add", toAdd],
    ["Add a memory under this", toUnder],
    ["Group", toGroup],
  ])("a form just opened shows none: %s", async (_, opens) => {
    await openB();
    await opens();
    none();
    for (const el of form().querySelectorAll("textarea, input, button")) {
      focus(el);
    }
    focus(save());
    none();
    expect(on(save())).toBe(false);
    expect(besideSave()).toBe("");
  });

  it.each<[string, () => Promise<void>, number[]]>([
    ["title", () => type(title(), "a"), [1, 2]],
    ["summary", () => type(summary(), "a"), [0, 2]],
    ["when to open it", () => type(hint(), "a"), [0, 1]],
    ["text", () => type(body(), "a"), ALL],
    ["where", () => where(1), ALL],
    ["under", () => pick(under(), titleOf(H1)), ALL],
    ["kind", () => kind(0), ALL],
    ["pinned", () => tap(pinned()), ALL],
    ["a reference", addRef, ALL],
  ])("the first change is to %s", async (_, does, blank) => {
    await openB();
    await toAdd();
    await does();
    expect(line()).toBe(needs(blank));
  });

  it("a tick in Group", async () => {
    await openB();
    await toGroup();
    await tick();
    expect(line()).toBe(needs(ALL));
  });

  it("an Edit with nothing blank has none", async () => {
    await openB();
    await toEdit(A1);
    await type(title(), "Another");
    await tap(pinned());
    none();
  });

  it.each<[string, () => Promise<void>]>([
    [
      "a letter in the text",
      async () => {
        await type(body(), "a");
        await type(body(), "");
      },
    ],
    [
      "the pin",
      async () => {
        await tap(pinned());
        await tap(pinned());
      },
    ],
    [
      "the title",
      async () => {
        await type(title(), "a");
        await type(title(), "");
      },
    ],
  ])("stays when the change is taken back: %s", async (_, does) => {
    await openB();
    await toAdd();
    await does();
    expect(line()).toBe(needs(ALL));
  });

  const WAYS: [string, (s: SB) => Promise<void>][] = [
    ["Back", back],
    [
      "Escape",
      async () => {
        focus(h1());
        await press("Escape");
      },
    ],
    ["another chat", toC2],
    [
      "a shortcut",
      async (s) => {
        s.fr.on("chat.create", () => ({ chatId: "c3", projectId: "p1" }));
        await press("n", { ctrlKey: true }, document.body);
      },
    ],
  ];

  it.each(WAYS)("is there again after %s", async (_, leaves) => {
    const s = await openB();
    await toAdd();
    await type(body(), "a");
    await leaves(s);
    expect(noForm()).toBe(true);
    await toAdd();
    expect(line()).toBe(needs(ALL));
    await openP();
    await tap(must(drafts()[0]));
    expect(line()).toBe(needs(ALL));
    await toUnder();
    expect(line()).toBe(needs(ALL));
  });

  it.each(WAYS)(
    "ends with a draft that has nothing left changed, by %s",
    async (_, leaves) => {
      const s = await openB();
      await toAdd();
      await type(body(), "a");
      await type(body(), "");
      expect(line()).toBe(needs(ALL));
      await leaves(s);
      expect(noForm()).toBe(true);
      await openP();
      expect(drafts()).toEqual([]);
      await toAdd();
      none();
      expect(on(save())).toBe(false);
      await type(body(), "a");
      expect(line()).toBe(needs(ALL));
    },
  );

  it("ends with the draft: discarded, then saved", async () => {
    await openB();
    await toAdd();
    await type(body(), "a");
    await tap(discard());
    await toAdd();
    none();
    await fill();
    await tap(save());
    await toAdd();
    none();
  });

  it("a stored blank hint is named after a change", async () => {
    const s = await openB();
    change(s, A1, { openWhen: "" });
    await toEdit(A1);
    none();
    await type(title(), "Another");
    expect(line()).toBe(needs([2]));
  });

  it("a Restore that nobody touched has none", async () => {
    const was = node(A1);
    await openB({
      changes: {
        restore: {
          draft: {
            title: was.title,
            kind: was.kind,
            summary: "",
            openWhen: was.openWhen,
            links: open(),
            codeRefs: [],
            pinned: false,
            body: "",
          },
        },
      },
    });
    await toOlder();
    expect(on(save())).toBe(false);
    none();
    await tap(pinned());
    expect(line()).toBe(needs([1], RESTORE));
  });

  it("isn't shared by drafts", async () => {
    await openB();
    await toAdd();
    await type(body(), "a");
    await toUserAdd();
    none();
  });
});

const lose = async (
  s: SB,
  method: "memory.edit" | "memory.create",
  then: () => void = () => undefined,
): Promise<void> => {
  hold(s, method);
  await tap(save());
  await drop(s);
  then();
  await stat(s, s.w.status);
  await reconnect(s);
};

describe("T-M5-200 Where it stands (FM5, LD8)", () => {
  const typed = async (): Promise<SB> => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), "Typed summary.");
    return s;
  };
  const under1 = (above: string, blank = [0], button = T("FM-11")): void => {
    expect(besideSave()).toBe(above + needs(blank, button));
    const all = Array.from(formBar().querySelectorAll("p")).map(text);
    expect(all.at(-1)).toBe(needs(blank, button));
  };

  it("under FM-15's line, until Reload", async () => {
    const s = await typed();
    await type(title(), " ");
    await elsewhere(s, (w) => {
      store(w, A1, { summary: "Changed there." });
    });
    under1(first("FM-15"));
    await tap(btn(RELOAD, form()));
    none();
  });

  it("stays after Keep my text", async () => {
    const s = await typed();
    await type(title(), " ");
    await elsewhere(s, (w) => {
      store(w, A1, { summary: "Changed there." });
    });
    await tap(btn(KEEP, form()));
    expect(besideSave()).toBe(needs([0]));
  });

  it("under FM-18's first sentence", async () => {
    const s = await typed();
    await lose(s, "memory.edit", () => {
      change(s, A1, { summary: "Neither." });
      s.w.status = OK("c9".repeat(20));
    });
    await type(title(), "");
    under1(first("FM-18"));
  });

  it("under FM-18b", async () => {
    const s = await typed();
    await lose(s, "memory.edit");
    await type(title(), "");
    under1(T("FM-18b"));
  });

  it("under FM-18, whole or its first sentence, on an Add", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    await lose(s, "memory.create");
    await type(title(), "");
    expect([T("FM-18"), first("FM-18")].map((w) => w + needs([0]))).toContain(
      besideSave(),
    );
  });

  it("under DR-15", async () => {
    const s = await openB();
    await toRestore();
    await elsewhere(s, () => {
      const was = node(A1);
      born(s.w, P1, "3f5g7h9j", "root", {
        title: "An old rule",
        kind: was.kind,
        summary: was.summary,
        openWhen: was.openWhen,
        links: [],
        codeRefs: [],
        pinned: false,
        body: "",
      });
      s.w.deleted = s.w.deleted.filter((d) => d.id !== "3f5g7h9j");
    });
    await type(title(), "");
    under1(T("DR-15"), [0], RESTORE);
  });

  it.each([
    ["PB-80", inside()],
    ["PB-81", refuse("busy")],
  ] as const)("with a refusal: %s", async (id, error) => {
    const s = await typed();
    const h = hold(s, "memory.edit");
    await tap(save());
    await h.fail(error);
    expect(besideSave()).toBe(T(id));
    await type(title(), "");
    under1(T(id));
  });

  it.each(["held", "unavailable", "dropped", "writing"])(
    "after LD8's line: %s",
    async (how) => {
      const s = await openB();
      await toEdit(A1);
      await type(title(), "");
      let above = T("LD-10");
      if (how === "held" || how === "unavailable") {
        await stat(s, how === "held" ? HELD : UNAV("ioFailed"));
        above = T(how === "held" ? "SN-3" : "SN-4");
      } else if (how === "dropped") {
        await drop(s);
        above = text(document.getElementById("reconnecting"));
      }
      const write = how === "writing" ? hold(s, "memory.pin") : null;
      if (write !== null) {
        await toMemory(H1);
        await tap(btn(T("ND-53", 1)));
        await toEdit(A1);
      }
      const said = describedBy(save());
      expect(said.startsWith(above)).toBe(true);
      expect(said.endsWith(needs([0]))).toBe(true);
      shows(formBar(), needs([0]));
      if (write !== null) {
        await write.release();
      } else if (how === "dropped") {
        await reconnect(s);
      } else {
        await stat(s, OK(C1));
      }
      expect(besideSave()).toBe(needs([0]));
    },
  );

  it("after LD8's line, with FM-15's between them", async () => {
    const s = await typed();
    await type(title(), " ");
    await elsewhere(s, (w) => {
      store(w, A1, { summary: "Changed there." });
    });
    await stat(s, HELD);
    const said = describedBy(save());
    expect(said.startsWith(T("SN-3"))).toBe(true);
    expect(said.endsWith(first("FM-15") + needs([0]))).toBe(true);
    await stat(s, OK(s.w.status.commit ?? C1));
    under1(first("FM-15"));
  });

  it("not over 64 KiB, nor after FM-16, nor while it saves", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(title(), "");
    await type(body(), "x".repeat(64 * 1024));
    expect(besideSave()).toBe(T("FM-21"));
    none();
    await type(body(), "x");
    expect(besideSave()).toBe(needs([0]));
    await type(title(), "Another");
    const write = hold(s, "memory.edit");
    await tap(save());
    none();
    await write.fail(refuse("busy"));
    await type(title(), "");
    expect(line()).toBe(needs([0]));
    deleteElsewhere(s, A1);
    await elsewhere(s);
    none();
    expect(besideSave()).not.toBe("");
  });

  it("names no parent and no tick", async () => {
    await openB();
    await toRestore();
    await type(title(), "");
    expect(line()).toBe(needs([0], RESTORE));
    await type(title(), "Another");
    none();
    expect(on(save())).toBe(false);
    await toGroup();
    await fill();
    none();
    expect(on(save())).toBe(false);
  });

  it.each<[string, () => Promise<void>]>([
    ["Change links", () => toLinks(H1)],
    ["Move", () => toMove(A1)],
    ["Arrange", toArrange],
  ])("never on %s", async (_, opens) => {
    await openB();
    await opens();
    none();
    const remove = named(form(), T("LN-2", 3))[0];
    if (remove !== undefined) {
      await tap(remove);
    }
    none();
  });

  it("Enter in a one-line field does nothing", async () => {
    const s = await openB();
    await toAdd();
    await type(body(), "a");
    for (const el of [title(), summary()]) {
      focus(el);
      await press("Enter");
      expect(document.activeElement).toBe(el);
    }
    expect(line()).toBe(needs(ALL));
    expect(sent(s, "memory.create")).toEqual([]);
  });
});
