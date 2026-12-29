// The Memory page's moves and reads: Back's history, one commit a page, the code check, the outside change and the four presses (M5 PG, LD, HC, UN).
import type { MemoryChatNoticesResult } from "../generated/MemoryChatNoticesResult";
import type { MemoryCheckCodeRefsResult } from "../generated/MemoryCheckCodeRefsResult";
import type { MemoryCheckOutsideResult } from "../generated/MemoryCheckOutsideResult";
import type { MemoryCountsResult } from "../generated/MemoryCountsResult";
import type { MemoryDeletedResult } from "../generated/MemoryDeletedResult";
import type { MemoryGraphResult } from "../generated/MemoryGraphResult";
import type { MemoryHistoryResult } from "../generated/MemoryHistoryResult";
import type { MemoryNodeResult } from "../generated/MemoryNodeResult";
import type { MemoryOutsideChangeResult } from "../generated/MemoryOutsideChangeResult";
import type { MemoryOutsideFileResult } from "../generated/MemoryOutsideFileResult";
import type { MemoryRefusedData } from "../generated/MemoryRefusedData";
import type { MemoryRestorePreviewResult } from "../generated/MemoryRestorePreviewResult";
import type { MemoryScope } from "../generated/MemoryScope";
import type { MemoryScopesResult } from "../generated/MemoryScopesResult";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { MemoryVersionResult } from "../generated/MemoryVersionResult";
import { type AllowedMethod, isRelayError, reasonOf } from "../relay/types";
import { relayTag, requestErrorCopy } from "./copy";
import { escapedText } from "./escape";
import {
  type CardPress,
  type CheckButton,
  type DeletedEntry,
  FIRST_CHANGES,
  type FileDiff,
  type FormPage,
  type MemoryLeft,
  type MemoryOrigin,
  type MemoryPage,
  type MemoryPress,
  type MemoryState,
  type MemoryVisit,
  NO_CHECK,
  NO_COUNTS,
  NO_DATA,
  NO_MEMORY,
  NO_OUTSIDE_CHECK,
  type OutsideCard,
  type OutsideCheck,
  type PageData,
  type PageError,
  type RefCheck,
  type UseCounts,
  UNREAD,
  acceptLine,
  canRead,
  checkEnd,
  gitIsWhy,
  mayCheck,
  onUserList,
  problemCount,
  sameLive,
  taskNotices,
  visitOf,
} from "./memory";
import {
  BROKEN_COPY,
  DELETED_COPY,
  LIST_COPY,
  LOAD_COPY,
  OUTSIDE_COPY,
  REFUSED_COPY,
  type Words,
  wordsText,
} from "./memoryCopy";
import { draftKey } from "./memoryDrafts";
import { type Left, MemoryEdits, type WriteEnd } from "./memoryEdits";
import { formHeading } from "./memoryFormCopy";

// What the pages need of the store: its relay, its connection, and a place to keep and show their state.
export interface MemoryHost {
  req: (method: AllowedMethod, params: object) => Promise<unknown>;
  connected: () => boolean;
  memory: () => MemoryState;
  set: (memory: MemoryState) => void;
  leave: (origin: MemoryOrigin) => void;
  // A write from a page that isn't one of memory's.
  changed: () => void;
}

// M4 SV3 refuses the ninth, so a page stays under it.
const AT_ONCE = 6;
// LD3, PB5.
const TRIES = 3;

const STATES: readonly unknown[] = ["starting", "ok", "held", "unavailable"];

function isStatus(v: unknown): v is MemoryStatus {
  return (
    typeof v === "object" &&
    v !== null &&
    STATES.includes((v as { state?: unknown }).state)
  );
}

function refusedData(e: unknown): Partial<MemoryRefusedData> {
  return isRelayError(e) && reasonOf(e) !== null
    ? (e.data as Partial<MemoryRefusedData>)
    : {};
}

const USER_COUNTS = "";

const countsKey = (scope: MemoryScope): string =>
  scope.kind === "user" ? USER_COUNTS : scope.projectId;

function isCounts(v: unknown): v is MemoryCountsResult {
  const { tasks, items } = (v ?? {}) as Partial<MemoryCountsResult>;
  return typeof tasks === "number" && Array.isArray(items);
}

function dropped(e: unknown): boolean {
  return relayTag(e) === "disconnected";
}

// PB5: the line for a failed read; the daemon's own message is never shown.
function readWords(e: unknown): Words {
  const reason = reasonOf(e);
  if (reason === "notReady" || reason === "busy") {
    return [LOAD_COPY.notNow];
  }
  return reason === "shuttingDown" || relayTag(e) !== null
    ? [requestErrorCopy(e)]
    : [REFUSED_COPY.failed];
}

// PB5: what accept, undo and a fresh start say when they are refused.
function pressWords(e: unknown, press: CardPress): Words {
  const reason = reasonOf(e);
  if (reason === "secretsUnavailable") {
    return [REFUSED_COPY.noSecrets];
  }
  if ((reason === "notReady" || reason === "busy") && press !== "recheck") {
    return [REFUSED_COPY.busy];
  }
  return press === "fresh" && reason === null && relayTag(e) === null
    ? [BROKEN_COPY.freshFailed]
    : readWords(e);
}

// HC5: a check that found a part svapna can't read, or null for any other failure.
function partWords(e: unknown): Words | null {
  const path = refusedData(e).path ?? null;
  switch (reasonOf(e)) {
    case "outsideUnreadable":
      return REFUSED_COPY.unreadable(path);
    case "outsideNewer":
      return REFUSED_COPY.newer(path ?? "");
    default:
      return null;
  }
}

function pageError(words: Words, again = true): PageError {
  return { words, again, gone: false, entry: false };
}

function sameChange(card: OutsideCard, status: MemoryStatus): boolean {
  return (
    card.last === (status.commit ?? null) &&
    (status.live == null || sameLive(card.live, status.live))
  );
}

// UN1, PB-60b: how many problems the reason lists, or null for none.
function reasonCount(status: MemoryStatus | null): string | null {
  const n =
    (status?.reason?.problems?.length ?? 0) + (status?.reason?.more ?? 0);
  return n === 0 ? null : REFUSED_COPY.problemCount(n);
}

function sameProblems(a: MemoryStatus, b: MemoryStatus): boolean {
  const list = ({ reason }: MemoryStatus) =>
    JSON.stringify([reason?.problems ?? [], reason?.more ?? 0]);
  return list(a) === list(b);
}

// UN1, UN2: the count goes in the same announcement as the words before it.
function withCount(said: string, status: MemoryStatus): string {
  const count = reasonCount(status);
  return count === null
    ? said
    : `${said}${said.endsWith(".") ? "" : "."} ${count}`;
}

