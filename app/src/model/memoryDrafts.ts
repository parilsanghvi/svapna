// A form's draft and its rules: what it holds, when it can be saved, what it sends, and what a changed memory does to it (M5 FM, PB1, LN).
import {
  MEMORY_MAX_CODE_REFS,
  MEMORY_MAX_CONFLICT_LINKS,
  MEMORY_MAX_OPEN_LINKS,
} from "../generated/MemoryConstants";
import type { MemoryCodeRef } from "../generated/MemoryCodeRef";
import type { MemoryDraft } from "../generated/MemoryDraft";
import type { MemoryDroppedLink } from "../generated/MemoryDroppedLink";
import type { MemoryGraphResult } from "../generated/MemoryGraphResult";
import type { MemoryKind } from "../generated/MemoryKind";
import type { MemoryLink } from "../generated/MemoryLink";
import type { MemoryProblem } from "../generated/MemoryProblem";
import type { MemoryRelink } from "../generated/MemoryRelink";
import type { MemoryScope } from "../generated/MemoryScope";
import type { AllowedMethod } from "../relay/types";
import {
  type FormKind,
  type FormPage,
  type PageData,
  formPage,
  sameScope,
} from "./memory";
import type { Words } from "./memoryCopy";
import { FORM_COPY, RESTORE_COPY, SAVE_REFUSED } from "./memoryFormCopy";

export const ROOT = "root";
export const REF_LIMIT = MEMORY_MAX_CODE_REFS;
export const GROUP_LIMIT = MEMORY_MAX_OPEN_LINKS;
// M4 OP4: how many memories one relink may change.
const RELINK_LIMIT = 50;
// M4 WT4.
const DRAFT_BYTES = 64 * 1024;

export interface RefValue {
  key: number;
  path: string;
  symbol: string;
  branch: string;
  commit: string;
  typed: boolean;
}

export interface Values {
  title: string;
  summary: string;
  openWhen: string;
  body: string;
  refs: readonly RefValue[];
  pinned: boolean;
  where: MemoryScope["kind"];
  under: string | null;
  kind: MemoryKind;
  open: readonly string[];
  conflicts: readonly string[];
  parents: readonly string[];
  chosen: readonly string[];
}

export type Field = keyof Values;
export type LinkPart = "open" | "conflicts";

export interface Known {
  title: string;
  user: boolean;
}

// What one read of memory says about the thing a form is for.
export interface Fresh {
  commit: string;
  title: string | null;
  values: Values;
  links: readonly MemoryLink[];
  names: ReadonlyMap<string, Known>;
  lists: ReadonlyMap<string, readonly MemoryLink[]>;
  restore: {
    from: string;
    at: string | null;
    deleted: boolean;
    parents: readonly string[];
    dropped: readonly MemoryDroppedLink[];
  } | null;
}

export type DraftNotice =
  "changed" | "deleted" | "lost" | "exists" | "nowDeleted";

export type ErrorPlace = "under" | "entries" | "body";

// FM6: `base` and `start` are the commit and values it began from; `pending` waits for Keep my text or Reload; a `late` one may still be saved by a press whose answer was lost; `failedAt` orders the saves that failed with their form closed (FM8).
export interface Draft {
  key: string;
  scope: MemoryScope;
  page: FormPage;
  base: string;
  start: Values;
  now: Values;
  kindPicked: boolean;
  fresh: Fresh;
  pending: Fresh | null;
  notice: DraftNotice | null;
  lost: boolean;
  unsure: boolean;
  notSaved: boolean;
  late: boolean;
  touched: boolean;
  failedAt: number | null;
  replaces: boolean;
  underGone: boolean;
  words: Words | null;
  errors: Partial<Record<ErrorPlace, Words>>;
  head: Words | null;
  problems: readonly MemoryProblem[];
  more: number;
  toProblem: number;
}

const TEXT: readonly Field[] = [
  "title",
  "summary",
  "openWhen",
  "body",
  "refs",
  "pinned",
];

