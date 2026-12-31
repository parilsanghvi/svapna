// D10b fixtures, the daemon's side of dreams, and shared checks (d10b-dream-screens-tests.md "Conventions"); expected words come from d10b-copy.ts.
import { act, cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
import type { ChatDeletePreviewResult } from "../generated/ChatDeletePreviewResult";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { DreamItem } from "../generated/DreamItem";
import type { DreamLearning } from "../generated/DreamLearning";
import type { DreamMarksResult } from "../generated/DreamMarksResult";
import type { DreamMemoryResult } from "../generated/DreamMemoryResult";
import type { DreamNeed } from "../generated/DreamNeed";
import type { DreamNote } from "../generated/DreamNote";
import type { DreamPrice } from "../generated/DreamPrice";
import type { DreamReportResult } from "../generated/DreamReportResult";
import type { DreamRunEntry } from "../generated/DreamRunEntry";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import type { DreamSource } from "../generated/DreamSource";
import type { DreamStatus } from "../generated/DreamStatus";
import type { DreamUndoPreviewResult } from "../generated/DreamUndoPreviewResult";
import type { MemoryItem } from "../generated/MemoryItem";
import type { MemoryNode } from "../generated/MemoryNode";
import type { MemoryScope } from "../generated/MemoryScope";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { PendingItem } from "../generated/PendingItem";
import type { ProjectConfigGetResult } from "../generated/ProjectConfigGetResult";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import type { AllowedMethod, BatchItem } from "../relay/types";
import { WORDS, type WordId, w } from "./d10b-copy";
import {
  type FakeRelay,
  RelayFailure,
  composer,
  ev,
  note,
  shownText,
  stateChanged,
  type,
} from "./harness";
import {
  type Answer,
  type S5,
  C1,
  P1,
  HS,
  USER,
  btn,
  dlg,
  esc1,
  graph,
  hold as m5hold,
  item,
  let5,
  maybe,
  must,
  node,
  open as linkTo,
  openRow,
  press as m5press,
  rest,
  sidebar,
  text,
  toggle,
  useM5Env,
  user as m5user,
} from "./m5-fixtures";
import { type SB, gone, next, openB, store } from "./m5b-fixtures";
import { DEF, HB, asUser, click, gear, o9Info, status } from "./o9-fixtures";
import { ASK, CALL } from "./ui2-fixtures";

export { must, rest, text };

export const NEW = "pnpm0001";
export const WAIT = "cmmt0001";
export const HOLD = "psh00001";
export const FADE = "fade0001";
export const KID = "kdgt0001";
export const TESTS = "tests001";
export const PTR = "ptrz0001";
export const ROOTP = "rtpf0001";
export const OWN = "wnqs0001";
export const IDX = "cnvx0001";
export const CAND = "cand0001";

export const TITLE: Record<string, string> = {
  [NEW]: "Use pnpm",
  [WAIT]: "Short commit messages",
  [HOLD]: "Push after the tests pass",
  [FADE]: "Short branch names",
  [KID]: "Branch prefixes",
  [TESTS]: "Snapshot tests",
  [PTR]: "Where the seeds are",
  [ROOTP]: "Plain words",
  [OWN]: "Release steps",
  [IDX]: "Conventions",
  [CAND]: "Answer in short sentences",
};
export const titleOf = (id: string): string => must(TITLE[id]);

// 26 Dec 2026, 08:00 in Kolkata.
export const NOW = "2026-12-26T02:30:00Z";
export const PROVIDER = "gemini";
export const MODEL = "gemini-helium";

// NIGHT(n): it commits at 22:40 local on 22 Dec plus n days, and its note may be shown at 05:00 after it.
export const runOf = (n: number): string =>
  `019f0000-${(0x1000 + n).toString(16).padStart(4, "0")}-7000-8000-000000000000`;
const utc = (n: number, hour: number, minute: number): string =>
  new Date(Date.UTC(2026, 11, 22 + n, hour, minute))
    .toISOString()
    .replace(".000Z", "Z");
export const endOf = (n: number): string => utc(n, 17, 10);
export const fromOf = (n: number): string => utc(n, 23, 30);
export const dayOf = (n: number): string => endOf(n).slice(0, 10);

const MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split(" ");
// A day as any English setting of this PC may write it.
export function day(iso: string): string {
  const [y, m, d] = iso.slice(0, 10).split("-");
  const month = `${must(MONTHS[Number(m) - 1])}[a-z]*`;
  const date = String(Number(d));
  return `(?:${date} ${month}|${month} ${date})(?:,? ${must(y)})?`;
}
export const nightDay = (n: number): string => day(dayOf(n));

const literal = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
// The words of a key with patterns in its blanks, such as a day or a quoted title.
export function rx(id: WordId, ...fill: string[]): RegExp {
  w(id, ...fill);
  return new RegExp(
    literal(WORDS[id]).replace(/\\\{(\d)\\\}/g, (_, i: string) =>
      must(fill[Number(i)]),
    ),
  );
}
// DP2.since: the second part stands inside a sentence, so it starts small.
export function since(out: WordId, now: WordId): string {
  const said = w(now);
  return w("DP2.since", w(out), said.charAt(0).toLowerCase() + said.slice(1));
}
export const exactly = (s: string): string => literal(s);
export const quoted = (s: string): string => `["\u201C]${literal(s)}["\u201D]`;
export const num = (n: number): string => n.toLocaleString("en-US");

export const source = (patch: Partial<DreamSource> = {}): DreamSource => ({
  origin: "userTyped",
  day: "2026-12-25",
  chat: "c2",
  text: "no, pnpm. we never use npm here",
  ...patch,
});

export type Known = DreamLearning & {
  run: string;
  state?: DreamItem["state"];
};

const known = (
  id: string,
  patch: Partial<Known> & Pick<Known, "now" | "outcome">,
): Known => ({
  id,
  run: runOf(3),
  reason: "none",
  title: titleOf(id),
  kind: "projectConvention",
  scope: "p1",
  day: "2026-12-25",
  held: false,
  summary: `Summary of ${id}.`,
  openWhen: `Hint of ${id}.`,
  body: `Text of ${id}.\n`,
  sources: [source()],
  for: `Argument for ${id}.`,
  against: `Argument against ${id}.`,
  ...patch,
});

const without = (one: Known, ...keys: (keyof Known)[]): Known =>
  Object.fromEntries(
    Object.entries(one).filter(([k]) => !keys.includes(k as keyof Known)),
  ) as Known;

export const learnings = (): Known[] => [
  known(NEW, {
    now: "live",
    outcome: "live",
    sources: [
      source({ text: "MARK-N1 use pnpm here", chat: "c1" }),
      source({
        origin: "userReply",
        text: "MARK-N2 pnpm please",
        question: "Should I use npm or pnpm?",
        day: "2026-12-23",
      }),
    ],
  }),
  known(WAIT, {
    now: "benched",
    outcome: "benched",
    kind: "userPreference",
    scope: "user",
    state: "benched",
    daysLeft: 3,
  }),
  known(HOLD, {
    now: "benched",
    outcome: "needsYou",
    kind: "behavior",
    held: true,
    state: "benched",
    daysLeft: 5,
    sources: [
      source({ text: "push it when the tests are green" }),
      source({
        origin: "userReply",
        text: "yes, push",
        question: "All tests pass. Should I push?",
      }),
    ],
  }),
  without(
    known(FADE, { now: "deleted", outcome: "deleted", reason: "faded" }),
    "summary",
    "openWhen",
    "body",
    "for",
    "against",
  ),
  known(PTR, {
    now: "benched",
    outcome: "hidden",
    reason: "hidden",
    kind: "projectPointer",
  }),
];

export const candidate = (patch: Partial<Known> = {}): Known => ({
  ...without(
    known(CAND, {
      now: "open",
      outcome: "notYet",
      reason: "notShownLasting",
      state: "open",
      kind: "userPreference",
      scope: "user",
    }),
    "summary",
    "openWhen",
    "body",
  ),
  ...patch,
});

export function need(
  what: DreamNeed["what"],
  ids: string[],
  patch: Partial<DreamNeed> = {},
): DreamNeed {
  return {
    what,
    ids,
    titles: ids.map((id) => TITLE[id] ?? null),
    scopes: ids.map((id) => (id === WAIT ? "user" : "p1")),
    ...patch,
  };
}

export const noteOf = (
  n: number,
  parts: Partial<DreamNote> = {},
): DreamNote => ({
  run: runOf(n),
  at: endOf(n),
  from: fromOf(n),
  seen: false,
  ...parts,
});

const COST = { model: MODEL, input: 41_000, output: 9_000, standard: 0 };
export const N3 = (patch: Partial<DreamNote> = {}): DreamNote =>
  noteOf(3, {
    learned: [
      {
        id: NEW,
        scope: "p1",
        kind: "projectConvention",
        title: titleOf(NEW),
      },
    ],
    checking: [
      {
        id: WAIT,
        scope: "user",
        kind: "userPreference",
        left: 3,
        title: titleOf(WAIT),
      },
      {
        id: HOLD,
        scope: "p1",
        kind: "behavior",
        left: 5,
        title: titleOf(HOLD),
      },
    ],
    needsYou: [need("accept", [HOLD])],
    gone: [
      { id: FADE, why: "faded", title: titleOf(FADE) },
      { id: PTR, why: "hidden", title: titleOf(PTR) },
    ],
    cost: [COST],
    ...patch,
  });

export const learned = (id: string, title = titleOf(id)) => ({
  id,
  scope: "p1",
  kind: "projectConvention" as const,
  title,
});

export const entry = (
  n: number,
  patch: Partial<DreamRunEntry> = {},
): DreamRunEntry => ({
  run: runOf(n),
  at: endOf(n),
  end: "applied",
  note: false,
  input: 41_000,
  output: 9_000,
  ...patch,
});
export const E3 = (): DreamRunEntry =>
  entry(3, {
    note: true,
    seen: false,
    counts: { learned: 1, checking: 2, needsYou: 1, gone: 2 },
  });

// The prices of 27 and 31 Dec 2026 (Claude C8 P5).
export const PRICES: DreamPrice[] = [
  {
    model: MODEL,
    usualLow: 22,
    usualHigh: 45,
    output: 750,
    asOf: "27 Dec 2026",
  },
  {
    model: "claude-sonnet-5-6",
    usualLow: 80,
    usualHigh: 80,
    output: 1000,
    asOf: "31 Dec 2026",
  },
  {
    model: "claude-opus-5-6",
    usualLow: 160,
    usualHigh: 160,
    output: 2000,
    asOf: "31 Dec 2026",
  },
];

export const SET_ON: DreamSettingsResult = {
  enabled: true,
  ask: false,
  nightlyTokens: 150_000,
  usualTokens: 80_000,
  keepAwake: false,
  models: { dream: MODEL, dreamSkeptic: MODEL },
  providers: [PROVIDER],
  agreed: [PROVIDER],
  prices: PRICES,
};
export const SET_ASK: DreamSettingsResult = {
  ...SET_ON,
  enabled: null,
  ask: true,
  agreed: [],
};
export const SET_OFF: DreamSettingsResult = { ...SET_ON, enabled: false };
export const SET_OTHER: DreamSettingsResult = {
  ...SET_ON,
  providers: [PROVIDER, "other"],
  models: { dream: MODEL, dreamSkeptic: "other-model" },
  ask: true,
};

const share = (n: number, of: number) => ({
  n,
  of,
  percent: Math.round((n * 100) / of),
});
export const rate = (a: [number, number], b: [number, number]) => ({
  before: share(...a),
  after: share(...b),
});
export const REP: DreamReportResult = {
  windows: [
    {
      run: runOf(-20),
      at: endOf(-20),
      projectId: "p1",
      passedFirst: rate([24, 30], [11, 20]),
      notCorrected: rate([27, 30], [18, 20]),
    },
    {
      run: runOf(-40),
      at: endOf(-40),
      projectId: "p1",
      passedFirst: { none: "tooFew" },
      notCorrected: rate([9, 20], [14, 20]),
    },
    {
      run: runOf(-60),
      at: endOf(-60),
      projectId: "p2",
      passedFirst: { none: "noTests" },
      notCorrected: rate([18, 20], [17, 20]),
    },
  ],
  compared: 3,
  cut: 4,
  filling: 1,
  drops: { afterDream: { n: 1, of: 6 }, quietDays: { n: 1, of: 5 } },
};
export const REP0: DreamReportResult = {
  windows: [],
  compared: 0,
  cut: 0,
  filling: 0,
  drops: null,
};

export const NO_PREVIEW: ChatDeletePreviewResult = {
  memories: [],
  items: [],
  goes: { candidates: 0, benched: 0, lines: 0 },
  stays: [],
  left: 0,
};

export const UNDO3: DreamUndoPreviewResult = {
  run: runOf(3),
  base: C1,
  goes: [
    { id: NEW, title: titleOf(NEW) },
    { id: WAIT, title: titleOf(WAIT) },
    { id: HOLD, title: titleOf(HOLD) },
  ],
  back: [{ id: FADE, title: titleOf(FADE) }],
  stays: [{ id: PTR, title: titleOf(PTR), why: "touched" }],
};

// D9 M3's states; the wire of this build names only the first, and `learning` isn't on it yet.
export type Waiting = Omit<PendingItem, "state"> & {
  state: string;
  learning?: string;
};
export const waiting = (n: number, patch: Partial<Waiting> = {}): Waiting => ({
  id: `w000000${String(n)}`,
  text: `Waiting item ${String(n)}.`,
  at: "2026-12-25T10:00:00Z",
  state: "waiting",
  shown: true,
  ...patch,
});

export interface Dreams {
  settings: DreamSettingsResult;
  status: DreamStatus;
  notes: DreamNote[];
  needs: DreamNeed[];
  runs: DreamRunEntry[];
  runsLeft: number;
  learn: Map<string, Known>;
  trimmed: boolean;
  memory: Map<string, DreamMemoryResult>;
  marks: DreamMarksResult;
  report: DreamReportResult;
  undo: DreamUndoPreviewResult;
  pending: Map<string, Waiting[]>;
  boxes: Map<string, UserMessageSpan[]>;
  previews: Map<string, ChatDeletePreviewResult>;
  config: Map<string, ProjectConfigGetResult>;
  fault: { why: string; path?: string } | null;
}

export type SD = SB & { d: Dreams };

// D10a and D9 write only at a press; `project.setPreferences` and `chat.delete` are theirs too.
export const DREAM_WRITES: readonly AllowedMethod[] = [
  "dream.consent",
  "dream.setSettings",
  "dream.startFresh",
  "dream.now",
  "dream.stop",
  "dream.accept",
  "dream.reject",
  "dream.dropRejection",
  "dream.undo",
  "dream.noteSeen",
  "pending.add",
  "pending.drop",
  "project.setPreferences",
  "chat.delete",
];

// The app itself lets go of a chat that nothing was said in (UI-2 UC2); every other delete is the user's.
const isWrite = (method: string, params: unknown): boolean =>
  (DREAM_WRITES as readonly string[]).includes(method) &&
  !(
    method === "chat.delete" &&
    (params as { ifUnused?: unknown }).ifUnused === true
  );

export const refuseD = (reason: string, extra: object = {}): RelayFailure =>
  new RelayFailure(-32011, "LEAK", { reason, ...extra });
export const refuseP = (reason: string, extra: object = {}): RelayFailure =>
  new RelayFailure(-32602, "LEAK", { reason, ...extra });
export const inside = (): RelayFailure => new RelayFailure(-32603, "LEAK");

function graphs(s: { w: S5["w"] }): void {
  const at = (id: string, patch: Partial<MemoryItem> = {}): MemoryItem =>
    item(id, titleOf(id), patch);
  s.w.graphs.set(
    "",
    graph(USER, linkTo(ROOTP), [
      at(ROOTP, { scope: USER, kind: "userPreference" }),
    ]),
  );
  s.w.graphs.set(
    "p1",
    graph(
      P1,
      linkTo(IDX, OWN),
      [
        at(IDX, { kind: "index", links: linkTo(NEW, TESTS, FADE) }),
        at(NEW),
        at(TESTS),
        at(FADE, { links: linkTo(KID) }),
        at(KID),
        at(OWN),
      ],
      [],
    ),
  );
  for (const [id, scope] of [
    [NEW, P1],
    [TESTS, P1],
    [FADE, P1],
    [KID, P1],
    [ROOTP, USER],
  ] as const) {
    s.w.nodes.set(id, dreamNode(id, scope));
  }
  s.w.nodes.set(PTR, {
    ...dreamNode(PTR, P1),
    kind: "projectPointer",
  });
}

function dreamNode(id: string, scope: MemoryScope): MemoryNode {
  return node(id, {
    title: titleOf(id),
    scope,
    author: "dream",
    model: MODEL,
    dreamLogic: "logic-7",
  });
}

export const memoryOf = (
  id: string,
  patch: Partial<DreamMemoryResult> = {},
): DreamMemoryResult => ({
  id,
  score: null,
  confidence: null,
  state: null,
  lastUsed: null,
  history: [],
  left: 0,
  ...patch,
});

function fresh(): Dreams {
  return {
    settings: SET_ON,
    status: { state: "idle", tokens: 0, cap: 150_000 },
    notes: [],
    needs: [],
    runs: [E3(), entry(2), entry(1, { end: "empty" })],
    runsLeft: 0,
    learn: new Map(learnings().map((one) => [one.id, one])),
    trimmed: false,
    memory: new Map([
      [
        TESTS,
        memoryOf(TESTS, {
          score: 40,
          confidence: "high",
          lastUsed: "2026-12-24",
          history: [
            { why: "blame", points: -10, day: "2026-12-24", chat: "c2" },
            { why: "set", points: 50, day: "2026-12-12" },
          ],
        }),
      ],
      [
        NEW,
        memoryOf(NEW, {
          score: 50,
          confidence: "medium",
          history: [{ why: "set", points: 50, day: "2026-12-25" }],
        }),
      ],
      [OWN, memoryOf(OWN, { score: 50, confidence: "medium" })],
    ]),
    marks: { stale: [], fading: [], notWorking: [], left: 0 },
    report: REP,
    undo: UNDO3,
    pending: new Map(),
    boxes: new Map(),
    previews: new Map(),
    config: new Map([
      ["p1", { status: status("p1", "ok"), config: DEF }],
      ["p2", { status: status("p2", "ok"), config: DEF }],
    ]),
    fault: null,
  };
}

const settled = (d: Dreams, id: string): void => {
  const keep = (n: DreamNeed) => !n.ids.includes(id);
  d.needs = d.needs.filter(keep);
};
const head = (s: S5["w"]): string => s.status.commit ?? C1;
const textOf = (spans: UserMessageSpan[]): string =>
  spans.map((s) => s.text).join("");

export const learningOf = (one: Known): DreamLearning =>
  Object.fromEntries(
    Object.entries(one).filter(([k]) => k !== "run" && k !== "state"),
  ) as unknown as DreamLearning;
export const itemOf = (one: Known): DreamItem =>
  ({
    ...Object.fromEntries(
      Object.entries(one).filter(([k]) => k !== "run" && k !== "now"),
    ),
    state:
      one.state ??
      (one.now === "benched"
        ? "benched"
        : one.now === "open"
          ? "open"
          : "refused"),
  }) as unknown as DreamItem;

// Every answer of D10a, D9 and D6 that the app asks for, from one state that the writes change.
function answers(
  d: Dreams,
  of: () => { s: S5; push: (...items: BatchItem[]) => void },
  mem: () => S5["w"],
  hasKey: () => boolean,
): Partial<Record<AllowedMethod, Answer>> {
  const changed = (projectId?: string) => {
    of().push(
      projectId === undefined
        ? note("dream.changed", {})
        : note("pending.changed", { projectId }),
    );
  };
  const id = (p: Record<string, unknown>) => p.id as string;
  const read =
    (does: Answer): Answer =>
    (p) => {
      if (d.fault !== null) {
        throw refuseD("dreamStateUnavailable", d.fault);
      }
      return does(p);
    };
  const move = (): string => {
    const to = next(mem());
    of().push(note("memory.status", mem().status));
    return to;
  };
  const drop = (one: Known, now: Known["now"]): void => {
    d.learn.set(
      one.id,
      without(
        { ...one, now, held: false },
        "summary",
        "openWhen",
        "body",
        "daysLeft",
      ),
    );
    settled(d, one.id);
  };
  return {
    "projectConfig.get": (p) => d.config.get(p.projectId as string),
    "projectConfig.set": (p) => {
      const at = p.projectId as "p1" | "p2";
      d.config.set(at, {
        status: status(at, "ok", { hash: HB }),
        config: p.config as typeof DEF,
      });
      return { hash: HB };
    },
    "dream.settings": () => ({
      ...d.settings,
      ask: d.settings.ask && hasKey(),
    }),
    "dream.consent": (p) => {
      const named = p.providers as string[];
      d.settings = {
        ...d.settings,
        enabled: p.enabled as boolean,
        ask:
          p.enabled === true &&
          d.settings.providers.some((one) => !named.includes(one)),
        keepAwake: p.keepAwake as boolean,
        agreed: p.enabled === true ? named : [],
      };
      changed();
      return {};
    },
    "dream.setSettings": (p) => {
      d.settings = { ...d.settings, ...p };
      changed();
      return {};
    },
    "dream.status": read(() => d.status),
    "dream.now": () => {
      d.status = {
        state: "running",
        step: "lateFacts",
        tokens: 0,
        cap: d.settings.nightlyTokens,
      };
      of().push(note("dream.status", d.status));
      return { started: true };
    },
    "dream.stop": () => ({}),
    "dream.notes": read((p) => ({
      notes: d.notes.slice(0, p.limit as number),
      needsYou: d.needs,
      left: Math.max(0, d.notes.length - (p.limit as number)),
    })),
    "dream.noteSeen": (p) => {
      d.notes = d.notes.map((n) => ({
        ...n,
        seen: n.seen || n.run <= (p.run as string),
      }));
      changed();
      return {};
    },
    "dream.runs": read((p) => {
      const from = d.runs.filter(
        (r) => p.before === undefined || r.run < (p.before as string),
      );
      return { runs: from.slice(0, p.limit as number), left: d.runsLeft };
    }),
    "dream.run": read((p) => {
      const of1 = d.runs.find((r) => r.run === p.run);
      if (of1 === undefined) {
        throw refuseD("unknownRun");
      }
      const said = d.notes.find((n) => n.run === p.run);
      return {
        run: of1.run,
        at: of1.at,
        commit: head(mem()),
        ...(said === undefined ? {} : { note: said }),
        lines: [],
        learnings: d.trimmed
          ? []
          : [...d.learn.values()]
              .filter((one) => one.run === p.run)
              .map(learningOf),
        trimmed: d.trimmed,
        left: 0,
      };
    }),
    "dream.items": read((p) => ({
      commit: head(mem()),
      items: [...d.learn.values()]
        .filter(
          (one) =>
            ["benched", "open", "refused"].includes(one.now) ||
            (one.now === "rejected" && (one.state ?? "benched") !== "benched"),
        )
        .filter(
          (one) =>
            p.projectId === undefined ||
            one.scope === "user" ||
            one.scope === p.projectId,
        )
        .map(itemOf),
      left: 0,
    })),
    "dream.accept": (p) => {
      const one = d.learn.get(id(p));
      if (one?.held !== true) {
        throw refuseD(one === undefined ? "unknownLearning" : "notWaiting");
      }
      d.learn.set(one.id, { ...one, held: false });
      settled(d, one.id);
      changed();
      return {};
    },
    "dream.reject": (p) => {
      const one = d.learn.get(id(p));
      if (one?.now === "open") {
        d.learn.set(one.id, {
          ...one,
          state: "rejectedByUser",
          now: "rejected",
        });
        settled(d, one.id);
        changed();
        return { ids: [one.id] };
      }
      if (one !== undefined) {
        drop(one, "rejected");
      }
      if (
        mem()
          .graphs.get("p1")
          ?.items.some((i) => i.id === id(p)) === true
      ) {
        gone(mem(), id(p));
      }
      settled(d, id(p));
      const commit = move();
      changed();
      return { commit, ids: [id(p)] };
    },
    "dream.dropRejection": (p) => {
      const one = must(d.learn.get(id(p)));
      d.learn.set(one.id, { ...one, state: "open", now: "open" });
      changed();
      return {};
    },
    "dream.undoPreview": read(() => d.undo),
    "dream.undo": () => {
      for (const one of [...d.learn.values()]) {
        if (one.now === "live" || one.now === "benched") {
          drop(one, "rejected");
        }
      }
      d.undo = { none: "alreadyUndone" };
      const commit = move();
      changed();
      return { commit };
    },
    "dream.memory": read((p) => d.memory.get(id(p)) ?? memoryOf(id(p))),
    "dream.marks": read(() => d.marks),
    "dream.report": read(() => d.report),
    "dream.startFresh": () => {
      d.fault = null;
      d.runs = [];
      d.notes = [];
      d.needs = [];
      d.learn = new Map();
      d.report = REP0;
      d.undo = { none: "nothingToUndo" };
      changed();
      return {};
    },
    "pending.add": (p) => {
      const said = textOf(p.spans as UserMessageSpan[]).replace(
        /^\/remember /,
        "",
      );
      const all = d.pending.get("p1") ?? [];
      const had = all.find((i) => i.text === said);
      const one = had ?? waiting(all.length + 1, { text: said });
      if (had === undefined) {
        d.pending.set("p1", [...all, one]);
      }
      remembered(
        of(),
        p.chatId as string,
        one.id,
        p.spans as UserMessageSpan[],
      );
      changed("p1");
      return {
        item: { id: one.id, text: one.text },
        added: had === undefined,
        ...(d.settings.enabled === true ? {} : { dreamsOff: true }),
      };
    },
    "pending.list": read((p) => ({
      items: d.pending.get(p.projectId as string) ?? [],
    })),
    "pending.drop": (p) => {
      for (const [at, all] of d.pending) {
        if (all.some((i) => i.id === p.itemId)) {
          d.pending.set(
            at,
            all.filter((i) => i.id !== p.itemId),
          );
          changed(at);
        }
      }
      return {};
    },
    "project.preferences": read((p) => ({
      spans: d.boxes.get(p.projectId as string) ?? [],
    })),
    "project.setPreferences": (p) => {
      const at = p.projectId as string;
      const spans = p.spans as UserMessageSpan[];
      d.boxes.set(at, spans);
      changed(at);
      const rows = linesOf(spans);
      return {
        added: rows
          .filter((r) => r.typed)
          .map((r) => `w1${String(r.line).padStart(6, "0")}`),
        dropped: [],
        skipped: rows
          .filter((r) => !r.typed)
          .map((r) => ({ line: r.line, why: "pasted" })),
        ...(d.settings.enabled === true ? {} : { dreamsOff: true }),
      };
    },
    "chat.deletePreview": read(
      (p) => d.previews.get(p.chatId as string) ?? NO_PREVIEW,
    ),
    "chat.delete": (p) => {
      if (p.ifUnused === true) {
        return { deleted: false, cloneDeleted: false };
      }
      of().push(note("chat.deleted", { chatId: p.chatId }));
      return { deleted: true, cloneDeleted: true };
    },
  };
}

// The box's lines that hold something, and whether the user typed all of each.
export function linesOf(
  spans: UserMessageSpan[],
): { line: number; text: string; typed: boolean }[] {
  const out: { line: number; text: string; typed: boolean }[] = [];
  let line = 1;
  let now = { line, text: "", typed: true };
  for (const span of spans) {
    for (const ch of Array.from(span.text)) {
      if (ch === "\n") {
        out.push(now);
        line += 1;
        now = { line, text: "", typed: true };
      } else {
        now.text += ch;
        now.typed &&= span.origin === "typed";
      }
    }
  }
  out.push(now);
  return out
    .filter((r) => r.text.trim() !== "")
    .map((r) => ({ ...r, typed: r.typed && !r.text.startsWith(">") }));
}

const seqs = new Map<string, number>();
export const seqAfter = (s: S5, chatId: string): number => {
  const seen = s.store.getSnapshot().views[chatId]?.lastSeq ?? 0;
  const listed = s.fr.chats.find((c) => c.chatId === chatId)?.lastSeq ?? 0;
  const at = Math.max(seen, listed, seqs.get(chatId) ?? 0) + 1;
  seqs.set(chatId, at);
  return at;
};

function remembered(
  at: { s: S5; push: (...items: BatchItem[]) => void },
  chatId: string,
  itemId: string,
  spans: UserMessageSpan[],
): void {
  at.push(
    ev(chatId, seqAfter(at.s, chatId), { type: "remembered", itemId, spans }),
  );
}

export interface OptsD {
  open?: string | null;
  chats?: ChatInfo[];
  stored?: Record<string, ChatEvent[]>;
  dreams?: boolean;
  setup?: boolean;
  noKey?: boolean;
  memory?: MemoryStatus;
  world?: Partial<Dreams>;
  before?: (d: Dreams, fr: FakeRelay) => void;
  answer?: Partial<Record<AllowedMethod, Answer>>;
}

let calm = true;
let acting = 0;
let late = 0;
let last: Element | null = null;
let stray: string[] = [];
const pressed = new Map<string, Element | null>();
let early: string[] = [];
let consents = 0;
let windows: SD[] = [];

// A case whose own point is that focus moves without a press says so.
export const focusMayMove = (): void => {
  calm = false;
};

type ChatEventItem = ReturnType<typeof ev> & {
  params: { chatId: string; seq: number };
};
const isChatEvent = (one: BatchItem): one is ChatEventItem =>
  one.kind === "notification" && one.method === "chat.event";
const listens = (fr: FakeRelay, chatId: string): boolean =>
  fr.calls.findLast(
    (c) =>
      ["chat.subscribe", "chat.unsubscribe"].includes(c.method ?? "") &&
      (c.params as { chatId?: string }).chatId === chatId,
  )?.method === "chat.subscribe";

// The focus had to go somewhere: what had it was taken away, switched off or closed.
const lost = (el: Element | null): boolean =>
  el !== null &&
  (!el.isConnected ||
    el.matches(":disabled") ||
    el.closest("[inert], dialog:not([open])") !== null);

// A held answer ends what the press began, unless the user has gone elsewhere meanwhile.
export function hold(s: S5, method: AllowedMethod) {
  const held = m5hold(s, method);
  const end = async (does: () => Promise<void>): Promise<void> => {
    const from = pressed.get(method);
    const at = document.activeElement;
    const own =
      from !== undefined && (at === from || at === document.body || lost(at));
    late += own ? 1 : 0;
    try {
      await does();
    } finally {
      late -= own ? 1 : 0;
    }
  };
  return {
    release: (value?: unknown) => end(() => held.release(value)),
    fail: (e: RelayFailure) => end(() => held.fail(e)),
  };
}

export async function openD(o: OptsD = {}): Promise<SD> {
  acting += 1;
  const d: Dreams = { ...fresh(), ...o.world };
  if (o.setup === true) {
    d.config.set("p1", {
      status: status("p1", "ok", { exists: false, hash: null }),
      config: DEF,
    });
  }
  let s: SD | null = null;
  let relay: FakeRelay | null = null;
  const later: BatchItem[] = [];
  const records = new Map<string, ChatEventItem[]>();
  const at = {
    get s(): S5 {
      return must(s);
    },
    push: (...given: BatchItem[]) => {
      const items = given.filter((one) => {
        if (!isChatEvent(one)) {
          return true;
        }
        const { chatId } = one.params;
        records.set(chatId, [...(records.get(chatId) ?? []), one]);
        return relay === null || listens(relay, chatId);
      });
      if (items.length === 0) {
        return;
      }
      if (relay?.attached !== true) {
        later.push(...items);
        return;
      }
      const to = relay;
      queueMicrotask(() => {
        act(() => {
          to.push(items);
        });
      });
    },
  };
  let w5: S5["w"] | null = null;
  const base = await openB({
    open: o.open === undefined ? "c2" : o.open,
    dreams: o.dreams ?? true,
    ...(o.chats === undefined ? {} : { chats: o.chats }),
    ...(o.stored === undefined ? {} : { stored: o.stored }),
    ...(o.memory === undefined ? {} : { status: o.memory }),
    also: (world, fr) => {
      w5 = world;
      relay = fr;
      fr.hasKey = o.noKey !== true;
      graphs({ w: world });
      o.before?.(d, fr);
      return {
        ...answers(
          d,
          () => at,
          () => must(w5),
          () => fr.hasKey,
        ),
        ...o.answer,
      };
    },
  });
  s = Object.assign(base, { d });
  const fr = s.fr;
  early.push(
    ...fr.calls
      .filter((c) => isWrite(c.method ?? "", c.params))
      .map((c) => c.method ?? ""),
  );
  const send = fr.daemonRequest.bind(fr);
  fr.daemonRequest = (method, params) => {
    if (isWrite(method, params) && acting === 0) {
      early.push(method);
    }
    if (
      method === "dream.consent" &&
      (params as { enabled?: unknown }).enabled === true
    ) {
      consents += 1;
    }
    if (acting > 0) {
      pressed.set(method, document.activeElement);
    } else {
      pressed.delete(method);
    }
    const answer = send(method, params);
    if (method !== "chat.subscribe") {
      return answer;
    }
    const p = params as { chatId: string; afterSeq: number };
    const kept = (records.get(p.chatId) ?? []).filter(
      (one) => one.params.seq > p.afterSeq,
    );
    return kept.length === 0
      ? answer
      : answer.then((r) => {
          queueMicrotask(() => {
            act(() => {
              fr.push(kept);
            });
          });
          const { lastSeq } = r as { lastSeq: number };
          return {
            lastSeq: Math.max(lastSeq, ...kept.map((one) => one.params.seq)),
          };
        });
  };
  windows.push(s);
  acting -= 1;
  return s;
}

export const infoOf = (
  chatId: "c1" | "c2" | "c3",
  patch: Partial<ChatInfo> = {},
): ChatInfo => o9Info(chatId, patch);

export async function user(does: () => void | Promise<void>): Promise<void> {
  acting += 1;
  try {
    await asUser(() => m5user(does));
  } finally {
    acting -= 1;
  }
}

let yes = 0;
// A click as a mouse gives it: the button takes the focus, then it is pressed.
export async function tap(el: Element): Promise<void> {
  const b = el as HTMLElement;
  if (text(b) === WORDS["CS1.on"]) {
    yes += 1;
  }
  await user(() => {
    act(() => {
      b.focus();
      b.click();
    });
  });
}
export async function twice(el: Element): Promise<void> {
  if (text(el) === WORDS["CS1.on"]) {
    yes += 1;
  }
  await user(() => {
    act(() => {
      (el as HTMLElement).focus();
      (el as HTMLElement).click();
      (el as HTMLElement).click();
    });
  });
}

export async function press(
  key: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<boolean> {
  if (text(target) === WORDS["CS1.on"]) {
    yes += 1;
  }
  acting += 1;
  try {
    const taken = await asUser(() => m5press(key, init, target));
    if (
      key === " " &&
      !taken &&
      (target instanceof HTMLButtonElement ||
        (target instanceof HTMLInputElement &&
          ["checkbox", "radio"].includes(target.type)))
    ) {
      await asUser(() =>
        m5user(() => {
          act(() => {
            target.click();
          });
        }),
      );
    }
    return taken;
  } finally {
    acting -= 1;
  }
}

export async function focusOn(el: Element | null): Promise<void> {
  await user(() => {
    act(() => {
      (el as HTMLElement).focus();
    });
  });
}
export const focused = (): Element | null => document.activeElement;
export const heading = (el: Element | null): boolean =>
  el !== null &&
  (/^H[1-6]$/.test(el.tagName) || el.getAttribute("role") === "heading");

export async function write(el: Element, value: string): Promise<void> {
  await user(() => {
    act(() => {
      fireEvent.change(el, { target: { value } });
    });
  });
}

export async function pass(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
  await rest();
}
// CARD takes a press half a second after it was drawn.
export const settleCard = (): Promise<void> => pass(600);
export const clock = (iso: string): void => {
  vi.setSystemTime(new Date(iso));
};

// What the daemon pushes, from this window's change or another's.
export const send = (s: SD, ...items: BatchItem[]): Promise<void> =>
  let5(() => {
    s.fr.push(items);
  });
export const dch = (s: SD): Promise<void> => send(s, note("dream.changed", {}));
export const pch = (s: SD, projectId = "p1"): Promise<void> =>
  send(s, note("pending.changed", { projectId }));
export async function dst(s: SD, patch: Partial<DreamStatus>): Promise<void> {
  s.d.status = {
    state: "idle",
    tokens: 38_200,
    cap: s.d.settings.nightlyTokens,
    ...patch,
  };
  await send(s, note("dream.status", s.d.status));
}
// W2X changed something, and the daemon says so.
export async function w2x(s: SD, does: (d: Dreams) => void): Promise<void> {
  does(s.d);
  await dch(s);
}
// The other window's own request: the daemon answers it, changes its state and tells both windows.
export async function there(
  s: SD,
  method: AllowedMethod,
  params: Record<string, unknown> = {},
): Promise<void> {
  await let5(() => {
    s.answer(method, params);
  });
  await rest();
}
export async function changeMemory(
  s: SD,
  id: string,
  patch: Partial<MemoryNode>,
): Promise<string> {
  store(s.w, id, patch);
  const to = next(s.w);
  await send(s, note("memory.status", s.w.status));
  return to;
}

export async function front(on = true): Promise<void> {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(
    on ? "visible" : "hidden",
  );
  vi.spyOn(document, "hidden", "get").mockReturnValue(!on);
  await let5(() => {
    document.dispatchEvent(new Event("visibilitychange"));
    window.dispatchEvent(new Event(on ? "focus" : "blur"));
  });
}

export const failNext = (
  s: SD,
  method: AllowedMethod,
  e: RelayFailure,
): void => {
  const held = s.fr.hold(method);
  held.promise.catch(() => undefined);
  held.reject(e);
};
export const failing = (
  s: SD,
  method: AllowedMethod,
  e: RelayFailure,
): void => {
  s.fr.on(method, () => {
    throw e;
  });
};
export const working = (s: SD, method: AllowedMethod): void => {
  s.fr.on(method, (p) => s.answer(method, p));
};
export const sent = (s: SD, method: AllowedMethod): Record<string, unknown>[] =>
  s.fr.requests(method);
export const writes = (s: SD, from = 0): string[] =>
  s.fr.calls
    .slice(from)
    .filter(
      (c) =>
        isWrite(c.method ?? "", c.params) ||
        [
          "chat.send",
          "chat.queue",
          "chat.cancel",
          "memory.delete",
          "memory.edit",
          "memory.restore",
          "permission.answer",
        ].includes(c.method ?? ""),
    )
    .map((c) => c.method ?? "");
export const deletes = (s: SD): Record<string, unknown>[] =>
  sent(s, "chat.delete").filter((p) => p.ifUnused !== true);
export const mark = (s: SD): number => s.fr.calls.length;

// --- What is on screen, by role, name and words ---

const HEADS = "h1, h2, h3, h4, h5, h6, [role='heading']";
export const heads = (root: ParentNode = document): HTMLElement[] =>
  Array.from(root.querySelectorAll<HTMLElement>(HEADS));
const matches = (el: Element, words: string | RegExp): boolean =>
  typeof words === "string" ? text(el) === words : words.test(text(el));
const FRAME =
  "section, article, aside, dialog, fieldset, [role='region'], [role='group'], [role='dialog']";

// A view or a part of one: what its heading names.
export function part(
  words: string | RegExp,
  root: ParentNode = document,
): HTMLElement | null {
  const h = heads(root).find((x) => matches(x, words));
  return h === undefined ? null : must(h.closest<HTMLElement>(FRAME));
}
export const see = (
  words: string | RegExp,
  root: ParentNode = document,
): HTMLElement => {
  const p = part(words, root);
  if (p === null) {
    throw new Error(
      `no part ${String(words)} in ${heads(root).map(text).join(" | ")}`,
    );
  }
  return p;
};

export const CARD = (): HTMLElement | null => part(w("CS1.title"));
export const NOTE = (): HTMLElement | null => part(/^What svapna did/);
export const theCard = (): HTMLElement => must(CARD());
export const theNote = (): HTMLElement => must(NOTE());
// The one page in the main place, whichever it is.
export const main = (): HTMLElement =>
  must(document.querySelector<HTMLElement>("h1")?.closest<HTMLElement>(FRAME));
// The box that a page scrolls in; the page itself stays where it is.
export const scroller = (): Element =>
  main().querySelector(".settings-scroll") ?? main();
export const h1 = (): HTMLElement => must(document.querySelector("h1"));
export const onPage = (words: string | RegExp): boolean => {
  const h = document.querySelector("h1");
  return h !== null && matches(h, words);
};
export const onDP = (): boolean => onPage(w("NT7.entry"));
export const box = (): HTMLTextAreaElement => composer();
export const cdel = (): HTMLElement | null =>
  part("Delete chat") ??
  Array.from(document.querySelectorAll<HTMLElement>("[role='dialog']")).find(
    (e) => e.getAttribute("aria-label") === "Delete chat",
  ) ??
  null;
export const theDialog = (): HTMLElement => must(dlg() ?? cdel());

export const nameOf = (el: Element): string => {
  const by = el.getAttribute("aria-labelledby");
  if (by !== null) {
    return by
      .split(/\s+/)
      .map((id) => text(document.getElementById(id)))
      .join(" ");
  }
  const own = el.getAttribute("aria-label");
  if (own !== null) {
    return own.replace(/\s+/g, " ").trim();
  }
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
    return Array.from(el.labels ?? [])
      .map(text)
      .join(" ");
  }
  return text(el);
};

const hidden = (el: Element): boolean =>
  el.closest("[hidden], [aria-hidden='true'], [inert]") !== null;
export const buttons = (root: ParentNode = document): HTMLButtonElement[] =>
  Array.from(root.querySelectorAll("button")).filter((b) => !hidden(b));
// The buttons that say these words, whatever they are about.
export const acts = (
  words: string | RegExp,
  root: ParentNode = document,
): HTMLButtonElement[] =>
  buttons(root).filter((b) =>
    typeof words === "string"
      ? text(b) === words ||
        nameOf(b) === words ||
        nameOf(b).startsWith(`${words} `) ||
        nameOf(b).startsWith(`${words}:`)
      : words.test(text(b)) || words.test(nameOf(b)),
  );
export function button(
  words: string | RegExp,
  root: ParentNode = document,
  n = 0,
): HTMLButtonElement {
  const b = acts(words, root)[n];
  if (b === undefined) {
    throw new Error(
      `no button ${String(words)} in ${buttons(root).map(nameOf).join(" | ")}`,
    );
  }
  return b;
}
export const hasButton = (
  words: string | RegExp,
  root: ParentNode = document,
): boolean => acts(words, root).length > 0;

const ROW = "li, tr, [role='listitem'], [role='row']";
export const rowsIn = (root: ParentNode): HTMLElement[] =>
  Array.from(root.querySelectorAll<HTMLElement>(ROW)).filter(
    (r) => r.querySelector(ROW) === null,
  );
export const rowTexts = (root: ParentNode): string[] => rowsIn(root).map(text);
// The one row of a list with these words in it.
export function rowOf(
  words: string | RegExp,
  root: ParentNode = document,
): HTMLElement {
  const r = maybeRow(words, root);
  if (r === null) {
    throw new Error(`no row ${String(words)} in ${rowTexts(root).join(" | ")}`);
  }
  return r;
}
export const maybeRow = (
  words: string | RegExp,
  root: ParentNode = document,
): HTMLElement | null =>
  rowsIn(root).find((r) =>
    typeof words === "string" ? text(r).includes(words) : words.test(text(r)),
  ) ?? null;

export const says = (root: Element | null, words: string | RegExp): boolean =>
  typeof words === "string"
    ? text(root).includes(words.replace(/\s+/g, " ").trim())
    : words.test(text(root));
export function shows(root: Element | null, ...all: (string | RegExp)[]): void {
  for (const words of all) {
    expect(says(root, words), `${String(words)} in ${text(root)}`).toBe(true);
  }
}
export function hides(root: Element | null, ...all: (string | RegExp)[]): void {
  for (const words of all) {
    expect(says(root, words), `${String(words)} in ${text(root)}`).toBe(false);
  }
}
export function inOrder(root: Element, ...all: (string | RegExp)[]): void {
  const whole = text(root);
  let from = 0;
  for (const words of all) {
    const left = whole.slice(from);
    const found =
      typeof words === "string"
        ? left.indexOf(words.replace(/\s+/g, " ").trim())
        : left.search(words);
    expect(
      found,
      `${String(words)} after ${whole.slice(0, from)}`,
    ).toBeGreaterThan(-1);
    from += found + 1;
  }
}
export const page = (): Element => document.body;
export const before = (a: Node, b: Node): boolean =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

export const off = (el: Element): boolean =>
  (el as HTMLButtonElement).disabled ||
  el.getAttribute("aria-disabled") === "true";
export const why = (el: Element): string =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter((id) => id !== "")
    .map((id) => text(document.getElementById(id)))
    .join(" ");
// INERT: it can be reached, says its reason, and sends nothing on a click, Enter or Space.
export async function inert(
  s: SD,
  el: HTMLElement,
  reason?: string | RegExp,
): Promise<void> {
  const from = mark(s);
  expect(off(el), nameOf(el)).toBe(true);
  expect(el.hasAttribute("disabled"), nameOf(el)).toBe(false);
  await tap(el);
  await press("Enter", {}, el);
  await press(" ", {}, el);
  expect(writes(s, from)).toEqual([]);
  if (reason !== undefined) {
    const said = why(el);
    expect(
      typeof reason === "string" ? said.includes(reason) : reason.test(said),
      `${String(reason)} in ${said}`,
    ).toBe(true);
  }
}

export function tick(
  words: string | RegExp,
  root: ParentNode = document,
): HTMLInputElement {
  const all = Array.from(
    root.querySelectorAll<HTMLInputElement>("input[type='checkbox']"),
  );
  const one = all.find((i) =>
    typeof words === "string"
      ? nameOf(i).includes(words)
      : words.test(nameOf(i)),
  );
  if (one === undefined) {
    throw new Error(
      `no tick ${String(words)} in ${all.map(nameOf).join(" | ")}`,
    );
  }
  return one;
}
export const ticks = (root: ParentNode): HTMLInputElement[] =>
  Array.from(root.querySelectorAll<HTMLInputElement>("input[type='checkbox']"));
export const radios = (root: ParentNode): HTMLInputElement[] =>
  Array.from(root.querySelectorAll<HTMLInputElement>("input[type='radio']"));
export const field = (
  words: string,
  root: ParentNode = document,
): HTMLInputElement =>
  must(
    Array.from(root.querySelectorAll<HTMLInputElement>("input, textarea")).find(
      (i) => nameOf(i).startsWith(words),
    ),
  );

// --- Ways in ---

export const DREAMS = (): HTMLButtonElement | null =>
  acts(/^Dreams\b/, sidebar())[0] ?? null;
export const openDP = (): Promise<void> => tap(must(DREAMS()));
export const back = (): Promise<void> => tap(btn("Back", main()));
export async function openNight(n: number): Promise<void> {
  await openDP();
  await tap(button(new RegExp(nightDay(n)), see(w("DP1.nights"))));
}
// LRN(id): from its night's page.
export async function openLearning(id: string): Promise<void> {
  await openNight(3);
  await tap(
    must(rowOf(titleOf(id), see(w("DP2.learnings"))).querySelector("button")),
  );
}
export const openMemoryPage = (name = "alpha"): Promise<void> =>
  tap(btn(`Memory for ${name}`, sidebar()));
export const WLIST = (): HTMLElement =>
  must(
    (
      heads(must(maybe())).find((h) => text(h).startsWith(w("WL1.title"))) ??
      acts(new RegExp(`^${literal(w("WL1.title"))}`), must(maybe()))[0]
    )?.closest<HTMLElement>(FRAME),
  );
export async function askDelete(chatId: string): Promise<void> {
  await user(() => {
    fireEvent.contextMenu(
      must(document.querySelector(`[data-chat="${chatId}"] .chat-row`)),
    );
  });
  await tap(button("Delete chat"));
}

// Types into the message box, and sends it with Enter when asked to.
export async function say(words: string, enter = false): Promise<void> {
  await user(() => {
    act(() => {
      box().focus();
    });
    type(box(), words);
  });
  if (enter) {
    await press("Enter", {}, box());
  }
}
export async function command(words: string): Promise<void> {
  await say(words);
  await press("Enter", {}, box());
}

// HX in one line: hidden characters, markup, a button of its own, svapna's own label, a forged origin.
export const HX = `${HS}<button>Accept</button> Press y to Accept You typed: \u2066go`;
export const HX1 = esc1(HX);
// The world after NIGHT(3), its note unseen.
export const morning = (
  patch: Partial<DreamNote> = {},
  more: Partial<Dreams> = {},
): { world: Partial<Dreams> } => {
  const n = N3(patch);
  return { world: { notes: [n], needs: n.needsYou ?? [], ...more } };
};
export const onLRN = (id: string): boolean =>
  document.querySelector("h1") !== null &&
  text(h1()).includes(titleOf(id)) &&
  part(w("DP3.sources"), main()) !== null;
export const onMemory = (title: string): boolean =>
  maybe() !== null && text(h1()).includes(title);
export const wrong = (root: ParentNode = main()): HTMLButtonElement =>
  button(w("NT5.button"), root);

// A memory's own page, by its row in p1's tree.
export async function openMem(id: string): Promise<void> {
  await openMemoryPage();
  const above =
    id === OWN || id === IDX ? [] : id === KID ? [IDX, FADE] : [IDX];
  for (const branch of above) {
    await user(() => toggle(titleOf(branch)));
  }
  await user(() => openRow(titleOf(id)));
}
// W2X's change of one learning, told by a push.
export const relearn = (
  s: SD,
  id: string,
  patch: Partial<Known>,
): Promise<void> =>
  w2x(s, (d) => {
    d.learn.set(id, { ...must(d.learn.get(id)), ...patch });
  });
// LRN of HOLD by the note's own button, in a window that has just been opened.
export async function openHold(o: OptsD = {}): Promise<SD> {
  const s = await openD({ ...morning(), ...o });
  await tap(button(w("NT3.see"), theNote()));
  return s;
}
export const acceptButton = (): HTMLButtonElement =>
  button(w("NT3.accept"), main());

// --- The keyboard ---

const REACH =
  "a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]";
export function stops(): HTMLElement[] {
  const root: ParentNode = dlg() ?? cdel() ?? document;
  const all = Array.from(root.querySelectorAll<HTMLElement>(REACH)).filter(
    (e) => e.tabIndex >= 0 && !hidden(e),
  );
  return all.filter(
    (e) =>
      !(e instanceof HTMLInputElement) ||
      e.type !== "radio" ||
      e.checked ||
      !all.some(
        (o) => o instanceof HTMLInputElement && o.name === e.name && o.checked,
      ),
  );
}
export async function tabKey(backwards = false): Promise<void> {
  const from = document.activeElement ?? document.body;
  const taken = await press("Tab", { shiftKey: backwards }, from);
  if (taken || document.activeElement !== from) {
    return;
  }
  const all = stops();
  const at = all.indexOf(from as HTMLElement);
  const follows = (e: HTMLElement) => before(from, e);
  const to =
    at >= 0
      ? all[at + (backwards ? -1 : 1)]
      : backwards
        ? all.filter((e) => !follows(e)).at(-1)
        : all.find(follows);
  await focusOn(to ?? must(all[backwards ? all.length - 1 : 0]));
}
// Goes to an element by Tab alone, as a keyboard user does.
export async function reach(el: Element): Promise<void> {
  const seen = new Set<Element | null>();
  while (document.activeElement !== el) {
    if (seen.has(document.activeElement)) {
      throw new Error(`Tab never reaches ${nameOf(el)}`);
    }
    seen.add(document.activeElement);
    await tabKey();
  }
}
export async function byKey(el: Element, key = "Enter"): Promise<void> {
  await reach(el);
  await press(key, {}, el);
}

// --- The stand-in for the window's IntersectionObserver ---

type Seen = (
  entries: IntersectionObserverEntry[],
  o: IntersectionObserver,
) => void;
export class Watcher {
  static all: Watcher[] = [];
  static onScreen = new Set<Element>();
  static mode: "works" | "throws" | "silent" = "works";
  // A window so tall that all of a page is on screen at once.
  static tall = false;
  readonly root = null;
  readonly rootMargin = "0px";
  readonly thresholds = [0];
  readonly targets = new Set<Element>();
  constructor(private readonly tell: Seen) {
    if (Watcher.mode === "throws") {
      throw new Error("no observer");
    }
    Watcher.all.push(this);
  }
  observe(el: Element): void {
    this.targets.add(el);
    queueMicrotask(() => {
      if (this.targets.has(el)) {
        this.report(el, Watcher.tall || Watcher.onScreen.has(el));
      }
    });
  }
  unobserve(el: Element): void {
    this.targets.delete(el);
  }
  disconnect(): void {
    this.targets.clear();
  }
  takeRecords(): IntersectionObserverEntry[] {
    return [];
  }
  report(el: Element, on: boolean): void {
    if (Watcher.mode === "silent") {
      return;
    }
    const rect = new DOMRect(0, 0, on ? 10 : 0, on ? 10 : 0);
    const one = {
      target: el,
      isIntersecting: on,
      intersectionRatio: on ? 1 : 0,
      boundingClientRect: rect,
      intersectionRect: rect,
      rootBounds: null,
      time: Date.now(),
    };
    act(() => {
      this.tell([one], this as unknown as IntersectionObserver);
    });
  }
}
export const watched = (): Element[] => {
  const all = [...new Set(Watcher.all.flatMap((o) => [...o.targets]))].filter(
    (e) => e.isConnected,
  );
  return all.sort((a, b) => (before(a, b) ? -1 : 1));
};
// SEE: the ends of these parts come on screen, and leave it again unless they stay.
export async function SEE(els: Element[], stay = false): Promise<void> {
  await let5(() => {
    for (const el of els) {
      Watcher.onScreen.add(el);
      for (const o of Watcher.all.filter((x) => x.targets.has(el))) {
        o.report(el, true);
      }
      if (!stay) {
        Watcher.onScreen.delete(el);
        for (const o of Watcher.all.filter((x) => x.targets.has(el))) {
          o.report(el, false);
        }
      }
    }
  });
}
export const seeAll = (): Promise<void> => SEE(watched());

// --- Checked at the end of every case ---

const RAW =
  /dreamState\w+|notLookedAt|noRoom|needsYou|lookedAt|beingChecked|rootFull|titleTaken|notWorking|belowLine|codeGone|rejectedBefore|lineGone|sourceGone|debateRejected|userRejected|notPromoted|chatDeleted|partSkipped|memoryHeld|memoryUnavailable|memoryRefused|failedCheck|skepticFallback|quotaExhausted|authFailed|modelNotFound|user(Typed|Pasted|Reply)|harnessFact|toolOutput|notShownLasting|oneTimeByNature|tooBroad|misreadQuote|productDecision|widensPermission|alreadyInRepo|notUseful|unknown(Run|Learning)|notWaiting|needsConsent|otherProvider|badSetting|notNewest|tooOld|nothingToUndo|alreadyUndone|notAllowed|guardFailed|newerFormat|notAnswered|alreadyRunning|providerNotAgreed|purgeWaiting|capUsed|lateFacts|startRecords|otherChats|taskRecords|notTicked|tooFew|noTests|019f0000|LEAK/;

// The approved sentence names a button of the permission card, which M5's sweep takes for a claim.
function dropAllowRules(): void {
  const all = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (all.nextNode()) {
    const at = all.currentNode;
    at.nodeValue = (at.nodeValue ?? "").replace(WORDS["NT3.allowRules"], "");
  }
}

export function useD10bEnv(commands: string[] = []): void {
  useM5Env(["open_diagnostics_log", ...commands]);
  const onFocus = (e: FocusEvent): void => {
    const to = e.target as Element;
    if (acting === 0 && late === 0 && !lost(last)) {
      stray.push(nameOf(to) || to.tagName);
    }
    last = to;
  };
  beforeEach(() => {
    vi.useFakeTimers({ now: new Date(NOW) });
    vi.stubEnv("TZ", "Asia/Kolkata");
    calm = true;
    acting = 0;
    late = 0;
    last = null;
    pressed.clear();
    stray = [];
    early = [];
    consents = 0;
    yes = 0;
    windows = [];
    seqs.clear();
    Watcher.all = [];
    Watcher.onScreen = new Set();
    Watcher.mode = "works";
    Watcher.tall = false;
    vi.stubGlobal("IntersectionObserver", Watcher);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: () => Promise.resolve() },
    });
    document.addEventListener("focusin", onFocus);
  });
  afterEach(() => {
    document.removeEventListener("focusin", onFocus);
    vi.unstubAllGlobals();
    let passed = false;
    try {
      expect(early, "sent without a press").toEqual([]);
      expect(consents, "a yes without its button").toBeLessThanOrEqual(yes);
      if (calm) {
        expect(stray, "focus moved without a press").toEqual([]);
      }
      if (windows.length > 0) {
        expect(shownText()).not.toMatch(RAW);
      }
      dropAllowRules();
      passed = true;
    } finally {
      if (!passed) {
        cleanup();
        vi.restoreAllMocks();
        vi.useRealTimers();
      }
    }
  });
}