// KB5: what a change of memory's state says, when it says anything.
function turned(was: MemoryStatus | null, now: MemoryStatus): string | null {
  if (
    was?.state === now.state &&
    (reasonCount(now) === null || sameProblems(was, now))
  ) {
    return null;
  }
  switch (now.state) {
    case "held":
      return OUTSIDE_COPY.title;
    case "unavailable":
      return gitIsWhy(now) ? null : withCount(BROKEN_COPY.title, now);
    case "ok":
      return was?.state === "held"
        ? OUTSIDE_COPY.ended
        : was?.state === "unavailable"
          ? BROKEN_COPY.works
          : null;
    case "starting":
      return null;
  }
}

function headingOf(
  page: MemoryPage,
  data: PageData,
  title: string | null,
): string {
  switch (page.kind) {
    case "list":
      return LIST_COPY.count(data.graph?.items.length ?? 0);
    case "deleted":
      return DELETED_COPY.title;
    case "memory":
      return escapedText(data.node?.node.title ?? "", true);
    case "version":
      return escapedText(data.version?.node.title ?? "", true);
    case "form":
      return wordsText(formHeading(page.form, page.id, title));
  }
}

interface DiffJob {
  at: number;
  part: boolean;
}

export class MemoryPages {
  private keys = 0;
  private run = 0;
  private link = 0;
  private running = 0;
  private waiting: (() => void)[] = [];
  private news = 0;
  private codeCheck: string | null = null;
  private codeTries = 0;
  private outsideCheck: string | null = null;
  private diffs: DiffJob[] = [];
  private diffRun = 0;
  private diffBusy = false;
  private heldBack: MemoryStatus | null = null;
  private scrolled: (() => number) | null = null;
  private answerLost = false;
  private hushed: number | null = null;
  private readonly asking = new Map<string, boolean>();
  private readonly unused = new Map<string, MemoryCountsResult>();
  readonly edits: MemoryEdits;

  constructor(private readonly host: MemoryHost) {
    this.edits = new MemoryEdits({
      m: () => this.m,
      patch: (patch) => {
        this.patch(patch);
      },
      say: (text, atOnce) => {
        this.say(text, atOnce);
      },
      connected: () => host.connected(),
      ask: (method, params) => this.ask(method, params),
      write: (press, method, params, saving) =>
        this.write(press, method, params, saving),
      open: (scope, page, left) => {
        this.open(scope, page, left);
      },
      back: () => {
        this.back();
      },
      visit: (scope, id) => {
        const visit = this.visit(scope, { kind: "memory", id }, null);
        this.hushed = visit.key;
        return visit;
      },
      list: (scope) => this.visit(scope, { kind: "list" }, null),
      go: (trail) => {
        this.stop();
        this.host.set({ ...this.rested(this.m), trail });
      },
      load: () => {
        if (visitOf(this.m) === null) {
          host.changed();
        }
        void this.load(true);
      },
      readForm: async (scope, page) => {
        const { commits, data } = await this.readFormOf(scope, page);
        const [commit = null, ...others] = commits;
        return others.every((c) => c === commit)
          ? { ...NO_DATA, ...data, commit }
          : null;
      },
      lastKey: () => this.keys,
      refused: refusedData,
      take: (status) => {
        this.take(status, true);
      },
      readWords,
    });
  }

  private get m(): MemoryState {
    return this.host.memory();
  }

  private patch(patch: Partial<MemoryState>): void {
    this.host.set({ ...this.m, ...patch });
  }

  private patchVisit(patch: Partial<MemoryVisit>): void {
    const top = visitOf(this.m);
    if (top !== null) {
      this.patch({
        trail: [...this.m.trail.slice(0, -1), { ...top, ...patch }],
      });
    }
  }

  private say(text: string, atOnce = false): void {
    this.patch({ said: { n: (this.m.said?.n ?? 0) + 1, text, atOnce } });
  }

  private key(): number {
    this.keys += 1;
    return this.keys;
  }

  // At most AT_ONCE requests run; the rest wait their turn.
  private async ask<T>(method: AllowedMethod, params: object): Promise<T> {
    const link = this.link;
    if (this.running >= AT_ONCE) {
      await new Promise<void>((go) => {
        this.waiting.push(go);
      });
    } else {
      this.running += 1;
    }
    try {
      return (await this.host.req(method, params)) as T;
    } finally {
      if (link === this.link) {
        const next = this.waiting.shift();
        if (next === undefined) {
          this.running -= 1;
        } else {
          next();
        }
      }
    }
  }

  private field: string | null = null;

  private visit(
    scope: MemoryScope,
    page: MemoryPage,
    title: string | null,
  ): MemoryVisit {
    return {
      key: this.key(),
      scope,
      page,
      title,
      from: null,
      scroll: 0,
      opened: new Set(
        page.kind === "deleted" && page.id !== null ? [page.id] : [],
      ),
      row: null,
      filter: "",
      busy: false,
      isChanged: false,
      reads: 0,
      data: null,
      error: null,
      refs: NO_CHECK,
      counts: {
        phase: "none",
        own: this.unused.get(countsKey(scope)) ?? null,
        user: this.unused.get(USER_COUNTS) ?? null,
      },
      entries: new Map(),
    };
  }

  // PG1, PG3, TL3: a press outside the page always starts afresh.
  start(
    scope: MemoryScope,
    origin: MemoryOrigin,
    page: MemoryPage,
    title: string | null,
    field: string | null = null,
  ): void {
    this.stop();
    this.field = field;
    this.host.set({
      ...this.rested(this.m),
      card: null,
      origin,
      trail: [this.visit(scope, page, title)],
    });
    void this.load(true);
  }

  // PG3: `from` names what was pressed, so Back can put focus on it again.
  open(scope: MemoryScope, page: MemoryPage, left: Left): void {
    if (visitOf(this.m) === null) {
      return;
    }
    this.stop();
    this.patchVisit({ from: left.from, scroll: left.scroll });
    this.host.set({
      ...this.rested(this.m),
      trail: [...this.m.trail, this.visit(scope, page, left.title)],
    });
    void this.load(true);
  }

  // NT2: the form's field that takes the focus once, in place of the heading.
  takeField(): string | null {
    const { field } = this;
    this.field = null;
    return field;
  }

  back(): void {
    if (visitOf(this.m) === null) {
      return;
    }
    if (this.m.trail.length === 1) {
      this.host.leave(this.m.origin);
      return;
    }
    this.stop();
    this.host.set({ ...this.rested(this.m), trail: this.m.trail.slice(0, -1) });
    void this.load(true);
  }

