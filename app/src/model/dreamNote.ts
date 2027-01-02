// The note of a night: its lines, their order, and where each one's button leads (V2.5 D10b NT).
import type { DreamCost } from "../generated/DreamCost";
import type { DreamNeed } from "../generated/DreamNeed";
import type { DreamNote } from "../generated/DreamNote";
import type { DreamNotesResult } from "../generated/DreamNotesResult";
import type { DreamSize } from "../generated/DreamSize";
import type { ProviderId } from "../generated/ProviderId";
import type { MemoryScope } from "../generated/MemoryScope";
import { DREAM_COPY, type DreamKey, counted, say } from "./dreamCopy";
import { type Copy, type DreamPage, scopeOf } from "./dreams";
import { type MemoryPage, formPage } from "./memory";
import type { Words } from "./memoryCopy";
import { PROVIDER_NAME, providerOf } from "./models";

const LINES = 6;
// NT1: this PC's clock may be a little behind the daemon's.
const EARLY_MS = 60_000;
const DAY_STARTS_AT = 5;

// A run after midnight belongs to the night before.
export function nightOf(at: string): Date {
  const night = new Date(at);
  night.setHours(night.getHours() - DAY_STARTS_AT);
  return night;
}

export function shortDay(date: Date): string {
  const isThisYear = date.getFullYear() === new Date().getFullYear();
  return date.toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    ...(isThisYear ? {} : { year: "numeric" }),
  });
}

export const nightCopy = (at: string): string => shortDay(nightOf(at));

// The month is said once, on the side where the reader's own way of writing a day has it.
function nightsWords(first: string, last: string): Words {
  const [from, to] = [nightOf(first), nightOf(last)];
  const [a, b] = [shortDay(from), shortDay(to)];
  if (
    from.getMonth() !== to.getMonth() ||
    from.getFullYear() !== to.getFullYear()
  ) {
    return say("NT.title.range", a, b);
  }
  return /^\d/.test(a)
    ? say("NT.title.range", String(from.getDate()), b)
    : say("NT.title.range", a, String(to.getDate()));
}

// A day of the wire, which is a local one already.
export function dayOf(day: string): Date | null {
  const date = new Date(`${day}T12:00:00`);
  return Number.isNaN(date.getTime()) ? null : date;
}

export function wireDay(day: string): string {
  const date = dayOf(day);
  return date === null ? day : shortDay(date);
}

export type Target =
  | { to: "dream"; page: DreamPage }
  | {
      to: "memory";
      scope: MemoryScope;
      page: MemoryPage;
      // The form's field the focus goes to.
      field: string | null;
    }
  | { to: "usage"; provider: ProviderId };

export interface DreamLine {
  key: string;
  words: Words;
  day: string | null;
  isNeed: boolean;
  action: { label: DreamKey; isQuiet: boolean; target: Target } | null;
}

export const learningPage = (
  id: string,
  run: string | null,
  more: Partial<Extract<DreamPage, { kind: "learning" }>> = {},
): Extract<DreamPage, { kind: "learning" }> => ({
  kind: "learning",
  id,
  run,
  title: null,
  copies: [],
  orMemory: null,
  ...more,
});

type Fill = Words[number];

const titled = (title: string | null | undefined, isGone = false): Fill =>
  title != null
    ? { title }
    : DREAM_COPY[isGone ? "NT2.deleted" : "NT2.untitled"];

const sameNeed = (a: DreamNeed, b: DreamNeed): boolean =>
  a.what === b.what && a.ids.join() === b.ids.join();

function memoryAt(
  scope: string | null | undefined,
  page: MemoryPage | null,
  field: string | null = null,
): Target {
  return scope == null || page === null
    ? { to: "dream", page: { kind: "dreams" } }
    : { to: "memory", scope: scopeOf(scope), page, field };
}

function copiesOf({ ids, scopes }: DreamNeed): Copy[] {
  return ids.flatMap((id, i) => {
    const scope = scopes[i];
    return scope == null ? [] : [{ id, scope: scopeOf(scope) }];
  });
}

