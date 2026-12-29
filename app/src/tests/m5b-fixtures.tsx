// The daemon's side of changing memory, and the forms, dialogs and pickers of M5b (m5-memory-view-tests.md "Harness additions").
import { act, fireEvent } from "@testing-library/react";
import { expect } from "vitest";
import type { MemoryDeletePreviewResult } from "../generated/MemoryDeletePreviewResult";
import type { MemoryDraft } from "../generated/MemoryDraft";
import type { MemoryGraphResult } from "../generated/MemoryGraphResult";
import type { MemoryHeadResult } from "../generated/MemoryHeadResult";
import type { MemoryItem } from "../generated/MemoryItem";
import type { MemoryLink } from "../generated/MemoryLink";
import type { MemoryNode } from "../generated/MemoryNode";
import type { MemoryRelink } from "../generated/MemoryRelink";
import type { MemoryRestorePreviewResult } from "../generated/MemoryRestorePreviewResult";
import type { MemoryScope } from "../generated/MemoryScope";
import type { AllowedMethod } from "../relay/types";
import { type CopyId, c } from "./m5-copy";
import {
  type Answer,
  type Opts5,
  type S5,
  type World,
  C1,
  OK,
  btn,
  commit,
  describedBy,
  dlg,
  item,
  keyOf,
  linksTo,
  memory,
  must,
  nodeOf,
  off,
  open5,
  openMemory,
  openP,
  openUser,
  refuse,
  sent,
  stat,
  tap,
  text,
  user,
} from "./m5-fixtures";

export const HEAD = commit("7a");
export const NEW = "n3w5m7k9";

export interface Changes {
  preview: Partial<MemoryDeletePreviewResult>;
  restore: Partial<MemoryRestorePreviewResult>;
  head: MemoryHeadResult;
}

export type SB = S5 & { b: Changes };

const at = (w: World): string => w.status.commit ?? C1;

const graphWith = (w: World, id: string): MemoryGraphResult | undefined =>
  [...w.graphs.values()].find((g) => g.items.some((i) => i.id === id));

const put = (w: World, g: MemoryGraphResult): void => {
  w.graphs.set(keyOf(g.scope), g);
};

// One memory's stored values, in its list and wherever it is linked.
export function store(w: World, id: string, patch: Partial<MemoryDraft>): void {
  const own = Object.fromEntries(
    Object.entries(patch).filter(
      ([k]) => !["summary", "openWhen", "body", "codeRefs"].includes(k),
    ),
  );
  const now = nodeOf(w, id);
  w.nodes.set(id, { ...(w.nodes.get(id) ?? now), ...patch });
  const set = (i: MemoryItem): MemoryItem =>
    i.id === id ? { ...i, ...own } : i;
  for (const g of w.graphs.values()) {
    put(w, { ...g, items: g.items.map(set), linked: g.linked.map(set) });
  }
}

function setLinks(
  w: World,
  scope: MemoryScope,
  id: string,
  links: MemoryLink[],
): void {
  const g = must(w.graphs.get(keyOf(scope)));
  if (id === "root") {
    put(w, { ...g, root: links });
  } else {
    store(w, id, { links });
  }
}

const listOf = (w: World, scope: MemoryScope, id: string): MemoryLink[] => {
  const g = must(w.graphs.get(keyOf(scope)));
  return id === "root" ? g.root : must(g.items.find((i) => i.id === id)).links;
};

export function born(
  w: World,
  scope: MemoryScope,
  id: string,
  parent: string,
  draft: MemoryDraft,
): void {
  const g = must(w.graphs.get(keyOf(scope)));
  const { title, kind, links, pinned } = draft;
  put(w, {
    ...g,
    items: [...g.items, item(id, title, { scope, kind, links, pinned })],
  });
  store(w, id, draft);
  setLinks(w, scope, parent, [
    ...listOf(w, scope, parent),
    { to: id, rel: "open" },
  ]);
}

export function gone(w: World, id: string): void {
  const without = (links: MemoryLink[]) => links.filter((l) => l.to !== id);
  const title = nodeOf(w, id).title;
  for (const g of w.graphs.values()) {
    const keep = (items: MemoryItem[]) =>
      items
        .filter((i) => i.id !== id)
        .map((i) => ({ ...i, links: without(i.links) }));
    put(w, {
      ...g,
      root: without(g.root),
      items: keep(g.items),
      linked: keep(g.linked),
    });
  }
  w.nodes.delete(id);
  w.deleted = [
    { id, title, deleted: "2026-12-05T10:00:00Z" },
    ...w.deleted.filter((d) => d.id !== id),
  ];
}

// The commit after this one: c2, c3, ...
export function next(w: World): string {
  const n = parseInt(at(w).slice(1, 2), 16);
  const to = commit(`c${(n + 1).toString(16)}`);
  w.status = OK(to);
  return to;
}

