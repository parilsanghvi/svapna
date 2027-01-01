// B4 fixtures: chats with finished, held and reviewed tasks, and the changes page as a case reads and uses it (b4-changes-view-tests.md).
import { act, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, expect, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatState } from "../generated/ChatState";
import type { GateChange } from "../generated/GateChange";
import type { ReviewCardTask } from "../generated/ReviewCardTask";
import type { ReviewDiffResult } from "../generated/ReviewDiffResult";
import type { ReviewSection } from "../generated/ReviewSection";
import type { ReviewSectionKind } from "../generated/ReviewSectionKind";
import type { TaskChange } from "../generated/TaskChange";
import { must } from "./a4-fixtures";
import {
  Deferred,
  type FakeRelay,
  composer,
  rpcError,
  settle,
  type,
} from "./harness";
import {
  COPY,
  START,
  type Opts,
  type Setup9,
  WRITES,
  button,
  buttons,
  click,
  fill,
  finishedG,
  openC3,
  sent,
  text,
} from "./o9-fixtures";
import { WAITING, failedRun, gateCard } from "./ui2-fixtures";

export const CANARY = "zq-hidden-canary";
export const SAYS = {
  back: "Back",
  show: "Show",
  more: "Show 100 more",
  link: "Open in Changes",
  secretName: "This file may hold secrets, so its text is hidden.",
  denyRule: "You told svapna not to read this file.",
  rulesUnreadable:
    "svapna can't read your rules file, so every file is hidden.",
  besideHidden:
    "This change removes a hidden file, and this may be the same text.",
  binary: "Binary file",
  cut: "Cut here: the rest is too long to show.",
  notIn: "This file isn't in the change.",
  failed: "svapna couldn't load this diff.",
  loading: "Loading…",
};
export const KINDS = [
  "secretName",
  "denyRule",
  "rulesUnreadable",
  "besideHidden",
] as const;

export const SUMMARY = "Make the backoff honour Retry-After";

export const file = (
  path: string,
  o: Partial<TaskChange> = {},
): TaskChange => ({
  path,
  status: "modified",
  ...o,
});

export const FILES: TaskChange[] = [
  file("assets/logo.png", { status: "added" }),
  file("src/a.rs", { added: 12, removed: 3 }),
  file("src/b.rs", { status: "added", added: 48, removed: 0 }),
  file("src/gone.rs", { status: "deleted", added: 0, removed: 9 }),
  file("z/kind", { status: "typeChanged" }),
];

export const many = (n: number): TaskChange[] =>
  Array.from({ length: n }, (_, i) =>
    file(`f/${String(i).padStart(3, "0")}.rs`, { added: 1, removed: 1 }),
  );

export function patch(lines: string, path = "src/a.rs"): string {
  return [
    `diff --git a/${path} b/${path}`,
    "index 1111111..2222222 100644",
    `--- a/${path}`,
    `+++ b/${path}`,
    lines,
    "",
  ].join("\n");
}

export type Diff = Partial<ReviewDiffResult>;

export const diffOf = (path: string, o: Diff = {}): Diff => ({
  path,
  status: "modified",
  text: patch(`@@ -1 +1 @@\n-old ${path}\n+new ${path}`, path),
  binary: false,
  secret: false,
  cut: false,
  ...o,
});

// The daemon's answer for a hidden file: no text before `reveal`.
export const hiddenDiff =
  (why: string) =>
  (reveal: boolean, path = "x"): Diff => {
    const base = {
      ...diffOf(path),
      hidden: why as ReviewDiffResult["hidden"] & string,
      secret: why === "secretName",
    };
    return reveal
      ? { ...base, text: patch(`@@ -0,0 +1 @@\n+${CANARY}`) }
      : { ...base, text: null };
  };

export type Diffs = Record<string, (reveal: boolean, path: string) => unknown>;

