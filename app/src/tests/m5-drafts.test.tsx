// @vitest-environment jsdom
// Drafts, a moved base and a lost answer (m5-memory-view-tests.md): T-M5-112 to 120, 122 and 181.
import { describe, expect, it, vi } from "vitest";
import type { MemoryNode } from "../generated/MemoryNode";
import type { AllowedMethod } from "../relay/types";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  C1,
  C2,
  C3,
  H1,
  HELD,
  OK,
  POLITE,
  PROB,
  REFS,
  type S5,
  U1,
  UH,
  UNAV,
  btn,
  conflicts,
  describedBy,
  dlg,
  drop,
  esc,
  focus,
  forget,
  h1,
  hides,
  hold,
  inert,
  let5,
  marksAt,
  memory,
  memoryCalls,
  must,
  named,
  open,
  openP,
  openRow,
  openUser,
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
  P1,
} from "./m5-fixtures";
import {
  KEEP,
  LABEL,
  RELOAD,
  type SB,
  T,
  besideSave,
  body,
  change,
  deleteElsewhere,
  discard,
  draftNames,
  draftOf,
  drafts,
  elsewhere,
  errorAt,
  fill,
  first,
  form,
  fromMenu,
  gone,
  hint,
  into,
  noForm,
  notice,
  on,
  only,
  openB,
  pick,
  save,
  savedAt,
  savedNow,
  stale,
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
  unseenBy,
  where,
} from "./m5b-fixtures";

useM5Env();

const TYPED = "Typed summary.";

async function edits(id = A1, words = TYPED): Promise<SB> {
  const s = await openB();
  await toEdit(id);
  await type(summary(), words);
  return s;
}
const noNotice = (): void => {
  expect(form().querySelector("[data-notice]")).toBeNull();
};
const firstNamed = (name: string): HTMLButtonElement =>
  must(named(form(), name)[0]);
const firstTick = (): HTMLInputElement =>
  must(form().querySelector<HTMLInputElement>('input[type="checkbox"]'));

describe("T-M5-112 Drafts stay", () => {
  it("keeps one whole, and marks its page and row", async () => {
    await edits();
    await openP("beta");
    await openP();
    expect(marksAt(row(titleOf(A1)))).toContain(T("TR-15"));
    await openRow(titleOf(A1));
    shows(must(h1().parentElement), T("TR-15"));
    await tap(btn(T("ND-53", 0)));
    expect(summary().value).toBe(TYPED);
    expect(title().value).toBe(titleOf(A1));
  });

  it("keeps each form's own", async () => {
    await openB();
    await toEdit(A1);
    await type(title(), "Edit of A1");
    await toLinks(A1);
    await tap(firstNamed(T("LN-2", 3)));
    await toMove(A1);
    await pick(btn(T("LN-2", 4), form()), titleOf(H1));
    await openP();
    await toggle(titleOf(H1));
    await openRow(titleOf(A2));
    await tap(btn(T("ND-53", 0)));
    await type(title(), "Edit of A2");
    await toAdd();
    await type(title(), "Add in p1");
    await toUserAdd();
    await type(title(), "Add for all");
    await toEdit(A1);
    expect(title().value).toBe("Edit of A1");
    await toLinks(A1);
    hides(form(), titleOf(UH));
    shows(form(), titleOf(A2));
    await toMove(A1);
    shows(form(), titleOf(H1));
    await toAdd();
    expect(title().value).toBe("Add in p1");
    await toUserAdd();
    expect(title().value).toBe("Add for all");
  });

  it("has one draft of a user memory from both pages", async () => {
    await openB();
    await toEdit(U1);
    await type(title(), "From p1");
    await openUser();
    expect(marksAt(row(titleOf(U1)))).toContain(T("TR-15"));
    await openRow(titleOf(U1));
    await tap(btn(T("ND-53", 0)));
    expect(title().value).toBe("From p1");
  });

  it("keeps an Add draft with the page it was opened on", async () => {
    await openB();
    await toAdd();
    await type(title(), "For all, from p1");
    await where(1);
    await openP();
    shows(must(btn(T("TR-14", 0)).parentElement), T("TR-15"));
    await openUser();
    hides(memory(), T("TR-15"), T("TR-16"));
    await tap(btn(T("TR-14", 0)));
    expect(title().value).toBe("");
  });

  it("drops one at a press of Discard changes", async () => {
    const s = await edits();
    await tap(discard());
    expect(dlg()).toBeNull();
    hides(memory(), T("TR-15"));
    expect(sent(s, "memory.edit")).toEqual([]);
    await tap(btn(T("ND-53", 0)));
    expect(summary().value).toBe("Installs run through pnpm.");
  });

  it("drops a deleted memory's drafts and no other", async () => {
    await edits();
    await toLinks(A1);
    await tap(firstNamed(T("LN-2", 3)));
    await toEdit(H1);
    await type(title(), "Tests");
    await toMemory(A1);
    await fromMenu(T("ND-53", 7));
    await tap(btn(T("DR-7", 1), must(dlg())));
    expect(draftNames()).toEqual([c("FM-1", { title: titleOf(H1) }, 1)]);
  });
});

