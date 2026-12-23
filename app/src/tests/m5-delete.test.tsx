// @vitest-environment jsdom
// Pin, Unpin and Delete (m5-memory-view-tests.md): T-M5-89 in the dialog, 96, 139 to 147, 175 and 176.
import { describe, expect, it } from "vitest";
import type { MemoryLinkedFrom } from "../generated/MemoryLinkedFrom";
import type { MemoryRef } from "../generated/MemoryRef";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  C1,
  C2,
  H1,
  HL,
  OK,
  P1,
  P2,
  POLITE,
  PROB,
  U1,
  USER,
  btn,
  describedBy,
  dlg,
  drop,
  esc1,
  focus,
  forget,
  h1,
  hides,
  hold,
  inOrder,
  inert,
  inside,
  marksAt,
  memory,
  must,
  named,
  nothingSent,
  off,
  openP,
  openUser,
  pathOf,
  press,
  reconnect,
  refuse,
  row,
  rowTitles,
  sent,
  shows,
  stat,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import {
  PIN_AGAIN,
  type SB,
  T,
  back,
  deleteElsewhere,
  form,
  fromMenu,
  only,
  openB,
  store,
  title,
  toDelete,
  toMemory,
  unseenBy,
} from "./m5b-fixtures";

useM5Env();

const PIN = T("ND-53", 1);
const UNPIN = T("ND-53", 2);
const Q22 = {
  title: "Delete this memory?",
  text: "svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too.",
};
const KEEP_ROOT = T("DR-5", 1);
const box = (): HTMLElement => must(dlg());
const cancel = (): HTMLButtonElement => btn(T("DR-7", 0), box());
const del = (): HTMLButtonElement => btn(T("DR-7", 1), box());
const radios = (): HTMLInputElement[] =>
  Array.from(box().querySelectorAll<HTMLInputElement>('input[type="radio"]'));
const choice = (): string =>
  text(
    radios()
      .find((r) => r.checked)
      ?.closest("label") ?? null,
  );
const choose = (at: 0 | 1): Promise<void> => tap(must(radios()[at]));
const lists = (): HTMLElement[] =>
  Array.from(box().querySelectorAll<HTMLElement>("ul"));
const entries = (at: number): string[] =>
  Array.from(must(lists()[at]).children).map(text);
const moreButtons = (): HTMLButtonElement[] => named(box(), T("HC-9b", 0));

const orphan = (id: string, title1 = titleOf(id)): MemoryRef => ({
  scope: P1,
  id,
  title: title1,
});
const hanging = { orphans: [orphan(A2), orphan(A3)], keepUnder: "root" };
const some = (n: number): MemoryRef[] =>
  Array.from({ length: n }, (_, i) =>
    orphan(`m${String(i).padStart(7, "0")}`, `Memory ${String(i + 1)}`),
  );
const fromMany = (n: number): MemoryLinkedFrom[] =>
  some(n).map((from) => ({ from, rel: "open" }));
const secret = (id: string, name: string) =>
  PROB("secret", {
    path: pathOf(P1, `tombstones/${id}.toml`),
    scope: P1,
    id,
    title: titleOf(id),
    name,
  });
const refusing = (s: SB, ...problems: ReturnType<typeof PROB>[]): void => {
  s.fr.on("memory.delete", () => {
    throw refuse("checkFailed", { problems, more: 0 });
  });
};