const FIELDS: Record<FormKind, readonly Field[]> = {
  add: [...TEXT, "where", "under", "kind"],
  edit: TEXT,
  restore: [...TEXT, "under"],
  links: ["open", "conflicts"],
  move: ["parents"],
  group: ["title", "summary", "openWhen", "chosen"],
};

export function draftKey(scope: MemoryScope, page: FormPage): string {
  return [
    page.form,
    scope.kind === "user" ? "" : scope.projectId,
    page.form === "add" ? "" : (page.id ?? ROOT),
  ].join("/");
}

const kindFor = (where: MemoryScope["kind"]): MemoryKind =>
  where === "user" ? "userPreference" : "projectConvention";

const linksOf = (links: readonly MemoryLink[], rel: LinkPart): string[] =>
  links.filter((l) => l.rel === rel).map((l) => l.to);

function refValues(refs: readonly MemoryCodeRef[]): RefValue[] {
  return refs.map((r, key) => ({
    key,
    path: r.path,
    symbol: r.symbol ?? "",
    branch: r.branch ?? "",
    commit: r.commit,
    typed: false,
  }));
}

function blank(where: MemoryScope["kind"]): Values {
  return {
    title: "",
    summary: "",
    openWhen: "",
    body: "",
    refs: [],
    pinned: false,
    where,
    under: null,
    kind: kindFor(where),
    open: [],
    conflicts: [],
    parents: [],
    chosen: [],
  };
}

function namesOf(
  graphs: readonly (MemoryGraphResult | null)[],
): Map<string, Known> {
  return new Map(
    graphs
      .flatMap((g) => (g === null ? [] : [...g.items, ...g.linked]))
      .map((i) => [i.id, { title: i.title, user: i.scope.kind === "user" }]),
  );
}

// FM7, LN5: what a read says of the form's memory, or null when that memory is gone.
export function freshOf(
  scope: MemoryScope,
  page: FormPage,
  data: PageData,
): Fresh | null {
  const { graph, userGraph, node, preview, history } = data;
  const id = page.id ?? ROOT;
  const names = namesOf([userGraph, graph]);
  const lists = new Map<string, readonly MemoryLink[]>(
    graph === null
      ? []
      : [
          [ROOT, graph.root],
          ...graph.items.map((i): [string, MemoryLink[]] => [i.id, i.links]),
        ],
  );
  const known = {
    commit: data.commit ?? "",
    title: names.get(id)?.title ?? null,
    links: [],
    names,
    lists,
    restore: null,
  };
  const none = blank(scope.kind);
  switch (page.form) {
    case "add":
      return { ...known, values: { ...none, under: page.under ?? ROOT } };
    case "edit": {
      if (node === null) {
        return null;
      }
      const { title, summary, openWhen, body, pinned, kind } = node.node;
      return {
        ...known,
        title,
        links: node.node.links,
        values: {
          ...none,
          title,
          summary,
          openWhen,
          body,
          pinned,
          kind,
          refs: refValues(node.node.codeRefs),
        },
      };
    }
    case "restore": {
      if (preview === null) {
        return null;
      }
      const { draft, from, deleted } = preview;
      const parents = preview.parents.map((p) => p.id);
      return {
        ...known,
        title: draft.title,
        links: draft.links,
        values: {
          ...none,
          title: draft.title,
          summary: draft.summary,
          openWhen: draft.openWhen,
          body: draft.body,
          pinned: draft.pinned,
          kind: draft.kind,
          refs: refValues(draft.codeRefs),
          under: deleted ? (parents[0] ?? null) : null,
        },
        restore: {
          from,
          at:
            page.at ??
            history?.versions.find((v) => v.commit === from)?.at ??
            null,
          deleted,
          parents,
          dropped: preview.droppedLinks,
        },
      };
    }
    default: {
      const links = lists.get(id);
      if (links === undefined) {
        return null;
      }
      return {
        ...known,
        links,
        values: {
          ...none,
          open: linksOf(links, "open"),
          conflicts: linksOf(links, "conflicts"),
          parents: [...lists]
            .filter(([, l]) => linksOf(l, "open").includes(id))
            .map(([parent]) => parent),
        },
      };
    }
  }
}