  // PG3: the page on screen says how far it is scrolled, for when Settings opens over it.
  onScreen(scrolled: () => number): () => void {
    this.scrolled = scrolled;
    return () => {
      if (this.scrolled === scrolled) {
        this.scrolled = null;
      }
    };
  }

  // PG3: the open page with its whole way back, for Settings to go back to.
  left(from: string | null = null): MemoryLeft {
    const scroll = this.scrolled?.() ?? 0;
    this.stop();
    this.patchVisit({ from, scroll });
    const { trail, origin, card } = this.m;
    return { trail, origin, card };
  }

  restore(left: MemoryLeft): void {
    this.stop();
    this.host.set({
      ...this.rested(this.m),
      ...left,
      trail: this.edits.open(left.trail),
    });
    void this.load(true);
  }

  // PG2: the store calls this when anything else takes the page's place.
  closed(): MemoryState {
    this.stop();
    const { m } = this;
    const drafts = visitOf(m) === null ? m.drafts : this.edits.told(m);
    return {
      ...this.rested({ ...m, drafts }),
      card: null,
      trail: [],
      origin: NO_MEMORY.origin,
    };
  }

  private rested(m: MemoryState): MemoryState {
    return {
      ...m,
      dialog: null,
      refused: null,
      lost: false,
      still: false,
      drafts: this.edits.kept(m),
    };
  }

  // LD5: nothing of this page goes on, and a late answer finds nobody waiting.
  private stop(): void {
    this.run += 1;
    this.codeTries = 0;
    this.answerLost = false;
    this.stopCodeCheck();
    this.pauseCard();
    const { refs, counts } = visitOf(this.m) ?? {
      refs: NO_CHECK,
      counts: NO_COUNTS,
    };
    this.patchVisit({
      busy: false,
      refs: { ...refs, asked: false },
      counts: counts.phase === "running" ? { ...counts, phase: "due" } : counts,
    });
  }

  private cancel(checkId: string | null): void {
    if (checkId !== null && this.host.connected()) {
      this.host.req("memory.cancelCheck", { checkId }).catch(() => undefined);
    }
  }

  private stopCodeCheck(): void {
    this.cancel(this.codeCheck);
    this.codeCheck = null;
    const refs = visitOf(this.m)?.refs;
    if (refs?.phase === "running") {
      this.patchVisit({ refs: { ...refs, phase: "due" } });
    }
  }

  // HC4: a paused card keeps what it has read, and what it was reading waits again.
  private pauseCard(): void {
    this.cancel(this.outsideCheck);
    this.outsideCheck = null;
    this.diffRun += 1;
    this.diffBusy = false;
    this.diffs = [];
    const { card } = this.m;
    if (card === null) {
      return;
    }
    if (card.phase === "reading") {
      this.patch({ card: null });
      return;
    }
    this.patchCard({
      part: card.part === "reading" ? "idle" : card.part,
      check:
        card.check.phase === "running"
          ? { ...card.check, phase: "due", asked: null }
          : { ...card.check, asked: null },
      diffs: new Map(
        [...card.diffs].map(([at, d]) => [
          at,
          {
            ...d,
            state: d.state === "reading" ? "waiting" : d.state,
            part: d.part === "reading" ? "waiting" : d.part,
          },
        ]),
      ),
    });
  }

  // LD6, LD8: what is on screen stays; a press whose answer is lost is over, and FM-18 says so after the reconnect.
  onDisconnected(): void {
    const { saving, press } = this.m;
    const lost = this.answerLost || (press !== null && saving === null);
    if (saving !== null) {
      this.edits.lost(saving);
    }
    this.stop();
    this.answerLost = lost;
    this.link += 1;
    this.running = 0;
    this.waiting = [];
    this.asking.clear();
    this.heldBack = null;
    if (press !== null) {
      this.patch({ press: null, saving: null });
    }
  }

  onConnected(): void {
    if (this.answerLost) {
      this.answerLost = false;
      this.patch({ dialog: null, lost: true });
    }
    if (visitOf(this.m) !== null) {
      void this.load(true);
    }
    void this.edits.onConnected();
  }

  // M4 ST2; FM8: while this window's own press runs, its answer comes first.
  onStatus(params: unknown): void {
    if (!isStatus(params)) {
      return;
    }
    if (this.m.press !== null) {
      this.heldBack = params;
      return;
    }
    this.news += 1;
    const was = this.m.status;
    this.take(params, true);
    const top = visitOf(this.m);
    if (top === null || !this.host.connected()) {
      return;
    }
    this.edits.moved();
    const other =
      top.data === null
        ? top.error !== null || top.page.kind === "form"
        : top.data.commit !== (params.commit ?? null);
    if (
      was?.state !== params.state ||
      (was.commit !== params.commit && canRead(params) && !top.busy && other)
    ) {
      void this.load(false);
    }
  }

  private take(status: MemoryStatus, aloud: boolean): void {
    const { status: was, card, dialog } = this.m;
    const seen = dialog?.kind === "fresh" ? dialog.seen : null;
    const over =
      seen === null
        ? dialog?.kind === "undo"
          ? status.state !== "held"
          : dialog !== null && status.state !== "ok"
        : seen.state !== status.state ||
          (seen.reasonKind ?? null) !== (status.reason?.kind ?? null);
    this.patch({
      status,
      still: was?.state === status.state && this.m.still,
      ...(over ? { dialog: null } : {}),
    });
    if (status.state !== "held") {
      this.dropCard();
    } else if (
      card !== null &&
      onUserList(visitOf(this.m)) &&
      !sameChange(card, status)
    ) {
      this.startCard(true);
    }
    const text = aloud ? turned(was, status) : null;
    if (text !== null) {
      this.say(text);
    }
  }

  private dropCard(): void {
    if (this.m.card !== null) {
      this.pauseCard();
      this.patch({ card: null });
    }
  }

  // LD5, LD7: Try again.
  // `isChanged`: the user pressed "This is wrong" on a text that wasn't the newest (V2.5 D10b NT5).
  reload(isChanged = false): void {
    this.patch({ lost: false });
    this.patchVisit({ isChanged });
    void this.load(true);
  }

  // V2.5 D10b NT2: from a dream page, which Back leads to when the dialog opens a form.
  async askDeleteFrom(
    origin: MemoryOrigin,
    scope: MemoryScope,
    node: { id: string; title: string },
  ): Promise<void> {
    if (this.m.status === null) {
      const status = await this.ask<unknown>("memory.getStatus", {}).catch(
        () => null,
      );
      if (!isStatus(status) || visitOf(this.m) !== null) {
        return;
      }
      this.take(status, false);
    }
    this.patch({ origin });
    this.edits.askDeleteOf(scope, node);
  }