// `task.changes` in hundreds, and both diffs by path; a path not listed gets its own one-line diff.
export function serve(
  by: Record<string, TaskChange[]> = {},
  diffs: Diffs = {},
): (fr: FakeRelay) => void {
  return (fr) => {
    fr.on("task.changes", (p) => {
      const files = by[p.taskId as string] ?? FILES;
      const from = p.from as number;
      return { files: files.slice(from, from + 100), total: files.length };
    });
    for (const method of ["task.diff", "review.diff"] as const) {
      fr.on(method, (p) => {
        const path = p.path as string;
        return (diffs[path] ?? (() => diffOf(path)))(p.reveal === true, path);
      });
    }
  };
}

interface Out {
  path: string;
  reveal: boolean;
  answer: Deferred<unknown>;
}

// Diffs that wait until the case answers them.
export class HeldDiffs {
  out: Out[] = [];
  readonly configure = (fr: FakeRelay): void => {
    serve()(fr);
    for (const method of ["task.diff", "review.diff"] as const) {
      fr.on(method, (p) => {
        const answer = new Deferred<unknown>();
        this.out.push({
          path: p.path as string,
          reveal: p.reveal === true,
          answer,
        });
        return answer.promise;
      });
    }
  };

  async answer(path: string, with_?: unknown): Promise<void> {
    const one = must(this.out.find((o) => o.path === path));
    this.out = this.out.filter((o) => o !== one);
    if (with_ instanceof Error) {
      one.answer.reject(with_);
    } else {
      one.answer.resolve(with_ ?? diffOf(path));
    }
    await settle();
  }
}

export function finished(
  taskId = "t1",
  files: TaskChange[] = FILES,
  o: Partial<Extract<ChatEvent, { type: "taskFinished" }>> = {},
): ChatEvent {
  return finishedG({
    taskId,
    commit: "abcdef1234567",
    filesChanged: files.length,
    files: files.slice(0, 100).map(({ path, status }) => ({ path, status })),
    filesMore: Math.max(0, files.length - 100),
    ...o,
  });
}

// A task whose `finish_task` said `summary`, or nothing.
export function task(
  taskId = "t1",
  files: TaskChange[] = FILES,
  summary: string | null = SUMMARY,
): ChatEvent[] {
  const call = `fin-${taskId}`;
  return [
    {
      type: "userMessage",
      messageId: `u-${taskId}`,
      spans: [{ text: `do ${taskId}`, origin: "typed" }],
    },
    { type: "taskState", taskId, state: "running" },
    ...(summary === null
      ? []
      : ([
          { type: "messageStarted", messageId: `m-${taskId}`, role: "model" },
          {
            type: "toolCall",
            messageId: `m-${taskId}`,
            partIndex: 0,
            callId: call,
            name: "finish_task",
            args: { summary },
          },
          {
            type: "messageEnded",
            messageId: `m-${taskId}`,
            finishReason: "STOP",
          },
        ] satisfies ChatEvent[])),
    finished(taskId, files),
    ...(summary === null
      ? []
      : ([
          {
            type: "toolResult",
            callId: call,
            name: "finish_task",
            outcome: "ok",
            display: "finished the task",
          },
        ] satisfies ChatEvent[])),
  ];
}

export const heldTask = (filesChanged?: number): ChatEvent[] => [
  ...START,
  failedRun(),
  gateCard(filesChanged === undefined ? {} : { filesChanged }),
  WAITING,
];

export type Rv = Extract<ChatEvent, { type: "reviewCard" }>;

export function section(
  kind: ReviewSectionKind,
  paths: (string | GateChange)[],
  o: Partial<ReviewSection> = {},
): ReviewSection {
  return {
    id: kind,
    kind,
    flagged: false,
    paths: paths.map((p) =>
      typeof p === "string" ? { path: p, status: "modified" } : p,
    ),
    omitted: 0,
    ...o,
  };
}

export const ENV = ".env";
export const PRIVATE = "private/b.txt";

export const reviewed = (taskId: string, summary: string): ReviewCardTask => ({
  taskId,
  level: "approve",
  summary,
});

