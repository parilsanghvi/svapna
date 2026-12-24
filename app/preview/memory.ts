// The Memory page's states for the preview: every one with the longest values a real memory can hold (m5-memory-view-tests.md T-M5-186).
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatInfo } from "../src/generated/ChatInfo";
import type { MemoryGraphResult } from "../src/generated/MemoryGraphResult";
import type { MemoryGuardFound } from "../src/generated/MemoryGuardFound";
import type { MemoryItem } from "../src/generated/MemoryItem";
import type { MemoryLink } from "../src/generated/MemoryLink";
import type { MemoryDraft } from "../src/generated/MemoryDraft";
import type { MemoryNodeResult } from "../src/generated/MemoryNodeResult";
import type { MemoryOutsideChangeResult } from "../src/generated/MemoryOutsideChangeResult";
import type { MemoryOutsideFileResult } from "../src/generated/MemoryOutsideFileResult";
import type { MemoryProblem } from "../src/generated/MemoryProblem";
import type { MemoryRefState } from "../src/generated/MemoryRefState";
import type { MemoryScope } from "../src/generated/MemoryScope";
import type { MemoryStatus } from "../src/generated/MemoryStatus";
import type { MemoryVersion } from "../src/generated/MemoryVersion";
import type { TaskMemory } from "../src/generated/TaskMemory";
import type { TaskUsage } from "../src/generated/TaskUsage";
import { formPage } from "../src/model/memory";
import type { AppStore } from "../src/model/store";
import { soon } from "./ready";

const id = (n: number) =>
  `0193f2c1-7a10-7c3e-9d52-0c6b1f2a${n.toString(16).padStart(4, "0")}`;
const fit = (text: string, most: number) =>
  text.repeat(Math.ceil(most / text.length)).slice(0, most - 1) + "x";
const range = <T>(length: number, make: (i: number) => T): T[] =>
  Array.from({ length }, (_, i) => make(i));

const TITLE = fit(
  "Database migrations always run through the deploy script ",
  80,
);
const WORD = fit("Datenbankverbindungszeit", 80);
const SUMMARY = fit("Run migrations with the script and never by hand. ", 200);
const HINT = fit("Before a migration or a change of the schema. ", 160);
const FOLDER = `E:\\${fit("clients\\payments-service\\", 297)}`;
const REF_PATH = fit("infrastructure/environments/services/", 300);
const COLUMNS = Array.from(
  { length: 12 },
  (_, i) => `deploy_script_${String(i)}`,
);
const WIDE_TABLE = [COLUMNS, COLUMNS.map(() => "---"), COLUMNS]
  .map((row) => `| ${row.join(" | ")} |`)
  .join("\n");
const LINE = fit("one long line of text - with + signs ", 400);

const PROJECT = id(0xa0);
const OTHER = id(0xa1);
const USER: MemoryScope = { kind: "user" };
const OWN: MemoryScope = { kind: "project", projectId: PROJECT };
const HEAD = "a".repeat(40);
const LIVE = "b".repeat(40);
const OLD = "c".repeat(40);
const DAY = "2026-12-22T08:35:00Z";

const open = (...to: number[]): MemoryLink[] =>
  to.map((n) => ({ to: id(n), rel: "open" }));
const item = (
  n: number,
  title: string,
  links: MemoryLink[] = [],
  more: Partial<MemoryItem> = {},
): MemoryItem => ({
  id: id(n),
  scope: OWN,
  title,
  kind: "projectConvention",
  links,
  pinned: false,
  protected: false,
  codeRefCount: 0,
  ...more,
});

const DEEP = 12;
const ALL_MARKS = { pinned: true, protected: true, codeRefCount: 1 };

// The forms and what stands around them; `lists` have links to 20 memories.
const FORMS =
  /^memory-(add|edit|restore|links|move|arrange|group|picker|delete|delete-three|drafts|refused|changed|form-held|restore-exists|restore-blank|failed|failed-form)$/;
