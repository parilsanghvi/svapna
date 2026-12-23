// @vitest-environment jsdom
// Restoring a memory, and Back after a save that opened a page (m5-memory-view-tests.md): T-M5-148 to 152, 164 and 193.
import { describe, expect, it } from "vitest";
import type { MemoryDraft } from "../generated/MemoryDraft";
import type { MemoryRef } from "../generated/MemoryRef";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  C1,
  C2,
  C3,
  H1,
  HS,
  P1,
  POLITE,
  PROB,
  U1,
  UH,
  btn,
  commit,
  dated,
  describedBy,
  esc,
  forget,
  h1,
  hides,
  hold,
  inert,
  links,
  memory,
  must,
  named,
  node,
  nothingSent,
  open,
  openP,
  pathOf,
  press,
  refuse,
  rest,
  row,
  rowTitles,
  section,
  sent,
  shows,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import {
  LABEL,
  type SB,
  T,
  back,
  besideSave,
  body,
  born,
  discard,
  draftOf,
  drafts,
  elsewhere,
  entry,
  errorAt,
  fill,
  first,
  form,
  fromMenu,
  gone,
  hasField,
  noForm,
  on,
  only,
  openB,
  pick,
  pickTitle,
  pickTitles,
  picks,
  problems,
  refs,
  save,
  stale,
  summary,
  title,
  toAdd,
  toDeleted,
  toMemory,
  toRestore,
  type,
  under,
  unseenBy,
} from "./m5b-fixtures";

useM5Env();

const OLD = "3f5g7h9j";
const OLD_TITLE = "An old rule";
const A1_WAS = commit("a1");
const RESTORE = T("ND-53", 8);
const parent = (id: string): MemoryRef => ({
  scope: P1,
  id,
  title: titleOf(id),
});
const TWO = [parent(H1), parent(A1)];
const draft = (patch: Partial<MemoryDraft> = {}): MemoryDraft => {
  const was = node(A1, { body: "Use npm.\n" });
  return {
    title: was.title,
    kind: was.kind,
    summary: was.summary,
    openWhen: was.openWhen,
    links: open(UH),
    codeRefs: was.codeRefs,
    pinned: was.pinned,
    body: was.body,
    ...patch,
  };
};
const openOlder = async (root: Element): Promise<void> => {
  await tap(must(must(root.querySelector("ul")).querySelectorAll("button")[1]));
  await tap(btn(RESTORE));
};
async function toOlder(id = A1): Promise<void> {
  await toMemory(id);
  await openOlder(section(T("ND-1", 7)));
}
async function toDeletedOlder(): Promise<void> {
  await toDeleted();
  await tap(must(entry(OLD_TITLE).querySelector("button[aria-expanded]")));
  await openOlder(entry(OLD_TITLE));
}
const previews = (s: SB) => sent(s, "memory.restorePreview");

describe("T-M5-148 Restore an older version", () => {
  it("opens the form with that version", async () => {
    const s = await openB({ changes: { restore: { draft: draft() } } });
    await toOlder();
    expect(previews(s)).toEqual([{ scope: P1, id: A1, commit: A1_WAS }]);
    expect(text(h1())).toBe(c("FM-1", { title: titleOf(A1) }, 2));
    const [before = "", after = ""] = c("DR-11", { time: "|" }).split("|");
    const words = text(form());
    shows(form(), before.trim(), after.trim(), T("DR-11b"));
    const time = words.slice(
      words.indexOf(before.trim()) + before.trim().length,
      words.indexOf(after.trim()),
    );
    expect(time.trim()).toBe(dated("2026-11-30T22:15"));
    hides(form(), T("DR-12"));
    for (const label of [LABEL.under, LABEL.where, LABEL.kind]) {
      expect(hasField(label), label).toBe(false);
    }
    expect(form().querySelectorAll('input[type="radio"]')).toHaveLength(0);
    shows(
      must(form().querySelector(".memory-placed")),
      T("TR-1", 2),
      T("ND-60", 1),
    );
    expect(title().value).toBe(titleOf(A1));
    expect(body().value).toBe("Use npm.\n");
    nothingSent(s);
  });

  it("sends the draft as given", async () => {
    const s = await openB({ changes: { restore: { draft: draft() } } });
    await toOlder();
    expect(text(save())).toBe("Restore");
    expect(on(save())).toBe(true);
    await tap(save());
    expect(only(s, "memory.restore")).toEqual({
      base: C1,
      scope: P1,
      id: A1,
      from: A1_WAS,
      draft: draft(),
    });
  });

  it("sends a changed title, and opens the page as stored", async () => {
    const s = await openB({ changes: { restore: { draft: draft() } } });
    await toOlder();
    await type(title(), "Use npm");
    s.fr.on("memory.restore", (p) => {
      const r = s.answer("memory.restore", p);
      s.w.nodes.set(A1, {
        ...must(s.w.nodes.get(A1)),
        title: "Use npm, as stored",
      });
      return r;
    });
    const reads = sent(s, "memory.node").length;
    await tap(save());
    expect(draftOf(only(s, "memory.restore"))).toEqual(
      draft({ title: "Use npm" }),
    );
    expect(noForm()).toBe(true);
    expect(text(h1())).toBe("Use npm, as stored");
    expect(sent(s, "memory.node").length).toBeGreaterThan(reads);
    shows(memory(), "Use npm.");
  });

  it("sends nothing on Discard changes", async () => {
    const s = await openB();
    await toOlder();
    await tap(discard());
    expect(noForm()).toBe(true);
    shows(memory(), "This is how the memory was on");
    nothingSent(s);
  });
});

