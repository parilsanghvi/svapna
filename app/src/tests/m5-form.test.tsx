// @vitest-environment jsdom
// Adding and editing a memory (m5-memory-view-tests.md): T-M5-87, 100, 103 to 111, 121 and 179.
import { describe, expect, it } from "vitest";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  ASSERT,
  C1,
  C2,
  H1,
  P1,
  POLITE,
  PROB,
  REFS,
  USER,
  btn,
  describedBy,
  esc,
  esc1,
  forget,
  h1,
  hides,
  hold,
  inert,
  memory,
  must,
  named,
  node,
  openRow,
  press,
  refuse,
  sent,
  shows,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import {
  BRANCH,
  COMMIT,
  FILE,
  HEAD,
  LABEL,
  NAME,
  NEW,
  T,
  addRef,
  back,
  besideSave,
  body,
  box,
  discard,
  draftOf,
  errorAt,
  field,
  fill,
  form,
  hasField,
  hint,
  kind,
  kindName,
  noForm,
  on,
  only,
  openB,
  pick,
  pickTitles,
  pinned,
  refAt,
  refs,
  save,
  summary,
  title,
  toAdd,
  toDeleted,
  toEdit,
  toMemory,
  toUserAdd,
  type,
  under,
  where,
} from "./m5b-fixtures";

useM5Env();

const DRAFT = {
  title: "New rule",
  summary: "What it says.",
  openWhen: "Before a change.",
  links: [],
  codeRefs: [],
  pinned: false,
};
const WIRE = [
  "index",
  "userPreference",
  "projectConvention",
  "projectPointer",
] as const;

const chosen = (set: string): string[] =>
  Array.from(field(set).querySelectorAll<HTMLInputElement>("input"))
    .filter((i) => i.checked)
    .map((i) => text(i.closest("label")));
const options = (set: string): string[] =>
  Array.from(field(set).querySelectorAll(".choice-options label")).map(text);

describe("T-M5-103 Add a memory, in both scopes", () => {
  it("sends one create for p1", async () => {
    const s = await openB();
    await toAdd();
    expect(text(h1())).toBe(T("FM-1", 0));
    expect([title(), summary(), hint(), body()].map((b) => b.value)).toEqual([
      "",
      "",
      "",
      "",
    ]);
    expect(options(LABEL.where)).toEqual([T("FM-5", 0), T("FM-5", 1)]);
    expect(chosen(LABEL.where)).toEqual([T("FM-5", 0)]);
    expect(text(under())).toBe(T("ND-7"));
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 2)]);
    expect(pinned().checked).toBe(false);
    expect(describedBy(hint())).toContain(T("FM-3"));
    expect(describedBy(pinned())).toBe(T("FM-4"));
    expect(text(save())).toBe(T("FM-11", 0));
    expect(text(discard())).toBe(T("FM-11", 1));
    await fill();
    await type(body(), "First line.\nSecond.\n");
    await tap(save());
    expect(only(s, "memory.create")).toEqual({
      base: C1,
      scope: P1,
      parent: "root",
      draft: {
        ...DRAFT,
        kind: "projectConvention",
        body: "First line.\nSecond.\n",
      },
    });
  });

  it("is for all projects from the user page", async () => {
    const s = await openB();
    await toUserAdd();
    expect(text(field(LABEL.where))).toBe(`${LABEL.where}${T("FM-5", 1)}`);
    expect(field(LABEL.where).querySelectorAll("input, button")).toHaveLength(
      0,
    );
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 1)]);
    expect(hasField(LABEL.refs)).toBe(false);
    await fill();
    await tap(save());
    expect(only(s, "memory.create")).toEqual({
      base: C1,
      scope: USER,
      parent: "root",
      draft: { ...DRAFT, kind: "userPreference", body: "" },
    });
  });

  for (const [scope, open] of [
    ["p1", toAdd],
    ["user", toUserAdd],
  ] as const) {
    it.each([0, 1, 2, 3])(`offers and sends kind %i in ${scope}`, async (n) => {
      const s = await openB();
      await open();
      expect(options(LABEL.kind)).toEqual(
        [0, 1, 2, 3].map((k) => T("FM-6", k)),
      );
      await kind(n);
      await fill();
      await tap(save());
      expect(draftOf(only(s, "memory.create")).kind).toBe(WIRE[n]);
    });
  }

  it("says nothing about links", async () => {
    await openB();
    await toAdd();
    hides(form(), T("ND-1", 3), T("ND-6", 0), T("ND-6", 1), T("ND-6", 2));
  });
});