// CARD of the test cases.
export function reviewCard(o: Partial<Rv> = {}): Rv {
  return {
    type: "reviewCard",
    cardId: "rv1",
    taskIds: ["t1"],
    headCommit: "c".repeat(40),
    mode: "auto",
    level: "inspect",
    reasons: [],
    tasks: [reviewed("t1", SUMMARY)],
    sections: [
      section("criticalPaths", ["a.rs", ENV, PRIVATE], { flagged: true }),
      section("weakenedTests", ["a.rs", "t.rs"], { flagged: true }),
      section("rest", ["c.rs"]),
    ],
    ...o,
  };
}

export const CARD_DIFFS: Diffs = {
  [ENV]: hiddenDiff("secretName"),
  [PRIVATE]: hiddenDiff("denyRule"),
};

export const [CRITICAL, WEAKENED, , , , REST, WHOLE] = COPY.V5;
export const [BRING, KEEP] = COPY.V10;

export function open(
  events: ChatEvent[],
  configure: (fr: FakeRelay) => void = serve(),
  state: ChatState = "idle",
  o: Opts = {},
): Promise<Setup9> {
  return openC3(events, state, { configure, ...o });
}

export const openCard = (
  card: Rv = reviewCard(),
  configure: (fr: FakeRelay) => void = serve({}, CARD_DIFFS),
): Promise<Setup9> => open([...START, finished("t1"), card], configure);

// jsdom has no layout to scroll; the rows that were asked into view are kept.
export function useViews(): Element[] {
  const seen: Element[] = [];
  beforeEach(() => {
    seen.length = 0;
    Element.prototype.scrollIntoView = vi.fn(function (this: Element) {
      seen.push(this);
    });
  });
  return seen;
}

export const maybePage = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".changes-page");
export const pg = (): HTMLElement => must(maybePage());
export const rows = (): HTMLElement[] =>
  Array.from(pg().querySelectorAll<HTMLElement>("li[data-path]"));
export const paths = (): string[] => rows().map((r) => must(r.dataset.path));
export const row = (path: string): HTMLElement =>
  must(rows().find((r) => r.dataset.path === path));
export const fold = (path: string): HTMLButtonElement =>
  must(row(path).querySelector<HTMLButtonElement>("button[aria-expanded]"));
export const isOpen = (path: string): boolean =>
  fold(path).getAttribute("aria-expanded") === "true";
export const opened = (): string[] => paths().filter(isOpen);
export const says = (path: string): string =>
  text(row(path).querySelector(".change-says"));
// What a file's row shows under its name.
export const under = (path: string): string =>
  text(row(path))
    .slice(text(fold(path)).length)
    .trim();
export const top = (): string =>
  Array.from(must(pg().querySelector(".search-top")).children)
    .map((e) => text(e))
    .join(" ");
export const alerts = (): string[] =>
  Array.from(pg().querySelectorAll('[role="alert"]')).map((e) => text(e));

// Each line of a file's diff as `number sign text`, a line without a number as its text.
export const lines = (path: string): string[] =>
  Array.from(row(path).querySelectorAll(".change-line")).map((line) =>
    line.children.length < 3
      ? line.textContent
      : Array.from(line.children)
          .map((e) => e.textContent)
          .join("|"),
  );

export const taskLists = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".task-files"));

// Opens the list of every finished task on screen that is closed.
export async function openLists(): Promise<void> {
  for (let i = 0; i < 20; i += 1) {
    const closed = Array.from(
      document.querySelectorAll<HTMLElement>(
        '.task-divider button[aria-expanded="false"]',
      ),
    ).find((b) => /files? changed/.test(text(b)));
    if (closed === undefined) {
      return;
    }
    await click(closed);
  }
}

export function taskLink(path: string, at = 0): HTMLButtonElement {
  const list = must(taskLists()[at]);
  return must(
    Array.from(list.querySelectorAll("button")).find((b) => text(b) === path),
  );
}