describe("T-M5-149 Restore a deleted memory", () => {
  it("offers its parents first, with the first chosen", async () => {
    const s = await openB({
      changes: { restore: { parents: TWO, draft: draft() } },
    });
    await toRestore();
    expect(previews(s)).toEqual([{ scope: P1, id: OLD }]);
    hides(form(), T("DR-11b"));
    expect(hasField(LABEL.where)).toBe(false);
    expect(hasField(LABEL.kind)).toBe(false);
    expect(text(under())).toBe(titleOf(H1));
    await tap(under());
    expect(pickTitles()).toEqual([
      titleOf(H1),
      titleOf(A1),
      T("ND-7"),
      ...[A2, A3].map(titleOf).toSorted(),
    ]);
    expect(pickTitles()).not.toContain(titleOf(U1));
    await tap(must(picks().find((p) => pickTitle(p) === titleOf(H1))));
    await tap(save());
    expect(only(s, "memory.restore")).toEqual({
      base: C1,
      scope: P1,
      id: OLD,
      from: A1_WAS,
      draft: draft(),
      parent: H1,
    });
  });

  it("waits for a place when it has none", async () => {
    const s = await openB();
    await toRestore();
    await inert(s, save(), T("LN-6"));
    await pick(under(), T("ND-7"));
    expect(on(save())).toBe(true);
    await tap(save());
    expect(only(s, "memory.restore").parent).toBe("root");
  });

  it("asks for the version it came from", async () => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toDeletedOlder();
    expect(previews(s)).toEqual([{ scope: P1, id: OLD, commit: A1_WAS }]);
    expect(text(under())).toBe(titleOf(H1));
    hides(form(), T("DR-11b"));
  });

  it("opens the memory, and the entry is gone", async () => {
    const s = await openB({
      changes: {
        restore: { parents: TWO, draft: draft({ title: OLD_TITLE }) },
      },
    });
    await toRestore();
    await tap(save());
    expect(text(h1())).toBe(OLD_TITLE);
    expect(sent(s, "memory.node").at(-1)).toEqual({ scope: P1, id: OLD });
    await toDeleted();
    expect(
      Array.from(memory().querySelectorAll(".memory-deleted .memory-name")).map(
        text,
      ),
    ).toEqual(["Another one"]);
  });

  it("says Saved when the user has left", async () => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toRestore();
    const write = hold(s, "memory.restore");
    await tap(save());
    await openP();
    forget();
    await write.release();
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    expect(POLITE().filter((t) => t === T("FM-13"))).toHaveLength(1);
  });
});