export function newDraft(
  scope: MemoryScope,
  page: FormPage,
  fresh: Fresh,
): Draft {
  return {
    key: draftKey(scope, page),
    scope,
    page,
    base: fresh.commit,
    start: fresh.values,
    now: fresh.values,
    kindPicked: false,
    fresh,
    pending: null,
    notice: null,
    lost: false,
    unsure: false,
    notSaved: false,
    late: false,
    touched: false,
    failedAt: null,
    replaces: false,
    underGone: false,
    words: null,
    errors: {},
    head: null,
    problems: [],
    more: 0,
    toProblem: 0,
  };
}

const sameList = (a: readonly string[], b: readonly string[]): boolean =>
  a.length === b.length && a.every((x, i) => x === b[i]);

const sameSet = (a: readonly string[], b: readonly string[]): boolean =>
  a.length === b.length && a.every((x) => b.includes(x));

// FM9: line ends as LF, and line breaks at the end left out; for the text only, and nothing else is allowed for.
const plain = (text: string): string =>
  text.replace(/\r\n?/g, "\n").replace(/\n+$/, "");

function sameField(field: Field, a: Values, b: Values, loose = false): boolean {
  switch (field) {
    case "body":
      return loose ? plain(a.body) === plain(b.body) : a.body === b.body;
    case "refs":
      return sameList(
        a.refs.map((r) => JSON.stringify(sentRef(r))),
        b.refs.map((r) => JSON.stringify(sentRef(r))),
      );
    case "open":
    case "conflicts":
      return sameList(a[field], b[field]);
    case "parents":
    case "chosen":
      return sameSet(a[field], b[field]);
    default:
      return a[field] === b[field];
  }
}

export function isChanged(d: Draft): boolean {
  return FIELDS[d.page.form].some((f) => !sameField(f, d.start, d.now));
}

// FM6, FM9: a form that was only looked at leaves no draft behind; one whose save was lost does.
export function isKept(d: Draft, saving: string | null): boolean {
  return (
    isChanged(d) ||
    d.lost ||
    d.unsure ||
    d.failedAt !== null ||
    d.key === saving
  );
}

// FM7, FM9: the fields that show what is stored now.
export function storedFields(d: Draft): ReadonlySet<Field> {
  const { pending, notice } = d;
  return new Set(
    pending === null
      ? []
      : FIELDS[d.page.form].filter((f) =>
          notice === "lost"
            ? !sameField(f, d.now, pending.values, true)
            : !sameField(f, d.start, pending.values),
        ),
  );
}

export const whereScope = (d: Draft): MemoryScope =>
  d.now.where === "user" ? { kind: "user" } : d.scope;

// FM2, LN6: the memories of one scope that something can go under.
function isParent(d: Draft, id: string): boolean {
  return (
    id === ROOT ||
    d.fresh.names.get(id)?.user === (whereScope(d).kind === "user")
  );
}

// LN4: what the parent leads to now, in its order.
export function groupChoices(d: Draft): string[] {
  return linksOf(d.fresh.lists.get(d.page.id ?? ROOT) ?? [], "open");
}

// FM7: a parent that is gone gives way to the top level, and says so.
function withParent(d: Draft): Draft {
  const { under } = d.now;
  return under === null || isParent(d, under)
    ? d
    : { ...d, underGone: true, now: { ...d.now, under: ROOT } };
}

function withEntries(d: Draft): Draft {
  const there = groupChoices(d);
  const chosen = d.now.chosen.filter((id) => there.includes(id));
  return chosen.length === d.now.chosen.length
    ? d
    : {
        ...d,
        now: { ...d.now, chosen },
        errors: { ...d.errors, entries: [SAVE_REFUSED.entries] },
      };
}