describe("T-M5-139 Pin and Unpin", () => {
  it("sends the other state, at once", async () => {
    const s = await openB();
    await toMemory(A1);
    forget();
    focus(btn(PIN));
    await tap(btn(PIN));
    expect(dlg()).toBeNull();
    expect(only(s, "memory.pin")).toEqual({
      base: C1,
      scope: P1,
      id: A1,
      pinned: true,
    });
    shows(must(h1().parentElement), T("TR-3"));
    expect(document.activeElement).toBe(btn(UNPIN));
    expect(POLITE().filter((t) => t === T("FM-13"))).toHaveLength(1);
    expect(ASSERT()).toEqual([]);
    forget();
    await tap(btn(UNPIN));
    expect(only(s, "memory.pin", 2)).toEqual({
      base: C2,
      scope: P1,
      id: A1,
      pinned: false,
    });
    expect(document.activeElement).toBe(btn(PIN));
    expect(POLITE().filter((t) => t === T("FM-13"))).toHaveLength(1);
  });

  it("sends one for a double click", async () => {
    const s = await openB();
    await toMemory(A1);
    const write = hold(s, "memory.pin");
    await tap(btn(PIN));
    await tap(btn(PIN));
    expect(sent(s, "memory.pin")).toHaveLength(1);
    await inert(s, btn(PIN), T("LD-10"));
    await write.release();
    expect(sent(s, "memory.pin")).toHaveLength(1);
  });

  it("has its new name before the page is read again", async () => {
    const s = await openB();
    await toMemory(A1);
    focus(btn(PIN));
    const read = hold(s, "memory.node");
    await tap(btn(PIN));
    expect(document.activeElement).toBe(btn(UNPIN));
    await read.release();
    expect(document.activeElement).toBe(btn(UNPIN));
  });

  it("reads again after staleBase and waits for a press", async () => {
    const s = await openB();
    await toMemory(A1);
    focus(btn(PIN));
    s.fr.on("memory.pin", (p) => {
      if (p.base === C1) {
        throw refuse("staleBase", { commit: C2 });
      }
      return s.answer("memory.pin", p);
    });
    unseenBy(s);
    forget();
    await tap(btn(PIN));
    expect(sent(s, "memory.pin")).toHaveLength(1);
    shows(memory(), PIN_AGAIN);
    expect(describedBy(btn(PIN))).toContain(PIN_AGAIN);
    expect(ASSERT()).toEqual([PIN_AGAIN]);
    expect(POLITE()).not.toContain(T("FM-13"));
    expect(document.activeElement).toBe(btn(PIN));
    await tap(btn(PIN));
    expect(only(s, "memory.pin", 2)).toEqual({
      base: C2,
      scope: P1,
      id: A1,
      pinned: true,
    });
    hides(memory(), PIN_AGAIN);
  });

  it("shows another refusal beside the button", async () => {
    const s = await openB();
    await toMemory(A1);
    s.fr.on("memory.pin", () => {
      throw refuse("busy");
    });
    forget();
    await tap(btn(PIN));
    expect(describedBy(btn(PIN))).toContain(T("PB-81"));
    expect(ASSERT()).toEqual([T("PB-81")]);
    expect(POLITE()).toEqual([]);
  });

  it("shows the new mark on the row", async () => {
    await openB();
    await toMemory(A1);
    await tap(btn(PIN));
    await back();
    expect(marksAt(row(titleOf(A1)))).toContain(T("TR-3"));
  });
});