function answers(w: World, b: Changes): Partial<Record<AllowedMethod, Answer>> {
  const id = (p: Record<string, unknown>) => p.id as string;
  const scope = (p: Record<string, unknown>) => p.scope as MemoryScope;
  const draft = (p: Record<string, unknown>) => p.draft as MemoryDraft;
  return {
    "memory.head": () => b.head,
    "memory.create": (p) => {
      born(w, scope(p), NEW, p.parent as string, draft(p));
      return { commit: next(w), id: NEW };
    },
    "memory.edit": (p) => {
      store(w, id(p), draft(p));
      return { commit: next(w) };
    },
    "memory.pin": (p) => {
      store(w, id(p), { pinned: p.pinned as boolean });
      return { commit: next(w) };
    },
    "memory.relink": (p) => {
      for (const r of p.changes as MemoryRelink[]) {
        setLinks(w, r.scope, r.id, r.links);
      }
      return { commit: next(w) };
    },
    "memory.group": (p) => {
      const from = p.from as string;
      const entries = p.entries as string[];
      const links = listOf(w, scope(p), from);
      born(w, scope(p), NEW, from, {
        title: p.title as string,
        summary: p.summary as string,
        openWhen: p.openWhen as string,
        kind: "index",
        links: links.filter((l) => entries.includes(l.to)),
        codeRefs: [],
        pinned: false,
        body: "",
      });
      setLinks(w, scope(p), from, [
        ...links.filter((l) => !entries.includes(l.to)),
        { to: NEW, rel: "open" },
      ]);
      return { commit: next(w), id: NEW };
    },
    "memory.deletePreview": (p) => ({
      commit: at(w),
      linkedFrom: linksTo(w, id(p)),
      linkedFromMore: 0,
      orphans: [],
      orphansMore: 0,
      ...b.preview,
    }),
    "memory.delete": (p) => {
      const with1 = p.orphans as { kind: string } | undefined;
      const ids = [
        id(p),
        ...(with1?.kind === "delete"
          ? (b.preview.orphans ?? []).map((o) => o.id)
          : []),
      ];
      for (const x of ids) {
        gone(w, x);
      }
      return { commit: next(w), ids };
    },
    "memory.restorePreview": (p) => {
      const { title, kind, summary, openWhen, links, codeRefs, pinned, body } =
        w.version;
      const deleted = graphWith(w, id(p)) === undefined;
      return {
        commit: at(w),
        from: (p.commit as string | undefined) ?? commit("a1"),
        draft: {
          title,
          kind,
          summary,
          openWhen,
          links,
          codeRefs,
          pinned,
          body,
        },
        droppedLinks: [],
        deleted,
        parents: [],
        ...b.restore,
      };
    },
    "memory.restore": (p) => {
      if (graphWith(w, id(p)) === undefined) {
        born(w, scope(p), id(p), p.parent as string, draft(p));
        w.deleted = w.deleted.filter((d) => d.id !== id(p));
      } else {
        store(w, id(p), draft(p));
      }
      return { commit: next(w), id: id(p) };
    },
  };
}

// What the window brought into view, in order; jsdom has no scrolling of its own.
export const into: Element[] = [];

export async function openB(
  o: Opts5 & {
    changes?: Partial<Changes>;
    also?: (w: World, fr: S5["fr"]) => Partial<Record<AllowedMethod, Answer>>;
  } = {},
): Promise<SB> {
  const { changes, also, ...others } = o;
  const b: Changes = {
    preview: {},
    restore: {},
    head: { branch: "main", commit: HEAD },
    ...changes,
  };
  into.length = 0;
  Element.prototype.scrollIntoView = function (this: Element) {
    into.push(this);
  };
  const s = await open5({
    ...others,
    more: (w, fr) => ({ ...answers(w, b), ...also?.(w, fr) }),
  });
  return Object.assign(s, { b });
}

// W2X: another window changes memory, and the daemon says so.
export async function elsewhere(
  s: S5,
  does: (w: World) => void = () => undefined,
): Promise<void> {
  does(s.w);
  next(s.w);
  await stat(s, s.w.status);
}
// The same, before any word of it came.
export function unseenBy(
  s: S5,
  does: (w: World) => void = () => undefined,
): string {
  does(s.w);
  return next(s.w);
}

export const change = (s: S5, id: string, patch: Partial<MemoryNode>): void => {
  s.w.nodes.set(id, { ...nodeOf(s.w, id), ...s.w.nodes.get(id), ...patch });
};
export function deleteElsewhere(s: S5, id: string): void {
  gone(s.w, id);
  s.fr.on("memory.node", (p) => {
    if (p.id === id) {
      throw refuse("deletedMemory");
    }
    return s.answer("memory.node", p);
  });
}
// The next press of a write finds another commit; the one after it goes through.
export function stale(s: S5, method: AllowedMethod, to: string): void {
  let refused = false;
  s.fr.on(method, (p) => {
    if (!refused) {
      refused = true;
      throw refuse("staleBase", { commit: to });
    }
    return s.answer(method, p);
  });
}