const LISTS =
  /^memory-(links|arrange|group|picker|move|drafts|delete|failed|failed-form)$/;
// What check 3 can name, with a path of 1,024 bytes and no space in it.
const FOUND = /^memory-broken-(extra|link|shared|cut|spaces)$/;
const FOUND_PATH = `C:\\${"d".repeat(1021)}`;
const SHORT = [
  "Testing",
  "Snapshot tests need a flag",
  "CI runs on Windows",
  "Use pnpm, never npm",
];

export const isMemory = (scenario: string) => scenario.startsWith("memory-");

export function memoryChats(
  scenario: string,
  info: (
    chatId: string,
    folder: string,
    state: ChatInfo["state"],
    createdAt: string,
    extra?: Partial<ChatInfo>,
  ) => ChatInfo,
): ChatInfo[] {
  const folder =
    scenario === "memory-empty-plain" ? "C:\\work\\northwind-api" : FOLDER;
  return ["c1", "c2"].map((c) =>
    info(c, folder, "idle", DAY, { projectId: PROJECT }),
  );
}

const USED: TaskUsage = {
  agent: {
    calls: 14,
    inputTokens: 182_000,
    cachedInputTokens: 96_000,
    outputTokens: 4100,
  },
  judge: {
    calls: 5,
    inputTokens: 23_000,
    cachedInputTokens: 18_000,
    outputTokens: 120,
    escalations: 2,
  },
  completionJudge: {
    calls: 2,
    inputTokens: 21_000,
    cachedInputTokens: 0,
    outputTokens: 300,
  },
};

const helped = (n: number, title: string, scope: TaskMemory["scope"]) => ({
  id: id(n),
  scope,
  title,
});
const TWO_HELPED: TaskMemory[] = [
  helped(1, TITLE, "project"),
  helped(200, "Short replies", "user"),
];
const FULL_HELPED: TaskMemory[] = range(50, (i) =>
  i % 5 === 4
    ? { id: "9c3t6fyz", scope: "project" }
    : i % 2 === 0
      ? helped(1, TITLE, "project")
      : helped(200, WORD, "user"),
);

// Twelve finished tasks: the third names the 50 memories a task can, with 12 more left out.
export function memoryTasks(): ChatEvent[] {
  return range(12, (i): ChatEvent[] => {
    const taskId = `t${String(i + 1)}`;
    return [
      {
        type: "userMessage",
        messageId: `u${taskId}`,
        spans: [{ text: `Job ${String(i + 1)}`, origin: "typed" }],
      },
      { type: "taskState", taskId, state: "running" },
      { type: "messageStarted", messageId: `m${taskId}`, role: "model" },
      {
        type: "textDelta",
        messageId: `m${taskId}`,
        partIndex: 0,
        text: `${SUMMARY}\n\n${SUMMARY}`,
      },
      { type: "messageEnded", messageId: `m${taskId}`, finishReason: "STOP" },
      {
        type: "taskFinished",
        taskId,
        by: "agent",
        closedAs: "done",
        commit: "9f3c2a1b7e",
        filesChanged: 2,
        checks: "ran",
        gate: {
          runs: 1,
          failedRuns: 0,
          last: "passed",
          layers: [
            {
              layer: "tests",
              state: "passed",
              checks: [{ name: "unit", result: "passed", durationMs: 1200 }],
            },
          ],
          changedByChecks: [],
          surface: null,
        },
        flags: [],
        usage: USED,
        ...(i === 2
          ? { memories: FULL_HELPED, memoriesMore: 12 }
          : { memories: TWO_HELPED }),
      },
    ];
  }).flat();
}

const refused = (reason: string, more: object = {}): Promise<never> =>
  Promise.reject(
    Object.assign(new Error(reason), {
      code: -32602,
      data: { reason, ...more },
    }),
  );
const later = (ms: number) =>
  new Promise<void>((done) => {
    soon(ms, done);
  });

