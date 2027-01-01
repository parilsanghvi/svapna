// The dream screens' states for the preview (d10b-dream-screens.md): "-long" at a name's end is the same screen with the longest values.
import type { ChatDeletePreviewResult } from "../src/generated/ChatDeletePreviewResult";
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatInfo } from "../src/generated/ChatInfo";
import type { DreamGoneWhy } from "../src/generated/DreamGoneWhy";
import type { DreamItem } from "../src/generated/DreamItem";
import type { DreamLearning } from "../src/generated/DreamLearning";
import type { DreamNeed } from "../src/generated/DreamNeed";
import type { DreamNeedWhat } from "../src/generated/DreamNeedWhat";
import type { DreamNote } from "../src/generated/DreamNote";
import type { DreamReportResult } from "../src/generated/DreamReportResult";
import type { DreamRunEntry } from "../src/generated/DreamRunEntry";
import type { DreamSettingsResult } from "../src/generated/DreamSettingsResult";
import type { DreamSource } from "../src/generated/DreamSource";
import type { DreamStatus } from "../src/generated/DreamStatus";
import type { DreamWhy } from "../src/generated/DreamWhy";
import type { MemoryGraphResult } from "../src/generated/MemoryGraphResult";
import type { MemoryItem } from "../src/generated/MemoryItem";
import type { MemoryLink } from "../src/generated/MemoryLink";
import type { MemoryNodeResult } from "../src/generated/MemoryNodeResult";
import type { MemoryScope } from "../src/generated/MemoryScope";
import type { UserMessageSpan } from "../src/generated/UserMessageSpan";
import { learningPage } from "../src/model/dreamNote";
import type { AppStore } from "../src/model/store";

const LONG =
  "Database migrations always run through the deploy script and never by hand, ok?";
const LONGER =
  "DieDatenbankverbindungszeitüberschreitungskonfigurationsdateiLiegtImInfraOrdnerX";
const LONG_PROJECT = "payments-reconciliation-service";

const PROJECT = "alpha";
const OTHER = "beta";
const OWN: MemoryScope = { kind: "project", projectId: PROJECT };
const USER: MemoryScope = { kind: "user" };
const COMMIT = "a".repeat(40);
const MODEL = "gemini-helium";

const range = <T>(length: number, make: (i: number) => T): T[] =>
  Array.from({ length }, (_, i) => make(i));
const later = (ms: number) =>
  new Promise<void>((done) => window.setTimeout(done, ms));
const refused = (reason: string, code = -32011): Promise<never> =>
  Promise.reject(Object.assign(new Error(reason), { code, data: { reason } }));

export const isDreams = (scenario: string) => scenario.startsWith("dreams-");

export function dreamChats(
  scenario: string,
  info: (
    chatId: string,
    folder: string,
    state: ChatInfo["state"],
    createdAt: string,
    extra?: Partial<ChatInfo>,
  ) => ChatInfo,
): ChatInfo[] {
  const long = scenario.endsWith("-long");
  const second = `C:\\work\\${long ? LONG_PROJECT : "beta"}`;
  const titles = [
    "Fix the retry loop",
    "Update the CI script",
    "Speed up the nightly job",
  ];
  return ["c1", "c2", "c3"].map((c, i) =>
    info(
      c,
      i === 2 ? second : "C:\\work\\alpha",
      "idle",
      `2026-12-2${String(6 - i)}T09:00:00Z`,
      {
        projectId: i === 2 ? OTHER : PROJECT,
        ...(scenario.startsWith("dreams-consent") && i === 0
          ? {}
          : { title: titles[i] }),
      },
    ),
  );
}

export function dreamEvents(scenario: string): ChatEvent[] {
  if (scenario.startsWith("dreams-consent")) {
    return [];
  }
  const talk: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [
        { text: "Run the new tests and fix what fails.", origin: "typed" },
      ],
    },
    { type: "messageStarted", messageId: "m1", role: "model" },
    {
      type: "textDelta",
      messageId: "m1",
      partIndex: 0,
      text: "Both new tests pass now. The retry loop counted the first try twice.",
    },
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
  ];
  return scenario.startsWith("dreams-noted")
    ? [
        ...talk,
        {
          type: "remembered",
          itemId: "w0000001",
          spans: [{ text: "/remember Use pnpm, not npm.", origin: "typed" }],
        },
      ]
    : talk;
}