function withSide(d: Draft, was: Fresh): Draft {
  const deleted = d.fresh.restore?.deleted === true;
  if (deleted === (was.restore?.deleted === true)) {
    return withParent(d);
  }
  return {
    ...d,
    notice: d.lost ? "lost" : deleted ? "nowDeleted" : "exists",
    replaces: !d.lost && !deleted,
    underGone: false,
    now: { ...d.now, under: null },
  };
}

// FM7, FM9, LN5, DR5: the draft against memory as it is now; "saved" when a lost answer turns out to have been a yes.
export function settle(
  d: Draft,
  fresh: Fresh | null,
  asked: boolean,
): Draft | "saved" {
  if (fresh === null) {
    return { ...d, notice: "deleted", pending: null, lost: false, words: null };
  }
  const { form } = d.page;
  const unsure = d.lost || d.unsure;
  const next: Draft = { ...d, fresh, unsure };
  const taken: Draft = {
    ...next,
    base: fresh.commit,
    pending: null,
    lost: false,
    words: asked ? [FORM_COPY.again] : d.words,
  };
  if (form === "add" || form === "group" || form === "restore") {
    const moved: Draft = {
      ...taken,
      lost: d.lost,
      notice: d.lost ? "lost" : d.notice === "deleted" ? null : d.notice,
    };
    const done =
      form === "add"
        ? withParent(moved)
        : form === "group"
          ? withEntries(moved)
          : withSide(moved, d.fresh);
    const told =
      done.underGone !== d.underGone ||
      done.errors !== d.errors ||
      done.notice !== d.notice;
    return { ...done, lost: false, words: told ? null : done.words };
  }
  const own = FIELDS[form];
  if (own.every((f) => sameField(f, d.start, fresh.values))) {
    const still = unsure && form !== "edit";
    const notSaved = !still && (d.lost || d.notSaved);
    return {
      ...taken,
      start: fresh.values,
      notice: still ? "lost" : null,
      unsure: still,
      notSaved,
      late: notSaved || d.late,
    };
  }
  if (
    (d.lost || d.late) &&
    own.every((f) => sameField(f, d.now, fresh.values, true))
  ) {
    return "saved";
  }
  return {
    ...next,
    pending: fresh,
    lost: false,
    words: null,
    notice: unsure ? "lost" : "changed",
  };
}

// FM7, FM9: the text stays, and only an edit's answer is settled by it.
export function keepText(d: Draft): Draft {
  const fresh = d.pending ?? d.fresh;
  const unsure = d.unsure && d.page.form !== "edit";
  return {
    ...d,
    pending: null,
    notice: unsure ? "lost" : null,
    lost: false,
    unsure,
    words: null,
    base: fresh.commit,
    start: fresh.values,
    fresh,
  };
}

export function reloadText(d: Draft): Draft {
  const fresh = d.pending ?? d.fresh;
  return { ...newDraft(d.scope, d.page, fresh), toProblem: d.toProblem };
}

function sentRef(r: RefValue): MemoryCodeRef {
  return {
    path: r.path,
    ...(r.symbol.trim() === "" ? {} : { symbol: r.symbol }),
    ...(r.branch.trim() === "" ? {} : { branch: r.branch }),
    commit: r.commit,
  };
}

const sentRefs = (d: Draft): MemoryCodeRef[] =>
  whereScope(d).kind === "user" ? [] : d.now.refs.map(sentRef);

function sentDraft(d: Draft): MemoryDraft {
  const { title, kind, summary, openWhen, pinned, body } = d.now;
  return {
    title,
    kind,
    summary,
    openWhen,
    links: d.page.form === "add" ? [] : [...d.fresh.links],
    codeRefs: sentRefs(d),
    pinned,
    body,
  };
}