describe("T-M5-104 Changing Where", () => {
  async function withRef() {
    const s = await openB();
    await toAdd();
    await fill();
    await addRef();
    await type(box(FILE, refAt(0)), "src/a.ts");
    await pick(under(), titleOf(H1));
    expect(text(under())).toBe(titleOf(H1));
    return s;
  }

  it("starts Under again and hides the references", async () => {
    const s = await withRef();
    await where(1);
    expect(text(under())).toBe(T("ND-7"));
    expect(refs()).toHaveLength(0);
    expect(named(form(), T("FM-8", 0))).toHaveLength(0);
    shows(form(), T("FM-23"));
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 1)]);
    await tap(under());
    expect(pickTitles()).toEqual([
      T("ND-7"),
      "Commit message style",
      "Plain words in docs",
      "Writing",
    ]);
    await press("Escape");
    await tap(save());
    const p = only(s, "memory.create");
    expect(p.scope).toEqual(USER);
    expect(draftOf(p).codeRefs).toEqual([]);
  });

  it("brings them back as they were", async () => {
    const s = await withRef();
    await where(1);
    await where(0);
    hides(form(), T("FM-23"));
    expect(refs()).toHaveLength(1);
    expect(box(FILE, refAt(0)).value).toBe("src/a.ts");
    await tap(under());
    expect(pickTitles()).toEqual([
      T("ND-7"),
      "CI runs on Windows",
      "Snapshot tests need a flag",
      "Testing",
      "Use pnpm, never npm",
    ]);
    await press("Escape");
    await tap(save());
    const p = only(s, "memory.create");
    expect(p.scope).toEqual(P1);
    expect(p.parent).toBe("root");
    expect(draftOf(p).codeRefs).toEqual([
      { path: "src/a.ts", branch: "main", commit: HEAD },
    ]);
  });

  it("says nothing of references when there are none", async () => {
    await openB();
    await toAdd();
    await where(1);
    hides(form(), T("FM-23"));
  });
});

describe("T-M5-105 The kind that is chosen", () => {
  it("follows Where until one is picked", async () => {
    await openB();
    await toAdd();
    await where(1);
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 1)]);
    await where(0);
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 2)]);
    await kind(3);
    await where(1);
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 3)]);
    await where(0);
    expect(chosen(LABEL.kind)).toEqual([T("FM-6", 3)]);
  });

  it("offers the four a user can pick, and none of a dream's (T-D3-67)", async () => {
    await openB();
    await toAdd();
    const radios = field(LABEL.kind).querySelectorAll('input[type="radio"]');
    expect(radios).toHaveLength(4);
    shows(field(LABEL.kind), ...[0, 1, 2, 3].map((at) => T("FM-6", at)));
    hides(field(LABEL.kind), T("TR-1", 4), T("TR-1", 5));
  });
});