describe("T-M5-112 Drafts of what a delete takes along", () => {
  it.each([true, false])("go with it: %s", async (too) => {
    const hung = [A2, A3].map((id) => ({
      scope: P1,
      id,
      title: titleOf(id),
    }));
    const s = await openB({
      changes: { preview: { orphans: hung, keepUnder: "root" } },
    });
    await toEdit(A2);
    await type(title(), "Typed");
    await toMemory(H1);
    await fromMenu(T("ND-53", 7));
    if (too) {
      await tap(must(dlg()?.querySelectorAll('input[type="radio"]')[1]));
    }
    await tap(btn(T("DR-7", 1), must(dlg())));
    expect(sent(s, "memory.delete")).toHaveLength(1);
    expect(draftNames()).toEqual(
      too ? [] : [c("FM-1", { title: titleOf(A2) }, 1)],
    );
  });
});

describe("T-M5-113 Another memory changed: the draft carries on", () => {
  it.each([
    ["p1", A3],
    ["the user scope", U1],
  ])("takes the new commit quietly after a change in %s", async (_, id) => {
    const s = await edits();
    forget();
    await elsewhere(s, (w) => {
      store(w, id, { title: "Changed there" });
    });
    expect(summary().value).toBe(TYPED);
    noNotice();
    expect(besideSave()).toBe("");
    expect(ASSERT()).toEqual([]);
    await tap(save());
    expect(only(s, "memory.edit").base).toBe(C2);
  });

  it("says so once after staleBase, and sends nothing by itself", async () => {
    const s = await edits();
    stale(s, "memory.edit", unseenBy(s));
    forget();
    await tap(save());
    expect(sent(s, "memory.edit")).toHaveLength(1);
    expect(besideSave()).toBe(T("FM-14", 0));
    expect(ASSERT()).toEqual([T("FM-14", 0)]);
    expect(summary().value).toBe(TYPED);
    await tap(save());
    expect(only(s, "memory.edit", 2).base).toBe(C2);
  });

  it("counts a new time alone as no change", async () => {
    const s = await edits();
    await elsewhere(s, () => {
      change(s, A1, { updated: "2026-12-09T09:00:00Z" });
    });
    noNotice();
    expect(on(save())).toBe(true);
  });
});