// LN1, LN2: only the lists that change, each whole.
function relinks(d: Draft): MemoryRelink[] {
  const { scope, now, start } = d;
  const id = d.page.id ?? ROOT;
  if (d.page.form === "links") {
    return [
      {
        scope,
        id,
        links: [
          ...now.open.map((to): MemoryLink => ({ to, rel: "open" })),
          ...now.conflicts.map((to): MemoryLink => ({ to, rel: "conflicts" })),
        ],
      },
    ];
  }
  const list = (parent: string) => d.fresh.lists.get(parent) ?? [];
  return [
    ...start.parents
      .filter((p) => !now.parents.includes(p))
      .map((p) => ({
        scope,
        id: p,
        links: list(p).filter((l) => l.to !== id || l.rel !== "open"),
      })),
    ...now.parents
      .filter((p) => !start.parents.includes(p))
      .map((p) => ({
        scope,
        id: p,
        links: [...list(p), { to: id, rel: "open" as const }],
      })),
  ];
}

// "Methods each PR sends": what one press of Save sends, with the commit the form was drawn from.
export function saveRequest(d: Draft): {
  method: AllowedMethod;
  params: object;
} {
  const { base, scope, now } = d;
  const id = d.page.id ?? ROOT;
  switch (d.page.form) {
    case "add":
      return {
        method: "memory.create",
        params: {
          base,
          scope: whereScope(d),
          parent: now.under ?? ROOT,
          draft: sentDraft(d),
        },
      };
    case "edit":
      return {
        method: "memory.edit",
        params: { base, scope, id, draft: sentDraft(d) },
      };
    case "restore":
      return {
        method: "memory.restore",
        params: {
          base,
          scope,
          id,
          from: d.fresh.restore?.from ?? "",
          draft: sentDraft(d),
          ...(d.fresh.restore?.deleted === true ? { parent: now.under } : {}),
        },
      };
    case "group": {
      const { title, summary, openWhen, chosen } = now;
      return {
        method: "memory.group",
        params: {
          base,
          scope,
          from: id,
          title,
          summary,
          openWhen,
          entries: groupChoices(d).filter((e) => chosen.includes(e)),
        },
      };
    }
    default:
      return {
        method: "memory.relink",
        params: { base, changes: relinks(d) },
      };
  }
}

export const charCount = (text: string): number => Array.from(text).length;

export const byteCount = (text: string): number =>
  new TextEncoder().encode(text).length;

// FM5, FM-21: every string the form sends, as M4 WT4 counts them.
function tooLong(d: Draft): boolean {
  const { title, summary, openWhen, body, codeRefs, links } = sentDraft(d);
  return (
    [
      title,
      summary,
      openWhen,
      body,
      ...codeRefs.flatMap((r) => [
        r.path,
        r.symbol ?? "",
        r.branch ?? "",
        r.commit,
      ]),
      ...links.map((l) => l.to),
    ].reduce((n, text) => n + byteCount(text), 0) > DRAFT_BYTES
  );
}

export const NEEDED = ["title", "summary", "openWhen"] as const;

const blanks = (v: Values): (typeof NEEDED)[number][] =>
  NEEDED.filter((f) => v[f].trim() === "");

// FM5: the needed boxes FM-22 names beside Save.
export function missing(d: Draft): readonly (typeof NEEDED)[number][] {
  const { form } = d.page;
  return !d.touched ||
    form === "links" ||
    form === "move" ||
    d.notice === "deleted" ||
    tooLong(d)
    ? []
    : blanks(d.now);
}

// FM8: the drafts FM-13b names, the oldest failure first; never the open form's own.
export function failedDrafts(
  drafts: ReadonlyMap<string, Draft>,
  open: string | null,
): Draft[] {
  return [...drafts.values()]
    .filter((d) => d.failedAt !== null && d.key !== open)
    .sort((a, b) => (a.failedAt ?? 0) - (b.failedAt ?? 0));
}

export interface SaveState {
  on: boolean;
  words: Words | null;
  lost: string | null;
  replaces: string | null;
}