describe("T-M5-150 A restore meets a moved base", () => {
  it("takes the new links and keeps the typed title", async () => {
    const s = await openB({
      changes: { restore: { draft: draft({ links: open(UH, A2) }) } },
    });
    await toOlder();
    await type(title(), "Typed");
    stale(s, "memory.restore", C2);
    unseenBy(s);
    s.b.restore = {
      draft: draft({ title: "Other", links: open(UH) }),
      droppedLinks: [{ to: A2, rel: "open", title: titleOf(A2) }],
    };
    await tap(save());
    expect(previews(s)).toHaveLength(2);
    expect(title().value).toBe("Typed");
    expect(besideSave()).toContain(T("FM-14", 0));
    shows(form(), T("DR-12"), titleOf(A2));
    expect(sent(s, "memory.restore")).toHaveLength(1);
    await tap(save());
    const p = only(s, "memory.restore", 2);
    expect(p.base).toBe(C2);
    expect(draftOf(p)).toEqual(draft({ title: "Typed" }));
  });

  it("says when the chosen place has gone", async () => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toRestore();
    await pick(under(), titleOf(A2));
    await elsewhere(s, (w) => {
      gone(w, A2);
    });
    shows(form(), T("FM-17"));
    expect(text(under())).toBe(T("ND-7"));
    await tap(save());
    expect(only(s, "memory.restore")).toMatchObject({
      base: C2,
      parent: "root",
    });
  });
});

describe("T-M5-151 Links that can't come back", () => {
  it("lists them, and sends neither", async () => {
    const s = await openB({
      changes: {
        restore: {
          draft: draft(),
          droppedLinks: [
            { to: "q1w2e3r4", rel: "open", title: HS },
            { to: "z9y8x7w6", rel: "conflicts" },
          ],
        },
      },
    });
    await toOlder();
    const list = must(form().querySelector(".memory-restore"));
    shows(list, T("DR-12"), esc(HS).trim(), T("DR-13"));
    expect(text(list.querySelector(".stand-in"))).toBe(T("DR-13"));
    expect(list.querySelectorAll("button, a, b, img")).toHaveLength(0);
    await tap(save());
    expect(draftOf(only(s, "memory.restore")).links).toEqual(open(UH));
  });
});

describe("T-M5-152 Fixing a restore before it is saved", () => {
  const refusing = (s: SB, code: string, patch: object): void => {
    s.fr.on("memory.restore", () => {
      throw refuse("checkFailed", {
        problems: [
          PROB(code, {
            path: pathOf(P1, `nodes/${A1}.md`),
            scope: P1,
            id: A1,
            title: titleOf(A1),
            ...patch,
          }),
        ],
        more: 0,
      });
    });
  };
  const through = (s: SB): void => {
    s.fr.on("memory.restore", (p) => s.answer("memory.restore", p));
  };

  it("takes a new title", async () => {
    const s = await openB();
    await toOlder();
    refusing(s, "duplicateTitle", {
      field: "title",
      title: titleOf(A3),
      ids: [A1, A3],
    });
    await tap(save());
    expect(errorAt(LABEL.title)).toBe(c("PB-5", { title: titleOf(A3) }));
    await type(title(), "Another title");
    through(s);
    await tap(save());
    expect(draftOf(only(s, "memory.restore", 2)).title).toBe("Another title");
    expect(noForm()).toBe(true);
  });

  it("takes a dead reference out", async () => {
    const s = await openB();
    await toOlder();
    expect(refs()).toHaveLength(2);
    refusing(s, "codeRefNotFound", { index: 0, result: "commitMissing" });
    await tap(save());
    shows(form(), T("PB-20"));
    await tap(btn(T("PB-29"), form()));
    expect(refs()).toHaveLength(1);
    through(s);
    await tap(save());
    expect(draftOf(only(s, "memory.restore", 2)).codeRefs).toHaveLength(1);
    expect(noForm()).toBe(true);
  });

  it("shows one that can't be fixed at the top", async () => {
    const s = await openB();
    await toOlder();
    await type(summary(), "Typed.");
    refusing(s, "userScopeNeedsUser", {});
    await tap(save());
    shows(problems(), T("PB-61"), c("PB-41", { where: "This memory" }));
    expect(summary().value).toBe("Typed.");
  });
});