describe("T-M5-106 After Add", () => {
  it("opens the new page, read at the new commit", async () => {
    const s = await openB();
    await toAdd();
    await fill("  New   rule ");
    s.fr.on("memory.create", (p) => {
      const r = s.answer("memory.create", {
        ...p,
        draft: { ...draftOf(p), title: "New rule, cleaned" },
      });
      return r;
    });
    forget();
    await tap(save());
    expect(noForm()).toBe(true);
    expect(text(h1())).toBe("New rule, cleaned");
    expect(sent(s, "memory.node").at(-1)).toEqual({ scope: P1, id: NEW });
    expect(POLITE().filter((t) => t === T("FM-13"))).toHaveLength(1);
    await back();
    hides(memory(), T("TR-16"), T("TR-15"));
  });

  it("goes to the user scope's page when Where says so", async () => {
    const s = await openB();
    await toAdd();
    await where(1);
    await fill();
    await tap(save());
    expect(sent(s, "memory.node").at(-1)).toEqual({ scope: USER, id: NEW });
    expect(text(h1())).toBe("New rule");
  });

  it("stays away when the user has left", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    const write = hold(s, "memory.create");
    await tap(save());
    await back();
    forget();
    await write.release();
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    expect(POLITE()).toContain(T("FM-13"));
    hides(memory(), T("TR-16"));
  });
});

describe("T-M5-107 Edit sends every value, with the links untouched", () => {
  it("changes the summary only", async () => {
    const s = await openB();
    await toEdit(A1);
    expect(text(h1())).toBe(c("FM-1", { title: titleOf(A1) }, 1));
    expect(title().value).toBe(titleOf(A1));
    expect(body().value).toBe("Use pnpm for every install.\n");
    await type(summary(), "Another summary.");
    await tap(save());
    expect(only(s, "memory.edit")).toEqual({
      base: C1,
      scope: P1,
      id: A1,
      draft: {
        title: titleOf(A1),
        kind: "projectConvention",
        summary: "Another summary.",
        openWhen: "Before installing a package.",
        links: [
          { to: "t5v6w7y8", rel: "open" },
          { to: A2, rel: "conflicts" },
        ],
        codeRefs: REFS,
        pinned: false,
        body: "Use pnpm for every install.\n",
      },
    });
    expect(noForm()).toBe(true);
    expect(text(h1())).toBe(titleOf(A1));
    shows(memory(), "Another summary.");
  });

  it("shows kind and scope as text", async () => {
    await openB();
    await toEdit(A1);
    expect(form().querySelectorAll('input[type="radio"]')).toHaveLength(0);
    expect(hasField(LABEL.under)).toBe(false);
    expect(text(form().querySelector(".memory-placed"))).toBe(
      `${kindName(2)} · ${T("FM-5", 0)}`,
    );
  });

  it("shows what was stored, not what was typed", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), "Typed\ttext");
    s.fr.on("memory.edit", (p) =>
      s.answer("memory.edit", {
        ...p,
        draft: { ...draftOf(p), summary: "Stored text" },
      }),
    );
    await tap(save());
    shows(memory(), "Stored text");
    hides(memory(), "Typed");
  });
});