export const form = (): HTMLElement =>
  must(memory().querySelector<HTMLElement>(".memory-form"));
export const noForm = (): boolean =>
  document.querySelector(".memory-form") === null;
export const T = (id: CopyId, at1 = 0): string => c(id, {}, at1);
export const first = (id: CopyId, at1 = 0): string =>
  `${must(T(id, at1).split(". ")[0]).replace(/\.$/, "")}.`;
export const PIN_AGAIN = T("FM-14", 1).replace(" (for Pin)", "");
export const savedNow = (value: string): string => c("FM-19", { value });
export const KEEP = T("FM-15", 1);
export const RELOAD = T("FM-15", 2);
export const LABEL = {
  title: T("FM-2", 0),
  summary: T("FM-2", 1),
  openWhen: T("FM-2", 2),
  body: T("FM-2", 3),
  refs: T("FM-2", 4),
  pinned: T("FM-2", 5),
  where: T("FM-2", 6),
  under: T("FM-2", 7),
  kind: T("FM-2", 8),
};

// One field: its label, box, help, count and error.
export function field(label: string, root: Element = form()): HTMLElement {
  const own = Array.from(
    root.querySelectorAll<HTMLElement>("label, legend, .field-label"),
  ).find((l) => text(l) === label);
  if (own === undefined) {
    throw new Error(`no field ${label}`);
  }
  return must(own.closest<HTMLElement>(".field"));
}
export const hasField = (label: string, root: Element = form()): boolean =>
  Array.from(root.querySelectorAll("label, legend, .field-label")).some(
    (l) => text(l) === label,
  );
export const box = (label: string, root?: Element): HTMLTextAreaElement =>
  must(field(label, root).querySelector("textarea"));
export const title = (): HTMLTextAreaElement => box(LABEL.title);
export const summary = (): HTMLTextAreaElement => box(LABEL.summary);
export const hint = (): HTMLTextAreaElement => box(LABEL.openWhen);
export const body = (): HTMLTextAreaElement => box(LABEL.body);
export const pinned = (): HTMLInputElement =>
  must(
    Array.from(form().querySelectorAll("label"))
      .find((l) => text(l) === LABEL.pinned)
      ?.querySelector<HTMLInputElement>('input[type="checkbox"]'),
  );

export async function type(
  el: HTMLTextAreaElement,
  value: string,
): Promise<void> {
  await user(() => {
    act(() => {
      fireEvent.change(el, { target: { value } });
    });
  });
}

export async function fill(
  t = "New rule",
  s = "What it says.",
  h = "Before a change.",
): Promise<void> {
  await type(title(), t);
  await type(summary(), s);
  await type(hint(), h);
}

export function option(set: string, name: string): HTMLInputElement {
  const label = Array.from(
    field(set).querySelectorAll<HTMLElement>(".choice-options label"),
  ).find((l) => text(l).startsWith(name));
  return must(label?.querySelector<HTMLInputElement>("input"));
}
export const where = (at1: 0 | 1): Promise<void> =>
  tap(option(LABEL.where, T("FM-5", at1)));
export const kindName = (at1: number): string => T("TR-1", at1);
export const kind = (at1: number): Promise<void> =>
  tap(option(LABEL.kind, kindName(at1)));

export const under = (): HTMLButtonElement =>
  must(field(LABEL.under).querySelector("button"));

export const picker = (): HTMLElement => {
  const d = must(dlg());
  expect(text(d.querySelector("h1, h2"))).toBe(T("LN-6"));
  return d;
};
export const picks = (): HTMLButtonElement[] =>
  Array.from(picker().querySelectorAll<HTMLButtonElement>("li button"));
export const pickTitle = (p: Element): string =>
  text(p.querySelector(".memory-name, .stand-in"));
export const pickTitles = (): string[] => picks().map(pickTitle);
export async function pick(
  opener: HTMLButtonElement,
  name: string,
): Promise<void> {
  await tap(opener);
  await tap(must(picks().find((p) => pickTitle(p) === name)));
}

export const refs = (): HTMLElement[] =>
  Array.from(form().querySelectorAll<HTMLElement>(".memory-ref-form"));
export const refAt = (n: number): HTMLElement => must(refs()[n]);
export const addRef = (): Promise<void> => tap(btn(T("FM-8", 0), form()));
export const FILE = T("ND-9", 0);
export const NAME = T("ND-9", 1);
export const BRANCH = T("ND-9", 2);
export const COMMIT = T("ND-9", 3);