// FM9: a save that may have worked is said beside Save, whole while a second press could save it twice; so is one that didn't.
export function saveState(d: Draft, can: boolean): SaveState {
  const { on, words } = saveReason(d, can);
  const told = d.pending !== null || d.notice === "deleted";
  const unsure = on ? FORM_COPY.lost : FORM_COPY.lostShort;
  return {
    on,
    words,
    lost: told
      ? null
      : d.unsure
        ? unsure
        : d.notSaved
          ? FORM_COPY.notSaved
          : null,
    replaces: d.replaces ? RESTORE_COPY.exists : null,
  };
}

// FM5, FM7, LN7, DR5: whether Save is on, and the reason beside it when the form has one.
function saveReason(
  d: Draft,
  can: boolean,
): Omit<SaveState, "lost" | "replaces"> {
  const off = (words: string | null = null) => ({
    on: false,
    words: words === null ? null : [words],
  });
  const { form } = d.page;
  const lists = form === "links" || form === "move";
  if (d.notice === "deleted") {
    return off(FORM_COPY.deletedShort);
  }
  if (d.pending !== null) {
    return off(
      d.notice === "lost" ? FORM_COPY.lostShort : FORM_COPY.changedShort,
    );
  }
  if (!lists && tooLong(d)) {
    return off(FORM_COPY.tooLong);
  }
  if (form === "move" && relinks(d).length > RELINK_LIMIT) {
    return off(SAVE_REFUSED.tooMany);
  }
  if (d.fresh.restore?.deleted === true && d.now.under === null) {
    return off(d.notice === "nowDeleted" ? RESTORE_COPY.nowDeletedShort : null);
  }
  const { length } = d.now.chosen;
  return {
    on:
      can &&
      (lists || blanks(d.now).length === 0) &&
      (!(lists || form === "edit") || isChanged(d)) &&
      (form !== "group" || (length >= 1 && length <= GROUP_LIMIT)),
    words: d.words,
  };
}

export const linkLimit = (part: LinkPart): number =>
  part === "open" ? MEMORY_MAX_OPEN_LINKS : MEMORY_MAX_CONFLICT_LINKS;

// PB1: whether a problem is about the memory this form saves; a new one's id isn't known here.
export function isOwn(d: Draft, p: MemoryProblem): boolean {
  if (typeof p.id !== "string") {
    return true;
  }
  return d.page.form === "add" || d.page.form === "group"
    ? p.id !== ROOT && !d.fresh.names.has(p.id)
    : p.id === d.page.id && (p.scope == null || sameScope(p.scope, d.scope));
}

const AT_REF: readonly unknown[] = ["path", "symbol", "branch", "commit"];
const AT_FIELD: readonly unknown[] = ["title", "summary", "openWhen", "body"];

// PB1: the field or item a problem shows at, or "top" for the box at the top of the form.
export function placeOf(d: Draft, p: MemoryProblem): string {
  const { form } = d.page;
  const texts = form !== "links" && form !== "move";
  if (texts && p.code === "duplicateTitle") {
    return "title";
  }
  if (!isOwn(d, p)) {
    return "top";
  }
  const at = p.index ?? null;
  if (form === "links") {
    return at !== null && at < d.now.open.length + d.now.conflicts.length
      ? `link:${String(at)}`
      : "top";
  }
  if (!texts) {
    return "top";
  }
  if (at === null) {
    if (AT_FIELD.includes(p.field)) {
      return p.field ?? "top";
    }
    return p.code === "codeRefOnUserNode" || p.what === "codeRefs"
      ? "refs"
      : "top";
  }
  if (form === "group" || at >= d.now.refs.length) {
    return "top";
  }
  if (AT_REF.includes(p.field)) {
    return `ref:${String(at)}:${p.field ?? ""}`;
  }
  switch (p.code) {
    case "codeRefNotFound":
      return `ref:${String(at)}:${
        p.result === "commitMissing"
          ? "commit"
          : p.result === "symbolMissing" || p.result === "symbolOnFolder"
            ? "symbol"
            : "path"
      }`;
    case "duplicateRef":
      return `ref:${String(at)}:path`;
    default:
      return "top";
  }
}