describe("T-M5-114 This memory changed", () => {
  const STORED = "Stored \u202Ethere";

  async function both(way: "status" | "staleBase"): Promise<SB> {
    const s = await edits();
    await type(hint(), "Only here.");
    const there = () => {
      change(s, A1, { title: "Title there", summary: STORED });
    };
    if (way === "status") {
      await elsewhere(s, there);
    } else {
      stale(s, "memory.edit", unseenBy(s, there));
      await tap(save());
    }
    return s;
  }

  describe.each(["status", "staleBase"] as const)("found by %s", (way) => {
    it("shows the stored values under the two", async () => {
      const s = await both(way);
      const before = sent(s, "memory.edit").length;
      shows(notice(), T("FM-15"));
      expect(savedAt(LABEL.title)).toBe(savedNow("Title there"));
      expect(savedAt(LABEL.summary)).toBe(savedNow(esc(STORED)));
      expect(savedAt(LABEL.openWhen)).toBe("");
      expect(savedAt(LABEL.body)).toBe("");
      expect(on(save())).toBe(false);
      await tap(save());
      expect(sent(s, "memory.edit")).toHaveLength(before);
    });

    it("takes the stored text with Reload", async () => {
      const s = await both(way);
      await tap(btn(RELOAD, form()));
      expect(title().value).toBe("Title there");
      expect(summary().value).toBe(STORED);
      expect(hint().value).toBe("Before installing a package.");
      expect(form().querySelector("[data-notice], .field-saved")).toBeNull();
      expect(on(save())).toBe(false);
      await type(hint(), "Again.");
      await tap(save());
      expect(must(sent(s, "memory.edit").at(-1)).base).toBe(C2);
    });

    it("keeps the typed text with Keep my text", async () => {
      const s = await both(way);
      await tap(btn(KEEP, form()));
      expect(title().value).toBe(titleOf(A1));
      expect(summary().value).toBe(TYPED);
      expect(form().querySelector("[data-notice], .field-saved")).toBeNull();
      expect(on(save())).toBe(true);
      await tap(save());
      const p = must(sent(s, "memory.edit").at(-1));
      expect(p.base).toBe(C2);
      expect(draftOf(p)).toMatchObject({
        title: titleOf(A1),
        summary: TYPED,
        openWhen: "Only here.",
      });
    });
  });

  it("shows a value both sides changed alike", async () => {
    const s = await edits();
    await elsewhere(s, () => {
      change(s, A1, { summary: TYPED });
    });
    expect(savedAt(LABEL.summary)).toBe(savedNow(TYPED));
  });

  it.each([
    [true, "Not pinned"],
    [false, "Pinned"],
  ])("shows a pin that was %s", async (from, now) => {
    const s = await openB();
    store(s.w, A1, { pinned: from });
    await toEdit(A1);
    await type(summary(), TYPED);
    await elsewhere(s, (w) => {
      store(w, A1, { pinned: !from });
    });
    shows(form(), T("FM-15"), savedNow(now));
  });

  it("counts a code reference", async () => {
    const s = await edits();
    await elsewhere(s, () => {
      change(s, A1, { codeRefs: [must(REFS[0])] });
    });
    shows(notice(), T("FM-15"));
  });

  it("follows the newest stored values, and presses nothing", async () => {
    const s = await both("status");
    await elsewhere(s, () => {
      change(s, A1, { title: "Title of c3" });
    });
    expect(savedAt(LABEL.title)).toBe(savedNow("Title of c3"));
    expect(summary().value).toBe(TYPED);
    expect(on(save())).toBe(false);
    await tap(btn(KEEP, form()));
    await tap(save());
    expect(only(s, "memory.edit").base).toBe(C3);
  });
});

describe("T-M5-115 Another window's links survive", () => {
  const THERE = [...conflicts(A2), ...open(A3)];

  it("sends the links of the new commit", async () => {
    const s = await edits();
    await elsewhere(s, (w) => {
      store(w, A1, { links: THERE });
    });
    noNotice();
    await tap(save());
    const p = only(s, "memory.edit");
    expect(p.base).toBe(C2);
    expect(draftOf(p).links).toEqual(THERE);
  });

  it.each([KEEP, RELOAD])("and after %s", async (name) => {
    const s = await edits();
    await elsewhere(s, (w) => {
      store(w, A1, { links: THERE, title: "Title there" });
    });
    hides(form(), T("ND-6", 0), titleOf(A3), titleOf(UH));
    await tap(btn(name, form()));
    await type(hint(), "Later.");
    await tap(save());
    expect(draftOf(only(s, "memory.edit")).links).toEqual(THERE);
  });
});