describe("T-M5-164 A restore whose memory changed sides", () => {
  const restored = (s: SB): void => {
    born(s.w, P1, OLD, H1, draft({ title: OLD_TITLE }));
    s.w.deleted = s.w.deleted.filter((d) => d.id !== OLD);
    s.b.restore = { draft: draft({ title: OLD_TITLE, links: open(A3) }) };
  };

  it.each(["status", "staleBase"])("it exists now: %s", async (way) => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toRestore();
    expect(text(under())).toBe(titleOf(H1));
    await type(title(), "Typed");
    const go = (): void => {
      restored(s);
    };
    if (way === "status") {
      await elsewhere(s, go);
      expect(sent(s, "memory.restore")).toEqual([]);
    } else {
      stale(s, "memory.restore", C2);
      unseenBy(s, go);
      await tap(save());
      expect(sent(s, "memory.restore")).toHaveLength(1);
    }
    expect(hasField(LABEL.under)).toBe(false);
    shows(form(), T("DR-15"));
    hides(form(), T("FM-16"), T("DR-16"));
    expect(title().value).toBe("Typed");
    await tap(save());
    const p = must(sent(s, "memory.restore").at(-1));
    expect(p.base).toBe(C2);
    expect(p).not.toHaveProperty("parent");
    expect(draftOf(p).title).toBe("Typed");
    expect(draftOf(p).links).toEqual(open(A3));
  });

  it("keeps the warning beside Restore until it is pressed", async () => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toRestore();
    expect(besideSave()).toBe("");
    await elsewhere(s, () => {
      restored(s);
    });
    expect(besideSave()).toContain(T("DR-15"));
    expect(on(save())).toBe(true);
    await type(title(), "Typed");
    expect(besideSave()).toContain(T("DR-15"));
    s.fr.on("memory.restore", () => {
      throw refuse("busy");
    });
    await tap(save());
    expect(besideSave()).toContain(T("PB-81"));
    expect(besideSave()).not.toContain(T("DR-15"));
    expect(sent(s, "memory.restore")).toHaveLength(1);
  });

  it("drops the warning beside Restore when the user leaves the form", async () => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toRestore();
    await type(title(), "Typed");
    await elsewhere(s, () => {
      restored(s);
    });
    expect(besideSave()).toContain(T("DR-15"));
    await back();
    await openP();
    await tap(must(drafts()[0]));
    expect(title().value).toBe("Typed");
    expect(on(save())).toBe(true);
    expect(besideSave()).not.toContain(T("DR-15"));
  });

  it.each(["status", "staleBase"])("it is deleted now: %s", async (way) => {
    const s = await openB();
    await toOlder();
    await type(title(), "Typed");
    shows(form(), T("DR-11b"));
    const go = (): void => {
      gone(s.w, A1);
      s.b.restore = { parents: [parent(H1)] };
    };
    if (way === "status") {
      await elsewhere(s, go);
    } else {
      stale(s, "memory.restore", C2);
      unseenBy(s, go);
      await tap(save());
    }
    const before = sent(s, "memory.restore").length;
    shows(form(), T("DR-16"));
    hides(form(), T("DR-11b"), T("DR-15"), T("FM-16"));
    expect(text(under())).toBe(T("LN-6"));
    expect(on(save())).toBe(false);
    expect(describedBy(save())).toContain(first("DR-16"));
    await tap(save());
    expect(sent(s, "memory.restore")).toHaveLength(before);
    await pick(under(), titleOf(H1));
    await tap(save());
    const p = must(sent(s, "memory.restore").at(-1));
    expect(p).toMatchObject({ base: C2, parent: H1 });
    expect(draftOf(p).title).toBe("Typed");
  });

  it.each(["preview", "staleBase"])(
    "a press during the read, and the %s first",
    async (order) => {
      const s = await openB();
      await toOlder();
      const read = hold(s, "memory.restorePreview");
      await elsewhere(s, (w) => {
        gone(w, A1);
        s.b.restore = { parents: [parent(H1)] };
      });
      hides(form(), T("DR-16"));
      const write = hold(s, "memory.restore");
      await tap(save());
      expect(only(s, "memory.restore").base).toBe(C1);
      const split: boolean[] = [];
      const seen = new MutationObserver(() => {
        const f = document.querySelector(".memory-form");
        if (f !== null) {
          split.push(text(f).includes(T("DR-16")) !== hasField(LABEL.under, f));
        }
      });
      seen.observe(document.body, { childList: true, subtree: true });
      const stale1 = refuse("staleBase", { commit: C2 });
      if (order === "preview") {
        await read.release();
        await write.fail(stale1);
      } else {
        await write.fail(stale1);
        await read.release();
      }
      await rest();
      seen.disconnect();
      expect(split.length).toBeGreaterThan(0);
      expect(split).not.toContain(true);
      shows(form(), T("DR-16"));
      expect(text(under())).toBe(T("LN-6"));
      expect(sent(s, "memory.restore")).toHaveLength(1);
      s.fr.on("memory.restore", (p) => s.answer("memory.restore", p));
      await pick(under(), titleOf(H1));
      await tap(save());
      expect(only(s, "memory.restore", 2)).toMatchObject({
        base: C2,
        parent: H1,
      });
    },
  );

  it("ends with the newest of two changes", async () => {
    const s = await openB({ changes: { restore: { parents: TWO } } });
    await toRestore();
    await elsewhere(s, () => {
      restored(s);
    });
    shows(form(), T("DR-15"));
    await elsewhere(s, (w) => {
      gone(w, OLD);
      s.b.restore = { parents: TWO };
    });
    shows(form(), T("DR-16"));
    hides(form(), T("DR-15"));
    expect(text(under())).toBe(T("LN-6"));
    expect(on(save())).toBe(false);
    await pick(under(), titleOf(A1));
    await tap(save());
    expect(only(s, "memory.restore")).toMatchObject({ base: C3, parent: A1 });
  });
});