export function problemsAt(d: Draft, place: string): MemoryProblem[] {
  return d.problems.filter((p) => placeOf(d, p) === place);
}

const PLACE: Partial<Record<Field, ErrorPlace>> = {
  under: "under",
  chosen: "entries",
  body: "body",
};

// What the user changed no longer answers for what was wrong with it.
export function edited(d: Draft, patch: Partial<Values>): Draft {
  const fields = Object.keys(patch) as Field[];
  const errors = { ...d.errors };
  for (const f of fields) {
    const place = PLACE[f];
    if (place !== undefined) {
      Reflect.deleteProperty(errors, place);
    }
  }
  return {
    ...d,
    now: { ...d.now, ...patch },
    errors,
    underGone: d.underGone && !fields.includes("under"),
    problems: d.problems.filter(
      (p) => !fields.some((f) => f === placeOf(d, p)),
    ),
  };
}

// FM2: changing Where starts Under again, and the kind follows until the user picks one.
export function pickWhere(d: Draft, where: Values["where"]): Draft {
  return edited(d, {
    where,
    under: ROOT,
    ...(d.kindPicked ? {} : { kind: kindFor(where) }),
  });
}

export function pickKind(d: Draft, kind: MemoryKind): Draft {
  return { ...edited(d, { kind }), kindPicked: true };
}

export function editRef(
  d: Draft,
  at: number,
  patch: Partial<Omit<RefValue, "key" | "typed">>,
): Draft {
  const starts = Object.keys(patch).map((f) => `ref:${String(at)}:${f}`);
  return {
    ...d,
    now: {
      ...d.now,
      refs: d.now.refs.map((r, i) => (i === at ? { ...r, ...patch } : r)),
    },
    problems: d.problems.filter((p) => !starts.includes(placeOf(d, p))),
  };
}

// PB3: the problems of the references after it move up with them.
export function removeRef(d: Draft, at: number): Draft {
  const isRef = (p: MemoryProblem) => placeOf(d, p).startsWith("ref:");
  return {
    ...d,
    now: { ...d.now, refs: d.now.refs.filter((_, i) => i !== at) },
    problems: d.problems.flatMap((p) =>
      !isRef(p) || (p.index ?? 0) < at
        ? [p]
        : p.index === at
          ? []
          : [{ ...p, index: (p.index ?? 0) - 1 }],
    ),
  };
}

export function addRef(
  d: Draft,
  at: { branch: string; commit: string; typed: boolean },
): Draft {
  if (d.now.refs.length >= REF_LIMIT) {
    return d;
  }
  const key = Math.max(-1, ...d.now.refs.map((r) => r.key)) + 1;
  return {
    ...d,
    now: {
      ...d.now,
      refs: [...d.now.refs, { key, path: "", symbol: "", ...at }],
    },
  };
}

function editLinks(d: Draft, patch: Partial<Values>): Draft {
  const changed = edited(d, patch);
  return {
    ...changed,
    problems: changed.problems.filter(
      (p) => !placeOf(d, p).startsWith("link:"),
    ),
  };
}

export function moveLink(
  d: Draft,
  part: LinkPart,
  at: number,
  by: -1 | 1,
): Draft {
  const list = [...d.now[part]];
  const [moved] = list.splice(at, 1);
  if (moved === undefined) {
    return d;
  }
  list.splice(at + by, 0, moved);
  return editLinks(d, { [part]: list });
}

export function dropLink(
  d: Draft,
  part: LinkPart | "parents",
  id: string,
): Draft {
  return editLinks(d, { [part]: d.now[part].filter((x) => x !== id) });
}

export function addLink(
  d: Draft,
  part: LinkPart | "parents",
  id: string,
): Draft {
  return d.now[part].includes(id)
    ? d
    : editLinks(d, { [part]: [...d.now[part], id] });
}