// NT2: the words of each kind, and its one button.
export function needLine(need: DreamNeed, run: string | null): DreamLine {
  const { what, ids, titles, scopes } = need;
  const [first = ""] = ids;
  const one = titled(titles[0]);
  const memory = (id: string | undefined): MemoryPage | null =>
    id === undefined ? null : { kind: "memory", id };
  const line = (words: Words, label: DreamKey, target: Target): DreamLine => ({
    key: `need:${what}:${ids.join()}`,
    words,
    day: null,
    isNeed: true,
    action: { label, isQuiet: false, target },
  });
  const learning = (
    more?: Partial<Extract<DreamPage, { kind: "learning" }>>,
  ): Target => ({
    to: "dream",
    page: learningPage(first, null, { title: titles[0] ?? null, ...more }),
  });
  switch (what) {
    case "accept":
      return line(say("NT2.accept", one), "NT3.see", learning());
    case "rootFull":
      return line(
        say("NT2.rootFull", one),
        "NT2.openMemory",
        memoryAt(
          scopes.find((scope) => scope !== null),
          { kind: "list" },
        ),
      );
    case "titleTaken":
      return line(
        say("NT2.titleTaken", one),
        "NT2.openMemory",
        memoryAt(scopes[1], memory(ids[1])),
      );
    case "notWorking":
      return line(
        say("NT2.notWorking", one),
        "NT2.reword",
        memoryAt(scopes[0], formPage("edit", first)),
      );
    case "missed":
      return line(
        say("NT2.missed", one),
        "NT2.reword",
        memoryAt(scopes[0], formPage("edit", first), "memory-openWhen"),
      );
    case "belowLine":
    case "codeGone":
    case "unchecked":
      return line(
        say(`NT2.${what}`, one),
        "NT2.openMemory",
        memoryAt(scopes[0], memory(first)),
      );
    case "conflict":
      return line(say("NT2.conflict", one, titled(titles[1])), "NT2.compare", {
        to: "dream",
        page: { kind: "compare", copies: copiesOf(need) },
      });
    case "merge": {
      const copies = copiesOf(need).filter(({ id }) => id !== first);
      return line(
        say(copies.length === 1 ? "NT2.merge.one" : "NT2.merge", one),
        "NT3.see",
        {
          to: "dream",
          page: learningPage(first, run, { title: titles[0] ?? null, copies }),
        },
      );
    }
    case "secret": {
      const scope = scopes[0];
      return line(
        say("NT2.secret"),
        "NT2.openMemory",
        learning({
          title: null,
          orMemory: scope == null ? null : scopeOf(scope),
        }),
      );
    }
    default:
      return line(say("NT2.other"), "NT3.see", {
        to: "dream",
        page: { kind: "dreams" },
      });
  }
}

const known = (key: string, other: DreamKey): DreamKey =>
  key in DREAM_COPY ? (key as DreamKey) : other;

export const goneWords = (why: string, title: Fill): Words =>
  say(known(`NT2.gone.${why}`, "NT2.gone.other"), title);

// b6 D5c, D5d, D8: a reason about a daily limit names its provider, and what a dream needs once that is known.
export function limitWords(
  key: string,
  provider: ProviderId,
  size: DreamSize | undefined,
): Words {
  const name = PROVIDER_NAME[provider];
  const words = say(known(key, "NT2.notDone.other"), name);
  return size === undefined
    ? words
    : [...words, " ", ...say("RU3.limitSize", size.needed, name, size.share)];
}

// What a night did by itself; `whole` keeps what is no longer true, for the night's own page.
function nightLines(
  note: DreamNote,
  whole: boolean,
  asked: DreamNeed[],
): DreamLine[] {
  const day = nightCopy(note.at);
  const line = (
    key: string,
    words: Words,
    id: string | null = null,
    title: string | null = null,
  ): DreamLine => ({
    key: `${note.run}:${key}`,
    words,
    day,
    isNeed: false,
    action:
      id === null
        ? null
        : {
            label: "NT5.button",
            isQuiet: true,
            target: {
              to: "dream",
              page: learningPage(id, note.run, { title }),
            },
          },
  });
  const held = new Set(
    [...asked, ...(note.needsYou ?? [])]
      .filter((n) => n.what === "accept")
      .flatMap((n) => n.ids),
  );
  const learned = (note.learned ?? []).filter((l) => whole || l.gone !== true);
  const checking = (note.checking ?? []).filter(
    (c) => !held.has(c.id) && (whole || c.gone !== true),
  );
  return [
    ...learned.map((l) =>
      line(
        `learned:${l.id}`,
        say("NT2.learned", titled(l.title, l.gone)),
        l.gone === true ? null : l.id,
        l.title ?? null,
      ),
    ),
    ...checking.map((c) => {
      const title = titled(c.title, c.gone);
      const form = c.left === 1 ? ".one" : c.left === 0 ? ".zero" : "";
      return line(
        `checking:${c.id}`,
        say(`NT2.checking${form}`, title, c.left),
        c.gone === true ? null : c.id,
        c.title ?? null,
      );
    }),
    ...(note.gone ?? []).map((g) =>
      line(
        `gone:${g.id}:${g.why}`,
        goneWords(
          g.why,
          g.title === undefined && g.id.startsWith("w")
            ? DREAM_COPY["NT2.untitledItem"]
            : titled(g.title),
        ),
      ),
    ),
    ...(note.notDone ?? []).map(({ why, provider, size }, i): DreamLine => {
      const at = `notDone:${String(i)}`;
      return provider === undefined
        ? line(at, say(known(`NT2.notDone.${why}`, "NT2.notDone.other")))
        : {
            ...line(at, limitWords(`NT2.notDone.${why}`, provider, size)),
            action: {
              label: "RU3.changeDailyLimit",
              isQuiet: true,
              target: { to: "usage", provider },
            },
          };
    }),
  ];
}