  // LD1 to LD4: asks memory's state, then reads the page; what is on screen stays until the answers are in.
  private async load(ask: boolean): Promise<void> {
    if (visitOf(this.m) === null || !this.host.connected()) {
      return;
    }
    this.run += 1;
    const run = this.run;
    this.stopCodeCheck();
    this.patchVisit({ busy: true, error: null });
    try {
      if (ask) {
        const status = await this.ask<unknown>("memory.getStatus", {});
        if (run !== this.run) {
          return;
        }
        if (!isStatus(status)) {
          throw new Error("not a status");
        }
        this.take(status, this.m.press === null);
        this.edits.moved();
      }
      await this.read(run);
    } catch (e) {
      if (run === this.run) {
        await this.failed(run, e);
      }
    }
  }

  private async read(run: number): Promise<void> {
    for (let tries = 0; tries < TRIES; tries += 1) {
      const { status } = this.m;
      const visit = visitOf(this.m);
      if (visit === null || status === null) {
        return;
      }
      if (status.state === "held" && onUserList(visit)) {
        this.openCard(status);
      }
      if (!canRead(status)) {
        this.patchVisit({ busy: false, data: null });
        return;
      }
      const { news } = this;
      const answers = await this.readPage(visit);
      if (run !== this.run) {
        return;
      }
      const [commit = null, ...others] = answers.commits;
      const now = this.m.status;
      if (
        others.every((c) => c === commit) &&
        (news === this.news || (now?.commit ?? null) === commit)
      ) {
        this.loaded(visit, { ...NO_DATA, ...answers.data, commit });
        return;
      }
    }
    this.patchVisit({ busy: false, error: pageError([LOAD_COPY.moving]) });
  }

  private async readPage(
    visit: MemoryVisit,
  ): Promise<{ commits: (string | null)[]; data: Partial<PageData> }> {
    const { scope, page } = visit;
    const graphOf = (s: MemoryScope) =>
      this.ask<MemoryGraphResult>("memory.graph", { scope: s });
    const commit = (r: { commit?: string | null }) => r.commit ?? null;
    switch (page.kind) {
      case "list": {
        const [graph, scopes] = await Promise.all([
          graphOf(scope),
          scope.kind === "user"
            ? this.ask<MemoryScopesResult>("memory.scopes", {})
            : null,
        ]);
        return {
          commits: [graph, ...(scopes === null ? [] : [scopes])].map(commit),
          data: { graph, scopes },
        };
      }
      case "memory": {
        const { id } = page;
        const [graph, node, history] = await Promise.all([
          graphOf(scope),
          this.ask<MemoryNodeResult>("memory.node", { scope, id }),
          this.ask<MemoryHistoryResult>("memory.history", { scope, id }),
        ]);
        return {
          commits: [graph, node, history].map(commit),
          data: { graph, node, history },
        };
      }
      case "version": {
        const { id, commit: at } = page;
        const [graph, userGraph, version] = await Promise.all([
          graphOf(scope),
          scope.kind === "user" ? null : graphOf({ kind: "user" }),
          this.ask<MemoryVersionResult>("memory.version", {
            scope,
            id,
            commit: at,
          }),
        ]);
        return {
          commits: [
            graph,
            version,
            ...(userGraph === null ? [] : [userGraph]),
          ].map(commit),
          data: { graph, userGraph, version },
        };
      }
      case "deleted": {
        const all = await this.ask<MemoryDeletedResult>("memory.deleted", {
          scope,
        });
        const { id } = page;
        const listed = id === null || all.items.some((i) => i.id === id);
        const one =
          listed || !all.more
            ? null
            : await this.ask<MemoryDeletedResult>("memory.deleted", {
                scope,
                id,
              });
        return {
          commits: [all, ...(one === null ? [] : [one])].map(commit),
          data: {
            deleted: {
              items: [...all.items, ...(one?.items ?? [])],
              more: all.more,
              missing: !listed && (one?.items ?? []).length === 0,
            },
          },
        };
      }
      case "form":
        return this.readFormOf(scope, page);
    }
  }

  // FM7: what each form is drawn from and compared with; a restore keeps to the version it showed.
  private async readFormOf(
    scope: MemoryScope,
    page: FormPage,
  ): Promise<{ commits: (string | null)[]; data: Partial<PageData> }> {
    const { form } = page;
    const id = page.id ?? "root";
    const draft = this.m.drafts.get(draftKey(scope, page));
    const from = draft?.fresh.restore?.from ?? page.commit;
    const graphOf = (s: MemoryScope) =>
      this.ask<MemoryGraphResult>("memory.graph", { scope: s });
    const [graph, userGraph, node, preview, history] = await Promise.all([
      form === "edit" ? null : graphOf(scope),
      scope.kind === "project" && (form === "add" || form === "links")
        ? graphOf({ kind: "user" })
        : null,
      form === "edit"
        ? this.ask<MemoryNodeResult>("memory.node", { scope, id })
        : null,
      form === "restore"
        ? this.ask<MemoryRestorePreviewResult>("memory.restorePreview", {
            scope,
            id,
            ...(from === null ? {} : { commit: from }),
          })
        : null,
      form === "restore" && page.at === null
        ? this.ask<MemoryHistoryResult>("memory.history", { scope, id })
        : null,
    ]);
    return {
      commits: [graph, userGraph, node, preview, history]
        .filter((r) => r !== null)
        .map((r) => r.commit ?? null),
      data: { graph, userGraph, node, preview, history },
    };
  }

  private loaded(visit: MemoryVisit, data: PageData): void {
    if (
      visit.page.kind === "form" &&
      !this.edits.loaded(visit, visit.page, data)
    ) {
      this.gone(false);
      return;
    }
    if (visitOf(this.m)?.key !== visit.key) {
      return;
    }
    const refs = visitOf(this.m)?.refs ?? NO_CHECK;
    const has =
      visit.scope.kind === "project" &&
      (visit.page.kind === "list"
        ? (data.graph?.items ?? []).some((i) => i.codeRefCount > 0)
        : visit.page.kind === "memory" &&
          (data.node?.node.codeRefs ?? []).length > 0);
    const checked =
      refs.commit === data.commit &&
      (refs.phase === "done" || refs.phase === "failed");
    this.patchVisit({
      busy: false,
      data,
      error: null,
      reads: visit.reads + 1,
      refs: !has
        ? NO_CHECK
        : checked
          ? refs
          : {
              ...NO_CHECK,
              phase: "due",
              asked: refs.asked,
              commit: data.commit,
            },
      counts:
        visit.page.kind === "list" || visit.page.kind === "memory"
          ? { ...visit.counts, phase: "due" }
          : NO_COUNTS,
    });
    if (visit.data === null && visit.key !== this.hushed) {
      this.say(
        headingOf(visit.page, data, this.edits.onForm()?.fresh.title ?? null),
      );
    }
    if (visit.page.kind === "deleted") {
      for (const id of visitOf(this.m)?.opened ?? []) {
        void this.readEntry(id);
      }
    }
  }