export function toggleEntry(d: Draft, id: string): Draft {
  const { chosen } = d.now;
  return edited(d, {
    chosen: chosen.includes(id)
      ? chosen.filter((x) => x !== id)
      : [...chosen, id],
  });
}

export interface Pick {
  id: string;
  title: string | null;
  user: boolean;
}

// LN6: what the picker offers, in title order, after the top level and a restore's own parents.
export function picksFor(
  d: Draft,
  place: "under" | "parents" | LinkPart,
): Pick[] {
  const { names, restore } = d.fresh;
  const { id } = d.page;
  const parent = place === "under" || place === "parents";
  const taken = new Set<string | null>([
    id,
    ...(place === "under" ? [] : d.now[place]),
  ]);
  const all = [...names]
    .filter(([x]) => !taken.has(x) && (!parent || isParent(d, x)))
    .sort(
      ([a, x], [b, y]) => x.title.localeCompare(y.title) || (a < b ? -1 : 1),
    )
    .map(([x, known]): Pick => ({ id: x, ...known }));
  const top: Pick[] =
    parent && !taken.has(ROOT) ? [{ id: ROOT, title: null, user: false }] : [];
  const list = [...top, ...all];
  const first = place === "under" ? (restore?.parents ?? []) : [];
  return [
    ...first.flatMap((x) => list.filter((p) => p.id === x)),
    ...list.filter((p) => !first.includes(p.id)),
  ];
}

export function filterPicks(picks: readonly Pick[], text: string): Pick[] {
  const wanted = text.toLowerCase();
  return picks.filter(
    (p) => wanted === "" || (p.title ?? "").toLowerCase().includes(wanted),
  );
}

// TR-15: whether a memory has a draft of its own to mark its row and its page with.
export function hasDraft(
  drafts: ReadonlyMap<string, Draft>,
  saving: string | null,
  scope: MemoryScope,
  id: string,
  forms: readonly FormKind[] = ["edit", "links", "move"],
): boolean {
  return forms.some((form) => {
    const d = drafts.get(draftKey(scope, formPage(form, id)));
    return d !== undefined && isKept(d, saving);
  });
}

// FM6: every draft of the scope, also one whose memory has a row.
export function scopeDrafts(
  drafts: ReadonlyMap<string, Draft>,
  saving: string | null,
  scope: MemoryScope,
): Draft[] {
  return [...drafts.values()].filter(
    (d) => sameScope(d.scope, scope) && isKept(d, saving),
  );
}

// FM4: where FM-9 stands: above the references, or, once one is typed or none can be read, at the first svapna filled in.
export function refHelpAt(d: Draft): "top" | number {
  const { refs } = d.now;
  const [head] = d.head ?? [];
  return head === FORM_COPY.noHead ||
    head === FORM_COPY.noCommits ||
    refs.some((r) => r.typed)
    ? refs.findIndex((r) => !r.typed)
    : "top";
}

// FM-15 to FM-18, DR-15, DR-16: the line at the top of the form.
export function noticeWords(d: Draft): string | null {
  switch (d.notice) {
    case "changed":
      return FORM_COPY.changed;
    case "deleted":
      return FORM_COPY.deleted;
    case "lost":
      return FORM_COPY.lost;
    case "exists":
      return RESTORE_COPY.exists;
    case "nowDeleted":
      return RESTORE_COPY.nowDeleted;
    case null:
      return null;
  }
}

// KB5: what a form says that is announced: its notice, else its first line about a refusal.
export function draftLine(d: Draft): Words | null {
  const notice = noticeWords(d);
  const refused = Object.values(d.errors)[0] ?? d.words;
  return (
    (d.notice === "lost" ? refused : null) ??
    (notice === null ? null : [notice]) ??
    (d.underGone ? [FORM_COPY.parentGone] : null) ??
    refused ??
    (d.notSaved ? [FORM_COPY.notSaved] : null)
  );
}