// DP2: one night's note in full, whatever became of its lines.
export function wholeNote(note: DreamNote): DreamLine[] {
  const needs = note.needsYou ?? [];
  return [
    ...needs.map((need) => needLine(need, note.run)),
    ...nightLines(note, true, needs).map((line) => ({ ...line, day: null })),
  ];
}

export function costWords(cost: readonly DreamCost[]): Words[] {
  const models = new Map<string, DreamCost>();
  for (const one of cost) {
    const sum = models.get(one.model);
    models.set(
      one.model,
      sum === undefined
        ? one
        : {
            model: one.model,
            input: sum.input + one.input,
            output: sum.output + one.output,
            standard: sum.standard + one.standard,
          },
    );
  }
  return [...models.values()].map(({ model, input, output, standard }) => [
    ...say("NT6.tokens", { value: model }, input, output),
    ...(standard === 0 || providerOf(model) === "claude"
      ? []
      : [
          ". ",
          ...(standard === 1
            ? say("NT6.standard.one")
            : say("NT6.standard.some", standard)),
        ]),
  ]);
}

export interface NoteCard {
  // The newest night, which stands for all of them when it is marked as seen.
  newest: DreamNote;
  runs: readonly string[];
  title: Words;
  lines: readonly DreamLine[];
  more: number;
  cost: readonly Words[];
  announce: Words;
}

// NT1, NT2: what stands on the card, or null when nothing is due.
export function noteCard(
  { notes, needsYou }: DreamNotesResult,
  readAt: number,
  closed: string | null,
): NoteCard | null {
  const time = (at: string) => new Date(at).getTime();
  const due = notes
    .filter(
      (n) =>
        !n.seen &&
        time(n.from) <= readAt + EARLY_MS &&
        (closed === null || time(n.at) > time(closed)),
    )
    .sort((a, b) => time(b.at) - time(a.at));
  const [newest] = due;
  const oldest = due.at(-1);
  if (newest === undefined || oldest === undefined) {
    return null;
  }
  const needs: { need: DreamNeed; run: string }[] = [];
  for (const { needsYou: asked = [], run } of due) {
    for (const need of asked) {
      const now =
        need.what === "merge"
          ? copiesOf(need).length > 1
            ? need
            : undefined
          : needsYou.find((n) => sameNeed(n, need));
      if (now !== undefined && !needs.some((n) => sameNeed(n.need, now))) {
        needs.push({ need: now, run });
      }
    }
  }
  const asked = needs.map(({ need }) => need);
  const told = due.flatMap((note) => nightLines(note, false, asked));
  const lines = [
    ...needs.map(({ need, run }) => needLine(need, run)),
    ...told.map((line) => (due.length > 1 ? line : { ...line, day: null })),
  ];
  if (lines.length === 0) {
    return null;
  }
  const cost = costWords(due.flatMap((n) => n.cost ?? []));
  const learned = due.flatMap((n) =>
    (n.learned ?? []).filter((l) => l.gone !== true),
  ).length;
  return {
    newest,
    runs: due.map((n) => n.run),
    title:
      due.length === 1
        ? say("NT.title.one", nightCopy(newest.at))
        : nightsWords(oldest.at, newest.at),
    lines: lines.slice(0, LINES),
    more: Math.max(0, lines.length - LINES),
    cost,
    announce:
      needs.length > 1
        ? say("NT1.announce", learned, needs.length)
        : needs.length === 1
          ? say("NT1.announce.one", learned)
          : learned > 0
            ? say("NT1.announce.none", learned)
            : say("NT1.announce.other"),
  };
}

// DP1: every one of them, those that aren't counted yet too.
export const needLines = (needs: readonly DreamNeed[]): DreamLine[] =>
  needs.map((need) => needLine(need, null));

export const needsCount = (needs: readonly DreamNeed[]): number =>
  needs.filter((n) => n.later !== true).length;

export const needsWords = (n: number): Words => counted("NT7.needsYou", n);