export class MemoryWorld {
  private readonly user: MemoryItem[] = [
    item(200, TITLE, open(201), { scope: USER, pinned: true }),
    item(201, WORD, [], { scope: USER, protected: true }),
    item(202, "Short replies", [], { scope: USER }),
  ];
  private status: MemoryStatus;
  private lateCheck: (() => void) | null = null;
  private changed = false;
  private gone = false;
  // What the next save of an edit meets: problems, a newer text, or no memory.
  next: "refused" | "changed" | "gone" = "refused";
  // How `memory.counts` answers: at once, when `giveCounts` says so, or not at all.
  counting: "now" | "wait" | "fail" = "now";
  private readonly waiting = new Map<string, (how: string) => void>();

  constructor(
    private readonly s: string,
    private readonly push: (method: string, params: unknown) => void,
  ) {
    const first = s === "memory-held-first" || s === "memory-fresh";
    const nothing = s === "memory-absent" || s === "memory-foreign";
    const dataFolder = "E:\\svapna-home-dev";
    const off = {
      canRevert: false,
      canAcknowledge: false,
      canStartFresh: false,
      dataFolder,
    };
    this.status = s.startsWith("memory-broken")
      ? {
          ...off,
          state: "unavailable",
          canStartFresh: true,
          reason:
            s === "memory-broken"
              ? { kind: "ioFailed" }
              : FOUND.test(s)
                ? {
                    kind: "guardFailed",
                    check: "3",
                    found: /cut|spaces/.test(s)
                      ? "link"
                      : (s.replace("memory-broken-", "") as MemoryGuardFound),
                    path: s.endsWith("spaces") ? "C:\\one    two" : FOUND_PATH,
                    ...(s.endsWith("cut") ? { pathCut: true } : {}),
                  }
                : {
                    kind: "startCheckFailed",
                    problems: range(50, (i) => this.problem(i)),
                    more: 150,
                  },
        }
      : first || nothing || /^memory-(held|undo|diff|chat)/.test(s)
        ? {
            ...off,
            state: "held",
            commit: first ? null : HEAD,
            live: nothing
              ? { kind: s === "memory-absent" ? "absent" : "foreign" }
              : { kind: "at", commit: LIVE },
            canRevert: !first,
            canAcknowledge: !nothing,
            canStartFresh: first,
          }
        : { ...off, state: "ok", commit: HEAD };
  }

  tell(status: Partial<MemoryStatus> = {}): void {
    this.status = { ...this.status, ...status };
    this.push("memory.status", this.status);
  }

  // Ends the check `memory-held-late` keeps running, with 200 problems.
  endCheck(): void {
    this.lateCheck?.();
  }

  private problem(i: number): MemoryProblem {
    return {
      code: "tooLong",
      path: `projects/${PROJECT}/nodes/${id(i)}.md`,
      ...(i % 2 === 0 ? { id: id(i), title: i % 4 === 0 ? TITLE : WORD } : {}),
      field: "summary",
      actual: 260,
      limit: 200,
    };
  }

  private get commit(): string {
    return this.status.commit ?? HEAD;
  }

  // Lets one scope's waiting counts go: with numbers, with no finished task, or refused.
  giveCounts(of: MemoryScope["kind"], how: "full" | "none" | "fail"): void {
    this.waiting.get(of)?.(how);
  }

  private async counts(scope: MemoryScope): Promise<unknown> {
    const how =
      this.counting === "wait"
        ? await new Promise<string>((go) => {
            this.waiting.set(scope.kind, go);
          })
        : this.counting;
    return how === "fail"
      ? refused("busy")
      : {
          tasks: how === "none" ? 0 : 50,
          items: [...this.items(), ...this.user].map((x) => ({
            id: x.id,
            shown: 50,
            listed: 50,
            opened: 50,
            declared: 50,
          })),
        };
  }