describe("T-M5-116 This memory was deleted elsewhere", () => {
  it.each(["status", "save"])("keeps the text, found by a %s", async (way) => {
    const s = await edits();
    if (way === "status") {
      deleteElsewhere(s, A1);
      await elsewhere(s);
    } else {
      s.fr.on("memory.edit", () => {
        deleteElsewhere(s, A1);
        throw refuse("deletedMemory");
      });
      await tap(save());
    }
    shows(form(), T("FM-16"));
    expect(on(save())).toBe(false);
    expect(summary().value).toBe(TYPED);
    expect(summary().disabled).toBe(false);
    await openP();
    expect(draftNames()).toEqual([c("FM-1", { title: titleOf(A1) }, 1)]);
    await tap(must(drafts()[0]));
    shows(form(), T("FM-16"));
    expect(summary().value).toBe(TYPED);
    expect(on(save())).toBe(false);
  });
});

describe("T-M5-117 The chosen parent is gone", () => {
  it("goes back to the top level and says so", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    await pick(under(), titleOf(H1));
    await elsewhere(s, (w) => {
      gone(w, H1);
    });
    expect(text(under())).toBe(T("ND-7"));
    shows(form(), T("FM-17"));
    expect(title().value).toBe("New rule");
    await tap(save());
    expect(only(s, "memory.create")).toMatchObject({
      base: C2,
      parent: "root",
    });
  });

  it("shows badParent at Under", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    s.fr.on("memory.create", () => {
      throw refuse("badParent");
    });
    await tap(save());
    expect(errorAt(LABEL.under)).toBe(T("PB-82"));
    expect(describedBy(under())).toBe(T("PB-82"));
  });
});