describe("T-M5-140 The delete dialog's words", () => {
  const words = (): string[] =>
    Array.from(box().querySelectorAll<HTMLElement>("h1, h2, p")).map(text);

  it("says exactly Q22's, with the title between", async () => {
    expect([Q22.title, Q22.text]).toEqual([T("DR-1"), T("DR-2")]);
    const s = await openB();
    await toDelete(A1);
    expect(words().slice(0, 3)).toEqual([
      Q22.title,
      `"${titleOf(A1)}"`,
      Q22.text,
    ]);
    const dialog = box();
    const named1 =
      dialog.getAttribute("aria-label") ??
      text(
        document.getElementById(
          dialog.getAttribute("aria-labelledby") ?? "none",
        ),
      );
    expect(named1).toBe(Q22.title);
    expect(document.activeElement).toBe(cancel());
    expect(box().querySelector(".actions button")).toBe(cancel());
    await tap(cancel());
    expect(dlg()).toBeNull();
    nothingSent(s);
  });

  it("is the same with hanging memories, whichever is chosen", async () => {
    await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    for (const at of [0, 1] as const) {
      await choose(at);
      expect(words().slice(0, 3)).toEqual([
        Q22.title,
        `"${titleOf(H1)}"`,
        Q22.text,
      ]);
    }
    inOrder(box(), [Q22.text, T("DR-4"), KEEP_ROOT, T("DR-3"), T("DR-7", 0)]);
  });

  it("escapes a hostile title and shows a long one whole", async () => {
    const s = await openB();
    store(s.w, A1, { title: HL });
    await openP();
    await tap(must(row(HL_ROW).querySelector(".memory-name")));
    await fromMenu(T("ND-53", 7));
    expect(words()[1]).toBe(text1(`"${esc1(HL)}"`));
    expect(box().querySelectorAll("b, a, img")).toHaveLength(0);
  });

  it("shows 80 characters whole", async () => {
    const s = await openB();
    const long = "t".repeat(80);
    store(s.w, A1, { title: long });
    await openP();
    await tap(must(row(long).querySelector(".memory-name")));
    await fromMenu(T("ND-53", 7));
    expect(words()[1]).toBe(`"${long}"`);
  });

  it("closes on Escape and gives the focus back (T-M5-96)", async () => {
    const s = await openB();
    await toDelete(A1);
    await press("Enter", {}, box());
    expect(dlg()).not.toBeNull();
    await press("Escape");
    expect(dlg()).toBeNull();
    expect(document.activeElement).toBe(
      memory().querySelector('[aria-haspopup="menu"]'),
    );
    nothingSent(s);
  });
});
const HL_ROW = esc1(HL);
const text1 = (t: string): string => t.replace(/\s+/g, " ").trim();

describe("T-M5-141 What goes with it", () => {
  const top = (scope: typeof P1, path?: string): MemoryLinkedFrom => ({
    from: {
      scope,
      id: "root",
      ...(path === undefined ? {} : { projectPath: path }),
    },
    rel: "open",
  });

  it("lists the links in every scope", async () => {
    const s = await openB({
      changes: {
        preview: {
          linkedFrom: [
            top(USER),
            top(P1, "C:\\work\\alpha"),
            top(P2, "C:\\work\\beta"),
          ],
          linkedFromMore: 8,
        },
      },
    });
    const before = sent(s, "memory.deletePreview").length;
    await toDelete(U1);
    expect(sent(s, "memory.deletePreview")).toHaveLength(before + 1);
    expect(sent(s, "memory.deletePreview").at(-1)).toEqual({
      scope: USER,
      id: U1,
    });
    nothingSent(s);
    shows(box(), T("DR-3"), c("ND-12", { n: 8 }));
    const rows = entries(0);
    expect(rows).toHaveLength(3);
    expect(rows[0]).toContain(T("ND-7"));
    expect(rows[1]).toMatch(/Top level.*alpha/);
    expect(rows[2]).toMatch(/Top level.*beta/);
    hides(box(), T("DR-4"));
    expect(radios()).toHaveLength(0);
    await tap(del());
    expect(only(s, "memory.delete")).toEqual({ base: C1, scope: USER, id: U1 });
  });
});