describe("T-M5-108 Add a reference", () => {
  it("takes the branch and commit from the project's folder", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    await addRef();
    expect(only(s, "memory.head")).toEqual({ projectId: "p1" });
    shows(form(), T("FM-9"), "main", HEAD.slice(0, 7));
    expect(hasField(BRANCH, refAt(0))).toBe(false);
    expect(hasField(COMMIT, refAt(0))).toBe(false);
    await type(box(FILE, refAt(0)), "src/a.ts");
    await type(box(NAME, refAt(0)), "run");
    await addRef();
    await type(box(FILE, refAt(1)), "src/b.ts");
    await tap(save());
    expect(draftOf(only(s, "memory.create")).codeRefs).toEqual([
      { path: "src/a.ts", symbol: "run", branch: "main", commit: HEAD },
      { path: "src/b.ts", branch: "main", commit: HEAD },
    ]);
  });

  it("leaves out a branch the answer has none of", async () => {
    const s = await openB({ changes: { head: { commit: HEAD } } });
    await toAdd();
    await fill();
    await addRef();
    await type(box(FILE, refAt(0)), "src/a.ts");
    await tap(save());
    expect(draftOf(only(s, "memory.create")).codeRefs).toEqual([
      { path: "src/a.ts", commit: HEAD },
    ]);
  });

  it.each(["noCheckout", "notGit", "gitFailed", undefined])(
    "lets them be typed after noHead (%s)",
    async (cause) => {
      const s = await openB();
      await toAdd();
      await fill();
      s.fr.on("memory.head", () => {
        throw refuse("noHead", cause === undefined ? {} : { cause });
      });
      await addRef();
      shows(form(), T("FM-10", 0));
      hides(form(), T("FM-9"));
      await type(box(FILE, refAt(0)), "src/a.ts");
      await type(box(BRANCH, refAt(0)), "topic");
      await type(box(COMMIT, refAt(0)), C2);
      await tap(save());
      expect(draftOf(only(s, "memory.create")).codeRefs).toEqual([
        { path: "src/a.ts", branch: "topic", commit: C2 },
      ]);
    },
  );

  it("adds none with no commits", async () => {
    const s = await openB();
    await toAdd();
    s.fr.on("memory.head", () => {
      throw refuse("noCommits");
    });
    await addRef();
    shows(form(), T("FM-10", 1));
    hides(form(), T("FM-9"));
    expect(refs()).toHaveLength(0);
  });

  it("stops at 10", async () => {
    const s = await openB();
    s.w.nodes.set(
      A1,
      node(A1, {
        codeRefs: Array.from({ length: 9 }, (_, i) => ({
          path: `src/${String(i)}.ts`,
          commit: C2,
        })),
      }),
    );
    await toEdit(A1);
    const add = () => btn(T("FM-8", 0), form());
    expect(on(add())).toBe(true);
    hides(form(), T("FM-20"));
    await addRef();
    expect(refs()).toHaveLength(10);
    await inert(s, add(), T("FM-20"));
    await tap(btn(T("FM-8", 1), refAt(4)));
    expect(refs()).toHaveLength(9);
    expect(on(add())).toBe(true);
    hides(form(), T("FM-20"));
  });

  it("removes that one, also between two with one path", async () => {
    const s = await openB();
    s.w.nodes.set(
      A1,
      node(A1, {
        codeRefs: ["one", "two", "three"].map((symbol) => ({
          path: "same.ts",
          symbol,
          commit: C2,
        })),
      }),
    );
    await toEdit(A1);
    await tap(btn(T("FM-8", 1), refAt(1)));
    expect(refs().map((r) => box(NAME, r).value)).toEqual(["one", "three"]);
    await tap(save());
    expect(
      draftOf(only(s, "memory.edit")).codeRefs.map((r) => r.symbol),
    ).toEqual(["one", "three"]);
  });

  it("puts a late answer on no other form", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    const head = hold(s, "memory.head");
    await addRef();
    await back();
    await openRow(titleOf(A1));
    await tap(btn(T("ND-53", 0)));
    await head.release();
    expect(refs()).toHaveLength(2);
    expect(on(save())).toBe(false);
  });

  it("says it only of what svapna filled in", async () => {
    const s = await openB();
    await toAdd();
    await addRef();
    s.fr.on("memory.head", () => {
      throw refuse("noHead");
    });
    await addRef();
    expect(refs()).toHaveLength(2);
    shows(refAt(0), T("FM-9"));
    hides(refAt(1), T("FM-9"));
    expect(text(form()).split(T("FM-9"))).toHaveLength(2);
  });
});

const n = (x: number): string => x.toLocaleString("en-US");
const counted = (x: number, limit: number, bytes = false): string =>
  c("FM-7", { n: n(x), limit: n(limit) }, bytes ? 1 : 0);
const past = (x: number): string => c("FM-7", { n: x }, 2);