describe("T-M5-118 While saving", () => {
  it("locks the form and every other write", async () => {
    const s = await edits();
    const write = hold(s, "memory.edit");
    await tap(save());
    await tap(save());
    expect(sent(s, "memory.edit")).toHaveLength(1);
    expect(text(save())).toBe(T("FM-12"));
    for (const el of form().querySelectorAll("textarea")) {
      expect(el.readOnly).toBe(true);
    }
    for (const el of form().querySelectorAll<HTMLInputElement>("input")) {
      expect(el.disabled).toBe(true);
    }
    for (const el of form().querySelectorAll("button")) {
      expect(el.disabled, text(el)).toBe(true);
    }
    expect(on(discard())).toBe(false);
    shows(memory(), T("LD-10"));
    await openP();
    shows(memory(), T("LD-10"));
    for (const at of [0, 1, 2]) {
      await inert(s, btn(T("TR-14", at)), T("LD-10"));
    }
    await openUser();
    shows(memory(), T("LD-10"));
    await write.release();
    hides(memory(), T("LD-10"));
  });

  it("lets the user go, and says how it ended", async () => {
    const s = await edits();
    const write = hold(s, "memory.edit");
    await tap(save());
    await tap(must(document.querySelector(".chat-row button, .chat-row")));
    expect(document.querySelector("section.memory")).toBeNull();
    forget();
    await write.release();
    expect(POLITE()).toContain(T("FM-13"));
    expect(document.querySelector("section.memory")).toBeNull();
    await openP();
    hides(memory(), T("TR-15"), T("TR-16"));
  });

  it("keeps what was refused for when the form opens again", async () => {
    const s = await edits();
    const write = hold(s, "memory.edit");
    await tap(save());
    await openP("beta");
    forget();
    await write.fail(
      refuse("checkFailed", {
        problems: [PROB("empty", { id: A1, field: "title" })],
        more: 0,
      }),
    );
    expect(ASSERT()).toEqual([T("PB-60b", 1)]);
    expect(text(h1())).toBe(c("PG-4", { name: "beta" }));
    await openP();
    await tap(must(drafts()[0]));
    expect(summary().value).toBe(TYPED);
    expect(errorAt(LABEL.title)).toBe(T("PB-1"));
  });

  it("says what a form that was left was refused for", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    const write = hold(s, "memory.create");
    await tap(save());
    await openP("beta");
    forget();
    await write.fail(refuse("badParent"));
    expect(ASSERT()).toEqual([T("PB-82")]);
    expect(text(h1())).toBe(c("PG-4", { name: "beta" }));
  });

  it("waits as long as it takes", async () => {
    const s = await edits();
    vi.useFakeTimers();
    try {
      const write = hold(s, "memory.edit");
      await tap(save());
      await let5(() => {
        vi.advanceTimersByTime(600_000);
      });
      expect(text(save())).toBe(T("FM-12"));
      await write.release();
      expect(noForm()).toBe(true);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("T-M5-119 The window's own save isn't a change elsewhere", () => {
  it("holds the status until the answer", async () => {
    const s = await edits();
    const write = hold(s, "memory.edit");
    await tap(save());
    const before = s.fr.calls.length;
    const answer = s.answer("memory.edit", only(s, "memory.edit"));
    await stat(s, OK(C2));
    expect(memoryCalls(s, before)).toEqual([]);
    noNotice();
    forget();
    await write.release(answer);
    expect(ASSERT()).toEqual([]);
    expect(noForm()).toBe(true);
    shows(memory(), TYPED);
    expect(
      s.fr.calls.slice(before).filter((x) => x.method === "memory.node"),
    ).toHaveLength(1);
  });

  it("reads the newest commit after the answer", async () => {
    const s = await edits();
    const write = hold(s, "memory.edit");
    await tap(save());
    const answer = s.answer("memory.edit", only(s, "memory.edit"));
    change(s, A1, { summary: "Summary of c3" });
    await stat(s, OK(C3));
    await write.release(answer);
    shows(memory(), "Summary of c3");
  });

  it("shows SN-3 only after the answer, with the draft kept", async () => {
    const s = await edits();
    const write = hold(s, "memory.edit");
    await tap(save());
    await stat(s, HELD);
    hides(memory(), T("SN-3"));
    await write.fail(refuse("held", { status: HELD }));
    shows(memory(), T("SN-3"));
    expect(summary().value).toBe(TYPED);
    await inert(s, save(), T("SN-3"));
  });
});

async function lose(
  s: SB,
  then: () => void = () => undefined,
  method: AllowedMethod = "memory.edit",
): Promise<void> {
  hold(s, method);
  await tap(save());
  await drop(s);
  then();
  forget();
  await reconnect(s);
}
const land =
  (s: S5, patch: Partial<MemoryNode> = {}) =>
  () => {
    s.answer("memory.edit", only(s, "memory.edit"));
    change(s, A1, patch);
  };

describe("T-M5-120 The answer to an edit is lost", () => {
  it("wasn't saved: says so beside Save until the next press", async () => {
    const s = await edits();
    await lose(s);
    expect(summary().value).toBe(TYPED);
    expect(besideSave()).toBe(T("FM-18b"));
    expect(ASSERT().filter((t) => t === T("FM-18b"))).toHaveLength(1);
    hides(memory(), first("FM-18"));
    expect(POLITE()).not.toContain(T("FM-13"));
    expect(on(save())).toBe(true);
    const write = hold(s, "memory.edit");
    await tap(save());
    hides(memory(), T("FM-18b"));
    await write.release();
    expect(sent(s, "memory.edit")).toHaveLength(2);
    expect(noForm()).toBe(true);
  });

  it("wasn't saved: a refused next press doesn't bring the line back", async () => {
    const s = await edits();
    await lose(s);
    s.fr.on("memory.edit", () => {
      throw refuse("busy");
    });
    await tap(save());
    expect(besideSave()).toBe(T("PB-81"));
    hides(memory(), T("FM-18b"));
  });

  it.each([true, false])(
    "is looked up when its form was left: saved %s",
    async (saved) => {
      const s = await edits();
      hold(s, "memory.edit");
      await tap(save());
      await openP();
      await drop(s);
      if (saved) {
        land(s)();
      }
      forget();
      await reconnect(s);
      expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
      expect(drafts()).toHaveLength(saved ? 0 : 1);
      expect(POLITE().includes(T("FM-13"))).toBe(saved);
      expect(ASSERT()).toEqual(saved ? [] : [T("FM-18b")]);
      expect(sent(s, "memory.edit")).toHaveLength(1);
    },
  );

  it("wasn't saved: Discard changes takes the line too", async () => {
    const s = await edits();
    await lose(s);
    await tap(discard());
    hides(memory(), T("FM-18b"), T("TR-15"));
    await tap(btn(T("ND-53", 0)));
    hides(memory(), T("FM-18b"));
  });

  it("was saved: the draft is gone", async () => {
    const s = await edits();
    await lose(s, land(s));
    expect(noForm()).toBe(true);
    shows(memory(), TYPED);
    hides(memory(), T("TR-15"));
    expect(sent(s, "memory.edit")).toHaveLength(1);
  });

  it.each(["status", "staleBase"])(
    "was saved after the first reading: %s",
    async (way) => {
      const s = await edits();
      await lose(s);
      expect(besideSave()).toBe(T("FM-18b"));
      forget();
      if (way === "status") {
        await elsewhere(s, land(s));
      } else {
        stale(s, "memory.edit", unseenBy(s, land(s)));
        await tap(save());
      }
      expect(noForm()).toBe(true);
      expect(POLITE().filter((t) => t === T("FM-13"))).toHaveLength(1);
      expect(ASSERT()).toEqual([]);
      shows(memory(), TYPED);
      hides(memory(), T("FM-15"), T("TR-15"));
      expect(sent(s, "memory.edit")).toHaveLength(way === "status" ? 1 : 2);
    },
  );

  it.each(["status", "staleBase"])(
    "a later reading is something else: %s",
    async (way) => {
      const s = await edits();
      await lose(s);
      const other = land(s, { summary: "Neither of the two." });
      if (way === "status") {
        await elsewhere(s, other);
      } else {
        stale(s, "memory.edit", unseenBy(s, other));
        await tap(save());
      }
      const said = text(must(notice()));
      expect([T("FM-15"), T("FM-18")].some((w) => said.includes(w))).toBe(true);
      expect(savedAt(LABEL.summary)).toBe(savedNow("Neither of the two."));
      expect(summary().value).toBe(TYPED);
      expect(on(save())).toBe(false);
      expect(POLITE()).not.toContain(T("FM-13"));
    },
  );

  it("another memory's change leaves the line where it is", async () => {
    const s = await edits();
    await lose(s);
    await elsewhere(s, (w) => {
      store(w, A2, { body: "Other.\n" });
    });
    expect(besideSave()).toBe(T("FM-18b"));
    expect(noForm()).toBe(false);
    expect(on(save())).toBe(true);
  });

  it("is something else: shows both, and Keep my text goes on", async () => {
    const s = await edits();
    await lose(s, land(s, { title: "Title there" }));
    shows(notice(), T("FM-18"));
    expect(savedAt(LABEL.title)).toBe(savedNow("Title there"));
    for (const label of [LABEL.summary, LABEL.openWhen, LABEL.body]) {
      expect(savedAt(label)).toBe("");
    }
    await inert(s, save(), first("FM-18"));
    expect(besideSave()).toBe(first("FM-18"));
    await tap(btn(KEEP, form()));
    expect(on(save())).toBe(true);
    await tap(save());
    expect(only(s, "memory.edit", 2).base).toBe(C2);
  });

  it("is something else: Reload takes the stored text", async () => {
    const s = await edits();
    await lose(s, land(s, { title: "Title there" }));
    await tap(btn(RELOAD, form()));
    expect(title().value).toBe("Title there");
    expect(summary().value).toBe(TYPED);
    expect(on(save())).toBe(false);
    hides(memory(), first("FM-18"));
  });

  it.each([
    ["abc", "abc\n", true],
    ["abc\n\n\n", "abc\n", true],
    ["a\r\nb", "a\nb\n", true],
    ["a\tb", "a    b", false],
    ["a\u00adb", "ab", false],
    ["abc ", "abc", false],
    ["a\n\nb", "a\nb", false],
  ])("takes %j stored as %j as saved: %s", async (typed, stored, saved) => {
    const s = await openB();
    await toEdit(A1);
    await type(body(), typed);
    await lose(s, land(s, { body: stored }));
    expect(noForm()).toBe(saved);
    if (!saved) {
      shows(notice(), T("FM-18"));
      expect(savedAt(LABEL.body)).not.toBe("");
    }
    expect(sent(s, "memory.edit")).toHaveLength(1);
  });

  it("allows nothing of the sort in a title", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(title(), "Two words\n");
    await lose(s, land(s, { title: "Two words" }));
    expect(noForm()).toBe(false);
    shows(notice(), T("FM-18"));
  });

  it("loses no typed word when only line breaks were added", async () => {
    const s = await openB();
    await toEdit(A1);
    const words = "Use pnpm for every install.";
    await type(body(), `${words}\n\n\n`);
    await lose(s);
    expect(sent(s, "memory.edit")).toHaveLength(1);
    shows(memory(), noForm() ? words : LABEL.body);
    if (!noForm()) {
      expect(body().value).toContain(words);
    }
  });
});

const LOST: [string, AllowedMethod, () => Promise<void>][] = [
  [
    "Add",
    "memory.create",
    async () => {
      await toAdd();
      await fill();
    },
  ],
  [
    "Group",
    "memory.group",
    async () => {
      await toGroup();
      await fill();
      await tap(firstTick());
    },
  ],
  [
    "Restore",
    "memory.restore",
    async () => {
      await toRestore();
      await pick(under(), T("ND-7"));
    },
  ],
  [
    "Change links",
    "memory.relink",
    async () => {
      await toLinks(H1);
      await tap(firstNamed(T("LN-2", 2)));
    },
  ],
  [
    "Arrange",
    "memory.relink",
    async () => {
      await toArrange();
      await tap(firstNamed(T("LN-2", 2)));
    },
  ],
  [
    "Move",
    "memory.relink",
    async () => {
      await toMove(A1);
      await pick(btn(T("LN-2", 4), form()), titleOf(H1));
    },
  ],
];

describe.each(LOST)("T-M5-120 The answer to %s is lost", (_, method, opens) => {
  it("says all of it beside Save, and sends once a press", async () => {
    const s = await openB();
    await opens();
    await lose(s, undefined, method);
    shows(form(), T("FM-18"));
    expect(on(save())).toBe(true);
    expect(besideSave()).toBe(T("FM-18"));
    expect(sent(s, method)).toHaveLength(1);
    const to = unseenBy(s);
    stale(s, method, to);
    await tap(save());
    expect(sent(s, method)).toHaveLength(2);
    expect(besideSave()).toContain(T("FM-18"));
    expect(besideSave()).toContain(T("FM-14", 0));
    await tap(save());
    expect(only(s, method, 3).base).toBe(to);
    expect(noForm()).toBe(true);
    await openP();
    hides(memory(), first("FM-18"));
  });

  it("drops the line with the draft", async () => {
    const s = await openB();
    await opens();
    await lose(s, undefined, method);
    await tap(discard());
    expect(noForm()).toBe(true);
    await opens();
    hides(memory(), first("FM-18"));
    await openP();
    hides(memory(), first("FM-18"));
  });
});

const FORMS: [string, () => Promise<void>, () => Promise<void>][] = [
  ["Add", toAdd, () => fill("Typed title")],
  ["Edit", () => toEdit(A1), () => type(title(), "Typed title")],
  [
    "Restore",
    async () => {
      await toRestore();
      await pick(under(), T("ND-7"));
    },
    () => type(title(), "Typed title"),
  ],
  ["Change links", () => toLinks(H1), () => tap(firstNamed(T("LN-2", 2)))],
  [
    "Move",
    () => toMove(A1),
    () => pick(btn(T("LN-2", 4), form()), titleOf(H1)),
  ],
  [
    "Group",
    toGroup,
    async () => {
      await fill("Typed title");
      await tap(firstTick());
    },
  ],
];
const values = (): string[] => [
  ...Array.from(form().querySelectorAll("textarea")).map((b) => b.value),
  ...Array.from(form().querySelectorAll("li .memory-name")).map(text),
  ...Array.from(form().querySelectorAll<HTMLInputElement>("input")).map((i) =>
    String(i.checked),
  ),
];

describe.each(FORMS)(
  "T-M5-122 Memory stops working under %s",
  (_, opens, types) => {
    it.each(["held", "unavailable", "dropped"])("%s", async (how) => {
      const s = await openB();
      await opens();
      await types();
      const was = values();
      expect(on(save())).toBe(true);
      if (how === "dropped") {
        await drop(s);
        const banner = text(document.getElementById("reconnecting"));
        expect(banner).not.toBe("");
        await inert(s, save(), banner);
      } else {
        await stat(s, how === "held" ? HELD : UNAV("ioFailed"));
        const why = T(how === "held" ? "SN-3" : "SN-4");
        shows(memory(), why);
        await inert(s, save(), why);
      }
      expect(values()).toEqual(was);
      const typed = form().querySelector("textarea");
      if (typed !== null) {
        await type(typed, "Typed later");
      }
      const then = values();
      await (how === "dropped" ? reconnect(s) : stat(s, OK(C1)));
      expect(values()).toEqual(then);
      expect(on(save())).toBe(true);
    });
  },
);

describe("T-M5-181 A changed memory: the two buttons, the reason and the focus", () => {
  const there = (s: S5) => () => {
    change(s, A1, { title: "Title there" });
  };

  it("puts Keep my text first and the reason beside Save", async () => {
    const s = await edits();
    await elsewhere(s, there(s));
    expect(
      Array.from(
        must(form().querySelector("[data-notice]")).querySelectorAll("button"),
      ).map(text),
    ).toEqual([KEEP, RELOAD]);
    await inert(s, save(), first("FM-15"));
    expect(besideSave()).toBe(first("FM-15"));
    expect(on(discard())).toBe(true);
    await tap(btn(KEEP, form()));
    expect(besideSave()).toBe("");
  });

  it("goes to the line after the user's own press", async () => {
    const s = await edits();
    stale(s, "memory.edit", unseenBy(s, there(s)));
    into.length = 0;
    await tap(save());
    const line = must(form().querySelector("[data-notice]"));
    expect(document.activeElement).toBe(line);
    expect(into).toContain(line);
  });

  it("moves nothing when it is found by itself", async () => {
    const s = await edits();
    focus(summary());
    summary().setSelectionRange(3, 3);
    into.length = 0;
    forget();
    await elsewhere(s, there(s));
    expect(ASSERT()).toEqual([T("FM-15")]);
    expect(document.activeElement).toBe(summary());
    expect(summary().selectionStart).toBe(3);
    expect(into).toEqual([]);
    await type(summary(), `${TYPED}x`);
    expect(summary().value).toBe(`${TYPED}x`);
  });

  it("waits for the form to open", async () => {
    const s = await edits();
    await openP();
    into.length = 0;
    const at = document.activeElement;
    await elsewhere(s, there(s));
    expect(document.activeElement).toBe(at);
    expect(into).toEqual([]);
    await tap(must(drafts()[0]));
    shows(notice(), T("FM-15"));
  });

  it("says both sentences beside Save for a lost Add", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    await lose(s, undefined, "memory.create");
    expect(besideSave()).toBe(T("FM-18"));
  });
});