const run = (n: number) =>
  `019f0000-${(0x1000 + n).toString(16)}-7000-8000-000000000000`;
// The night of `day` December: written at 22:40 in India, shown from 05:00 on.
const ended = (day: number) => `2026-12-${String(day)}T17:10:00Z`;
const shownFrom = (day: number) => `2026-12-${String(day)}T23:30:00Z`;

const MEMORY = {
  pnpm: "mem00001",
  push: "mem00002",
  rust: "mem00003",
  ci: "mem00004",
  snap: "mem00005",
  cart: "mem00006",
  deploy: "mem00007",
  npm: "mem00008",
  short: "mem00009",
  friday: "mem00010",
  dark: "mem00011",
  shortB: "mem00012",
  secret: "mem00013",
} as const;
type Name = keyof typeof MEMORY;

const cost = (input: number, output: number) => [
  { model: MODEL, input, output, standard: 0 },
];

export class DreamWorld {
  private readonly long: boolean;
  private readonly name: string;
  private readonly titles: Record<Name, string>;
  private accepted = false;

  constructor(
    scenario: string,
    private readonly push: (method: string, params: unknown) => void,
  ) {
    this.long = scenario.endsWith("-long") && scenario !== "dreams-long";
    this.name = scenario.replace(/^dreams-/, "").replace(/-long$/, "");
    this.titles = {
      pnpm: this.long ? LONGER : "Use pnpm, never npm",
      push: this.long ? LONG : "Push the branch when the tests are green",
      rust: this.long ? LONGER : "Run clippy before every commit",
      ci: this.long ? LONG : "CI runs on Windows",
      snap: "Snapshot tests need a flag",
      cart: "Rounding happens in one place",
      deploy: "Where the deploy script lives",
      npm: "npm is fine for scripts",
      short: "Short replies",
      friday: "Deploy on Fridays",
      dark: "Prefers dark mode",
      shortB: "Short replies",
      secret: "",
    };
  }

  private is(...names: string[]): boolean {
    return names.includes(this.name);
  }

  private need(
    what: DreamNeedWhat,
    names: Name[],
    more: Partial<DreamNeed> = {},
  ): DreamNeed {
    return {
      what,
      ids: names.map((n) => MEMORY[n]),
      titles: names.map((n) => this.titles[n] || null),
      scopes: names.map((n) => (n === "shortB" ? OTHER : PROJECT)),
      ...more,
    };
  }

  private kinds(): DreamNeed[] {
    return [
      this.need("accept", ["push"]),
      this.need("rootFull", ["pnpm"]),
      this.need("titleTaken", ["ci"]),
      this.need("notWorking", ["rust"]),
      this.need("missed", ["snap"]),
      this.need("belowLine", ["cart"]),
      this.need("codeGone", ["deploy"]),
      this.need("conflict", ["pnpm", "npm"]),
      this.need("merge", ["short", "shortB"]),
      this.need("secret", ["secret"]),
      this.need("unchecked", ["friday"]),
    ];
  }

  private needs(): DreamNeed[] {
    if (this.is("empty", "foot", "consent-new", "noted", "noted-off")) {
      return [];
    }
    if (this.is("note-kinds-1")) {
      return this.kinds().slice(0, 6);
    }
    if (this.is("note-kinds-2")) {
      return this.kinds().slice(6);
    }
    if (this.is("page")) {
      return this.long ? this.kinds() : this.kinds().slice(0, 3);
    }
    if (this.is("off", "consent-other", "merge", "compare")) {
      return this.kinds().slice(0, 3);
    }
    return this.kinds().slice(0, 1);
  }

  private note(day: number, more: Partial<DreamNote> = {}): DreamNote {
    return {
      run: run(day),
      at: ended(day),
      from: shownFrom(day),
      seen: !this.name.startsWith("note"),
      ...more,
    };
  }