  private items(): MemoryItem[] {
    if (this.s === "memory-delete-three") {
      return SHORT.map((title, i) =>
        item(i + 1, title, i === 0 ? open(2, 3, 4) : []),
      );
    }
    if (LISTS.test(this.s)) {
      return range(21, (i) =>
        item(
          i + 1,
          i % 3 === 0 ? TITLE : i % 3 === 1 ? WORD : `Short ${String(i)}`,
          i === 0 ? open(...range(18, (j) => j + 2), 201, 202) : [],
          ALL_MARKS,
        ),
      );
    }
    if (this.s === "memory-deep") {
      return range(DEEP, (i) =>
        item(
          i + 1,
          i + 1 === DEEP ? TITLE : `Level ${String(i + 1)}`,
          i + 1 === DEEP ? [] : open(i + 2),
        ),
      );
    }
    if (this.s === "memory-marks") {
      return [
        item(1, "Every mark", open(3), ALL_MARKS),
        item(2, TITLE, open(3), ALL_MARKS),
        item(3, WORD, [], ALL_MARKS),
        item(4, "Pinned", []),
      ];
    }
    return range(8, (i) =>
      item(
        i + 1,
        i % 2 === 0 ? TITLE : WORD,
        i === 7 ? [] : open(i + 2),
        ALL_MARKS,
      ),
    );
  }

  private graph(scope: MemoryScope): MemoryGraphResult {
    if (this.s.startsWith("memory-empty")) {
      return { commit: this.commit, scope, root: [], items: [], linked: [] };
    }
    if (scope.kind === "user") {
      return {
        commit: this.commit,
        scope,
        root: open(200, 202),
        items: this.user,
        linked: [],
      };
    }
    const root = LISTS.test(this.s)
      ? open(...range(18, (i) => i + 1), 201, 202)
      : this.s === "memory-marks"
        ? open(1, 2, 4)
        : open(1, 201);
    return {
      commit: this.commit,
      scope,
      root,
      items: this.items(),
      linked: this.user.slice(1),
    };
  }

  private node(memory: string): MemoryNodeResult {
    const it =
      [...this.items(), ...this.user].find((x) => x.id === memory) ??
      item(1, TITLE, [], ALL_MARKS);
    const from = (i: number) => ({
      from: {
        scope:
          i % 2 === 0 ? OWN : ({ kind: "project", projectId: OTHER } as const),
        id: id(1000 + i),
        title: i % 2 === 0 ? TITLE : WORD,
        projectPath: FOLDER,
      },
      rel: "open" as const,
    });
    return {
      commit: this.commit,
      linkedFrom: range(200, from),
      linkedFromMore: 12,
      node: {
        ...it,
        summary: this.changed ? `Another summary. ${HINT}` : SUMMARY,
        openWhen: this.changed ? SUMMARY.slice(0, 150) : HINT,
        links: open(...range(20, (i) => (i % 2 === 0 ? 2 : 201))),
        codeRefs: range(FORMS.test(this.s) ? 10 : 3, () => ({
          path: REF_PATH,
          symbol: WORD,
          branch: `release/${WORD}`,
          commit: LIVE,
        })),
        author: "user",
        created: DAY,
        updated: DAY,
        evidence: range(2, () => ({
          date: "2026-12-10",
          hash: "d".repeat(64),
          source: "userTyped" as const,
          projectId: PROJECT,
          snippet: SUMMARY,
        })),
        body: `${SUMMARY}\n\n## ${TITLE}\n\n- ${WORD}\n\n\`\`\`\n${LINE}\n${"x".repeat(400)}\n\`\`\`\n\n| Check | When |\n| --- | --- |\n| ${TITLE} | ${TITLE} |\n\n${WIDE_TABLE}\n`,
      },
    };
  }

  private draft(memory: string): MemoryDraft {
    const { node } = this.node(memory);
    const { title, kind, summary, openWhen, links, codeRefs, pinned, body } =
      node;
    return { title, kind, summary, openWhen, links, codeRefs, pinned, body };
  }

