// The Memory page's states for the preview: every one with the longest values a real memory can hold (m5-memory-view-tests.md T-M5-186).
import type { ChatInfo } from "../src/generated/ChatInfo";
import type { MemoryGraphResult } from "../src/generated/MemoryGraphResult";
import type { MemoryItem } from "../src/generated/MemoryItem";
import type { MemoryLink } from "../src/generated/MemoryLink";
import type { MemoryNodeResult } from "../src/generated/MemoryNodeResult";
import type { MemoryOutsideChangeResult } from "../src/generated/MemoryOutsideChangeResult";
import type { MemoryOutsideFileResult } from "../src/generated/MemoryOutsideFileResult";
import type { MemoryProblem } from "../src/generated/MemoryProblem";
import type { MemoryRefState } from "../src/generated/MemoryRefState";
import type { MemoryScope } from "../src/generated/MemoryScope";
import type { MemoryStatus } from "../src/generated/MemoryStatus";
import type { MemoryVersion } from "../src/generated/MemoryVersion";
import type { AppStore } from "../src/model/store";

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

const refused = (reason: string) =>
  Promise.reject(
    Object.assign(new Error(reason), { code: -32602, data: { reason } }),
  );
const later = (ms: number) =>
  new Promise<void>((done) => {
    window.setTimeout(done, ms);
  });

export class MemoryWorld {
  private readonly user: MemoryItem[] = [
    item(200, TITLE, open(201), { scope: USER, pinned: true }),
    item(201, WORD, [], { scope: USER, protected: true }),
    item(202, "Short replies", [], { scope: USER }),
  ];
  private status: MemoryStatus;
  private lateCheck: (() => void) | null = null;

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

  private items(): MemoryItem[] {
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
      return { commit: HEAD, scope, root: [], items: [], linked: [] };
    }
    if (scope.kind === "user") {
      return {
        commit: HEAD,
        scope,
        root: open(200, 202),
        items: this.user,
        linked: [],
      };
    }
    const root = this.s === "memory-marks" ? open(1, 2, 4) : open(1, 201);
    return {
      commit: HEAD,
      scope,
      root,
      items: this.items(),
      linked: this.user.slice(1, 2),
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
      commit: HEAD,
      linkedFrom: range(200, from),
      linkedFromMore: 12,
      node: {
        ...it,
        summary: SUMMARY,
        openWhen: HINT,
        links: open(...range(20, (i) => (i % 2 === 0 ? 2 : 201))),
        codeRefs: range(3, () => ({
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
          commit: HEAD,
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
        return this.node(p.id ?? "");
      case "memory.version": {
        const { node } = this.node(p.id ?? "");
        return {
          commit: HEAD,
          node: { ...node, body: `${node.body}\nab\u202Ecd\n` },
        };
      }
      case "memory.history":
        return {
          commit: HEAD,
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
          commit: HEAD,
          more: true,
          items: range(30, (i) => ({
            id: id(500 + i),
            title: i % 2 === 0 ? TITLE : WORD,
            deleted: DAY,
          })),
        };
      case "memory.checkCodeRefs":
        return {
          commit: HEAD,
          tips: [{ ref: `refs/heads/release/${WORD}`, commit: HEAD }],
          refs: this.refs(),
        };
      case "memory.outsideChange":
        return this.change();
      case "memory.outsideFile":
        return this.file(p.path ?? "");
      case "memory.checkOutside":
        return this.check();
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
    if (this.s === "memory-chat") {
      return;
    }
    const left = { from: null, scroll: 0, title: null };
    const own =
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
    for (
      let row = this.closed();
      own && row !== undefined;
      row = this.closed()
    ) {
      store.memory.toggleRow(row);
      await later(10);
    }
  }

  private closed(): string | undefined {
    return document.querySelector<HTMLElement>(
      '[role="treeitem"][aria-expanded="false"]',
    )?.dataset.row;
  }
}