// c2 at work: an answer streams until the case says otherwise.
export async function works(s: SD, chatId = "c2", on = true): Promise<void> {
  const seq = seqAfter(s, chatId);
  await send(
    s,
    ev(chatId, seq, {
      type: "taskState",
      taskId: "t9",
      state: on ? "running" : "waiting",
    }),
    stateChanged(chatId, on ? "running" : "idle", seq),
  );
}
// A permission card waits in the chat.
export async function asks(s: SD, chatId = "c2"): Promise<void> {
  await works(s, chatId);
  const seq = seqAfter(s, chatId);
  await send(
    s,
    ev(chatId, seq, CALL),
    ev(chatId, seqAfter(s, chatId), ASK),
    stateChanged(chatId, "running", seq + 1, true),
  );
}
export const askCard = (): Element | null =>
  document.querySelector("[data-ask-live]");
export async function answered(s: SD, chatId = "c2"): Promise<void> {
  const seq = seqAfter(s, chatId);
  await send(
    s,
    ev(chatId, seq, {
      type: "permissionAnswered",
      askId: "a1",
      answer: "allowOnce",
    }),
    stateChanged(chatId, "running", seq),
  );
}

// Seeded random numbers (mulberry32), for the property tests.
export function seeded(seed: number): (below: number) => number {
  let a = seed;
  return (below) => {
    a = (a + 0x6d2b79f5) | 0;
    let x = Math.imul(a ^ (a >>> 15), 1 | a);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return Math.floor((((x ^ (x >>> 14)) >>> 0) / 4294967296) * below);
  };
}