  private refusal(memory: string): Promise<never> {
    const own = (
      code: MemoryProblem["code"],
      more: Partial<MemoryProblem>,
    ) => ({
      code,
      path: `projects/${PROJECT}/nodes/${memory}.md`,
      scope: OWN,
      id: memory,
      title: TITLE,
      ...more,
    });
    const problems = [
      own("tooLong", { field: "summary", actual: 260, limit: 200 }),
      own("codeRefNotFound", { index: 0, result: "pathMissing" }),
      ...range(6, (i) =>
        own("openOutputTooLarge", {
          id: id(i + 2),
          title: i % 2 === 0 ? WORD : TITLE,
        }),
      ),
      own("rootTooLarge", { id: "root", title: null }),
    ];
    return refused("checkFailed", { problems, more: 40 });
  }

  private change(): MemoryOutsideChangeResult {
    const diff = this.s === "memory-diff";
    return {
      last: this.status.commit ?? null,
      live: { kind: "at", commit: LIVE },
      files: range(diff ? 3 : 1000, (i) => {
        const scope = i % 3 === 0 ? USER : OWN;
        const place = scope === USER ? "user" : `projects/${PROJECT}`;
        return {
          path:
            i % 5 === 4
              ? `${place}/${fit("nodes/", 280)}.md`
              : `${place}/nodes/${id(i)}.md`,
          change: i % 2 === 0 ? ("changed" as const) : ("added" as const),
          what: "memory" as const,
          scope,
          title: i % 5 === 4 ? null : i % 2 === 0 ? TITLE : WORD,
        };
      }),
      more: 0,
      unexpected:
        this.s === "memory-held-unexpected"
          ? range(50, (i) => ({ path: `${REF_PATH}${String(i)}`, cut: true }))
          : [],
      unexpectedMore: this.s === "memory-held-unexpected" ? 50 : 0,
    };
  }

  private file(path: string): MemoryOutsideFileResult {
    const whole = {
      cut: false,
      binary: false,
      lineEndingsOnly: false,
    };
    if (this.s === "memory-diff" && path.endsWith(`${id(1)}.md`)) {
      return {
        ...whole,
        entries: range(400, (i) => ({
          op: "add",
          text: `line ${String(i + 1)}`,
        })),
      };
    }
    return {
      ...whole,
      entries: [
        { op: "same", text: "One idea in each sentence." },
        { op: "del", text: LINE },
        { op: "add", text: LINE },
        { op: "add", text: "x".repeat(400) },
        { op: "add", text: fit("- + ", 400) },
        { op: "add", text: "- old" },
      ],
    };
  }

  private async check(): Promise<unknown> {
    const problems = { problems: range(50, (i) => this.problem(i)), more: 150 };
    if (this.s === "memory-held-late") {
      await new Promise<void>((done) => {
        this.lateCheck = done;
      });
      return problems;
    }
    return this.s === "memory-held-problems"
      ? problems
      : { problems: [], more: 0 };
  }

  private refs(): MemoryRefState[] {
    return this.items()
      .filter((x) => x.codeRefCount > 0 && x.id !== id(4))
      .flatMap((x) =>
        range(3, (index) => ({
          id: x.id,
          index,
          atCommit: "present" as const,
          atTip: index === 0 ? ("pathMissing" as const) : ("present" as const),
          symbol: "none" as const,
          tip: 0,
          stale: index === 0,
          commitGone: index === 1,
        })),
      );
  }