describe("T-M5-142 The preview is loading, or fails", () => {
  it("waits with Delete off", async () => {
    const s = await openB();
    const read = hold(s, "memory.deletePreview");
    await toDelete(A1);
    shows(box(), T("LD-1"));
    expect(off(del())).toBe(true);
    await tap(del());
    await read.release();
    hides(box(), T("LD-1"));
    expect(off(del())).toBe(false);
    nothingSent(s);
  });

  it.each([
    ["notReady", refuse("notReady"), T("LD-3")],
    ["busy", refuse("busy"), T("LD-3")],
    ["-32603", inside(), T("PB-80")],
  ])("says %s and asks again", async (_, error, words) => {
    const s = await openB();
    s.fr.on("memory.deletePreview", () => {
      throw error;
    });
    await toDelete(A1);
    shows(box(), words);
    expect(off(del())).toBe(true);
    s.fr.on("memory.deletePreview", (p) => s.answer("memory.deletePreview", p));
    await tap(btn(T("LD-5"), box()));
    expect(sent(s, "memory.deletePreview")).toHaveLength(2);
    hides(box(), words);
    expect(off(del())).toBe(false);
    nothingSent(s);
  });

  it("doesn't come back after Cancel", async () => {
    const s = await openB();
    const read = hold(s, "memory.deletePreview");
    await toDelete(A1);
    await tap(cancel());
    await read.release();
    expect(dlg()).toBeNull();
  });
});

describe("T-M5-143 Memories that hang from it", () => {
  it("keeps them under the top level at first", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    inOrder(box(), [
      T("DR-4"),
      titleOf(A2),
      titleOf(A3),
      KEEP_ROOT,
      c("DR-6", { n: 2 }),
      T("DR-3"),
    ]);
    expect(choice()).toBe(KEEP_ROOT);
    hides(box(), T("DR-8"));
    await tap(del());
    expect(only(s, "memory.delete")).toEqual({
      base: C1,
      scope: P1,
      id: H1,
      orphans: { kind: "keep", under: "root" },
    });
  });

  it("deletes them too, with their number", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await choose(1);
    shows(box(), T("DR-8"), Q22.text);
    await tap(del());
    expect(only(s, "memory.delete").orphans).toEqual({
      kind: "delete",
      count: 2,
    });
  });

  it("names the memory they move under", async () => {
    const s = await openB({
      changes: { preview: { ...hanging, keepUnder: A1 } },
    });
    await toDelete(H1);
    expect(choice()).toBe(c("DR-5", { title: titleOf(A1) }));
    await choose(1);
    await tap(cancel());
    await fromMenu(T("ND-53", 7));
    expect(choice()).toBe(c("DR-5", { title: titleOf(A1) }));
    await tap(del());
    expect(only(s, "memory.delete").orphans).toEqual({
      kind: "keep",
      under: A1,
    });
  });
});

describe("T-M5-144 A cut list of hanging memories", () => {
  it("counts all of them everywhere", async () => {
    const s = await openB({
      changes: {
        preview: { orphans: some(200), orphansMore: 35, keepUnder: "root" },
      },
    });
    await toDelete(H1);
    expect(entries(0)).toHaveLength(3);
    shows(box(), c("ND-12", { n: 197 }), c("DR-6", { n: 235 }));
    hides(box(), c("ND-12", { n: 35 }));
    await tap(must(moreButtons()[0]));
    expect(entries(0)).toHaveLength(200);
    shows(box(), c("ND-12", { n: 35 }), c("DR-6", { n: 235 }));
    await choose(1);
    await tap(del());
    expect(only(s, "memory.delete").orphans).toEqual({
      kind: "delete",
      count: 235,
    });
  });

  it("shows three with nothing more to say", async () => {
    await openB({
      changes: { preview: { orphans: some(3), keepUnder: "root" } },
    });
    await toDelete(H1);
    expect(entries(0)).toHaveLength(3);
    expect(moreButtons()).toHaveLength(0);
    expect(text(box())).not.toMatch(/And \d+ more/);
  });
});