  private async failed(run: number, e: unknown): Promise<void> {
    const visit = visitOf(this.m);
    if (visit === null || dropped(e)) {
      this.patchVisit({ busy: false });
      return;
    }
    const { status } = refusedData(e);
    if (isStatus(status) && status.state !== this.m.status?.state) {
      this.take(status, true);
      if (!canRead(status)) {
        this.patchVisit({ busy: false, data: null });
        return;
      }
    }
    const { page, scope } = visit;
    const id = page.kind === "list" ? null : page.id;
    const reason = reasonOf(e);
    if (
      page.kind === "form" &&
      (reason === "deletedMemory" || reason === "unknownMemory") &&
      this.edits.loaded(visit, page, null)
    ) {
      this.patchVisit({ busy: false, data: null });
      return;
    }
    switch (reason) {
      case "deletedMemory":
        if (visit.data !== null) {
          this.gone(true);
          return;
        }
        this.openDeletedHere();
        return;
      case "unknownMemory":
        this.gone(false);
        return;
      case "unknownVersion": {
        const entry = await this.ask<MemoryDeletedResult>("memory.deleted", {
          scope,
          id,
        }).then(
          (r) => r.items.length > 0,
          () => false,
        );
        if (run === this.run) {
          this.gone(entry);
        }
        return;
      }
      case "unknownProject":
        this.patchVisit({
          busy: false,
          data: null,
          error: pageError([LOAD_COPY.unknownProject], false),
        });
        return;
      default:
        this.patchVisit({ busy: false, error: pageError(readWords(e)) });
    }
  }

  // LD-6, LD-6b.
  private gone(entry: boolean): void {
    this.patchVisit({
      busy: false,
      data: null,
      error: { words: [LOAD_COPY.gone], again: false, gone: true, entry },
    });
  }

  // LD7, P-S23: the deleted list takes the memory's place, so Back goes to where the user came from.
  openDeletedHere(): void {
    const visit = visitOf(this.m);
    if (visit === null || visit.page.kind === "list") {
      return;
    }
    const { scope, page } = visit;
    this.stop();
    this.patch({
      trail: [
        ...this.m.trail.slice(0, -1),
        this.visit(scope, { kind: "deleted", id: page.id }, null),
      ],
    });
    void this.load(true);
  }

  // LD2: called once the page is on screen.
  shown(): void {
    const visit = visitOf(this.m);
    if (visit === null || visit.busy) {
      return;
    }
    if (visit.refs.phase === "due") {
      void this.checkRefs();
    }
    if (visit.counts.phase === "due") {
      void this.readCounts(visit);
    }
  }

  // LD2, LD5, TR6: each scope's numbers are drawn when they come; a failed read leaves them out and says nothing.
  private async readCounts({
    scope,
    page,
    data,
    counts,
  }: MemoryVisit): Promise<void> {
    const { run } = this;
    const graph = data?.graph;
    const withUser =
      page.kind === "list" &&
      scope.kind === "project" &&
      [...(graph?.items ?? []), ...(graph?.linked ?? [])].some(
        (item) => item.scope.kind === "user",
      );
    const read = (of: MemoryScope) =>
      this.ask<unknown>("memory.counts", { scope: of }).then(
        (r) => (isCounts(r) ? this.counted(of, r) : null),
        () => null,
      );
    const land = (patch: Partial<UseCounts>) => {
      const now = visitOf(this.m)?.counts;
      if (run === this.run && now !== undefined) {
        this.patchVisit({ counts: { ...now, ...patch } });
      }
    };
    land({ phase: "running", user: withUser ? counts.user : null });
    const [own] = await Promise.all([
      read(scope).then((answer) => {
        land({ own: answer });
        return answer;
      }),
      withUser
        ? read({ kind: "user" }).then((user) => {
            land({ user });
          })
        : null,
    ]);
    land({ phase: own === null ? "failed" : "done" });
  }

  // TR6: a scope with no finished task is remembered, so its next page keeps no room for numbers and nothing moves.
  private counted(
    scope: MemoryScope,
    answer: MemoryCountsResult,
  ): MemoryCountsResult {
    if (answer.tasks === 0) {
      this.unused.set(countsKey(scope), answer);
    } else {
      this.unused.delete(countsKey(scope));
    }
    return answer;
  }

  // SN5: the tasks of a chat that met a hold; one question at a time, asked again if a task started meanwhile.
  async readNotices(chatId: string): Promise<void> {
    if (!this.host.connected()) {
      return;
    }
    if (this.asking.has(chatId)) {
      this.asking.set(chatId, true);
      return;
    }
    this.asking.set(chatId, false);
    const { link } = this;
    const answer = await this.ask<Partial<MemoryChatNoticesResult> | null>(
      "memory.chatNotices",
      { chatId },
    ).catch(() => null);
    if (link !== this.link) {
      return;
    }
    const again = this.asking.get(chatId) === true;
    this.asking.delete(chatId);
    if (Array.isArray(answer?.notices)) {
      this.patch({
        notices: new Map(this.m.notices).set(
          chatId,
          taskNotices(answer.notices),
        ),
      });
    }
    if (again) {
      await this.readNotices(chatId);
    }
  }

  // TR-13, ND-30: Check again.
  recheckRefs(): void {
    const refs = visitOf(this.m)?.refs;
    if (refs === undefined || refs.asked || !this.host.connected()) {
      return;
    }
    this.codeTries = 0;
    this.patchVisit({ refs: { ...refs, asked: true } });
    void this.checkRefs();
  }

  private async checkRefs(): Promise<void> {
    const visit = visitOf(this.m);
    if (
      visit?.scope.kind !== "project" ||
      visit.data === null ||
      this.codeCheck !== null ||
      !this.host.connected()
    ) {
      return;
    }
    const { commit } = visit.data;
    const { asked } = visit.refs;
    const checkId = `refs-${String(this.key())}`;
    this.codeCheck = checkId;
    this.patchVisit({
      refs: { ...NO_CHECK, phase: "running", asked, commit },
    });
    try {
      const r = await this.ask<MemoryCheckCodeRefsResult>(
        "memory.checkCodeRefs",
        {
          projectId: visit.scope.projectId,
          ...(commit === null ? {} : { commit }),
          ...(visit.page.kind === "memory" ? { id: visit.page.id } : {}),
          checkId,
        },
      );
      if (this.codeCheck !== checkId) {
        return;
      }
      this.codeCheck = null;
      this.codeTries = 0;
      this.codeEnd(asked, {
        ...NO_CHECK,
        phase: "done",
        commit,
        refs: r.refs,
        tips: r.tips,
      });
    } catch (e) {
      if (this.codeCheck !== checkId) {
        return;
      }
      this.codeCheck = null;
      if (reasonOf(e) === "staleView" && this.codeTries < TRIES) {
        this.codeTries += 1;
        this.patchVisit({ refs: { ...NO_CHECK, phase: "due", asked } });
        await this.load(true);
        return;
      }
      const lost = dropped(e);
      this.codeEnd(asked && !lost, {
        ...NO_CHECK,
        phase: lost ? "due" : "failed",
        commit,
      });
    }
  }