export const formBar = (): HTMLElement =>
  must(memory().querySelector<HTMLElement>(".save-bar"));
export const save = (): HTMLButtonElement =>
  must(formBar().querySelector<HTMLButtonElement>("button"));
export const discard = (): HTMLButtonElement => btn(T("FM-11", 1), formBar());
export const on = (el: HTMLButtonElement): boolean => !off(el);
// What stands beside Save: the words its description names.
export const besideSave = (): string => describedBy(save());

export const notice = (): HTMLElement | null =>
  form().querySelector<HTMLElement>("[data-notice]");
export const problems = (): HTMLElement | null =>
  form().querySelector<HTMLElement>(".memory-refused");
const maybeText = (el: Element | null): string => (el === null ? "" : text(el));
export const errorAt = (label: string, root?: Element): string =>
  maybeText(field(label, root).querySelector(".field-error"));
export const savedAt = (label: string): string =>
  maybeText(field(label).querySelector(".field-saved"));

// FM-22 for the boxes `blank` names by their place on the form, 0 to 2.
export function needs(blank: number[], button = T("FM-11")): string {
  const at1 = ["0", "1", "2", "01", "02", "12", "012"].indexOf(blank.join(""));
  return T("FM-22", at1).replace(/^Save/, button);
}
export const needsLine = (): HTMLElement | null =>
  Array.from(formBar().querySelectorAll<HTMLElement>("p")).find((p) =>
    /^(Save|Restore) needs /.test(text(p)),
  ) ?? null;

// FM-13b's lines on the page, in order.
export const failed = (): string[] =>
  Array.from(document.querySelectorAll(".memory-failed")).map(text);
export const failedLink = (n = 0): HTMLButtonElement =>
  must(
    document.querySelectorAll<HTMLButtonElement>(".memory-failed button")[n],
  );
export const notSaved = (heading: string): string => c("FM-13b", { heading });

export const back = (): Promise<void> => tap(btn(T("PG-7")));

// The ways into each form.
export async function toMemory(id: string): Promise<void> {
  await openP();
  await openMemory(id);
}
export async function toEdit(id: string): Promise<void> {
  await toMemory(id);
  await tap(btn(T("ND-53", 0)));
}
export async function toLinks(id: string): Promise<void> {
  await toMemory(id);
  await tap(btn(T("ND-53", 4)));
}
export async function toMove(id: string): Promise<void> {
  await toMemory(id);
  await tap(btn(T("ND-53", 3)));
}
export async function toAdd(): Promise<void> {
  await openP();
  await tap(btn(T("TR-14", 0)));
}
export async function toUserAdd(): Promise<void> {
  await openUser();
  await tap(btn(T("TR-14", 0)));
}
export async function toArrange(): Promise<void> {
  await openP();
  await tap(btn(T("TR-14", 1)));
}
export async function toGroup(): Promise<void> {
  await openP();
  await tap(btn(T("TR-14", 2)));
}
export const menuButton = (): HTMLButtonElement =>
  must(memory().querySelector<HTMLButtonElement>('[aria-haspopup="menu"]'));
export const menuItems = (): HTMLButtonElement[] =>
  Array.from(memory().querySelectorAll<HTMLButtonElement>('[role="menuitem"]'));
export async function fromMenu(name: string): Promise<void> {
  await tap(menuButton());
  await tap(must(menuItems().find((i) => text(i) === name)));
}
export async function toDelete(id: string): Promise<void> {
  await toMemory(id);
  await fromMenu(T("ND-53", 7));
}
export async function toDeleted(): Promise<void> {
  await openP();
  await tap(btn(T("TR-14", 3)));
}
export const entry = (name: string): HTMLElement =>
  must(
    Array.from(
      memory().querySelectorAll<HTMLElement>(".memory-deleted > li"),
    ).find((li) => text(li.querySelector(".memory-name")) === name),
  );
export async function toRestore(name = "An old rule"): Promise<void> {
  await toDeleted();
  await tap(must(entry(name).querySelector("button[aria-expanded]")));
  await tap(btn(T("DL-5", 1), entry(name)));
}

// TR-16's list: each entry as it reads.
export const drafts = (): HTMLButtonElement[] =>
  Array.from(
    document.querySelectorAll<HTMLButtonElement>(".memory-drafts li button"),
  );
export const draftNames = (): string[] =>
  Array.from(document.querySelectorAll(".memory-drafts li")).map(text);

export function only(
  s: S5,
  method: AllowedMethod,
  n = 1,
): Record<string, unknown> {
  expect(sent(s, method)).toHaveLength(n);
  return must(sent(s, method).at(-1));
}
export const draftOf = (p: Record<string, unknown>): MemoryDraft =>
  p.draft as MemoryDraft;