  async request(method: string, params: object): Promise<unknown> {
    const p = params as {
      scope?: MemoryScope;
      id?: string;
      path?: string;
    };
    switch (method) {
      case "memory.getStatus":
        return this.status;
      case "memory.scopes":
        return {
          commit: this.commit,
          more: 4,
          scopes: [
            { scope: USER, memories: 3, deleted: 0 },
            ...range(6, (i) => ({
              scope: { kind: "project", projectId: id(0xb0 + i) },
              projectPath: i === 5 ? null : FOLDER,
              memories: 2,
              deleted: 0,
            })),
          ],
        };
      case "memory.graph":
        return this.graph(p.scope ?? USER);
      case "memory.node":
        return this.gone ? refused("unknownMemory") : this.node(p.id ?? "");
      case "memory.version": {
        const { node } = this.node(p.id ?? "");
        return {
          commit: this.commit,
          node: { ...node, body: `${node.body}\nab\u202Ecd\n` },
        };
      }
      case "memory.history":
        return {
          commit: this.commit,
          versions: range(200, (i): MemoryVersion => ({
            commit: i.toString(16).padStart(40, "e"),
            at: DAY,
            actor: "user",
            action: "edit",
            own: true,
            outside: i === 2,
            state: "present",
          })),
          more: true,
        };
      case "memory.deleted":
        return {
          commit: this.commit,
          more: true,
          items: range(30, (i) => ({
            id: id(500 + i),
            title: i % 2 === 0 ? TITLE : WORD,
            deleted: DAY,
          })),
        };
      case "memory.checkCodeRefs":
        return {
          commit: this.commit,
          tips: [{ ref: `refs/heads/release/${WORD}`, commit: HEAD }],
          refs: this.refs(),
        };
      case "memory.outsideChange":
        return this.change();
      case "memory.outsideFile":
        return this.file(p.path ?? "");
      case "memory.checkOutside":
        return this.check();
      case "memory.counts":
        return this.counts(p.scope ?? USER);
      case "memory.chatNotices":
        return {
          more: 0,
          notices:
            this.s === "memory-tasks"
              ? [
                  { taskId: "t2", state: "held" },
                  { taskId: "t4", state: "unavailable" },
                  { taskId: "t12", state: "held" },
                ]
              : [],
        };
      case "memory.head":
        return { branch: `release/${WORD}`, commit: LIVE };
      case "memory.edit":
        if (this.next === "refused") {
          return this.refusal(p.id ?? "");
        }
        this.changed = this.next === "changed";
        this.gone = this.next === "gone";
        this.status = { ...this.status, commit: LIVE };
        return refused("staleBase", { commit: LIVE });
      case "memory.deletePreview": {
        const three = this.s === "memory-delete-three";
        const orphans = range(three ? 3 : 200, (i) => ({
          scope: OWN,
          id: id(i + 2),
          title: three ? SHORT[i + 1] : i % 2 === 0 ? TITLE : WORD,
        }));
        const { linkedFrom } = this.node(p.id ?? "");
        return {
          commit: this.commit,
          linkedFrom: three ? linkedFrom.slice(0, 1) : linkedFrom,
          linkedFromMore: three ? 0 : 12,
          orphans,
          orphansMore: three ? 0 : 12,
          keepUnder: "root",
        };
      }
      case "memory.restorePreview":
        return {
          commit: this.commit,
          from: OLD,
          draft: this.draft(id(1)),
          droppedLinks: range(20, (i) => ({
            to: id(700 + i),
            rel: "open",
            ...(i % 3 === 0 ? {} : { title: i % 3 === 1 ? TITLE : WORD }),
          })),
          deleted: !this.changed,
          parents: [],
        };
      case "memory.acknowledge":
        await later(600);
        return refused("busy");
      default:
        return {};
    }
  }