describe("T-M5-193 Back after a save that opened a page", () => {
  const LIST = c("PG-4", { name: "alpha" });

  describe.each(["Back", "Escape"])("by %s", (way) => {
    const goBack = async (): Promise<void> => {
      await (way === "Back" ? back() : press("Escape"));
    };

    it("after an Add, the list", async () => {
      await openB();
      await toAdd();
      await fill();
      await tap(save());
      expect(text(h1())).toBe("New rule");
      await goBack();
      expect(text(h1())).toBe(LIST);
      expect(rowTitles()).toContain("New rule");
    });

    it("after an Add under H1, H1's page", async () => {
      const s = await openB();
      await toMemory(H1);
      await fromMenu(T("ND-53", 5));
      await fill();
      await tap(save());
      expect(only(s, "memory.create").parent).toBe(H1);
      await goBack();
      expect(text(h1())).toBe(titleOf(H1));
      expect(links(0).map(text).join()).toContain("New rule");
      await goBack();
      expect(text(h1())).toBe(LIST);
    });

    it("after an Add from the unsaved drafts, the list", async () => {
      await openB();
      await toAdd();
      await fill();
      await openP();
      await tap(must(drafts()[0]));
      await tap(save());
      expect(text(h1())).toBe("New rule");
      await goBack();
      expect(text(h1())).toBe(LIST);
    });

    it.each([
      ["entry", () => toRestore()],
      ["version", toDeletedOlder],
    ])("after a restore from the %s, the deleted list", async (_, opens) => {
      await openB({
        changes: {
          restore: { parents: TWO, draft: draft({ title: OLD_TITLE }) },
        },
      });
      await opens();
      await tap(save());
      expect(text(h1())).toBe(OLD_TITLE);
      await goBack();
      expect(text(h1())).toBe(T("DL-1"));
      expect(document.activeElement).toBe(h1());
      expect(named(memory(), OLD_TITLE)).toHaveLength(0);
      await goBack();
      expect(text(h1())).toBe(LIST);
    });

    it("after a restore of A1, what A1 was opened from", async () => {
      await openB({ changes: { restore: { draft: draft() } } });
      await toOlder();
      await tap(save());
      expect(text(h1())).toBe(titleOf(A1));
      await goBack();
      expect(text(h1())).toBe(LIST);
      expect(document.activeElement).toBe(row(titleOf(A1)));
    });

    it("the same for one opened through a link", async () => {
      const s = await openB({ changes: { restore: { draft: draft() } } });
      const g = must(s.w.graphs.get("p1"));
      s.setGraph({
        ...g,
        items: g.items.map((i) =>
          i.id === H1 ? { ...i, links: open(A1, A2) } : i,
        ),
      });
      await toMemory(H1);
      await tap(must(must(links(0)[0]).querySelector("button")));
      expect(text(h1())).toBe(titleOf(A1));
      await openOlder(section(T("ND-1", 7)));
      await tap(save());
      expect(text(h1())).toBe(titleOf(A1));
      await goBack();
      expect(text(h1())).toBe(titleOf(H1));
    });
  });
});