  // KB5: a check that ran by itself ends in silence.
  private codeEnd(asked: boolean, refs: RefCheck): void {
    this.patchVisit({ refs });
    const visit = visitOf(this.m);
    if (asked && visit !== null) {
      this.say(checkEnd(visit));
    }
  }

  setFilter(filter: string): void {
    this.patchVisit({ filter });
  }

  setRow(row: string): void {
    this.patchVisit({ row });
  }

  toggleRow(key: string): void {
    const visit = visitOf(this.m);
    if (visit === null) {
      return;
    }
    const opened = new Set(visit.opened);
    if (!opened.delete(key)) {
      opened.add(key);
    }
    this.patchVisit({ opened });
  }

  // DL2: an entry's history is read when it opens.
  toggleEntry(id: string): void {
    this.toggleRow(id);
    const visit = visitOf(this.m);
    if (visit?.opened.has(id) === true && visit.entries.get(id) === undefined) {
      void this.readEntry(id);
    }
  }

  private setEntry(id: string, entry: DeletedEntry): void {
    const visit = visitOf(this.m);
    if (visit !== null) {
      this.patchVisit({ entries: new Map(visit.entries).set(id, entry) });
    }
  }

  async readEntry(id: string): Promise<void> {
    const visit = visitOf(this.m);
    if (
      visit?.data?.deleted?.items.some((i) => i.id === id) !== true ||
      !this.host.connected()
    ) {
      return;
    }
    const { key, reads } = visit;
    const current = () => {
      const top = visitOf(this.m);
      return top?.key === key && top.reads === reads;
    };
    const history = visit.entries.get(id)?.history ?? null;
    this.setEntry(id, { phase: "reading", history, error: null });
    try {
      const r = await this.ask<MemoryHistoryResult>("memory.history", {
        scope: visit.scope,
        id,
      });
      if (current()) {
        this.setEntry(id, { phase: "done", history: r, error: null });
      }
    } catch (e) {
      if (current()) {
        this.setEntry(id, {
          phase: "failed",
          history,
          error: dropped(e) ? null : readWords(e),
        });
      }
    }
  }

  private patchCard(patch: Partial<OutsideCard>): void {
    const { card } = this.m;
    if (card !== null) {
      this.patch({ card: { ...card, ...patch } });
    }
  }

  private setDiff(at: number, patch: Partial<FileDiff>): void {
    const { card } = this.m;
    if (card !== null) {
      const diffs = new Map(card.diffs);
      diffs.set(at, { ...(card.diffs.get(at) ?? UNREAD), ...patch });
      this.patchCard({ diffs });
    }
  }

  // HC8: a card kept while its page was left goes on, unless memory moved meanwhile.
  private openCard(status: MemoryStatus): void {
    const { card } = this.m;
    if (card === null) {
      this.startCard(false);
    } else if (!sameChange(card, status)) {
      this.startCard(true);
    } else if (card.phase === "ready") {
      this.diffs = [...card.diffs].flatMap(([at, d]) =>
        d.state === "waiting" || d.part === "waiting"
          ? [{ at, part: d.state !== "waiting" }]
          : [],
      );
      this.cardShown();
    }
  }

  // HC8: the parts, diffs and checks of the old change go with the old card.
  private startCard(moved: boolean): void {
    this.pauseCard();
    const { status, dialog } = this.m;
    const live = status?.live ?? { kind: "foreign" as const };
    const nothing = status?.live != null && status.live.kind !== "at";
    const card: OutsideCard = {
      key: this.key(),
      live,
      last: status?.commit ?? null,
      phase: nothing ? "nothing" : "reading",
      words: null,
      files: [],
      first: 0,
      more: 0,
      part: "idle",
      capped: false,
      unexpected: [],
      unexpectedMore: 0,
      diffs: new Map(),
      check: NO_OUTSIDE_CHECK,
      moved,
      toProblem: 0,
    };
    this.patch({
      card,
      refused: null,
      dialog: dialog?.kind === "undo" ? null : dialog,
    });
    if (!nothing) {
      void this.readChange(card.key);
    }
  }

  // HC9: Try again, when the list itself couldn't be read.
  retryChange(): void {
    this.startCard(this.m.card?.moved ?? false);
  }

  private async readChange(key: number): Promise<void> {
    try {
      const r = await this.ask<MemoryOutsideChangeResult>(
        "memory.outsideChange",
        {},
      );
      const { card, status } = this.m;
      if (card?.key !== key) {
        return;
      }
      if (r.live.kind !== "at") {
        this.patchCard({
          live: r.live,
          last: r.last ?? null,
          phase: "nothing",
        });
        return;
      }
      const first = Math.min(FIRST_CHANGES, r.files.length);
      const next: OutsideCard = {
        ...card,
        live: r.live,
        last: r.last ?? null,
        phase: "ready",
        files: r.files,
        first,
        more: r.more,
        capped: r.capped != null,
        unexpected: r.unexpected,
        unexpectedMore: r.unexpectedMore,
        diffs: new Map(
          Array.from({ length: first }, (_, at) => [
            at,
            { ...UNREAD, open: true, state: "waiting" },
          ]),
        ),
      };
      const checks = mayCheck(next, status?.canAcknowledge === true);
      this.diffs = [...next.diffs.keys()].map((at) => ({ at, part: false }));
      this.patch({
        card: {
          ...next,
          check: checks ? { ...NO_OUTSIDE_CHECK, phase: "due" } : next.check,
        },
      });
    } catch (e) {
      if (this.m.card?.key !== key || dropped(e)) {
        return;
      }
      if (this.noLongerHeld(e)) {
        return;
      }
      this.patchCard({
        phase: "failed",
        words:
          reasonOf(e) === "notReady"
            ? [OUTSIDE_COPY.notInTime(this.m.status?.canRevert === true)]
            : (partWords(e) ?? readWords(e)),
      });
    }
  }