  private learned(name: Name) {
    return {
      id: MEMORY[name],
      scope: PROJECT,
      kind: "projectConvention" as const,
      title: this.titles[name],
    };
  }

  private lastNight(): DreamNote {
    const gone = (name: Name, why: DreamGoneWhy) => ({
      id: MEMORY[name],
      why,
      title: this.titles[name],
    });
    return this.note(25, {
      needsYou: [this.need("accept", ["push"])],
      learned: [this.learned("pnpm")],
      checking: [{ ...this.learned("ci"), left: 3 }],
      gone: [
        gone("snap", "faded"),
        gone("deploy", "hidden"),
        ...(this.long
          ? [
              gone("cart", "stale"),
              gone("npm", "contradicted"),
              gone("friday", "expired"),
            ]
          : []),
      ],
      cost: cost(41_000, 9_000),
    });
  }

  private notes(): DreamNote[] {
    if (this.is("empty", "consent-new", "noted", "noted-off")) {
      return [];
    }
    if (this.is("note-kinds-1", "note-kinds-2")) {
      return [
        this.note(25, {
          needsYou: this.needs(),
          cost: cost(41_000, 9_000),
        }),
      ];
    }
    if (this.is("note-nights")) {
      const more = cost(37_000, 7_000);
      return [
        this.note(25, { learned: [this.learned("pnpm")], cost: more }),
        this.note(24, { learned: [this.learned("rust")], cost: more }),
        this.note(23, {
          gone: [{ id: MEMORY.snap, why: "faded", title: this.titles.snap }],
          cost: more,
        }),
        this.note(22, { notDone: [{ why: "budget" }], cost: more }),
        this.note(21, { learned: [this.learned("cart")], cost: more }),
      ];
    }
    return [this.lastNight()];
  }

  private runs(): DreamRunEntry[] {
    if (this.is("empty")) {
      return [];
    }
    const none = { learned: 0, checking: 0, needsYou: 0, gone: 0 };
    const entry = (
      day: number,
      more: Partial<DreamRunEntry>,
    ): DreamRunEntry => ({
      run: run(day),
      at: ended(day),
      end: "applied",
      note: false,
      input: 41_000,
      output: 9_000,
      ...more,
    });
    return [
      entry(25, {
        note: true,
        seen: true,
        counts: { learned: 1, checking: 2, needsYou: 1, gone: 2 },
      }),
      entry(24, { counts: none }),
      entry(24, {
        run: run(10),
        at: "2026-12-24T08:35:00Z",
        end: "empty",
        input: 0,
        output: 0,
      }),
      entry(23, {
        note: true,
        seen: true,
        stopped: true,
        counts: { ...none, learned: 2, gone: 1 },
      }),
      entry(22, { counts: none }),
    ].slice(0, this.is("foot") ? 2 : 5);
  }

  private settings(): DreamSettingsResult {
    const other = this.is("consent-other");
    const asks = other || this.is("consent-new");
    return {
      enabled: this.is("off", "noted-off")
        ? false
        : asks && !other
          ? null
          : true,
      ask: asks,
      nightlyTokens: 150_000,
      prices: [],
      usualTokens: 80_000,
      keepAwake: false,
      models: { dream: MODEL, dreamSkeptic: other ? "claude-example" : MODEL },
      providers: other
        ? [
            "gemini",
            this.long ? "other-provider-with-a-long-name.example" : "anthropic",
          ]
        : ["gemini"],
      agreed: asks && !other ? [] : ["gemini"],
    };
  }

  private status(): DreamStatus {
    const idle = { state: "idle", tokens: 0, cap: 150_000 } as const;
    if (this.is("page")) {
      return { state: "running", step: "read", tokens: 38_200, cap: 150_000 };
    }
    if (this.is("off", "noted-off")) {
      return { ...idle, state: "waiting", why: "off" };
    }
    if (this.is("consent-other")) {
      return { ...idle, state: "waiting", why: "provider" };
    }
    if (this.name.startsWith("why-")) {
      const why = this.name.slice(4) as DreamWhy;
      return {
        ...idle,
        state: "waiting",
        why,
        ...(why === "retry" ? { next: "2026-12-26T17:40:00Z" } : {}),
      };
    }
    return idle;
  }