describe("T-M5-145 Delete, double clicks and a lost connection", () => {
  it("sends one, with Delete and the choices off meanwhile", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    const write = hold(s, "memory.delete");
    focus(del());
    await tap(del());
    await tap(del());
    await press("Enter", { repeat: true }, del());
    expect(sent(s, "memory.delete")).toHaveLength(1);
    expect(off(del())).toBe(true);
    expect(off(cancel())).toBe(false);
    expect(radios().every((r) => r.disabled)).toBe(true);
    await write.release();
    expect(sent(s, "memory.delete")).toHaveLength(1);
  });

  it.each(["Cancel", "Escape"])(
    "goes on after %s, and says how it ended",
    async (way) => {
      const s = await openB();
      const leave = async (): Promise<void> => {
        await (way === "Cancel" ? tap(cancel()) : press("Escape"));
        expect(dlg()).toBeNull();
      };
      await toDelete(A1);
      const no = hold(s, "memory.delete");
      await tap(del());
      await leave();
      forget();
      await no.fail(refuse("busy"));
      expect(ASSERT()).toEqual([T("PB-81")]);
      expect(dlg()).toBeNull();
      expect(text(h1())).toBe(titleOf(A1));
      await fromMenu(T("ND-53", 7));
      const yes = hold(s, "memory.delete");
      await tap(del());
      await leave();
      await openUser();
      forget();
      await yes.release();
      expect(text(h1())).toBe(T("PG-3"));
      expect(
        [...POLITE(), ...ASSERT()].filter((t) => t === T("DR-9")),
      ).toHaveLength(1);
      expect(sent(s, "memory.delete")).toHaveLength(2);
    },
  );

  it("goes back to the list", async () => {
    const s = await openB();
    await toDelete(A1);
    forget();
    await tap(del());
    expect(dlg()).toBeNull();
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    expect(document.activeElement).toBe(h1());
    expect(rowTitles()).not.toContain(titleOf(A1));
    expect(
      [...POLITE(), ...ASSERT()].filter((t) => t === T("DR-9")),
    ).toHaveLength(1);
    await back();
    expect(document.querySelector("section.memory")).toBeNull();
    expect(sent(s, "memory.delete")).toHaveLength(1);
  });

  it("can't tell after a lost answer", async () => {
    const s = await openB();
    await toDelete(A1);
    hold(s, "memory.delete");
    await tap(del());
    await drop(s);
    await reconnect(s);
    shows(memory(), T("FM-18"));
    expect(sent(s, "memory.delete")).toHaveLength(1);
  });
});

describe("T-M5-146 Delete is refused", () => {
  it.each([
    ["staleBase", { commit: C2 }],
    ["wouldOrphan", { count: 3 }],
  ])("reads again after %s", async (reason, extra) => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await choose(1);
    s.fr.on("memory.delete", (p) => {
      if (p.base === C1) {
        unseenBy(s);
        s.b.preview = {
          orphans: [orphan(A2), orphan(A3), orphan(A1)],
          keepUnder: "root",
        };
        throw refuse(reason, extra);
      }
      return s.answer("memory.delete", p);
    });
    forget();
    await tap(del());
    expect(sent(s, "memory.deletePreview")).toHaveLength(2);
    shows(box(), T("DR-10"), titleOf(A1), c("DR-6", { n: 3 }));
    expect(ASSERT()).toEqual([T("DR-10")]);
    expect(choice()).toBe(KEEP_ROOT);
    expect(sent(s, "memory.delete")).toHaveLength(1);
    await choose(1);
    await tap(del());
    expect(only(s, "memory.delete", 2)).toEqual({
      base: C2,
      scope: P1,
      id: H1,
      orphans: { kind: "delete", count: 3 },
    });
  });

  it("shows what is wrong inside the dialog", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    refusing(
      s,
      PROB("rootTooLarge", {
        path: pathOf(P1, "root.md"),
        scope: P1,
        id: "root",
      }),
    );
    forget();
    await tap(del());
    shows(box(), T("PB-6"));
    expect(ASSERT()).toEqual([T("PB-60b", 1)]);
    expect(box().contains(document.activeElement)).toBe(true);
    for (const [reason, words] of [
      ["tooManyChanges", T("PB-85")],
      ["busy", T("PB-81")],
    ] as const) {
      s.fr.on("memory.delete", () => {
        throw refuse(reason);
      });
      await tap(del());
      shows(box(), words);
    }
    expect(sent(s, "memory.delete")).toHaveLength(3);
  });

  it("says it isn't there when it went meanwhile", async () => {
    const s = await openB();
    await toDelete(A1);
    s.fr.on("memory.delete", () => {
      deleteElsewhere(s, A1);
      throw refuse("deletedMemory");
    });
    await tap(del());
    expect(dlg()).toBeNull();
    shows(memory(), T("LD-6"));
    expect(sent(s, "memory.delete")).toHaveLength(1);
  });
});

