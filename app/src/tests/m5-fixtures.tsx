// M5 fixtures, builders and shared checks (m5-memory-view-tests.md "Conventions", "Harness additions", "Fixtures"); expected words come from m5-copy.ts.
import { act, cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { DiffEntry } from "../generated/DiffEntry";
import type { MemoryChatNotice } from "../generated/MemoryChatNotice";
import type { MemoryCodeRef } from "../generated/MemoryCodeRef";
import type { MemoryCount } from "../generated/MemoryCount";
import type { MemoryCountsResult } from "../generated/MemoryCountsResult";
import type { MemoryDeletedItem } from "../generated/MemoryDeletedItem";
import type { MemoryGraphResult } from "../generated/MemoryGraphResult";
import type { MemoryItem } from "../generated/MemoryItem";
import type { MemoryLink } from "../generated/MemoryLink";
import type { MemoryLinkedFrom } from "../generated/MemoryLinkedFrom";
import type { MemoryLive } from "../generated/MemoryLive";
import type { MemoryNode } from "../generated/MemoryNode";
import type { MemoryOutsideChangeResult } from "../generated/MemoryOutsideChangeResult";
import type { MemoryOutsideEntry } from "../generated/MemoryOutsideEntry";
import type { MemoryOutsideFileResult } from "../generated/MemoryOutsideFileResult";
import type { MemoryProblem } from "../generated/MemoryProblem";
import type { MemoryRefState } from "../generated/MemoryRefState";
import type { MemoryScope } from "../generated/MemoryScope";
import type { MemoryScopeInfo } from "../generated/MemoryScopeInfo";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { MemoryVersion } from "../generated/MemoryVersion";
import type { AllowedMethod } from "../relay/types";
import { must, overclaims } from "./a4-fixtures";
import { type FakeRelay, RelayFailure, note, push, shownText } from "./harness";
import { type CopyId, c } from "./m5-copy";
import {
  type Opts,
  type Setup9,
  UP,
  o9Info,
  open9,
  text,
  useO9Env,
} from "./o9-fixtures";

export { must, push, text };

export const commit = (two: string): string => two.repeat(20);
export const C1 = commit("c1");
export const C2 = commit("c2");
export const C3 = commit("c3");
export const CX = commit("e4");
export const CY = commit("e5");

export const USER: MemoryScope = { kind: "user" };
export const project = (projectId: string): MemoryScope => ({
  kind: "project",
  projectId,
});
export const P1 = project("p1");
export const P2 = project("p2");
export const P3 = project("p3");
export const P4_ID = "0193f2c1-7a10-7c3e-9d52-0c6b1f2a9e44";
export const P4 = project(P4_ID);

export const U1 = "7k2m9qxa";
export const UH = "t5v6w7y8";
export const U2 = "p8d2r7wc";
export const H1 = "0d4vh8tr";
export const A1 = "9c3t6fyz";
export const A2 = "2b7n4kwe";
export const A3 = "5j8s1xhc";

export const HS =
  "a\u202Eb\u200Bc\u0007<b>x</b> [l](https://example.invalid) ![i](https://example.invalid/i.png)";
export const HL = `${HS}\nsecond\tpart\u{E0041}`;
export const HB = "para\u202Eone\n\n- item\u200B\n\n```\n\u2066x\n  two\n```\n";

const RANGES: [number, number][] = [
  [0x00, 0x08],
  [0x0b, 0x1f],
  [0x7f, 0x9f],
  [0xad, 0xad],
  [0x200b, 0x200f],
  [0x202a, 0x202e],
  [0x2060, 0x2069],
  [0xfeff, 0xfeff],
  [0xe0000, 0xe007f],
];
const unseen = (ch: string): boolean => {
  const at = ch.codePointAt(0) ?? 0;
  return RANGES.some(([from, to]) => at >= from && at <= to);
};
const mark = (ch: string): string =>
  `<U+${(ch.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}>`;

// P2.6 P2 and ES2 for the characters these cases use, written apart from escape.ts.
export const esc = (s: string): string =>
  Array.from(s)
    .map((ch) => (unseen(ch) ? mark(ch) : ch))
    .join("");
export const esc1 = (s: string): string =>
  esc(s).replaceAll("\n", mark("\n")).replaceAll("\t", mark("\t"));

export const open = (...ids: string[]): MemoryLink[] =>
  ids.map((to) => ({ to, rel: "open" }));
export const conflicts = (...ids: string[]): MemoryLink[] =>
  ids.map((to) => ({ to, rel: "conflicts" }));

export function item(
  id: string,
  title: string,
  patch: Partial<MemoryItem> = {},
): MemoryItem {
  return {
    id,
    scope: P1,
    title,
    kind: "projectConvention",
    links: [],
    pinned: false,
    protected: false,
    codeRefCount: 0,
    ...patch,
  };
}

export const ITEMS: Record<string, MemoryItem> = {
  [U1]: item(U1, "Plain words in docs", {
    scope: USER,
    kind: "userPreference",
    pinned: true,
    protected: true,
  }),
  [UH]: item(UH, "Writing", { scope: USER, kind: "index", links: open(U2) }),
  [U2]: item(U2, "Commit message style", {
    scope: USER,
    kind: "userPreference",
  }),
  [H1]: item(H1, "Testing", { kind: "index", links: open(A2, A3) }),
  [A1]: item(A1, "Use pnpm, never npm", {
    links: [...open(UH), ...conflicts(A2)],
    codeRefCount: 2,
  }),
  [A2]: item(A2, "Snapshot tests need a flag", {
    links: open(A3, H1),
    pinned: true,
  }),
  [A3]: item(A3, "CI runs on Windows", { kind: "projectPointer" }),
};

const known = (id: string): MemoryItem => must(ITEMS[id]);
export const titleOf = (id: string): string => known(id).title;

export function graph(
  scope: MemoryScope,
  root: MemoryLink[],
  items: MemoryItem[],
  linked: MemoryItem[] = [],
): MemoryGraphResult {
  return { scope, root, items, linked };
}

export const USER_GRAPH = graph(USER, open(UH, U1), [U1, U2, UH].map(known));
export const P1_GRAPH = graph(
  P1,
  open(H1, A1, U1),
  [A1, A2, A3, H1].map(known),
  [U1, U2, UH].map(known),
);

export const REFS: MemoryCodeRef[] = [
  { path: "package.json", branch: "main", commit: `9d36957${"a".repeat(33)}` },
  {
    path: "scripts/ci.ps1",
    symbol: "Run-Tests",
    branch: "main",
    commit: `9d36957${"b".repeat(33)}`,
  },
];

export function node(id: string, patch: Partial<MemoryNode> = {}): MemoryNode {
  const { codeRefCount, ...of } = ITEMS[id] ?? item(id, `Memory ${id}`);
  return {
    ...of,
    summary: `Summary of ${id}.`,
    openWhen: `Hint of ${id}.`,
    codeRefs: codeRefCount > 0 ? REFS : [],
    author: "user",
    created: "2026-12-01T03:15:00Z",
    updated: "2026-12-04T22:40:00Z",
    evidence: [],
    body: `Text of ${id}.\n`,
    ...(id === A1
      ? {
          summary: "Installs run through pnpm.",
          openWhen: "Before installing a package.",
          body: "Use pnpm for every install.\n",
        }
      : {}),
    ...patch,
  };
}

export const NFULL = node(A1, {
  author: "dream",
  model: "example-model",
  dreamLogic: "logic-7",
  evidence: [
    {
      date: "2026-11-30",
      hash: "f".repeat(64),
      source: "userTyped",
      projectId: "p1",
      snippet: "please use pnpm",
    },
  ],
});

export function version(
  two: string,
  patch: Partial<MemoryVersion> = {},
): MemoryVersion {
  return {
    commit: commit(two),
    at: "2026-12-04T22:40:00Z",
    actor: "user",
    action: "edit",
    own: true,
    outside: false,
    state: "present",
    ...patch,
  };
}

export const HISTORY: MemoryVersion[] = [
  version("a2"),
  version("a1", { action: "create", at: "2026-12-01T03:15:00Z" }),
];

export const at = (commitId: string): MemoryLive => ({
  kind: "at",
  commit: commitId,
});

const FLAGS = { canRevert: false, canAcknowledge: false, canStartFresh: false };
export const HOME = "C:\\tmp\\home";

export const OK = (commitId: string): MemoryStatus => ({
  state: "ok",
  commit: commitId,
  ...FLAGS,
});
export const HELD: MemoryStatus = {
  state: "held",
  commit: C1,
  live: at(CX),
  canRevert: true,
  canAcknowledge: true,
  canStartFresh: false,
};
export const HELD0: MemoryStatus = {
  state: "held",
  live: at(CX),
  canRevert: false,
  canAcknowledge: true,
  canStartFresh: true,
  dataFolder: HOME,
};
export const HABS: MemoryStatus = {
  ...HELD,
  live: { kind: "absent" },
  canAcknowledge: false,
};
export const HFOR: MemoryStatus = {
  ...HELD,
  live: { kind: "foreign" },
  canAcknowledge: false,
};
export const START: MemoryStatus = { state: "starting", ...FLAGS };

export function UNAV(
  kind: string,
  reason: object = {},
  patch: Partial<MemoryStatus> = {},
): MemoryStatus {
  const git = kind === "gitMissing" || kind === "gitTooOld";
  return {
    state: "unavailable",
    reason: { kind, ...reason } as NonNullable<MemoryStatus["reason"]>,
    ...FLAGS,
    ...(git ? {} : { canStartFresh: true, dataFolder: HOME }),
    ...patch,
  };
}

export const REASONS = [
  "gitMissing",
  "gitTooOld",
  "guardFailed",
  "repoMissing",
  "newerFormat",
  "corruptObject",
  "readerFailed",
  "startCheckFailed",
  "ioFailed",
];

export const refuse = (reason: string, extra: object = {}): RelayFailure =>
  new RelayFailure(-32011, "LEAK", { reason, ...extra });
export const inside = (): RelayFailure => new RelayFailure(-32603, "LEAK");

export const pathOf = (scope: MemoryScope, name: string): string =>
  scope.kind === "user"
    ? `user/${name}`
    : `projects/${scope.projectId}/${name}`;

export function file(
  change: MemoryOutsideEntry["change"],
  scope: MemoryScope,
  id: string,
  title: string | null,
  patch: Partial<MemoryOutsideEntry> = {},
): MemoryOutsideEntry {
  return {
    path: pathOf(scope, `nodes/${id}.md`),
    change,
    what: "memory",
    scope,
    id,
    ...(title === null ? {} : { title }),
    ...patch,
  };
}

export const OCH_A: MemoryOutsideEntry[] = [
  file("removed", USER, U1, titleOf(U1)),
  file("changed", P1, A1, titleOf(A1)),
  file("added", P1, "8w4k2m6n", "Where the deploy script lives"),
  {
    path: pathOf(P1, "root.md"),
    change: "changed",
    what: "root",
    scope: P1,
    id: "root",
  },
  file("added", P1, "3f5g7h9j", "An old rule", {
    path: pathOf(P1, "deleted/3f5g7h9j.md"),
    what: "deletedEntry",
  }),
  file("added", P1, "6q8r2s4t", "Tried and set aside", {
    path: pathOf(P1, "bench/6q8r2s4t.md"),
    what: "bench",
  }),
];

export const files = (n: number, from = 0): MemoryOutsideEntry[] =>
  Array.from({ length: n }, (_, i) => {
    const id = String(i + from).padStart(8, "0");
    return file(
      "changed",
      i + from < 3 ? USER : P1,
      id,
      `Change ${String(i + from + 1)}`,
    );
  });

export function OCH(
  list: MemoryOutsideEntry[] = OCH_A,
  patch: Partial<MemoryOutsideChangeResult> = {},
): MemoryOutsideChangeResult {
  return {
    last: C1,
    live: at(CX),
    files: list,
    more: 0,
    unexpected: [],
    unexpectedMore: 0,
    ...patch,
  };
}

export function OFILE(
  entries: DiffEntry[] = [
    { op: "same", text: "kept line" },
    { op: "del", text: "old line" },
    { op: "add", text: "new line" },
  ],
  patch: Partial<MemoryOutsideFileResult> = {},
): MemoryOutsideFileResult {
  return {
    entries,
    cut: false,
    binary: false,
    lineEndingsOnly: false,
    ...patch,
  };
}

export function REF(
  id: string,
  index: number,
  patch: Partial<MemoryRefState> = {},
): MemoryRefState {
  return {
    id,
    index,
    atCommit: "present",
    atTip: "present",
    symbol: index === 1 ? "present" : "none",
    tip: 0,
    stale: false,
    commitGone: false,
    ...patch,
  };
}

export const TIPS = [{ ref: "refs/heads/main", commit: commit("7a") }];

export function PROB(
  code: string,
  patch: Partial<MemoryProblem> = {},
): MemoryProblem {
  return {
    code: code as MemoryProblem["code"],
    path: pathOf(P1, `nodes/${A1}.md`),
    ...patch,
  };
}

// The daemon's side of memory: what each method answers now, edited by a case as it goes.
export interface World {
  status: MemoryStatus;
  graphs: Map<string, MemoryGraphResult>;
  scopes: MemoryScopeInfo[];
  scopesMore: number;
  nodes: Map<string, MemoryNode>;
  linkedFrom: Map<string, MemoryLinkedFrom[]>;
  linkedFromMore: number;
  history: MemoryVersion[];
  historyMore: boolean;
  version: MemoryNode;
  deleted: MemoryDeletedItem[];
  deletedMore: boolean;
  refs: MemoryRefState[];
  tips: typeof TIPS;
  change: MemoryOutsideChangeResult;
  diff: (path: string, skip: number) => MemoryOutsideFileResult;
  problems: MemoryProblem[];
  problemsMore: number;
  counts: Map<string, MemoryCountsResult>;
  notices: Map<string, MemoryChatNotice[]>;
  noticesMore: number;
}

export const COUNT = (
  id: string,
  patch: Partial<MemoryCount> = {},
): MemoryCount => ({
  id,
  shown: 0,
  listed: 0,
  opened: 0,
  declared: 0,
  ...patch,
});

export const COUNTS = (
  tasks: number,
  ...items: MemoryCount[]
): MemoryCountsResult => ({ tasks, items });

export const keyOf = (scope: MemoryScope) =>
  scope.kind === "user" ? "" : scope.projectId;

export type Answer = (p: Record<string, unknown>) => unknown;
type Answer5 = (m: AllowedMethod, p: Record<string, unknown>) => unknown;

export type S5 = Setup9 & {
  w: World;
  most: () => number;
  asked: () => number;
  answer: Answer5;
  setGraph: (g: MemoryGraphResult) => void;
};

export const WRITES: readonly AllowedMethod[] = [
  "memory.create",
  "memory.edit",
  "memory.pin",
  "memory.relink",
  "memory.group",
  "memory.delete",
  "memory.restore",
  "memory.acknowledge",
  "memory.revert",
  "memory.startFresh",
  "memory.recheck",
];

function freshWorld(): World {
  return {
    status: OK(C1),
    graphs: new Map([
      ["", USER_GRAPH],
      ["p1", P1_GRAPH],
      ["p2", graph(P2, [], [])],
      [
        "p3",
        graph(P3, open("4g6h8j2k", "5m7n9p3q"), [
          item("4g6h8j2k", "Gamma one", { scope: P3 }),
          item("5m7n9p3q", "Gamma two", { scope: P3 }),
        ]),
      ],
      [P4_ID, graph(P4, [], [])],
    ]),
    scopes: [
      { scope: USER, memories: 3, deleted: 0 },
      { scope: P1, projectPath: "C:\\work\\alpha", memories: 4, deleted: 0 },
      { scope: P2, projectPath: "C:\\work\\beta", memories: 0, deleted: 0 },
      { scope: P3, projectPath: "C:\\work\\gamma", memories: 2, deleted: 0 },
      { scope: P4, memories: 0, deleted: 1 },
    ],
    scopesMore: 0,
    nodes: new Map(),
    linkedFrom: new Map(),
    linkedFromMore: 0,
    history: HISTORY,
    historyMore: false,
    version: node(A1, { body: "Use npm.\n" }),
    deleted: [
      { id: "3f5g7h9j", title: "An old rule", deleted: "2026-12-03T10:00:00Z" },
      { id: "6q8r2s4t", title: "Another one", deleted: "2026-12-02T10:00:00Z" },
    ],
    deletedMore: false,
    refs: [REF(A1, 0), REF(A1, 1)],
    tips: TIPS,
    change: OCH(),
    diff: () => OFILE(),
    problems: [],
    problemsMore: 0,
    counts: new Map(),
    notices: new Map(),
    noticesMore: 0,
  };
}

export function linksTo(w: World, id: string): MemoryLinkedFrom[] {
  const all: MemoryLinkedFrom[] = [];
  for (const g of w.graphs.values()) {
    const path = w.scopes.find(
      (s) => keyOf(s.scope) === keyOf(g.scope),
    )?.projectPath;
    const from = (at1: string, title?: string) =>
      ({
        scope: g.scope,
        id: at1,
        ...(title === undefined ? {} : { title }),
        ...(typeof path === "string" ? { projectPath: path } : {}),
      }) as MemoryLinkedFrom["from"];
    for (const l of g.root.filter((r) => r.to === id)) {
      all.push({ from: from("root"), rel: l.rel });
    }
    for (const i of g.items) {
      for (const l of i.links.filter((r) => r.to === id)) {
        all.push({ from: from(i.id, i.title), rel: l.rel });
      }
    }
  }
  return all;
}

export function nodeOf(w: World, id: string): MemoryNode {
  const known1 = [...w.graphs.values()]
    .flatMap((g) => g.items)
    .find((i) => i.id === id);
  if (known1 === undefined) {
    return node(id);
  }
  const { scope, title, kind, links, pinned } = known1;
  return node(id, { scope, title, kind, links, pinned });
}

let worlds: S5[] = [];
let unasked: string[] = [];
let acting = false;

export interface Opts5 extends Omit<Opts, "configure"> {
  status?: MemoryStatus;
  world?: Partial<World>;
  more?: (w: World, fr: FakeRelay) => Partial<Record<AllowedMethod, Answer>>;
}

// The window with chats c1 (no task), c2 and c3, and memory as `status` says.
export async function open5(o: Opts5 = {}): Promise<S5> {
  const { status, world, more, ...others } = o;
  const w: World = { ...freshWorld(), ...world };
  w.status = status ?? w.status;
  let pending = 0;
  let most = 0;
  let asked = 0;
  const answers = new Map<string, Answer>();
  const base = await open9({
    ...others,
    configure: (fr) => {
      const on = (m: AllowedMethod, does: Answer) => {
        answers.set(m, does);
        fr.on(m, does);
      };
      const now = () =>
        typeof w.status.commit === "string" ? { commit: w.status.commit } : {};
      const scopeOf = (p: Record<string, unknown>) =>
        keyOf(p.scope as MemoryScope);
      on("memory.getStatus", () => w.status);
      on("memory.scopes", () => ({
        ...now(),
        scopes: w.scopes,
        more: w.scopesMore,
      }));
      on("memory.graph", (p) => ({
        ...now(),
        ...must(w.graphs.get(scopeOf(p))),
      }));
      on("memory.node", (p) => {
        const id = p.id as string;
        if (
          w.deleted.some((one) => one.id === id) &&
          ![...w.graphs.values()].some((g) => g.items.some((i) => i.id === id))
        ) {
          throw refuse("deletedMemory");
        }
        return {
          ...now(),
          node: w.nodes.get(id) ?? nodeOf(w, id),
          linkedFrom: w.linkedFrom.get(id) ?? linksTo(w, id),
          linkedFromMore: w.linkedFromMore,
        };
      });
      on("memory.history", () => ({
        ...now(),
        versions: w.history,
        more: w.historyMore,
      }));
      on("memory.version", (p) => ({
        ...now(),
        node: { ...w.version, id: p.id as string },
      }));
      on("memory.deleted", (p) => ({
        ...now(),
        items:
          p.id === undefined
            ? w.deleted
            : w.deleted.filter((i) => i.id === p.id),
        more: p.id === undefined && w.deletedMore,
      }));
      on("memory.checkCodeRefs", (p) => ({
        ...now(),
        refs: w.refs.filter((r) => p.id === undefined || r.id === p.id),
        tips: w.tips,
      }));
      on("memory.cancelCheck", () => ({}));
      on("memory.counts", (p) => w.counts.get(scopeOf(p)) ?? COUNTS(0));
      on("memory.chatNotices", (p) => ({
        notices: w.notices.get(p.chatId as string) ?? [],
        more: w.noticesMore,
      }));
      on("memory.outsideChange", () => w.change);
      on("memory.outsideFile", (p) =>
        w.diff(p.path as string, (p.skip as number | undefined) ?? 0),
      );
      on("memory.checkOutside", () => ({
        problems: w.problems,
        more: w.problemsMore,
      }));
      on("memory.acknowledge", () => (w.status = OK(CX)));
      on("memory.revert", () => (w.status = OK(C1)));
      on("memory.startFresh", () => {
        w.graphs.set("", graph(USER, [], []));
        w.scopes = [{ scope: USER, memories: 0, deleted: 0 }];
        return (w.status = OK(C2));
      });
      on("memory.recheck", () => w.status);
      for (const [m, does] of Object.entries(more?.(w, fr) ?? {})) {
        on(m as AllowedMethod, does);
      }
      const send = fr.daemonRequest.bind(fr);
      fr.daemonRequest = async (method, params) => {
        if ((WRITES as readonly string[]).includes(method) && !acting) {
          unasked.push(method);
        }
        if (!method.startsWith("memory.")) {
          return send(method, params);
        }
        asked += 1;
        if (asked > 600) {
          return new Promise(() => undefined);
        }
        pending += 1;
        most = Math.max(most, pending);
        try {
          return await send(method, params);
        } finally {
          pending -= 1;
        }
      };
    },
  });
  const s: S5 = {
    ...base,
    w,
    most: () => most,
    asked: () => asked,
    answer: (m, p) => must(answers.get(m))(p),
    setGraph: (g) => {
      w.graphs.set(keyOf(g.scope), g);
    },
  };
  worlds.push(s);
  await stat(s, w.status);
  forget();
  return s;
}

const heard: { polite: boolean; text: string }[] = [];
const last = { polite: "", assertive: "" };

function listen(): void {
  for (const name of ["polite", "assertive"] as const) {
    const said =
      document.querySelector(`[aria-live="${name}"]`)?.textContent ?? "";
    if (said !== last[name]) {
      last[name] = said;
      if (said !== "") {
        heard.push({
          polite: name === "polite",
          text: said.replace(/\u00a0$/, ""),
        });
      }
    }
  }
}

// Every text the polite or the assertive region got, in order, since the case last forgot them.
export const POLITE = (): string[] =>
  heard.filter((h) => h.polite).map((h) => h.text);
export const ASSERT = (): string[] =>
  heard.filter((h) => !h.polite).map((h) => h.text);
export function forget(): void {
  heard.length = 0;
}

// One promise step at a time, each drawn, so nothing announced in between is missed; ends once nothing more is sent.
export async function rest(): Promise<void> {
  const calls = () => worlds.reduce((n, s) => n + s.fr.calls.length, 0);
  let quiet = 0;
  let seen = calls();
  while (quiet < 25) {
    await act(async () => {
      await Promise.resolve();
    });
    listen();
    quiet = calls() === seen ? quiet + 1 : 0;
    seen = calls();
  }
}

export async function user(does: () => void | Promise<void>): Promise<void> {
  acting = true;
  try {
    await does();
  } finally {
    acting = false;
  }
  listen();
  await rest();
}

export const tap = (el: Element): Promise<void> =>
  user(() => {
    act(() => {
      (el as HTMLElement).click();
    });
  });

export async function press(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<boolean> {
  let kept = true;
  await user(() => {
    act(() => {
      kept = fireEvent.keyDown(target, { key: k, ...init });
      if (
        kept &&
        k === "Enter" &&
        target instanceof HTMLButtonElement &&
        !target.disabled
      ) {
        target.click();
      }
      if (init.repeat !== true) {
        fireEvent.keyUp(target, { key: k, ...init });
      }
    });
  });
  return !kept;
}

export async function write(el: Element, value: string): Promise<void> {
  await user(() => {
    act(() => {
      fireEvent.change(el, { target: { value } });
    });
  });
}

export function focus(el: Element | null): void {
  act(() => {
    (el as HTMLElement).focus();
  });
}

export async function let5(does: () => void): Promise<void> {
  act(does);
  listen();
  await rest();
}

const arrives = (s: S5, item: Parameters<typeof push>[1][number]) =>
  let5(() => {
    s.fr.push([item]);
  });

export async function stat(s: S5, status: MemoryStatus): Promise<void> {
  s.w.status = status;
  await arrives(s, note("memory.status", status));
}

export const drop = (s: S5): Promise<void> =>
  arrives(s, { kind: "connection", state: "reconnecting", detail: null });

export const reconnect = (s: S5): Promise<void> => arrives(s, UP);

// Holds the next call of a method; `release` gives it the world's answer, or the one it is told.
export function hold(s: S5, method: AllowedMethod) {
  const d = s.fr.hold(method);
  // A call that was never made leaves nobody to take the refusal; what was sent is the case's own check.
  d.promise.catch(() => undefined);
  const params = () => must(sent(s, method).at(-1));
  return {
    release: (value?: unknown) =>
      let5(() => {
        d.resolve(value ?? s.answer(method, params()));
      }),
    fail: (error: RelayFailure) =>
      let5(() => {
        d.reject(error);
      }),
  };
}

export const failing = (
  s: S5,
  method: AllowedMethod,
  e: RelayFailure,
): void => {
  s.fr.on(method, () => {
    throw e;
  });
};
export const working = (s: S5, method: AllowedMethod): void => {
  s.fr.on(method, (p) => s.answer(method, p));
};

export const sent = (s: S5, method: AllowedMethod): Record<string, unknown>[] =>
  s.fr.requests(method);

export const memoryCalls = (s: S5, from = 0): string[] =>
  s.fr.calls
    .slice(from)
    .map((call) => call.method ?? "")
    .filter((m) => m.startsWith("memory."));

export function nothingSent(s: S5): void {
  for (const m of WRITES) {
    expect(sent(s, m), m).toEqual([]);
  }
}

export const maybe = (): HTMLElement | null =>
  document.querySelector<HTMLElement>("section.memory");
export const memory = (): HTMLElement => must(maybe());
export const h1 = (): HTMLElement => must(memory().querySelector("h1"));

export const nameOf = (b: Element): string =>
  b.getAttribute("aria-label") ?? text(b);
export const named = (root: ParentNode, name: string): HTMLButtonElement[] =>
  Array.from(root.querySelectorAll("button")).filter((b) => nameOf(b) === name);
export function btn(
  name: string,
  root: ParentNode = memory(),
  n = 0,
): HTMLButtonElement {
  const b = named(root, name)[n];
  if (b === undefined) {
    throw new Error(`no button ${name}`);
  }
  return b;
}

export const sidebar = (): HTMLElement =>
  must(document.querySelector<HTMLElement>("nav.sidebar, .sidebar"));
export const MEM = (): HTMLButtonElement =>
  must(sidebar().querySelector<HTMLButtonElement>(".sidebar-foot button"));
export const MEMP = (name: string): HTMLButtonElement =>
  btn(c("PG-2", { name }), sidebar());

export const openUser = (): Promise<void> => tap(MEM());
export const openP = (name = "alpha"): Promise<void> => tap(MEMP(name));

export const rows = (): HTMLElement[] =>
  Array.from(memory().querySelectorAll<HTMLElement>('[role="treeitem"]'));
export const titleAt = (row1: Element): Element =>
  must(row1.querySelector(".memory-name"));
export const rowTitles = (): string[] =>
  rows().map((r) => titleAt(r).textContent);
export const row = (title: string, n = 0): HTMLElement => {
  const r = rows().filter((x) => titleAt(x).textContent === title)[n];
  if (r === undefined) {
    throw new Error(`no row ${title}`);
  }
  return r;
};
export const marksAt = (r: Element): string[] =>
  Array.from(
    must(r.querySelector(".tree-row")).querySelectorAll(".memory-mark"),
  ).map((m) => m.textContent);
export const toggle = (title: string, n = 0): Promise<void> =>
  tap(must(row(title, n).querySelector(".tree-toggle")));
export const openRow = (title: string, n = 0): Promise<void> =>
  tap(titleAt(row(title, n)));

// OPEN(id): from p1's list, through the branches above it.
export async function openMemory(id: string): Promise<void> {
  const above: Record<string, string[]> = {
    [A2]: [H1],
    [A3]: [H1],
    [UH]: [A1],
    [U2]: [A1, UH],
  };
  for (const branch of above[id] ?? []) {
    await toggle(titleOf(branch));
  }
  await openRow(titleOf(id));
}

export const card = (): HTMLElement =>
  must(memory().querySelector<HTMLElement>(".memory-outside"));
export const noCard = (): boolean =>
  document.querySelector(".memory-outside") === null;
export const bar = (): HTMLElement =>
  must(memory().querySelector<HTMLElement>(".save-bar"));
export const dlg = (): HTMLDialogElement | null =>
  document.querySelector<HTMLDialogElement>("dialog[open]");
export const accept = (): HTMLButtonElement =>
  must(card().querySelector<HTMLButtonElement>("[data-accept]"));
export const describedBy = (el: Element): string =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter((id) => id !== "")
    .map((id) => text(document.getElementById(id)))
    .join(" ");
// What stands beside Accept: the text its description names.
export const beside = (): string => describedBy(accept());
export const undo = (): HTMLButtonElement => btn(c("HC-19", {}, 1), bar());

export const cardFiles = (): HTMLElement[] =>
  Array.from(card().querySelectorAll<HTMLElement>(".memory-change"));
export const fileAt = (n: number): HTMLElement => must(cardFiles()[n]);
export const foldOf = (el: Element): HTMLButtonElement =>
  must(el.querySelector<HTMLButtonElement>("button[aria-expanded]"));
export const isOpen = (el: Element): boolean =>
  foldOf(el).getAttribute("aria-expanded") === "true";

const heads = (): Element[] =>
  Array.from(memory().querySelectorAll("h2, h2 + *, .memory-fold")).filter(
    (h) => h.tagName === "H2",
  );
export const labels = (): string[] => heads().map(text);
// The section under a heading of that name.
export function section(label: string): HTMLElement {
  const head = heads().find((h) => text(h) === label);
  if (head === undefined) {
    throw new Error(`no section ${label} in ${labels().join(", ")}`);
  }
  return must(head.closest<HTMLElement>("section"));
}

// The list under one of ND-6's headings.
export function links(at1: 0 | 1 | 2): HTMLElement[] {
  const head = must(
    Array.from(memory().querySelectorAll("h3")).find(
      (h) => text(h) === c("ND-6", {}, at1),
    ),
  );
  const list = (head.closest(".memory-section-head") ?? head)
    .nextElementSibling;
  return list?.tagName === "UL"
    ? (Array.from(list.children) as HTMLElement[])
    : [];
}

export function inOrder(root: Element, wanted: string[]): void {
  const all = text(root);
  let from = 0;
  for (const w of wanted) {
    const next = all.indexOf(w.replace(/\s+/g, " ").trim(), from);
    expect(next, `${w} after ${String(from)} in ${all}`).toBeGreaterThan(-1);
    from = next + w.length;
  }
}

export const has = (
  root: Element | null,
  id: CopyId,
  fill: Record<string, string | number> = {},
  at1 = 0,
): boolean => text(root).includes(c(id, fill, at1));

// A day, or a day and a time in the window's zone, as this machine's own settings write it.
export const dated = (at: string): string =>
  new Date(`${at.length > 10 ? at : `${at}T12:00`}:00Z`)
    .toLocaleString(undefined, {
      dateStyle: "medium",
      timeStyle: at.length > 10 ? "short" : undefined,
      timeZone: "UTC",
    })
    .replace(/\s+/g, " ");

export function shows(root: Element | null, ...words: string[]): void {
  for (const w of words) {
    expect(text(root)).toContain(w);
  }
}
export function hides(root: Element | null, ...words: string[]): void {
  for (const w of words) {
    expect(text(root)).not.toContain(w);
  }
}

export const off = (el: HTMLButtonElement): boolean =>
  el.disabled || el.getAttribute("aria-disabled") === "true";

// INERT: off, silent on click and Enter, with its reason in the element it names.
export async function inert(
  s: S5,
  el: HTMLButtonElement,
  reason: string,
): Promise<void> {
  const before = s.fr.calls.length;
  expect(off(el)).toBe(true);
  await tap(el);
  await press("Enter", {}, el);
  expect(s.fr.calls).toHaveLength(before);
  expect(describedBy(el)).toContain(reason);
}

export function plain(el: Element): void {
  expect(el.querySelectorAll("a, b, em, i, img, script, iframe")).toHaveLength(
    0,
  );
}

// T-M5-128, 129: the wire's names, and a refusal's own message, which are never shown.
const RAW =
  /LEAK|stale(Base|View|Change)|notHeld|noLast|notAllowed|(unknown|deleted)(Memory|Version|Path|Project)|bad(Parent|Entries|Body|Character|Ref\w+)|wouldOrphan|tooMany|checkFailed|outside(Unreadable|Newer)|secretsUnavailable|notReady|shuttingDown|git(Missing|TooOld|Failed)|guardFailed|repoMissing|newerFormat|corruptObject|readerFailed|startCheckFailed|ioFailed|readFailed|user(Preference|Typed|Pasted|Reply)|project(Convention|Pointer)|toolOutput|(commit|path|symbol)(Missing|Gone|OnFolder)|notCheckedYet|noCheckout|mismatched|notGit|timedOut|partialClone|noDefaultBranch|notLocal|codeRef[NO]|duplicate[A-Z]|root(TooLarge|Missing|Removed|LinkKind)|tombstone|linkTo|selfLink|wrongScope|evidence(Missing|Kind)|statedNeedsUser|holdsNotAllowed|dream(ChangedText|TouchedKept|WroteOther)|aiFailure|harnessFact|reservedField|notCanonical|invalidPath|deletedEntry|canRevert|somethingNew|undefined|NaN|Invalid Date|\[object|-32\d\d\d/;

const unseenIn = (s: string): string[] => Array.from(s).filter(unseen);

// What the page draws as text; a box holds the raw value (ES7), and React keeps a copy of it inside the element.
function drawnText(): string {
  const boxes = Array.from(document.querySelectorAll("textarea"));
  return boxes.reduce(
    (all, b) => (b.textContent === "" ? all : all.replace(b.textContent, "")),
    shownText(),
  );
}

function sweep(): void {
  const shown = drawnText();
  expect(shown).not.toMatch(RAW);
  expect(overclaims(shown)).toBeNull();
  for (const t of [shown, ...heard.map((h) => h.text)]) {
    expect(unseenIn(t)).toEqual([]);
    expect(t).not.toMatch(/sandbox|guarantee|\bproved\b/);
    expect(t).not.toMatch(RAW);
  }
  for (const el of document.body.querySelectorAll("*")) {
    for (const a of Array.from(el.attributes)) {
      expect(unseenIn(a.value), `${el.tagName} ${a.name}`).toEqual([]);
    }
  }
}

// The component env with KC, NW, NX, NR and N6 for every window a case made.
export function useM5Env(commands: string[] = []): void {
  useO9Env(commands);
  beforeEach(() => {
    vi.stubEnv("TZ", "America/New_York");
    worlds = [];
    unasked = [];
    acting = false;
    heard.length = 0;
    last.polite = "";
    last.assertive = "";
  });
  afterEach(() => {
    vi.unstubAllEnvs();
    try {
      expect(unasked).toEqual([]);
      for (const s of worlds) {
        expect(s.most()).toBeLessThanOrEqual(6);
        expect(s.asked(), "the window keeps on asking").toBeLessThan(600);
      }
      if (worlds.length > 0) {
        sweep();
      }
    } finally {
      cleanup();
    }
  });
}

export const chats = (patch: Partial<ChatInfo> = {}): ChatInfo[] => [
  o9Info("c1", patch),
  o9Info("c2"),
  o9Info("c3"),
];