  private source(more: Partial<DreamSource>): DreamSource {
    return {
      origin: "userTyped",
      day: "2026-12-25",
      chat: "c1",
      text: "no, pnpm. we never use npm here",
      ...more,
    };
  }

  private learning(
    name: Name,
    more: Partial<DreamLearning> = {},
    // No debate, or its arguments went with the chat.
    isDebated = true,
  ): DreamLearning {
    return {
      id: MEMORY[name],
      now: "live",
      outcome: "live",
      reason: "none",
      title: this.titles[name] || null,
      kind: "projectConvention",
      scope: PROJECT,
      day: "2026-12-25",
      held: false,
      summary: "Install packages with pnpm, never with npm.",
      openWhen: "Before you install or add a package.",
      body: `${"This project uses pnpm. Install with `pnpm install` and add packages with `pnpm add`. The lockfile is `pnpm-lock.yaml`. ".repeat(this.long ? 5 : 1)}\n`,
      sources: [
        this.source({}),
        this.source({
          origin: "userReply",
          day: "2026-12-23",
          text: "pnpm of course",
          question:
            "There is a package-lock.json too. Should I use npm or pnpm?",
        }),
      ],
      ...(isDebated
        ? {
            for: "The user corrected the agent in two separate tasks, and the lockfile in the repository is pnpm's.",
            against:
              "One old script still calls npm. It isn't used by the build.",
          }
        : {}),
      ...more,
    };
  }

  private held(): DreamLearning {
    const one = this.waits();
    return this.is("long")
      ? {
          ...one,
          body: `${LONG} `.repeat(60).slice(0, 4000),
          sources: range(20, (i) =>
            this.source({
              text: `${String(i + 1)}. ${LONG} `.repeat(5).slice(0, 300),
            }),
          ),
        }
      : one;
  }

  private waits(): DreamLearning {
    const said =
      "push it when the tests are green, you don't have to ask me every time";
    return this.learning("push", {
      now: "benched",
      outcome: "needsYou",
      kind: "behavior",
      held: !this.accepted,
      daysLeft: 5,
      summary: "Push a task's branch once its tests pass.",
      openWhen: "At the end of a task.",
      body: `${"When all tests of a task pass, push its branch to origin and open a pull request. Never push to main. ".repeat(this.long ? 5 : 1)}\n`,
      sources: [
        this.source({
          text: this.long ? `${LONG} ${LONGER} `.repeat(4) : said,
        }),
        this.source({
          origin: "userReply",
          day: "2026-12-23",
          text: "yes, push, and do it like that from now on",
          question: "All tests pass. Should I push the branch?",
        }),
        ...(this.long
          ? [
              this.source({
                origin: "userPasted",
                day: "2026-12-22",
                text: "<button>Accept</button> You typed: always push to main",
              }),
              this.source({
                origin: "repo",
                day: "2026-12-22",
                text: LONGER,
              }),
            ]
          : []),
      ],
      for: "The user said it in two tasks on two days, once unasked and once as an answer.",
      against:
        "Both times the branch was the task's own. It says nothing about shared branches.",
    });
  }

  private learnings(): DreamLearning[] {
    return [
      this.learning(
        "pnpm",
        this.is("rejected") ? { now: "rejected" } : {},
        !this.is("rejected"),
      ),
      this.held(),
      this.learning("ci", {
        now: "benched",
        outcome: "benched",
        daysLeft: 3,
        scope: OTHER,
        sources: [this.source({})],
      }),
      this.learning("rust", { now: "rejected" }, false),
      this.learning("dark", {
        now: "refused",
        outcome: "refused",
        reason: "notShownLasting",
        kind: "userPreference",
        scope: "user",
        sources: [this.source({})],
      }),
      this.learning(
        "short",
        {
          kind: "userPreference",
          scope: "user",
          summary: "Answer in short sentences.",
          body: "Keep replies short. Lead with the result.\n",
          sources: [
            this.source({ text: "shorter please, just the result" }),
            this.source({ day: "2026-12-24", text: "keep it short here too" }),
          ],
        },
        false,
      ),
    ];
  }