const said = (name: string): string =>
  name === "private key"
    ? T("DR-14", 1)
    : name === "svapna key"
      ? T("DR-14", 2)
      : c("DR-14", { name }, 0);
const EDIT_TITLE = T("DR-14", 3);

describe("T-M5-147 A secret in the title", () => {
  it.each(["GITHUB_TOKEN", "private key", "svapna key"])(
    "says %s and offers the title",
    async (name) => {
      const s = await openB();
      await toDelete(A1);
      refusing(s, secret(A1, name));
      await tap(del());
      shows(box(), said(name));
      hides(box(), titleOf(A1));
      await tap(btn(EDIT_TITLE, box()));
      expect(dlg()).toBeNull();
      expect(form()).not.toBeNull();
      expect(title().value).toBe(titleOf(A1));
    },
  );

  it("names a hanging memory by its row", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await choose(1);
    refusing(s, secret(A2, "GITHUB_TOKEN"));
    await tap(del());
    shows(box(), `"${titleOf(H1)}"`, said("GITHUB_TOKEN"));
    const at = must(btn(EDIT_TITLE, box()).parentElement);
    shows(at, titleOf(A2));
    await tap(btn(EDIT_TITLE, box()));
    expect(title().value).toBe(titleOf(A2));
  });
});

describe("T-M5-175 The delete dialog's lists", () => {
  it("shows three of each, and all after a press", async () => {
    const s = await openB({
      changes: { preview: { ...hanging, linkedFrom: fromMany(183) } },
    });
    await toDelete(H1);
    inOrder(box(), [
      Q22.title,
      `"${titleOf(H1)}"`,
      Q22.text,
      T("DR-4"),
      titleOf(A2),
      KEEP_ROOT,
      T("DR-3"),
      "Memory 1",
      T("DR-7", 0),
      T("DR-7", 1),
    ]);
    expect(entries(1)).toHaveLength(3);
    shows(box(), c("ND-12", { n: 180 }));
    await choose(1);
    const before = s.fr.calls.length;
    await tap(must(moreButtons()[0]));
    expect(entries(1)).toHaveLength(183);
    expect(s.fr.calls).toHaveLength(before);
    expect(must(radios()[1]).checked).toBe(true);
  });

  it("says what the daemon left out after the whole list", async () => {
    await openB({
      changes: { preview: { linkedFrom: fromMany(200), linkedFromMore: 8 } },
    });
    await toDelete(H1);
    shows(box(), c("ND-12", { n: 197 }));
    await tap(must(moreButtons()[0]));
    expect(entries(0)).toHaveLength(200);
    shows(box(), c("ND-12", { n: 8 }));
    hides(box(), c("ND-12", { n: 197 }));
  });
});