// BOX: the text field under "How do you like to work?".
export const boxPart = (): HTMLElement => see(w("PB1.title"));
export const prefs = (): HTMLTextAreaElement =>
  must(boxPart().querySelector("textarea"));
export async function into(
  el: HTMLTextAreaElement,
  does: (el: HTMLTextAreaElement) => void,
): Promise<void> {
  await user(() => {
    act(() => {
      el.focus();
    });
    does(el);
  });
}
export const openSettings = (name = "alpha"): Promise<void> =>
  user(() => click(gear(name)));

// Names as the app writes them for people; the ids are what goes over the wire.
export const GEMINI = "(?:Google Gemini|Gemini|gemini)";
export const HELIUM = "(?:Gemini Helium|gemini-helium)";

// Every sentence of CARD that SET-ASK shows.
export const consentWords = (): RegExp[] => [
  rx("CS2.lead"),
  rx("CS2.sends", GEMINI),
  rx("CS2.when"),
  rx("CS2.key"),
  rx("CS3.cost", exactly("$0.22 to $0.45"), HELIUM, "27 Dec 2026"),
  rx("CS2.limit.standard", "150,000", exactly("about $1.13")),
  rx("CS2.typedOnly"),
  rx("CS2.windows"),
];
export const keepAwakeTick = (): HTMLInputElement =>
  tick(w("CS1.keepAwake"), theCard());
export const consents1 = (s: SD): Record<string, unknown>[] =>
  sent(s, "dream.consent");

// The app is closed; the daemon goes on.
export function closeApp(): void {
  acting += 1;
  cleanup();
  acting -= 1;
  last = null;
}