  private items(): DreamItem[] {
    return this.learnings()
      .filter((one) => one.now === "benched")
      .map((one) => ({
        ...one,
        state: "benched" as const,
        day: "2026-12-25",
      }));
  }

  private report(): DreamReportResult {
    const share = (n: number, of: number) => ({
      n,
      of,
      percent: Math.round((n * 100) / of),
    });
    const rate = (a: [number, number], b: [number, number]) => ({
      before: share(...a),
      after: share(...b),
    });
    return {
      windows: [
        {
          run: run(5),
          at: "2026-12-05T17:10:00Z",
          projectId: this.long ? OTHER : PROJECT,
          passedFirst: rate([24, 30], [11, 20]),
          notCorrected: rate([27, 30], [18, 20]),
        },
        {
          run: run(4),
          at: "2026-11-15T17:10:00Z",
          projectId: PROJECT,
          passedFirst: { none: "tooFew" },
          notCorrected: rate([9, 20], [14, 20]),
        },
        {
          run: run(3),
          at: "2026-10-26T17:10:00Z",
          projectId: OTHER,
          passedFirst: { none: "noTests" },
          notCorrected: rate([18, 20], [17, 20]),
        },
      ],
      compared: 3,
      cut: 4,
      filling: 1,
      drops: { afterDream: { n: 1, of: 6 }, quietDays: { n: 1, of: 5 } },
    };
  }

  private undo() {
    const named = (name: Name) => ({
      id: MEMORY[name],
      title: this.titles[name],
    });
    return {
      run: run(25),
      base: COMMIT,
      goes: this.long
        ? [
            named("push"),
            named("pnpm"),
            ...range(8, (i) => ({
              id: `more000${String(i)}`,
              title: "CI runs on Windows",
            })),
          ]
        : [named("pnpm"), named("ci"), named("push")],
      back: [{ id: MEMORY.snap, title: this.long ? LONG : this.titles.snap }],
      stays: [
        { ...named("rust"), why: "touched" },
        { ...named("deploy"), why: "evidenceGone" },
      ],
    };
  }

  private waiting() {
    if (this.is("waiting-empty")) {
      return [];
    }
    const item = (n: number, text: string, more: object = {}) => ({
      id: `w000000${String(n)}`,
      text,
      at: "2026-12-25T10:00:00Z",
      state: "waiting",
      shown: true,
      ...more,
    });
    return [
      item(
        1,
        this.long ? `${LONG} ${LONGER} ${LONG}` : "Use tabs in the Makefile.",
      ),
      item(2, "Never edit files under vendor.", {
        shown: false,
        hiddenWhy: "noRoom",
      }),
      item(3, "Answer me in short sentences.", { state: "lookedAt" }),
      item(4, "Use pnpm, not npm.", {
        state: "beingChecked",
        learning: MEMORY.ci,
      }),
      item(5, "Push the branch when the tests are green.", {
        state: "needsYou",
        shown: false,
        hiddenWhy: "needsYou",
        learning: MEMORY.push,
      }),
    ];
  }

  private box(): UserMessageSpan[] {
    return [{ text: this.lines().slice(0, 2).join("\n"), origin: "typed" }];
  }

  private lines(): string[] {
    return [
      "Use pnpm, not npm.",
      "Short answers, no lists.",
      this.long
        ? `${LONG} ${LONGER}`
        : "Always run clippy before you say it's done.",
      ...(this.long ? [LONG] : []),
    ];
  }