  // PB5: the page is shown as it now is.
  private noLongerHeld(e: unknown): boolean {
    const reason = reasonOf(e);
    if (
      reason !== "notHeld" &&
      reason !== "noLast" &&
      reason !== "notAllowed" &&
      reason !== "held" &&
      reason !== "unavailable"
    ) {
      return false;
    }
    const { status } = refusedData(e);
    if (isStatus(status)) {
      this.take(status, true);
    }
    void this.load(true);
    return true;
  }

  // HC5: called once the list is on screen.
  cardShown(): void {
    const { card, status } = this.m;
    if (card?.phase !== "ready" || !this.reading()) {
      return;
    }
    const { phase } = card.check;
    if (
      (phase === "due" || phase === "none") &&
      mayCheck(card, status?.canAcknowledge === true)
    ) {
      void this.checkChange();
    }
    void this.readDiffs();
  }

  private reading(): boolean {
    return onUserList(visitOf(this.m)) && this.host.connected();
  }

  // HC3: the next part; one drawn from another change starts the card again.
  async moreChanges(): Promise<void> {
    const { card } = this.m;
    const after = card?.files[card.files.length - 1]?.path;
    if (
      card?.phase !== "ready" ||
      card.part === "reading" ||
      after === undefined ||
      !this.reading()
    ) {
      return;
    }
    const { key } = card;
    this.patchCard({ part: "reading" });
    const { diffRun } = this;
    const current = () => this.m.card?.key === key && diffRun === this.diffRun;
    try {
      const r = await this.ask<MemoryOutsideChangeResult>(
        "memory.outsideChange",
        { after },
      );
      if (!current()) {
        return;
      }
      if (!sameLive(r.live, card.live) || (r.last ?? null) !== card.last) {
        this.startCard(true);
        return;
      }
      this.patchCard({
        part: "idle",
        files: [...(this.m.card?.files ?? []), ...r.files],
        more: r.more,
        capped: card.capped || r.capped != null,
      });
    } catch (e) {
      if (!current()) {
        return;
      }
      if (reasonOf(e) === "staleChange") {
        this.startCard(true);
      } else if (!this.noLongerHeld(e)) {
        this.patchCard({ part: dropped(e) ? "idle" : "failed" });
      }
    }
  }

  // HC4: a change past the first 20 is read when it is opened.
  toggleChange(at: number): void {
    const diff = this.m.card?.diffs.get(at) ?? UNREAD;
    this.setDiff(at, { open: !diff.open });
    if (!diff.open && diff.state === "unread") {
      this.readChangeAt(at);
    }
  }

  readChangeAt(at: number): void {
    this.setDiff(at, { state: "waiting", words: null });
    this.diffs.push({ at, part: false });
    void this.readDiffs();
  }

  moreOfChange(at: number): void {
    this.setDiff(at, { part: "waiting" });
    this.diffs.push({ at, part: true });
    void this.readDiffs();
  }

  // HC6: one press beside Accept tries every change that failed.
  retryFailed(): void {
    for (const [at, diff] of this.m.card?.diffs ?? []) {
      if (diff.state === "failed") {
        this.readChangeAt(at);
      }
    }
  }

  // HC4: one change at a time, and none once the page is left, the window is offline or the card starts again.
  private async readDiffs(): Promise<void> {
    while (!this.diffBusy && this.reading()) {
      const { card } = this.m;
      const job = this.diffs.shift();
      if (job === undefined || card?.phase !== "ready") {
        return;
      }
      this.diffBusy = true;
      const { diffRun } = this;
      const again = await this.readDiff(card, job, diffRun);
      if (!again || diffRun !== this.diffRun) {
        return;
      }
      this.diffBusy = false;
    }
  }

  private async readDiff(
    card: OutsideCard,
    { at, part }: DiffJob,
    diffRun: number,
  ): Promise<boolean> {
    const file = card.files[at];
    if (file === undefined) {
      return true;
    }
    const before = part ? (card.diffs.get(at)?.entries ?? []) : [];
    this.setDiff(at, part ? { part: "reading" } : { state: "reading" });
    try {
      const r = await this.ask<MemoryOutsideFileResult>("memory.outsideFile", {
        ...this.drawnFrom(card),
        path: file.path,
        ...(part ? { skip: before.length } : {}),
      });
      if (diffRun !== this.diffRun) {
        return false;
      }
      this.setDiff(at, {
        state: "done",
        part: "idle",
        words: null,
        entries: [...before, ...r.entries],
        cut: r.cut,
        binary: r.binary,
        lineEndingsOnly: r.lineEndingsOnly,
      });
    } catch (e) {
      if (diffRun !== this.diffRun) {
        return false;
      }
      const reason = reasonOf(e);
      if (reason === "staleChange") {
        this.startCard(true);
        return false;
      }
      if (dropped(e)) {
        this.setDiff(at, part ? { part: "waiting" } : { state: "waiting" });
        return false;
      }
      if (this.noLongerHeld(e)) {
        return false;
      }
      this.setDiff(
        at,
        reason === "outsideUnreadable"
          ? {
              state: "unreadable",
              part: "idle",
              words: REFUSED_COPY.unreadable(refusedData(e).path ?? file.path),
            }
          : part
            ? { part: "failed" }
            : { state: "failed" },
      );
    }
    return true;
  }

  // A4: accept, undo, a check and a diff each name the change the card was drawn from.
  private drawnFrom(card: OutsideCard): object {
    return {
      live: card.live,
      ...(card.last === null ? {} : { last: card.last }),
    };
  }

  // HC5: Check this change again.
  recheckChange(asked: CheckButton): void {
    if (this.outsideCheck === null) {
      void this.checkChange(asked);
    }
  }

  private async checkChange(asked: CheckButton | null = null): Promise<void> {
    const { card } = this.m;
    if (card === null || this.outsideCheck !== null || !this.reading()) {
      return;
    }
    const checkId = `change-${String(this.key())}`;
    this.outsideCheck = checkId;
    const done = (patch: Partial<OutsideCheck>) => {
      this.outsideCheck = null;
      this.patchCard({ check: { ...NO_OUTSIDE_CHECK, asked, ...patch } });
    };
    this.patchCard({
      check: { ...NO_OUTSIDE_CHECK, asked, phase: "running" },
    });
    try {
      const r = await this.ask<MemoryCheckOutsideResult>(
        "memory.checkOutside",
        { ...this.drawnFrom(card), checkId },
      );
      if (this.outsideCheck !== checkId) {
        return;
      }
      if (r.problems.length === 0 && r.more === 0) {
        done({ phase: "passed" });
        this.say(OUTSIDE_COPY.passed);
      } else {
        done({ phase: "problems", problems: r.problems, more: r.more });
        if (asked !== null) {
          this.toProblem();
        }
        this.sayProblems();
      }
    } catch (e) {
      if (this.outsideCheck !== checkId) {
        return;
      }
      const words = partWords(e);
      if (words !== null) {
        done({ phase: "refused", words });
      } else if (reasonOf(e) === "staleChange") {
        this.startCard(true);
      } else {
        done({ phase: dropped(e) ? "due" : "failed" });
        this.noLongerHeld(e);
      }
    }
  }