export async function fromTask(path = "src/a.rs", at = 0): Promise<void> {
  await openLists();
  await click(taskLink(path, at));
}

export const gateLink = (): HTMLButtonElement | undefined =>
  Array.from(
    document.querySelectorAll<HTMLButtonElement>(
      '[data-card] button[data-from^="change:"]',
    ),
  ).at(-1);

export const theCard = (): HTMLElement =>
  must(document.querySelector<HTMLElement>(".review-card"));
export const sections = (): HTMLElement[] =>
  Array.from(theCard().querySelectorAll<HTMLElement>(".review-section"));
export const partHead = (root: Element): HTMLButtonElement =>
  must(root.querySelector<HTMLButtonElement>("button[aria-expanded]"));
export const part = (name: string): HTMLElement =>
  must(sections().find((s) => text(partHead(s)).startsWith(name)));

export async function unfold(name: string): Promise<HTMLElement> {
  if (partHead(part(name)).getAttribute("aria-expanded") === "false") {
    await click(partHead(part(name)));
  }
  return part(name);
}

export const cardFile = (name: string, path: string): HTMLElement =>
  must(
    Array.from(part(name).querySelectorAll<HTMLElement>("li")).find((li) =>
      text(partHead(li)).startsWith(path),
    ),
  );

export const cardLink = (name: string, path: string): HTMLButtonElement =>
  button(cardFile(name, path), `${SAYS.link}: ${path}`);

export async function fromCard(name: string, path: string): Promise<void> {
  await unfold(name);
  await click(cardLink(name, path));
}

export const back = (): Promise<void> => click(button(pg(), SAYS.back));
export const show = (path: string): HTMLButtonElement =>
  button(row(path), SAYS.show);

// Back in the chat, once the row it was opened from has settled.
export async function landed(key: RegExp): Promise<void> {
  expect(maybePage()).toBeNull();
  await waitFor(
    () => {
      expect(document.activeElement?.getAttribute("data-from")).toMatch(key);
    },
    { timeout: 5_000 },
  );
}

export const asked = (s: Setup9): string[] =>
  [...sent(s, "task.diff"), ...sent(s, "review.diff")].map(
    (p) => p.path as string,
  );
export const reveals = (s: Setup9): string[] =>
  [...sent(s, "task.diff"), ...sent(s, "review.diff")]
    .filter((p) => "reveal" in p)
    .map((p) => p.path as string);

export function noWrites(s: Setup9): void {
  for (const m of WRITES) {
    expect(sent(s, m), m).toEqual([]);
  }
}

export function stateText(s: Setup9): string {
  return JSON.stringify(s.store.getSnapshot(), (_, v: unknown) =>
    v instanceof Map || v instanceof Set
      ? Array.from(v as Iterable<unknown>)
      : v,
  );
}

export function gone(s: Setup9, word = CANARY): void {
  expect(document.documentElement.outerHTML).not.toContain(word);
  expect(stateText(s)).not.toContain(word);
  for (const kept of [localStorage, sessionStorage]) {
    expect(JSON.stringify(Object.entries(kept))).not.toContain(word);
  }
}

// What Bring back still waits for; null once it can be pressed.
export function waitsFor(): string | null {
  const off = button(theCard(), BRING).disabled;
  const line = Array.from(theCard().querySelectorAll("p"))
    .map((p) => text(p))
    .find((t) => /^Open .* to bring this back\.$/.test(t));
  expect(line !== undefined).toBe(off);
  return line ?? null;
}

export const readOnly = () => rpcError(-32602, "readOnly");

export async function openStore(run: () => void): Promise<void> {
  act(run);
  await settle();
}