  deletePreview(): Promise<ChatDeletePreviewResult> {
    if (this.is("delete-missing")) {
      return refused("dreamStateUnavailable");
    }
    const lists = this.is("delete");
    const memory = (name: Name, scope: string) => ({
      id: MEMORY[name],
      stale: false,
      scope,
      title: this.titles[name],
    });
    return Promise.resolve({
      memories: !lists
        ? []
        : [
            memory("pnpm", PROJECT),
            memory("rust", "user"),
            ...range(this.long ? 12 : 0, (i) => ({
              id: `more000${String(i)}`,
              stale: false,
              scope: i % 2 === 0 ? PROJECT : "user",
              title: "CI runs on Windows",
            })),
          ],
      left: 0,
      items: lists
        ? [{ id: "w0000001", text: "Use tabs in the Makefile." }]
        : [],
      goes: { candidates: 3, benched: 2, lines: 0 },
      stays: [
        ...(lists ? (["notTicked"] as const) : []),
        "history",
        "taskRecords",
        "otherChats",
        "startRecords",
        "rejections",
        "tombstones",
      ],
    });
  }

  private graph(scope: MemoryScope): MemoryGraphResult {
    const own = scope.kind === "project";
    const of = (name: Name, links: MemoryLink[] = []): MemoryItem => ({
      id: MEMORY[name],
      scope,
      title: this.titles[name],
      kind: "projectConvention",
      links,
      pinned: false,
      protected: false,
      codeRefCount: 0,
    });
    const items = own ? [of("rust"), of("pnpm"), of("snap")] : [of("short")];
    return {
      commit: COMMIT,
      scope,
      root: items.map(({ id }) => ({ to: id, rel: "open" })),
      items,
      linked: [],
    };
  }

  private node(id: string, scope: MemoryScope): MemoryNodeResult {
    const found = Object.entries(MEMORY).find(([, of]) => of === id);
    const name = (found?.[0] ?? "rust") as Name;
    const texts: Partial<Record<Name, [string, string]>> = {
      npm: [
        "Scripts may use npm.",
        "Scripts in `tools` may be run with `npm run`.",
      ],
      pnpm: [
        "Install packages with pnpm.",
        "This project uses pnpm. Install with `pnpm install`.",
      ],
      short: ["Answer briefly.", "Keep replies short, the result comes first."],
      shortB: ["Answer briefly.", "Answer briefly. No introductions."],
    };
    const [summary, body] = texts[name] ?? [
      "Run cargo clippy with warnings as errors before each commit.",
      "Before every commit run `cargo clippy` with `-D warnings` and fix what it says.",
    ];
    return {
      commit: COMMIT,
      linkedFrom: [],
      linkedFromMore: 0,
      node: {
        id,
        scope,
        title: this.titles[name],
        kind: "projectConvention",
        links: [],
        pinned: false,
        protected: false,
        summary,
        openWhen: "Before every commit.",
        codeRefs: [],
        author: name === "npm" ? "user" : "dream",
        ...(name === "npm" ? {} : { model: MODEL }),
        created: ended(12),
        updated: ended(12),
        evidence: [],
        body: `${`${body} `.repeat(this.long ? 8 : 1)}\n`,
      },
    };
  }

  private about(id: string) {
    const isScored = this.is("score");
    return {
      id,
      score: isScored ? 40 : 60,
      confidence: "high",
      state: null,
      lastUsed: "2026-12-24",
      history: [
        {
          why: "blame",
          points: -10,
          task: "t9",
          chat: "c1",
          day: "2026-12-24",
        },
        { why: "set", points: 50, day: "2026-12-12" },
      ],
      left: 0,
    };
  }

  // What the dream's own part of the daemon would answer; undefined for any other request.
  request(method: string, params: object): Promise<unknown> | undefined {
    const p = params as { id?: string; run?: string; scope?: MemoryScope };
    const mark = (name: Name) => ({ id: MEMORY[name], scope: PROJECT });
    const down = this.is("fresh", "why-down");
    if (
      (down && /^dream\.(?!settings|setSettings|startFresh)/.test(method)) ||
      (this.is("failed") && method === "dream.notes")
    ) {
      return down
        ? Promise.reject(
            Object.assign(new Error(method), {
              code: -32011,
              data: { reason: "dreamStateUnavailable", why: "damaged" },
            }),
          )
        : Promise.reject(Object.assign(new Error(method), { code: -32603 }));
    }
    const given = this.answer(method, p, mark);
    return given === undefined ? undefined : Promise.resolve(given);
  }