describe("T-M5-109 Counts and limits", () => {
  it.each([
    [LABEL.title, 80, false],
    [LABEL.summary, 200, false],
    [LABEL.openWhen, 160, false],
    [LABEL.body, 3000, true],
  ] as const)("counts %s", async (label, limit, bytes) => {
    await openB();
    await toAdd();
    await fill();
    await type(box(label), "x".repeat(limit));
    expect(describedBy(box(label))).toContain(counted(limit, limit, bytes));
    await type(box(label), "x".repeat(limit + 1));
    expect(describedBy(box(label))).toContain(past(1));
    hides(field(label), counted(limit + 1, limit, bytes));
    expect(on(save())).toBe(true);
  });

  it.each([
    [FILE, 300],
    [NAME, 100],
    [BRANCH, 250],
  ] as const)("counts a reference's %s", async (label, limit) => {
    const s = await openB();
    await toAdd();
    await fill();
    s.fr.on("memory.head", () => {
      throw refuse("noHead");
    });
    await addRef();
    await type(box(label, refAt(0)), "x".repeat(limit));
    hides(refAt(0), past(1));
    await type(box(label, refAt(0)), "x".repeat(limit + 1));
    expect(describedBy(box(label, refAt(0)))).toContain(past(1));
    expect(on(save())).toBe(true);
  });

  it.each([
    ["\u{1F600}", 1, 4],
    ["\u00e9", 1, 2],
    ["e\u0301", 2, 3],
  ])("counts %s as people and bytes do", async (letter, chars, bytes) => {
    await openB();
    await toAdd();
    await type(title(), letter);
    await type(body(), letter);
    shows(field(LABEL.title), counted(chars, 80));
    shows(field(LABEL.body), counted(bytes, 3000, true));
  });

  it("lets the daemon decide", async () => {
    const s = await openB();
    await toAdd();
    await fill("x".repeat(81));
    s.fr.on("memory.create", () => {
      throw refuse("checkFailed", {
        problems: [
          PROB("tooLong", {
            path: `projects/p1/nodes/${NEW}.md`,
            id: NEW,
            field: "title",
            actual: 81,
            limit: 80,
          }),
        ],
        more: 0,
      });
    });
    await tap(save());
    expect(errorAt(LABEL.title)).toBe(c("PB-2", { actual: 81, limit: 80 }));
  });
});

describe("T-M5-110 When Save is off", () => {
  it.each(["", "  ", "\u00a0", "\u3000", "\n\t"])(
    "is off with a blank %j",
    async (blank) => {
      const s = await openB();
      await toAdd();
      await fill();
      expect(on(save())).toBe(true);
      for (const el of [title, summary, hint]) {
        const was = el().value;
        await type(el(), blank);
        expect(on(save())).toBe(false);
        await tap(save());
        await type(el(), was);
        expect(on(save())).toBe(true);
      }
      expect(sent(s, "memory.create")).toEqual([]);
    },
  );

  it("needs a change in an Edit", async () => {
    await openB();
    await toEdit(A1);
    expect(on(save())).toBe(false);
    const was = body().value;
    await type(body(), `${was}x`);
    expect(on(save())).toBe(true);
    await type(body(), was);
    expect(on(save())).toBe(false);
    await tap(pinned());
    expect(on(save())).toBe(true);
    await tap(pinned());
    expect(on(save())).toBe(false);
    await tap(btn(T("FM-8", 1), refAt(0)));
    expect(on(save())).toBe(true);
  });

  it("sends nothing on Enter while it is off", async () => {
    const s = await openB();
    await toEdit(A1);
    title().focus();
    await press("Enter");
    summary().focus();
    await press("Enter");
    expect(sent(s, "memory.edit")).toEqual([]);
    expect(noForm()).toBe(false);
  });
});