// NOTED of the test cases: lines 118 to 123 of `a.rs`, a file after it and a hidden one.
export const NOTED_FILES: TaskChange[] = [
  file("a.rs", { added: 2, removed: 1 }),
  file("b.rs", { added: 1, removed: 1 }),
  file(PRIVATE, { hidden: "denyRule" }),
];
export const A_TEXT = patch(
  [
    "@@ -118,5 +118,6 @@",
    " fn send() {",
    "   for attempt in 0..3 {",
    "-    let wait = backoff(attempt);",
    "+    let wait = backoff(attempt, after);",
    "+    debug(wait);",
    "     sleep(wait);",
    " }",
    "\\ No newline at end of file",
  ].join("\n"),
  "a.rs",
);
export const NOTED_DIFFS = {
  "a.rs": () => diffOf("a.rs", { text: A_TEXT }),
  [PRIVATE]: hiddenDiff("denyRule"),
} satisfies Diffs;
export const NOTE = {
  hint: "Click a line to write a note",
  sends: "Send gives the model your notes and the lines they are on.",
  moved: "The chat has moved on, so they can only be copied.",
  offline: "svapna isn't connected, so they can't be sent now.",
  full: "20 notes is the most for one message.",
  stay: "Keep writing",
  leave: "Delete them and leave",
  close: "Close and delete the notes",
};
export const UNSENT = "not sent yet";

// The page of a finished task, open at `a.rs`, with words in the chat's message box.
export async function noted(
  configure: (fr: FakeRelay) => void = serve({ t1: NOTED_FILES }, NOTED_DIFFS),
  events: ChatEvent[] = task("t1", NOTED_FILES),
): Promise<Setup9> {
  const s = await open(events, configure);
  type(composer(), UNSENT);
  await fromTask("a.rs");
  return s;
}

// A line by its number and sign, such as `120+` or `119 `.
export const lineOf = (path: string, mark: string): HTMLElement =>
  must(
    Array.from(
      row(path).querySelectorAll<HTMLElement>(".change-line[data-at]"),
    ).find(
      (el) =>
        `${el.children[0]?.textContent ?? ""}${el.children[1]?.textContent ?? ""}` ===
        mark,
    ),
  );
export const boxes = (): HTMLTextAreaElement[] =>
  Array.from(
    maybePage()?.querySelectorAll<HTMLTextAreaElement>(".note textarea") ?? [],
  );
export const box = (): HTMLTextAreaElement => must(boxes()[0]);
export const write = (words: string): Promise<void> => fill(box(), words);
export async function keep(): Promise<void> {
  act(() => {
    fireEvent.keyDown(box(), { key: "Enter", ctrlKey: true });
  });
  await settle();
}
export async function note(
  mark: string,
  words: string,
  path = "a.rs",
): Promise<void> {
  await click(lineOf(path, mark));
  await write(words);
  await keep();
}
// The kept notes on the page, each as the line before it and its words.
export const keptNotes = (): string[] =>
  Array.from(pg().querySelectorAll(".note p:first-child")).map((p) => {
    const line = must(p.closest(".note")).previousElementSibling;
    const [n, sign] = Array.from(must(line).children).map((e) => e.textContent);
    return `${n ?? ""}${sign ?? ""} ${p.textContent}`;
  });
export const maybeBar = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".notes-bar");
export const bar = (): HTMLElement => must(maybeBar());
export const barButtons = (): string[] =>
  Array.from(bar().querySelectorAll("button")).map((b) => text(b));
export const barSays = (): string => text(bar().querySelector(".note-says"));
export const inBar = (name: string): HTMLButtonElement => button(bar(), name);
export const sends = (): HTMLButtonElement[] => buttons(bar(), "Send");
// THREE: two kept notes and a field that is open with words.
export async function three(): Promise<void> {
  await note("120+", "first");
  await note("120-", "second");
  await click(lineOf("a.rs", "121+"));
  await write("third");
}
export const messages = (s: Setup9): unknown[] =>
  sent(s, "chat.send").map((p) => p.message);
export const holds = (s: Setup9): unknown[] =>
  s.fr.commands("hold_close").map((c) => (c.params as { hold: string }).hold);