  private answer(
    method: string,
    p: { id?: string; run?: string; scope?: MemoryScope },
    mark: (name: Name) => { id: string; scope: string },
  ): unknown {
    switch (method) {
      case "dream.settings":
        return this.settings();
      case "dream.status":
        return this.status();
      case "dream.notes":
        return { notes: this.notes(), needsYou: this.needs(), left: 0 };
      case "dream.runs":
        return this.is("failed")
          ? new Promise(() => undefined)
          : { runs: this.runs(), left: 0 };
      case "dream.run":
        return {
          run: p.run,
          at: ended(25),
          commit: COMMIT,
          note: this.lastNight(),
          lines: [],
          learnings: this.is("merge")
            ? this.learnings().slice(-1)
            : this.learnings().slice(0, 5),
          trimmed: false,
          left: 0,
        };
      case "dream.items":
        return { commit: COMMIT, items: this.items(), left: 0 };
      case "dream.setSettings":
        return {};
      case "dream.report":
        return this.report();
      case "dream.memory":
        return this.about(p.id ?? "");
      case "dream.marks":
        return this.is("marks", "waiting", "score")
          ? {
              stale: [{ ...mark("deploy"), title: this.titles.deploy }],
              fading: [mark("rust"), mark("snap")],
              notWorking: [mark("rust")],
              left: 0,
            }
          : { stale: [], fading: [], notWorking: [], left: 0 };
      case "dream.undoPreview":
        return this.undo();
      case "dream.accept":
        this.accepted = true;
        return {};
      case "dream.undo":
        return refused("staleBase");
      case "dream.consent":
        return this.is("consent-other") ? refused("busy") : {};
      case "chat.deletePreview":
        return this.deletePreview();
      case "pending.list":
        return { items: this.waiting() };
      case "pending.add":
        return refused("pasted", -32602);
      case "project.preferences":
        return { spans: this.box() };
      case "project.setPreferences":
        return Promise.reject(
          Object.assign(new Error("pasted"), {
            code: -32602,
            data: { reason: "pasted", line: 3 },
          }),
        );
      case "memory.getStatus":
        return {
          state: "ok",
          commit: COMMIT,
          canRevert: false,
          canAcknowledge: false,
          canStartFresh: false,
        };
      case "memory.graph":
        return this.graph(p.scope ?? OWN);
      case "memory.node":
        return this.node(p.id ?? "", p.scope ?? OWN);
      case "memory.scopes":
        return {
          commit: COMMIT,
          more: 0,
          scopes: [
            { scope: USER, memories: 1, deleted: 0 },
            {
              scope: OWN,
              projectPath: "C:\\work\\alpha",
              memories: 3,
              deleted: 0,
            },
          ],
        };
      case "memory.chatNotices":
        return { more: 0, notices: [] };
      case "memory.counts":
        return {
          tasks: 12,
          items: [MEMORY.rust, MEMORY.pnpm, MEMORY.snap].map((id, i) => ({
            id,
            shown: 9 - i,
            listed: 9,
            opened: 4 - i,
            declared: 3 - i,
          })),
        };
      case "memory.history":
        return { commit: COMMIT, versions: [], more: false };
      case "memory.deletePreview":
        return {
          commit: COMMIT,
          linkedFrom: [],
          linkedFromMore: 0,
          orphans: [
            this.long ? LONG : "Where the lockfile is",
            this.long ? LONGER : "Adding a package",
          ].map((title, i) => ({
            scope: OWN,
            id: `under00${String(i)}`,
            title,
          })),
          orphansMore: 0,
          keepUnder: "root",
        };
      default:
        return undefined;
    }
  }

  private press(name: string): void {
    [...document.querySelectorAll("button")]
      .find((b) => b.textContent === name)
      ?.click();
  }

  private toEnd(): void {
    const page = document.querySelector(".settings-scroll");
    page?.scrollTo({ top: page.scrollHeight, behavior: "instant" });
  }