describe("T-M5-111 64 KiB", () => {
  const CAP = 64 * 1024;

  it("adds up everything an Add sends", async () => {
    const s = await openB();
    await toAdd();
    await fill("tt", "ss", "hh");
    await addRef();
    await type(box(FILE, refAt(0)), "src/a.ts");
    await type(box(NAME, refAt(0)), "run");
    const rest = 6 + "src/a.ts".length + "run".length + "main".length + 40;
    await type(body(), "x".repeat(CAP - rest));
    expect(on(save())).toBe(true);
    hides(memory(), T("FM-21"));
    await type(body(), "x".repeat(CAP - rest + 1));
    await inert(s, save(), T("FM-21"));
    const three = Math.floor((CAP - rest) / 3);
    await type(body(), "\u3042".repeat(three));
    expect(on(save())).toBe(true);
    await type(body(), "\u3042".repeat(three + 1));
    expect(on(save())).toBe(false);
    await where(1);
    expect(on(save())).toBe(true);
    await where(0);
    expect(on(save())).toBe(false);
  });

  it("counts an Edit's links and references", async () => {
    await openB();
    await toEdit(A1);
    const refBytes = REFS.map(
      (r) =>
        r.path.length + (r.symbol ?? "").length + (r.branch ?? "").length + 40,
    ).reduce((a, b) => a + b, 0);
    const rest =
      titleOf(A1).length +
      summary().value.length +
      hint().value.length +
      refBytes +
      16;
    await type(body(), "x".repeat(CAP - rest));
    expect(on(save())).toBe(true);
    await type(body(), "x".repeat(CAP - rest + 1));
    expect(on(save())).toBe(false);
    expect(besideSave()).toContain(T("FM-21"));
  });

  it("keeps the text when the daemon says so", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(body(), "Typed.");
    s.fr.on("memory.edit", () => {
      throw refuse("tooLarge");
    });
    await tap(save());
    shows(memory(), T("FM-21"));
    expect(body().value).toBe("Typed.");
    expect(only(s, "memory.edit")).toBeTruthy();
  });
});

describe("T-M5-121 Pasted tabs and soft hyphens", () => {
  it("sends them as typed and shows what was stored", async () => {
    const s = await openB();
    await toEdit(A1);
    const typed = "a\tb\u00adc\n";
    await type(body(), typed);
    s.fr.on("memory.edit", (p) =>
      s.answer("memory.edit", {
        ...p,
        draft: { ...draftOf(p), body: "a    bc\n" },
      }),
    );
    forget();
    await tap(save());
    expect(draftOf(only(s, "memory.edit")).body).toBe(typed);
    expect(noForm()).toBe(true);
    expect(memory().textContent).toContain("bc");
    expect(ASSERT()).toEqual([]);
  });
});

describe("T-M5-87 Edit boxes with hidden characters", () => {
  const SHOWN = ".field-hidden";

  it("shows the escaped value under the box", async () => {
    const s = await openB();
    const raw = "one\u200Btwo";
    s.w.nodes.set(A1, node(A1, { summary: raw }));
    await toEdit(A1);
    expect(summary().value).toBe(raw);
    expect(text(field(LABEL.summary).querySelector(SHOWN))).toContain(esc(raw));
    expect(field(LABEL.title).querySelector(SHOWN)).toBeNull();
    await type(title(), "Another title");
    await tap(save());
    expect(draftOf(only(s, "memory.edit")).summary).toBe(raw);
  });

  it("follows typing", async () => {
    await openB();
    await toAdd();
    await type(title(), "a\u202Eb");
    expect(text(field(LABEL.title).querySelector(SHOWN))).toContain(
      esc("a\u202Eb"),
    );
    await type(title(), "ab");
    expect(field(LABEL.title).querySelector(SHOWN)).toBeNull();
    await type(title(), "a\tb");
    expect(text(field(LABEL.title).querySelector(SHOWN))).toContain(
      esc1("a\tb"),
    );
    await type(body(), "a\n\tb");
    expect(field(LABEL.body).querySelector(SHOWN)).toBeNull();
    await type(body(), "a\u2066b");
    expect(text(field(LABEL.body).querySelector(SHOWN))).toContain(
      esc("a\u2066b"),
    );
    await type(title(), "");
    await type(body(), "");
  });
});