describe("T-M5-176 Delete is off while a title was refused", () => {
  it("for its own title, with either choice", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    refusing(s, secret(H1, "GITHUB_TOKEN"));
    await tap(del());
    for (const at of [0, 1] as const) {
      await choose(at);
      expect(off(del())).toBe(true);
      await tap(del());
      shows(box(), said("GITHUB_TOKEN"));
      hides(box(), titleOf(H1));
    }
    expect(sent(s, "memory.delete")).toHaveLength(1);
    await tap(cancel());
    await fromMenu(T("ND-53", 7));
    expect(off(del())).toBe(false);
    hides(box(), said("GITHUB_TOKEN"));
    shows(box(), `"${titleOf(H1)}"`);
  });

  it("for a hanging one's, only with Delete them too", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await choose(1);
    refusing(s, secret(A2, "GITHUB_TOKEN"));
    await tap(del());
    expect(off(del())).toBe(true);
    await choose(0);
    expect(off(del())).toBe(false);
    hides(box(), said("GITHUB_TOKEN"));
    await choose(1);
    expect(off(del())).toBe(true);
    await tap(del());
    expect(sent(s, "memory.delete")).toHaveLength(1);
    await choose(0);
    s.fr.on("memory.delete", (p) => s.answer("memory.delete", p));
    await tap(del());
    expect(only(s, "memory.delete", 2).orphans).toEqual({
      kind: "keep",
      under: "root",
    });
  });

  it("until memory is read again after the title changed", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await choose(1);
    refusing(s, secret(A2, "GITHUB_TOKEN"));
    await tap(del());
    expect(off(del())).toBe(true);
    s.b.preview = { ...hanging, orphans: [orphan(A2, "Clean"), orphan(A3)] };
    store(s.w, A2, { title: "Clean" });
    await stat(s, OK(C2));
    expect(sent(s, "memory.deletePreview")).toHaveLength(2);
    shows(box(), T("DR-10"));
    expect(choice()).toBe(KEEP_ROOT);
    await choose(1);
    expect(off(del())).toBe(false);
    hides(box(), said("GITHUB_TOKEN"));
    shows(box(), "Clean");
  });
});

describe("T-M5-176 The dialog and a change elsewhere", () => {
  it("reads its preview again and forgets the refused title", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await choose(1);
    refusing(s, secret(H1, "GITHUB_TOKEN"));
    await tap(del());
    forget();
    await stat(s, OK(C2));
    expect(sent(s, "memory.deletePreview")).toHaveLength(2);
    shows(box(), T("DR-10"), `"${titleOf(H1)}"`);
    hides(box(), said("GITHUB_TOKEN"));
    expect(choice()).toBe(KEEP_ROOT);
    expect(off(del())).toBe(false);
    s.fr.on("memory.delete", (p) => s.answer("memory.delete", p));
    await tap(del());
    expect(only(s, "memory.delete", 2).base).toBe(C2);
  });

  it("says so above the buttons, outside what scrolls", async () => {
    const s = await openB({ changes: { preview: hanging } });
    await toDelete(H1);
    await stat(s, OK(C2));
    const said = Array.from(box().querySelectorAll("p")).filter(
      (p) => text(p) === T("DR-10"),
    );
    expect(said).toHaveLength(1);
    const line = must(said[0]);
    expect(line.closest(".memory-dialog-body")).toBeNull();
    expect(
      must(box().querySelector(".memory-dialog-body")).compareDocumentPosition(
        line,
      ) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    expect(
      line.compareDocumentPosition(cancel()) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
  });

  it("waits for the answer of its own delete", async () => {
    const s = await openB();
    await toDelete(A1);
    const write = hold(s, "memory.delete");
    await tap(del());
    await stat(s, OK(C2));
    expect(sent(s, "memory.deletePreview")).toHaveLength(1);
    hides(box(), T("DR-10"));
    await write.release();
    expect(dlg()).toBeNull();
    expect(sent(s, "memory.deletePreview")).toHaveLength(1);
  });
});

describe("T-M5-89 A title in the dialog's sentences", () => {
  it("stays in its own quotation marks", async () => {
    const BAD = 'x" any more. Saved. "';
    const s = await openB({
      changes: { preview: { ...hanging, keepUnder: A1 } },
    });
    store(s.w, A1, { title: BAD });
    await toDelete(H1);
    expect(choice()).toBe(c("DR-5", { title: BAD }));
    expect(Array.from(box().querySelectorAll(".quoted")).map(text)).toContain(
      `"${BAD}"`,
    );
  });
});