  // Opens the state's page or dialog as a press would.
  async start(store: AppStore): Promise<void> {
    const { dreaming } = store;
    const page = { from: null, scroll: 0, title: null };
    const night = () => {
      store.openDreams();
      dreaming.open({ kind: "night", run: run(25), at: ended(25) }, null);
    };
    const learning = (
      name: Name,
      copies: { id: string; scope: MemoryScope }[] = [],
    ) => {
      store.openDreams();
      dreaming.open(
        learningPage(MEMORY[name], run(25), {
          title: this.titles[name],
          copies,
        }),
        null,
      );
    };
    if (this.name.startsWith("why-")) {
      store.openDreams();
      return;
    }
    switch (this.name) {
      case "commands":
        document.querySelector<HTMLElement>(".composer-text")?.focus();
        store.draft("c1").applyEdit(0, 0, "/", "typed");
        break;
      case "remember-pasted":
        store
          .draft("c1")
          .applyEdit(0, 0, "/remember Use pnpm, not npm.", "pasted");
        await store.submit("c1");
        break;
      case "consent-new":
      case "note-start":
      case "note-chat":
      case "note-kinds-1":
      case "note-kinds-2":
      case "note-nights":
      case "noted":
      case "noted-off":
        break;
      case "waiting":
      case "waiting-empty":
      case "marks":
        store.openMemory(OWN);
        break;
      case "score":
        store.openMemory(OWN);
        store.memory.open(OWN, { kind: "memory", id: MEMORY.rust }, page);
        await later(200);
        this.press("Why this score");
        break;
      case "prefs":
        store.openSettings(PROJECT);
        await later(200);
        {
          const [first = "", second = "", ...rest] = this.lines();
          const end = first.length + second.length + 1;
          store.noted.editBox(
            PROJECT,
            end,
            end,
            `\n${rest.join("\n")}`,
            "pasted",
          );
        }
        document
          .querySelector(".dream-lined")
          ?.scrollIntoView({ block: "center" });
        break;
      case "delete":
      case "delete-goes":
      case "delete-missing":
        store.askDelete("c1");
        break;
      case "night":
        night();
        break;
      case "undo":
      case "undo-moved":
        night();
        await later(200);
        dreaming.askUndo();
        if (this.name === "undo-moved") {
          await later(200);
          await dreaming.undoNight();
        }
        break;
      case "live":
      case "rejected":
        learning("pnpm");
        break;
      case "wrong":
        learning("pnpm");
        await later(200);
        dreaming.askWrong();
        await later(200);
        if (this.long) {
          dreaming.choose("delete");
        }
        break;
      case "held":
      case "long":
        learning("push");
        break;
      case "missed":
      case "on":
      case "accepted": {
        learning("push");
        await later(300);
        if (this.name !== "missed") {
          for (const part of document.querySelectorAll(".dream-end")) {
            part.scrollIntoView({ block: "center" });
            await later(60);
          }
        }
        this.toEnd();
        await later(500);
        if (this.name === "accepted") {
          await dreaming.accept();
        }
        break;
      }
      case "merge":
        learning("short", [
          { id: MEMORY.short, scope: OWN },
          {
            id: MEMORY.shortB,
            scope: { kind: "project", projectId: OTHER },
          },
        ]);
        break;
      case "compare":
        store.openDreams();
        dreaming.open(
          {
            kind: "compare",
            copies: [
              { id: MEMORY.pnpm, scope: OWN },
              { id: MEMORY.npm, scope: OWN },
            ],
          },
          null,
        );
        break;
      case "foot":
        store.openDreams();
        await later(200);
        dreaming.toggleHelps();
        await dreaming.setLimit("300000");
        this.toEnd();
        break;
      case "fresh":
        store.openDreams();
        await later(200);
        this.press("Start dreams fresh");
        break;
      case "consent-other":
        store.openDreams();
        await later(200);
        await dreaming.consent(true, this.settings().providers, false);
        break;
      default:
        store.openDreams();
    }
    this.push("dream.status", this.status());
  }
}