describe("T-M5-100 Words, labels and groups on the forms", () => {
  it("names every box, count and set", async () => {
    await openB();
    await toAdd();
    await addRef();
    for (const el of form().querySelectorAll<HTMLElement>("textarea, input")) {
      const label = must((el as HTMLInputElement).labels?.[0]);
      expect(text(label)).not.toBe("");
      expect(label.className).not.toContain("sr-only");
      if (el.tagName === "TEXTAREA") {
        expect(el.getAttribute("aria-invalid")).toBe("false");
      }
    }
    for (const label of [LABEL.where, LABEL.kind]) {
      const set = must(field(label).closest("fieldset"));
      expect(text(set.querySelector("legend"))).toBe(label);
      expect(
        Array.from(set.querySelectorAll("input")).every(
          (i) => i.type === "radio",
        ),
      ).toBe(true);
    }
  });

  it("marks a box only while it has an error", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), "Changed.");
    s.fr.on("memory.edit", () => {
      throw refuse("checkFailed", {
        problems: [PROB("empty", { id: A1, field: "title" })],
        more: 0,
      });
    });
    await tap(save());
    expect(title().getAttribute("aria-invalid")).toBe("true");
    expect(describedBy(title())).toContain(T("PB-1"));
    expect(summary().getAttribute("aria-invalid")).toBe("false");
    await type(title(), "Another");
    expect(title().getAttribute("aria-invalid")).toBe("false");
  });
});

const placeOf = (label: string): Element => field(label);
function ordered(...els: Element[]): void {
  for (const [i, el] of els.entries()) {
    const before = els[i - 1];
    if (before !== undefined) {
      expect(
        before.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING,
        `${text(before)} before ${text(el)}`,
      ).not.toBe(0);
    }
  }
}

describe("T-M5-179 The order of a form", () => {
  it("orders an Add", async () => {
    await openB();
    await toAdd();
    ordered(
      ...[
        LABEL.title,
        LABEL.summary,
        LABEL.openWhen,
        LABEL.body,
        LABEL.where,
        LABEL.under,
        LABEL.kind,
        LABEL.refs,
      ].map(placeOf),
      pinned(),
    );
    shows(must(h1().parentElement), "alpha");
  });

  it("orders an Edit the same way", async () => {
    await openB();
    await toEdit(A1);
    ordered(
      ...[LABEL.title, LABEL.summary, LABEL.openWhen, LABEL.body].map(placeOf),
      must(form().querySelector(".memory-placed")),
      placeOf(LABEL.refs),
      pinned(),
    );
    shows(must(h1().parentElement), "alpha");
  });

  it.each([true, false])("orders a restore, deleted %s", async (deleted) => {
    await openB({ changes: { restore: { deleted } } });
    if (deleted) {
      await toDeleted();
      await tap(
        must(memory().querySelector(".memory-deleted button[aria-expanded]")),
      );
      await tap(btn(T("DL-5", 1)));
    } else {
      await toMemory(A1);
      await tap(btn(T("ND-42")));
      await tap(btn(T("ND-53", 8)));
    }
    const placed = must(form().querySelector(".memory-placed"));
    expect(placed.querySelectorAll("input, button")).toHaveLength(0);
    ordered(placeOf(LABEL.body), placed);
    expect(hasField(LABEL.under)).toBe(deleted);
    ordered(
      placeOf(LABEL.body),
      ...(deleted ? [placeOf(LABEL.under)] : []),
      placeOf(LABEL.refs),
      pinned(),
    );
  });

  it("names the scope under each heading", async () => {
    await openB();
    await toUserAdd();
    shows(must(h1().parentElement), T("TR-2"));
  });
});