  // Opens the state's page over the open chat, as the sidebar and the page's own rows do.
  async start(store: AppStore): Promise<void> {
    this.tell();
    if (this.s === "memory-chat" || this.s === "memory-tasks") {
      return;
    }
    const left = { from: null, scroll: 0, title: null };
    const own =
      FORMS.test(this.s) ||
      /^memory-(list|one|version|deleted|deep|marks|empty|empty-plain)$/.test(
        this.s,
      );
    store.openMemory(own ? OWN : USER);
    await later(200);
    if (this.s === "memory-one") {
      store.memory.open(OWN, { kind: "memory", id: id(1) }, left);
    }
    if (this.s === "memory-version") {
      const page = {
        kind: "version",
        id: id(1),
        commit: OLD,
        at: DAY,
      } as const;
      store.memory.open(OWN, { ...page, outside: true }, left);
    }
    if (this.s === "memory-deleted") {
      store.memory.open(OWN, { kind: "deleted", id: null }, left);
    }
    if (this.s === "memory-undo") {
      store.memory.askUndo();
    }
    if (this.s === "memory-fresh") {
      store.memory.askFresh();
    }
    if (FORMS.test(this.s)) {
      await this.startForm(store);
      return;
    }
    for (
      let row = this.closed();
      own && row !== undefined;
      row = this.closed()
    ) {
      store.memory.toggleRow(row);
      await later(10);
    }
  }

  private async startForm(store: AppStore): Promise<void> {
    const left = { from: null, scroll: 0, title: null };
    const { edits } = store.memory;
    const to = async (
      form: Parameters<typeof formPage>[0],
      memory: number | null = null,
    ) => {
      edits.openForm(
        OWN,
        formPage(form, memory === null ? null : id(memory)),
        left,
      );
      await later(150);
    };
    const type = (title: string) => {
      edits.change((d) => ({
        ...d,
        now: { ...d.now, title, summary: SUMMARY, openWhen: HINT, body: LINE },
      }));
    };
    const drop = () => {
      edits.change((d) => ({
        ...d,
        now: {
          ...d.now,
          open: d.now.open.slice(1),
          parents: d.now.parents.slice(1),
        },
      }));
    };
    const name = this.s.replace("memory-", "");
    switch (name) {
      case "add":
        await to("add");
        type(TITLE);
        break;
      case "restore":
        await to("restore", 500);
        break;
      case "restore-exists":
        await to("restore", 500);
        type(TITLE);
        this.changed = true;
        this.tell({ commit: LIVE });
        break;
      case "restore-blank":
        await to("restore", 500);
        edits.change((d) => ({
          ...d,
          now: { ...d.now, title: "", summary: "", openWhen: "" },
        }));
        this.changed = true;
        this.tell({ commit: LIVE });
        break;
      // Two saves refused after their forms were left, titled TITLE and WORD.
      case "failed":
      case "failed-form":
        for (const memory of [1, 2]) {
          await to("edit", memory);
          edits.change((d) => ({
            ...d,
            now: { ...d.now, summary: `Another ${String(memory)}.` },
          }));
          void edits.save();
          store.openMemory(OWN);
          await later(150);
        }
        if (name === "failed-form") {
          await to("add");
        }
        break;
      case "links":
      case "picker":
        await to("links", 1);
        drop();
        await later(50);
        if (name === "picker") {
          [...document.querySelectorAll("button")]
            .find((b) => b.textContent === "Add a link")
            ?.click();
        }
        break;
      case "move":
        await to("move", 5);
        break;
      case "arrange":
        await to("links");
        break;
      case "group":
        await to("group");
        type(WORD);
        break;
      case "delete":
      case "delete-three":
        store.memory.open(OWN, { kind: "memory", id: id(1) }, left);
        await later(200);
        edits.askDelete();
        break;
      case "drafts":
        for (const form of ["add", "edit", "links", "move"] as const) {
          await to(form, form === "add" ? null : 1);
          type(WORD);
          drop();
        }
        store.openMemory(OWN);
        break;
      default:
        await to("edit", 1);
        type(TITLE);
        if (name === "refused") {
          await edits.save();
        }
        if (name === "changed") {
          edits.change((d) => ({ ...d, now: { ...d.now, summary: WORD } }));
          this.changed = true;
          this.tell({ commit: LIVE });
        }
        if (name === "form-held") {
          this.tell({ state: "held", live: { kind: "at", commit: LIVE } });
        }
    }
  }

  private closed(): string | undefined {
    return document.querySelector<HTMLElement>(
      '[role="treeitem"][aria-expanded="false"]',
    )?.dataset.row;
  }
}