  // KB5: focus goes to the first problem after the user's own press only.
  private toProblem(): void {
    this.patchCard({ toProblem: (this.m.card?.toProblem ?? 0) + 1 });
  }

  private sayProblems(): void {
    const { card } = this.m;
    if (card !== null) {
      this.say(REFUSED_COPY.problemCount(problemCount(card.check)), true);
    }
  }

  // HC6: one press, with the change the card shows.
  accept(): void {
    const { card, status } = this.m;
    if (card !== null && acceptLine(card, status?.canAcknowledge === true).on) {
      void this.press("accept", "memory.acknowledge", this.drawnFrom(card));
    }
  }

  askUndo(): void {
    if (this.m.press === null) {
      this.patch({ dialog: { kind: "undo" }, refused: null });
    }
  }

  // HC7: with no list on the card, Undo names what memory's status holds.
  undo(): void {
    const { card, status } = this.m;
    if (card === null) {
      return;
    }
    const unread = card.phase === "failed" || card.phase === "reading";
    void this.press(
      "undo",
      "memory.revert",
      this.drawnFrom(
        unread && status?.live != null
          ? { ...card, live: status.live, last: status.commit ?? null }
          : card,
      ),
    );
  }

  askFresh(): void {
    const { status, press } = this.m;
    if (status === null || press !== null) {
      return;
    }
    const kind = status.reason?.kind;
    this.patch({
      refused: null,
      dialog: {
        kind: "fresh",
        seen: {
          state: status.state,
          ...(kind === undefined ? {} : { reasonKind: kind }),
        },
      },
    });
  }

  startFresh(): void {
    const { dialog } = this.m;
    if (dialog?.kind === "fresh") {
      void this.press("fresh", "memory.startFresh", { seen: dialog.seen });
    }
  }

  recheck(): void {
    void this.press("recheck", "memory.recheck", {});
  }

  closeDialog(): void {
    this.patch({ dialog: null, refused: null });
  }

  // MX1, LD8: one at a time, and never sent again by itself.
  private async send(
    press: MemoryPress,
    method: AllowedMethod,
    params: object,
    saving: string | null = null,
  ): Promise<WriteEnd | null> {
    if (this.m.press !== null || !this.host.connected()) {
      return null;
    }
    const { link } = this;
    this.patch({ press, saving, refused: null, lost: false, still: false });
    try {
      const answer = await this.ask<unknown>(method, params);
      return link === this.link ? { answer } : null;
    } catch (error) {
      return link === this.link ? { error } : null;
    }
  }

  // FM8: the write's answer comes first, then the status that waited for it.
  private async write(
    press: MemoryPress,
    method: AllowedMethod,
    params: object,
    saving?: string,
  ): Promise<WriteEnd | null> {
    const end = await this.send(press, method, params, saving);
    if (end === null) {
      return null;
    }
    const later = this.heldBack;
    this.heldBack = null;
    if ("error" in end && dropped(end.error)) {
      if (saving === undefined) {
        this.answerLost = true;
      } else {
        this.edits.lost(saving);
      }
      this.patch({ press: null, saving: null });
      return null;
    }
    this.patch({ press: null, saving: null });
    if (later !== null) {
      this.take(later, true);
    }
    if ("error" in end) {
      const { status } = refusedData(end.error);
      if (isStatus(status)) {
        this.take(status, true);
      }
      this.edits.moved();
      const now = this.m.status;
      const top = visitOf(this.m);
      if (
        later !== null &&
        now !== null &&
        (!canRead(now) || (top?.data?.commit ?? null) !== (now.commit ?? null))
      ) {
        void this.load(false);
      }
    }
    return end;
  }

  private async press(
    press: CardPress,
    method: AllowedMethod,
    params: object,
  ): Promise<void> {
    const end = await this.send(press, method, params);
    if (end === null) {
      return;
    }
    if ("error" in end) {
      this.pressFailed(press, end.error);
      return;
    }
    const { answer } = end;
    const later = this.heldBack;
    this.heldBack = null;
    this.patch({ press: null, dialog: null });
    const status = isStatus(answer) ? answer : later;
    if (status !== null) {
      this.landed(press, status);
    }
    void this.load(true);
  }

  // HC-22, UN-15, UN-16: said for this window's own press.
  private landed(press: CardPress, status: MemoryStatus): void {
    const was = this.m.status;
    this.take(status, false);
    if (status.state !== "ok") {
      const still = press === "recheck" && status.state === "unavailable";
      this.patch({ still });
      const text = still
        ? withCount(BROKEN_COPY.still, status)
        : turned(was, status);
      if (text !== null) {
        this.say(text);
      }
      return;
    }
    this.say(
      press === "accept"
        ? OUTSIDE_COPY.accepted
        : press === "undo"
          ? OUTSIDE_COPY.undone
          : BROKEN_COPY.works,
    );
  }

  private pressFailed(press: CardPress, e: unknown): void {
    const later = this.heldBack;
    this.heldBack = null;
    if (dropped(e)) {
      this.answerLost = true;
      this.patch({ press: null });
      return;
    }
    this.patch({ press: null });
    if (later !== null) {
      this.take(later, true);
    }
    const reason = reasonOf(e);
    if (reason === "staleChange") {
      const { status } = refusedData(e);
      const { card } = this.m;
      if (isStatus(status)) {
        this.take(status, true);
      }
      if (this.m.card !== null && this.m.card.key === card?.key) {
        this.startCard(true);
      }
      return;
    }
    if (this.noLongerHeld(e)) {
      this.patch({ dialog: null });
      return;
    }
    const part = press === "accept" ? partWords(e) : null;
    if (part !== null) {
      this.patchCard({
        check: { ...NO_OUTSIDE_CHECK, phase: "refused", words: part },
      });
      return;
    }
    if (press === "accept" && reason === "checkFailed") {
      const { problems, more } = refusedData(e);
      this.patchCard({
        check: {
          ...NO_OUTSIDE_CHECK,
          phase: "problems",
          problems: problems ?? [],
          more: more ?? 0,
        },
      });
      this.toProblem();
      this.sayProblems();
      return;
    }
    this.patch({ refused: { press, words: pressWords(e, press) } });
  }
}
