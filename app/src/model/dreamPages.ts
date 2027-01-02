// The dream pages, the consent card and the note: what they read, where a press leads, and what it sends (V2.5 D10b).
import type { ProviderId } from "../generated/ProviderId";
import type { DreamItemsResult } from "../generated/DreamItemsResult";
import type { DreamMarksResult } from "../generated/DreamMarksResult";
import type { DreamMemoryResult } from "../generated/DreamMemoryResult";
import type { DreamNotesResult } from "../generated/DreamNotesResult";
import type { DreamNowResult } from "../generated/DreamNowResult";
import type { DreamRejectResult } from "../generated/DreamRejectResult";
import type { DreamReportResult } from "../generated/DreamReportResult";
import type { DreamRunResult } from "../generated/DreamRunResult";
import type { DreamRunsResult } from "../generated/DreamRunsResult";
import type { DreamSetSettingsParams } from "../generated/DreamSetSettingsParams";
import type { DreamSettingsResult } from "../generated/DreamSettingsResult";
import type { DreamStatus } from "../generated/DreamStatus";
import type { DreamUndoPreviewResult } from "../generated/DreamUndoPreviewResult";
import type { MemoryDeletePreviewResult } from "../generated/MemoryDeletePreviewResult";
import type { MemoryNode } from "../generated/MemoryNode";
import type { MemoryNodeResult } from "../generated/MemoryNodeResult";
import type { MemoryScope } from "../generated/MemoryScope";
import { type AllowedMethod, reasonOf } from "../relay/types";
import { relayTag } from "./copy";
import { type DreamKey, tell } from "./dreamCopy";
import { canReject, missingParts, ofItem, ofRun } from "./dreamLearning";
import type { Target } from "./dreamNote";
import {
  type Copy,
  type DreamDialog,
  type DreamFault,
  type DreamPage,
  type DreamVisit,
  type DreamsHost,
  type DreamsLeft,
  type FocusOn,
  type Shown,
  faultOf,
  marksKey,
  scopeOf,
  visitNow,
} from "./dreams";
import { type MemoryOrigin, type MemoryPage, formPage } from "./memory";
import { Reads } from "./reads";

export interface PagesHost extends DreamsHost {
  leave: (origin: MemoryOrigin) => void;
  // A memory's page, over the dream page that is left.
  toMemory: (
    scope: MemoryScope,
    page: MemoryPage,
    field: string | null,
    origin: MemoryOrigin,
  ) => void;
  toMessageBox: () => void;
  toUsage: (provider: ProviderId) => void;
  // The open memory's page is read again.
  toMemoryAgain: (isChanged: boolean) => void;
  // After "This is wrong" on a memory's own page.
  rejected: (scope: MemoryScope, id: string, ids: string[]) => void;
}

const NOTES = 50;
const NIGHTS = 30;
export const MOST_TOKENS = 5_000_000;

type Land<T> = (value: T) => void;
type End<T> = { answer: T } | { error: unknown };

const isLost = (e: unknown): boolean => relayTag(e) === "disconnected";

const CLOSES_UNDO: Readonly<Record<string, DreamKey>> = {
  tooOld: "NT4.tooOld",
  notNewest: "NT4.notNewest",
  alreadyUndone: "NT4.alreadyUndone",
  nothingToUndo: "NT4.nothing",
  unknownRun: "NT4.notNewest",
};

const isBusy = (e: unknown): boolean =>
  ["busy", "dreamStateBusy"].includes(reasonOf(e) ?? "");

const errorKey = (e: unknown): DreamKey =>
  isBusy(e) ? "RU3.busy" : "RU3.failed";

const same = (a: readonly string[], b: readonly string[]): boolean =>
  a.length === b.length && a.every((one, i) => one === b[i]);

// CS3: "150,000" or "150000"; anything else is no whole number.
export function limitOf(text: string): number | null {
  const own = text.trim();
  if (!/^(\d+|\d{1,3}(,\d{3})+)$/.test(own)) {
    return null;
  }
  const n = Number(own.replaceAll(",", ""));
  return n <= MOST_TOKENS ? n : null;
}

export class DreamPages {
  private readonly reads = new Reads();
  private readonly watched = new Map<string, number>();
  private readonly pressing = new Set<string>();
  private keys = 0;
  private focuses = 0;
  private scrolled: (() => number) | null = null;
  // The line of the note that was pressed, for when Back leads to it.
  private pressed: { key: string; index: number } | null = null;
  private announced: string | null = null;
  private stoppedWaiting = false;
  private answered: readonly string[] | null = null;

  constructor(private readonly host: PagesHost) {}

  private get d() {
    return this.host.dreams();
  }

  // --- The connection and what it says ---

  onDisconnected(): void {
    this.reads.cut();
    const { dialog, consent, stop } = this.d;
    const wasPressed = dialog?.busy === true;
    this.pressing.clear();
    this.host.set({
      consent: { ...consent, busy: false },
      stop: stop === "stopping" ? "none" : stop,
      dialog:
        dialog === null || (wasPressed && dialog.kind !== "undo")
          ? null
          : { ...dialog, busy: false },
    });
  }

  onConnected(): void {
    this.readAll();
    const { dialog } = this.d;
    if (dialog?.kind === "undo") {
      void this.previewAgain();
    }
  }

  onFront(): void {
    if (this.d.on && this.host.connected()) {
      this.readNotes();
    }
  }

  onChanged(): void {
    this.host.set({ nowSaid: null });
    this.readAll();
  }

  // Memory moved: what is read from it may say something else now.
  onMemory(): void {
    const kind = visitNow(this.d)?.page.kind;
    if (this.host.connected() && (kind === "learning" || kind === "compare")) {
      this.load();
    }
  }

  onStatus(status: DreamStatus): void {
    this.reads.drop("status");
    this.host.set({ nowSaid: null });
    this.landStatus(status);
  }

  private readAll(): void {
    if (!this.host.connected()) {
      return;
    }
    if (this.d.on) {
      this.readSettings();
      this.readNotes();
    }
    this.load();
    for (const key of this.watched.keys()) {
      this.readWatched(key);
    }
  }

  // DP4: its start and its end, never a step, and only on the page that shows it.
  private sayRun(was: DreamStatus | null, now: DreamStatus): void {
    if (was === null || visitNow(this.d)?.page.kind !== "dreams") {
      return;
    }
    const isStart = was.state !== "running" && was.state !== "paused";
    if (isStart && now.state === "running") {
      this.sayKey("RU3.alreadyRunning");
    } else if (was.state !== "idle" && now.state === "idle") {
      const isStopped = this.d.stop === "stopping";
      this.sayKey(
        !isStopped
          ? "RU3.idle"
          : this.stoppedWaiting
            ? "DP4.stopped.nothing"
            : "DP4.stopped",
      );
    }
  }

  private landStatus(status: DreamStatus): void {
    const { stop } = this.d;
    this.sayRun(this.d.status, status);
    this.host.set({
      status,
      statusFault: null,
      stop:
        status.state !== "idle"
          ? stop === "stopping"
            ? stop
            : "none"
          : stop === "stopping"
            ? this.stoppedWaiting
              ? "nothing"
              : "stopped"
            : stop,
    });
  }

  private read<T>(
    key: string,
    method: AllowedMethod,
    params: object,
    land: Land<T>,
    failed: (e: unknown) => void,
    wanted?: () => boolean,
  ): void {
    this.reads.read(
      key,
      () => this.host.req<T>(method, params),
      (landed) => {
        if ("value" in landed) {
          land(landed.value);
        } else {
          failed(landed.error);
        }
      },
      wanted,
    );
  }

  // RU2: said at once when a page is open to show it.
  private failedRead(e: unknown): DreamFault {
    const fault = faultOf(e);
    if (visitNow(this.d) !== null) {
      this.sayKey(
        fault.kind === "state" ? "RU3.dreamStateUnavailable" : "RU3.failed",
        true,
      );
    }
    return fault;
  }

  readSettings(): void {
    this.read<DreamSettingsResult>(
      "settings",
      "dream.settings",
      {},
      (settings) => {
        const { answered } = this;
        this.answered = null;
        this.host.set({
          settings,
          settingsFault: null,
          ...(answered === null
            ? {}
            : {
                consent: {
                  ...this.d.consent,
                  isNew: settings.ask && !same(answered, settings.providers),
                },
              }),
        });
      },
      (e) => {
        this.host.set({ settingsFault: this.failedRead(e) });
      },
    );
  }

  readNotes(): void {
    this.read<DreamNotesResult>(
      "notes",
      "dream.notes",
      { limit: NOTES },
      (value) => {
        this.host.set({
          notes: { value, readAt: Date.now() },
          notesFault: null,
        });
        if (value.notes.some((n) => !n.seen)) {
          this.readUndo();
        }
      },
      (e) => {
        this.host.set({ notesFault: this.failedRead(e) });
      },
    );
  }

  readStatus(): void {
    this.read<DreamStatus>(
      "status",
      "dream.status",
      {},
      (status) => {
        this.landStatus(status);
      },
      (e) => {
        this.host.set({ statusFault: this.failedRead(e) });
      },
    );
  }

  private readUndo(): void {
    this.read<DreamUndoPreviewResult>(
      "undo",
      "dream.undoPreview",
      {},
      (undo) => {
        this.host.set({ undo: "none" in undo ? null : undo });
      },
      () => {
        this.host.set({ undo: null });
      },
    );
  }

  readRuns(): void {
    const limit = Math.max(NIGHTS, this.d.runs?.entries.length ?? 0);
    this.read<DreamRunsResult>(
      "runs",
      "dream.runs",
      { limit },
      ({ runs, left }) => {
        this.host.set({ runs: { entries: runs, left }, runsFault: null });
      },
      (e) => {
        this.host.set({ runsFault: this.failedRead(e) });
      },
    );
  }

  moreRuns(): void {
    const { runs } = this.d;
    const before = runs?.entries.at(-1)?.run;
    if (before === undefined || !this.host.connected()) {
      return;
    }
    this.read<DreamRunsResult>(
      `runs:${before}`,
      "dream.runs",
      { before, limit: NIGHTS },
      ({ runs: older, left }) => {
        const entries = this.d.runs?.entries ?? [];
        if (entries.at(-1)?.run === before) {
          this.host.set({ runs: { entries: [...entries, ...older], left } });
        }
      },
      (e) => {
        this.host.set({ runsFault: faultOf(e) });
      },
    );
  }

  readReport(): void {
    this.read<DreamReportResult>(
      "report",
      "dream.report",
      {},
      (report) => {
        this.host.set({ report, reportFault: null });
      },
      (e) => {
        this.host.set({ reportFault: this.failedRead(e) });
      },
      () => visitNow(this.d)?.helps === true,
    );
  }

  // --- Marks and scores of the Memory pages ---

  private watch(key: string): () => void {
    this.watched.set(key, (this.watched.get(key) ?? 0) + 1);
    if (this.host.connected()) {
      this.readWatched(key);
    }
    return () => {
      const left = (this.watched.get(key) ?? 1) - 1;
      if (left === 0) {
        this.watched.delete(key);
      } else {
        this.watched.set(key, left);
      }
    };
  }

  watchScore = (id: string): (() => void) => this.watch(`score:${id}`);

  watchMarks = (projectId: string | null): (() => void) =>
    this.watch(`marks:${marksKey(projectId)}`);

  private readWatched(key: string): void {
    const at = key.indexOf(":");
    const own = key.slice(at + 1);
    const isWatched = () => this.watched.has(key);
    if (key.startsWith("score:")) {
      this.read<DreamMemoryResult>(
        key,
        "dream.memory",
        { id: own },
        (score) => {
          this.host.set({ scores: { ...this.d.scores, [own]: score } });
        },
        () => {
          this.host.set({ scores: omit(this.d.scores, own) });
        },
        isWatched,
      );
      return;
    }
    this.read<DreamMarksResult>(
      key,
      "dream.marks",
      own === "" ? {} : { projectId: own },
      (marks) => {
        this.host.set({ marks: { ...this.d.marks, [own]: marks } });
      },
      () => {
        this.host.set({ marks: omit(this.d.marks, own) });
      },
      isWatched,
    );
  }

  // --- The way between the pages ---

  private visit(page: DreamPage): DreamVisit {
    this.keys += 1;
    return {
      key: this.keys,
      page,
      from: null,
      scroll: 0,
      helps: false,
      night: null,
      learning: null,
      nodes: {},
      fault: null,
      seen: new Set(),
      wasHeld: false,
      rejected: null,
      notice: null,
      refused: null,
    };
  }

  // A press outside these pages starts a way of its own.
  start(page: DreamPage, origin: MemoryOrigin): void {
    this.host.set({
      ...RESTED,
      origin,
      trail: [this.visit(page)],
    });
    this.load();
  }

  open(page: DreamPage, from: string | null): void {
    const { trail } = this.d;
    this.host.set({
      ...RESTED,
      trail: [...this.left(from).trail, this.visit(page)],
    });
    if (trail.length === 0) {
      this.host.set({ origin: { kind: "start" } });
    }
    this.load();
  }

  go(target: Target, from: string): void {
    if (target.to === "dream") {
      this.open(target.page, from);
      return;
    }
    if (target.to === "usage") {
      this.host.toUsage(target.provider);
      return;
    }
    this.host.toMemory(target.scope, target.page, target.field, {
      kind: "dreams",
      left: this.left(from),
    });
  }

  back(): void {
    const { trail, origin } = this.d;
    if (trail.length <= 1) {
      this.host.leave(origin);
      return;
    }
    this.host.set({ ...RESTED, trail: rested(trail.slice(0, -1)) });
    this.load();
  }

  // The page on screen says how far it is scrolled, for when another page opens over it.
  onScreen(scrolled: () => number): () => void {
    this.scrolled = scrolled;
    return () => {
      if (this.scrolled === scrolled) {
        this.scrolled = null;
      }
    };
  }

  left(from: string | null = null): DreamsLeft {
    const { trail, origin } = this.d;
    const scroll = this.scrolled?.() ?? 0;
    const top = trail.at(-1);
    return {
      origin,
      trail:
        top === undefined
          ? []
          : [...trail.slice(0, -1), { ...top, from, scroll }],
    };
  }

  restore({ trail, origin }: DreamsLeft): void {
    this.host.set({ ...RESTED, origin, trail: rested(trail) });
    this.load();
  }

  // The store calls this when anything else takes the pages' place.
  closed() {
    return { ...RESTED, trail: [], origin: { kind: "start" } as const };
  }

  private patchVisit(key: number, patch: Partial<DreamVisit>): void {
    this.host.set({
      trail: this.d.trail.map((v) => (v.key === key ? { ...v, ...patch } : v)),
    });
  }

  private focusOn(on: FocusOn): void {
    this.focuses += 1;
    this.host.set({ focus: { n: this.focuses, on } });
  }

  // The focus was put where it was asked for.
  focused(): void {
    if (this.d.focus !== null) {
      this.host.set({ focus: null });
    }
  }

  noteFocused(): void {
    if (this.d.noteFocus !== null) {
      this.host.set({ noteFocus: null });
    }
  }

  // RU2: a page's heading, once what it shows is there.
  sayHeading(text: string): void {
    if (this.d.focus === null) {
      this.host.say(text, false);
    }
  }

  sayAnswer(text: string): void {
    this.host.say(text, false);
  }

  toMessageBox(): void {
    this.host.toMessageBox();
  }

  private sayKey(key: DreamKey, atOnce = false): void {
    this.host.say(tell(key), atOnce);
  }

  load(): void {
    const top = visitNow(this.d);
    if (top === null || !this.host.connected()) {
      return;
    }
    const { page, key } = top;
    switch (page.kind) {
      case "dreams":
        this.readSettings();
        this.readNotes();
        this.readStatus();
        this.readRuns();
        if (top.helps) {
          this.readReport();
        }
        return;
      case "night":
        this.readUndo();
        this.readNight(key, page.run);
        return;
      case "learning":
        this.readLearning(top, page);
        this.readNodes(key, page.copies);
        return;
      case "compare":
        this.readNodes(key, page.copies);
    }
  }

  // Without what else the page asks for: "Try again" repeats only the read that failed.
  readNight(key: number, run: string): void {
    this.read<DreamRunResult>(
      `night:${run}`,
      "dream.run",
      { run },
      (night) => {
        this.patchVisit(key, { night, fault: null });
      },
      (e) => {
        const isGone = reasonOf(e) === "unknownRun";
        this.patchVisit(key, { fault: isGone ? "gone" : this.failedRead(e) });
      },
      () => visitNow(this.d)?.key === key,
    );
  }

  // --- One learning ---

  private readLearning(
    { key }: DreamVisit,
    page: Extract<DreamPage, { kind: "learning" }>,
  ): void {
    const { id, run } = page;
    const failed = (e: unknown) => {
      const isGone = reasonOf(e) === "unknownRun";
      this.patchVisit(key, { fault: isGone ? "gone" : this.failedRead(e) });
    };
    const isWanted = () => visitNow(this.d)?.key === key;
    const at = `learning:${String(key)}`;
    if (run === null) {
      this.read<DreamItemsResult>(
        at,
        "dream.items",
        {},
        ({ items, commit }) => {
          const item = items.find((one) => one.id === id);
          this.landLearning(
            key,
            page,
            item === undefined ? null : ofItem(item, commit),
          );
        },
        failed,
        isWanted,
      );
      return;
    }
    this.read<DreamRunResult>(
      at,
      "dream.run",
      { run },
      ({ learnings, commit }) => {
        const one = learnings.find((l) => l.id === id);
        this.landLearning(
          key,
          page,
          one === undefined ? null : ofRun(one, commit),
        );
      },
      failed,
      isWanted,
    );
  }

  private landLearning(
    key: number,
    { id, orMemory }: Extract<DreamPage, { kind: "learning" }>,
    read: Shown | null,
  ): void {
    const { trail, origin } = this.d;
    const visit = trail.find((v) => v.key === key);
    if (visit === undefined) {
      return;
    }
    const was = visit.learning;
    if (read === null && orMemory !== null && was === null) {
      if (visitNow(this.d)?.key === key) {
        const before = trail.slice(0, -1);
        this.host.toMemory(
          orMemory,
          { kind: "memory", id },
          null,
          before.length === 0
            ? origin
            : { kind: "dreams", left: { trail: before, origin } },
        );
      }
      return;
    }
    if (
      visit.rejected !== null &&
      was !== null &&
      (read === null || read.now === "rejected")
    ) {
      // After the user's own press the page keeps what it said, now marked as wrong.
      const commit = read?.commit ?? was.commit;
      this.patchVisit(key, {
        learning: { ...was, now: "rejected", held: false, commit },
        fault: null,
      });
      if (read === null && was.isMemory) {
        this.findRestored(key, was);
      }
      return;
    }
    this.patchVisit(key, {
      learning: read,
      rejected: null,
      fault: read === null ? "gone" : null,
      wasHeld: visit.wasHeld || read?.held === true,
    });
  }

  // The lists of what is checked don't hold a memory that was brought back.
  private findRestored(key: number, { id, scope }: Shown): void {
    this.read<MemoryNodeResult>(
      `restored:${String(key)}`,
      "memory.node",
      { scope: scopeOf(scope), id },
      () => {
        this.patchVisit(key, { learning: null, rejected: null, fault: "gone" });
      },
      () => undefined,
      () => visitNow(this.d)?.key === key,
    );
  }

  private readNodes(key: number, copies: readonly Copy[]): void {
    for (const { id, scope } of copies) {
      const land = (node: MemoryNode | "gone") => {
        const visit = this.d.trail.find((v) => v.key === key);
        if (visit !== undefined) {
          this.patchVisit(key, { nodes: { ...visit.nodes, [id]: node } });
        }
      };
      this.read<MemoryNodeResult>(
        `node:${String(key)}:${id}`,
        "memory.node",
        { scope, id },
        ({ node }) => {
          land(node);
        },
        (e) => {
          const reason = reasonOf(e);
          if (reason === "unknownMemory" || reason === "deletedMemory") {
            land("gone");
          } else {
            this.patchVisit(key, { fault: this.failedRead(e) });
          }
        },
        () => visitNow(this.d)?.key === key,
      );
    }
  }

  // NT3: a part's end was on screen in a window the user could see.
  sawPart(key: number, part: string): void {
    const visit = this.d.trail.find((v) => v.key === key);
    if (visit === undefined || visit.seen.has(part)) {
      return;
    }
    const before = missingParts(visit);
    const seen = new Set(visit.seen).add(part);
    this.patchVisit(key, { seen });
    if (
      visit.learning?.held === true &&
      before > 0 &&
      missingParts({ ...visit, seen }) === 0
    ) {
      this.sayKey("NT3.accept");
    }
  }

  // One press, one request; null when it is under way already or the connection is gone.
  private async send<T>(
    press: string,
    method: AllowedMethod,
    params: object,
  ): Promise<End<T> | null> {
    if (!this.host.connected() || this.pressing.has(press)) {
      return null;
    }
    this.pressing.add(press);
    try {
      return { answer: await this.host.req<T>(method, params) };
    } catch (error) {
      return { error };
    } finally {
      this.pressing.delete(press);
    }
  }

  async accept(): Promise<void> {
    const visit = visitNow(this.d);
    const one = visit?.learning;
    if (
      visit === null ||
      one?.held !== true ||
      one.commit === null ||
      missingParts(visit) > 0
    ) {
      return;
    }
    const { key } = visit;
    this.patchVisit(key, { refused: null, notice: null });
    const end = await this.send("accept", "dream.accept", {
      id: one.id,
      base: one.commit,
    });
    if (end === null) {
      return;
    }
    if ("answer" in end) {
      const now = this.d.trail.find((v) => v.key === key)?.learning ?? one;
      this.patchVisit(key, {
        learning: { ...now, held: false },
        wasHeld: true,
      });
      this.sayKey("NT3.accepted");
      this.focusOn("notice");
      this.readNotes();
      this.load();
      return;
    }
    const { error } = end;
    switch (isLost(error) ? null : reasonOf(error)) {
      case "staleBase":
        this.patchVisit(key, { notice: "NT3.changed" });
        this.sayKey("NT3.changed", true);
        this.load();
        return;
      case "notWaiting":
      case "unknownLearning":
        this.readNotes();
        this.load();
        return;
      default:
        if (!isLost(error)) {
          this.patchVisit(key, { refused: errorKey(error) });
          this.sayKey(errorKey(error), true);
        }
    }
  }

  // DP3: a candidate is only let go of; a memory comes back by Memory's own form.
  async takeBack(): Promise<void> {
    const visit = visitNow(this.d);
    const one = visit?.learning;
    if (visit === null || one?.now !== "rejected") {
      return;
    }
    const { key } = visit;
    if (one.isMemory) {
      this.host.toMemory(
        scopeOf(one.scope),
        formPage("restore", one.id),
        null,
        {
          kind: "dreams",
          left: this.left("takeBack"),
        },
      );
      return;
    }
    const end = await this.send("takeBack", "dream.dropRejection", {
      id: one.id,
    });
    if (end === null || ("error" in end && isLost(end.error))) {
      return;
    }
    if ("answer" in end || reasonOf(end.error) === "unknownLearning") {
      const isDone = "answer" in end;
      this.patchVisit(key, {
        rejected: null,
        refused: null,
        notice: isDone ? "DP3.takenBack" : null,
        learning: isDone ? { ...one, now: "open" } : one,
      });
      if (isDone) {
        this.sayKey("DP3.takenBack");
        this.focusOn("notice");
      }
      this.load();
      return;
    }
    this.patchVisit(key, { refused: errorKey(end.error) });
    this.sayKey(errorKey(end.error), true);
  }

  // --- "This is wrong" ---

  askWrong(): void {
    const one = visitNow(this.d)?.learning;
    if (one != null && one.commit !== null && canReject(one)) {
      this.openWrong({
        id: one.id,
        scope: scopeOf(one.scope),
        title: one.title,
        base: one.commit,
        inUse: one.now === "live",
        onMemoryPage: false,
      });
    }
  }

  openWrong(
    about: Pick<
      Extract<DreamDialog, { kind: "wrong" }>,
      "id" | "scope" | "title" | "base" | "inUse" | "onMemoryPage"
    >,
  ): void {
    this.host.set({
      dialog: {
        kind: "wrong",
        ...about,
        phase: about.inUse ? "reading" : "ready",
        preview: null,
        choice: "keep",
        changed: 0,
        busy: false,
        error: null,
      },
    });
    if (about.inUse) {
      void this.readWrong(0);
    }
  }

  private wrong(id: string): Extract<DreamDialog, { kind: "wrong" }> | null {
    const { dialog } = this.d;
    return dialog?.kind === "wrong" && dialog.id === id ? dialog : null;
  }

  // `changed` counts the times the lists were read again because they no longer held.
  private async readWrong(changed: number): Promise<void> {
    const { dialog } = this.d;
    if (dialog?.kind !== "wrong") {
      return;
    }
    const { id, scope } = dialog;
    try {
      const preview = await this.host.req<MemoryDeletePreviewResult>(
        "memory.deletePreview",
        { scope, id },
      );
      const now = this.wrong(id);
      if (now !== null) {
        this.host.set({
          dialog: {
            ...now,
            phase: "ready",
            preview,
            choice: "keep",
            changed,
            error: null,
          },
        });
      }
    } catch (e) {
      const now = this.wrong(id);
      if (now !== null && !isLost(e)) {
        this.host.set({ dialog: { ...now, phase: "failed" } });
      }
    }
  }

  previewWrongAgain(): void {
    const { dialog } = this.d;
    if (dialog?.kind === "wrong" && this.host.connected()) {
      this.host.set({ dialog: { ...dialog, phase: "reading" } });
      void this.readWrong(dialog.changed);
    }
  }

  choose(choice: "keep" | "delete"): void {
    const { dialog } = this.d;
    if (dialog?.kind === "wrong" && !dialog.busy) {
      this.host.set({ dialog: { ...dialog, choice } });
    }
  }

  closeDialog(): void {
    this.host.set({ dialog: null });
  }

  async reject(): Promise<void> {
    const { dialog } = this.d;
    if (
      dialog?.kind !== "wrong" ||
      dialog.phase !== "ready" ||
      dialog.busy ||
      !this.host.connected()
    ) {
      return;
    }
    const { id, base, scope, preview, choice, onMemoryPage } = dialog;
    const count = (preview?.orphans.length ?? 0) + (preview?.orphansMore ?? 0);
    this.host.set({ dialog: { ...dialog, busy: true, error: null } });
    const end = await this.send<DreamRejectResult>("reject", "dream.reject", {
      id,
      base,
      ...(count === 0
        ? {}
        : {
            orphans:
              choice === "keep"
                ? { kind: "keep", under: preview?.keepUnder ?? "root" }
                : { kind: "delete", count },
          }),
    });
    if (end === null || ("error" in end && isLost(end.error))) {
      return;
    }
    if ("answer" in end) {
      this.wasRejected(id, scope, end.answer, onMemoryPage);
      return;
    }
    this.rejectFailed(id, end.error, onMemoryPage);
  }

  private wasRejected(
    id: string,
    scope: MemoryScope,
    { ids, madeFrom = [] }: DreamRejectResult,
    onMemoryPage: boolean,
  ): void {
    this.host.set({
      dialog: null,
      trail: this.d.trail.map((v) =>
        v.learning?.id === id
          ? {
              ...v,
              rejected: madeFrom,
              notice: null,
              refused: null,
              learning: { ...v.learning, now: "rejected", held: false },
            }
          : v,
      ),
    });
    this.sayKey("NT5.done");
    if (onMemoryPage) {
      this.host.rejected(scope, id, ids);
    } else {
      this.focusOn("heading");
      this.load();
    }
    if (this.d.on) {
      this.readNotes();
    }
  }

  private rejectFailed(id: string, e: unknown, onMemoryPage: boolean): void {
    const dialog = this.wrong(id);
    const top = visitNow(this.d);
    if (dialog === null) {
      return;
    }
    switch (reasonOf(e)) {
      case "wouldOrphan":
        this.host.set({
          dialog: { ...dialog, busy: false, phase: "reading", choice: "keep" },
        });
        void this.readWrong(dialog.changed + 1);
        this.sayKey("NT4.changed", true);
        return;
      case "staleBase":
        this.host.set({ dialog: null });
        this.sayKey("NT5.changed", true);
        if (onMemoryPage) {
          this.host.toMemoryAgain(true);
        } else if (top !== null) {
          this.patchVisit(top.key, { notice: "NT5.changed" });
          this.focusOn("heading");
          this.load();
        }
        return;
      case "unknownLearning":
      case "unknownMemory":
      case "deletedMemory":
        this.host.set({ dialog: null });
        this.sayKey("DP3.gone", true);
        if (onMemoryPage) {
          this.host.toMemoryAgain(false);
        } else {
          this.focusOn("heading");
          this.load();
        }
        return;
      default: {
        const error = errorKey(e);
        this.host.set({ dialog: { ...dialog, busy: false, error } });
        this.sayKey(error, true);
      }
    }
  }

  // --- Undo ---

  askUndo(): void {
    const { undo } = this.d;
    if (undo !== null) {
      this.host.set({
        undoSaid: null,
        dialog: {
          kind: "undo",
          lists: undo,
          changed: 0,
          busy: false,
          error: null,
        },
      });
    }
  }

  // The lists no longer hold: they are read again, and nothing is sent until the next press.
  private async previewAgain(isMoved = false): Promise<void> {
    try {
      const undo = await this.host.req<DreamUndoPreviewResult>(
        "dream.undoPreview",
        {},
      );
      const { dialog } = this.d;
      if (dialog?.kind !== "undo") {
        return;
      }
      if ("none" in undo) {
        this.noUndo(undo.none);
      } else if (undo.run !== dialog.lists.run) {
        this.host.set({ undo });
        this.noUndo("notNewest", true);
      } else {
        const hasMoved = isMoved || undo.base !== dialog.lists.base;
        this.host.set({
          undo,
          dialog: {
            ...dialog,
            lists: undo,
            changed: dialog.changed + (hasMoved ? 1 : 0),
            busy: false,
            error: null,
          },
        });
        if (hasMoved) {
          this.sayKey("NT4.changed", true);
        }
      }
    } catch (e) {
      const { dialog } = this.d;
      if (dialog?.kind === "undo" && !isLost(e)) {
        const error = errorKey(e);
        this.host.set({ dialog: { ...dialog, busy: false, error } });
      }
    }
  }

  private noUndo(why: string, keepsOther = false): void {
    const undoSaid = CLOSES_UNDO[why] ?? "NT4.nothing";
    this.host.set({
      dialog: null,
      undoSaid,
      ...(keepsOther ? {} : { undo: null }),
    });
    this.sayKey(undoSaid, true);
    this.focusOn("heading");
    this.readUndo();
  }

  async undoNight(): Promise<void> {
    const { dialog } = this.d;
    if (
      dialog?.kind !== "undo" ||
      dialog.busy ||
      !this.host.connected() ||
      dialog.lists.goes.length + dialog.lists.back.length === 0
    ) {
      return;
    }
    const { run, base } = dialog.lists;
    this.host.set({ dialog: { ...dialog, busy: true, error: null } });
    const end = await this.send("undo", "dream.undo", { run, base });
    if (end === null || ("error" in end && isLost(end.error))) {
      return;
    }
    if ("answer" in end) {
      this.host.set({ dialog: null, undo: null, undoSaid: "NT4.done" });
      this.sayKey("NT4.done");
      this.focusOn("heading");
      this.readNotes();
      this.load();
      return;
    }
    const reason = reasonOf(end.error) ?? "";
    if (reason === "staleBase") {
      await this.previewAgain(true);
    } else if (reason in CLOSES_UNDO) {
      this.noUndo(reason);
    } else if (this.d.dialog?.kind === "undo") {
      const error = errorKey(end.error);
      this.host.set({ dialog: { ...this.d.dialog, busy: false, error } });
      this.sayKey(error, true);
    }
  }

  // --- The note ---

  // Said once for each newest night, when its card is drawn.
  noteShown(run: string, words: string): void {
    if (this.announced !== run) {
      this.announced = run;
      this.host.say(words, false);
    }
  }

  closeNote({ run, at }: { run: string; at: string }): void {
    this.host.set({ closed: at });
    this.host
      .req("dream.noteSeen", { run })
      .then(() => {
        this.readNotes();
      })
      .catch(() => undefined);
  }

  // Which line of the note was pressed, so Back can lead to it again.
  pressedInNote(key: string, index: number): void {
    this.pressed = { key, index };
  }

  leftNote(): void {
    this.pressed = null;
  }

  // Back led to where the note is.
  backAtNote(): void {
    if (this.pressed !== null) {
      this.focuses += 1;
      this.host.set({ noteFocus: { n: this.focuses, ...this.pressed } });
      this.pressed = null;
    }
  }

  // --- Yes and no ---

  async consent(
    isYes: boolean,
    providers: readonly string[],
    keepAwake: boolean,
    model: string | null = null,
  ): Promise<boolean> {
    const { settings, consent } = this.d;
    if (
      settings === null ||
      consent.busy ||
      !this.host.connected() ||
      (model === null && !same(providers, settings.providers))
    ) {
      return false;
    }
    this.host.set({ consent: { busy: true, failed: false, isNew: false } });
    const end = await this.send("consent", "dream.consent", {
      enabled: isYes,
      providers,
      keepAwake,
      ...(isYes && model !== null && { model }),
    });
    if (end === null || "error" in end) {
      this.host.set({ consent: { busy: false, failed: true, isNew: false } });
      this.sayKey("CS1.failed", true);
      return false;
    }
    const now = this.d.settings ?? settings;
    this.host.set({
      consent: { busy: false, failed: false, isNew: false },
      settings: {
        ...now,
        enabled: isYes,
        ask: false,
        keepAwake,
        agreed: isYes ? [...providers] : [],
        ...(isYes &&
          model !== null && {
            providers: [...providers],
            models: { dream: model, dreamSkeptic: model },
          }),
      },
      nowSaid: null,
    });
    if (isYes) {
      this.sayKey("CS1.isOn");
    }
    if (visitNow(this.d) === null) {
      this.host.toMessageBox();
    } else {
      this.focusOn("heading");
    }
    this.answered = providers;
    this.readSettings();
    return true;
  }

  showCard(): void {
    this.focusOn("card");
  }

  // --- The settings ---

  private async save(
    at: "off" | "keepAwake" | "limit",
    patch: DreamSetSettingsParams,
  ): Promise<boolean> {
    this.host.set({ settingSaid: null });
    const end = await this.send(`set:${at}`, "dream.setSettings", patch);
    if (end === null) {
      return false;
    }
    if ("error" in end) {
      const isBad = reasonOf(end.error) === "badSetting";
      const key = isBad && at === "limit" ? "CS3.badLimit" : "CS1.failed";
      this.host.set({ settingSaid: { at, key } });
      this.sayKey(key, true);
      return false;
    }
    const { settings } = this.d;
    if (settings !== null) {
      const { nightlyTokens, keepAwake, enabled } = patch;
      this.host.set({
        settings: {
          ...settings,
          ...(nightlyTokens === undefined ? {} : { nightlyTokens }),
          ...(keepAwake === undefined ? {} : { keepAwake }),
          ...(enabled === undefined ? {} : { enabled }),
        },
      });
    }
    this.readSettings();
    return true;
  }

  async turnOff(): Promise<void> {
    if (await this.save("off", { enabled: false })) {
      this.focusOn("card");
    }
  }

  async setKeepAwake(keepAwake: boolean): Promise<void> {
    await this.save("keepAwake", { keepAwake });
  }

  async setLimit(text: string): Promise<boolean> {
    const nightlyTokens = limitOf(text);
    if (nightlyTokens === null) {
      this.host.set({ settingSaid: { at: "limit", key: "CS3.badLimit" } });
      this.sayKey("CS3.badLimit", true);
      return false;
    }
    const before = this.d.settings?.nightlyTokens ?? nightlyTokens;
    const isSaved = await this.save("limit", { nightlyTokens });
    if (isSaved) {
      this.host.set({ raised: nightlyTokens > before });
      this.sayKey("PB1.saved");
    }
    return isSaved;
  }

  changeLimit(): void {
    this.host.set({ raised: true });
    this.focusOn("limit");
  }

  // --- The run now ---

  async dreamNow(): Promise<void> {
    this.host.set({ nowSaid: null });
    const end = await this.send<DreamNowResult>("now", "dream.now", {});
    if (end === null || ("error" in end && isLost(end.error))) {
      return;
    }
    if ("answer" in end && end.answer.started) {
      this.host.set({ stop: "none" });
      return;
    }
    const why =
      "answer" in end
        ? (end.answer.why ?? "other")
        : isBusy(end.error)
          ? "busy"
          : (reasonOf(end.error) ?? "failed");
    const fault = "error" in end ? faultOf(end.error) : null;
    this.host.set({
      nowSaid: {
        why,
        fault: fault?.kind === "state" ? fault : null,
        ...("answer" in end && {
          provider: end.answer.provider,
          size: end.answer.size,
        }),
      },
      stop: "none",
    });
    if (["notAnswered", "off", "providerNotAgreed"].includes(why)) {
      this.readSettings();
      this.focusOn("card");
    }
  }

  async stop(): Promise<void> {
    const { status, stop } = this.d;
    if (stop === "stopping" || !this.host.connected()) {
      return;
    }
    this.stoppedWaiting = status?.state === "waiting";
    this.host.set({ stop: "stopping" });
    const end = await this.send("stop", "dream.stop", {});
    if (end !== null && "error" in end) {
      this.host.set({
        stop: "none",
        ...(isLost(end.error) ? {} : { nowSaid: { why: "busy", fault: null } }),
      });
    }
  }

  // --- "Is it helping?" ---

  toggleHelps(): void {
    const top = visitNow(this.d);
    if (top !== null) {
      this.patchVisit(top.key, { helps: !top.helps });
      if (!top.helps && this.host.connected()) {
        this.readReport();
      }
    }
  }

  // --- Starting fresh ---

  askFresh(seen: string): void {
    this.host.set({
      dialog: { kind: "fresh", seen, busy: false, error: null },
    });
  }

  async startFresh(): Promise<void> {
    const { dialog } = this.d;
    if (dialog?.kind !== "fresh" || dialog.busy || !this.host.connected()) {
      return;
    }
    this.host.set({ dialog: { ...dialog, busy: true, error: null } });
    const end = await this.send("fresh", "dream.startFresh", {
      seen: dialog.seen,
    });
    if (end === null || ("error" in end && isLost(end.error))) {
      return;
    }
    if ("answer" in end || reasonOf(end.error) === "notAllowed") {
      this.host.set({
        dialog: null,
        nowSaid: null,
        notesFault: null,
        runsFault: null,
      });
      if ("answer" in end) {
        this.host.set({ runs: null, notes: null, undo: null, report: null });
        this.sayKey("RU6.done");
      }
      this.focusOn("heading");
      this.readAll();
      return;
    }
    const error = errorKey(end.error);
    this.host.set({ dialog: { ...dialog, busy: false, error } });
    this.sayKey(error, true);
  }
}

// What a page says for a moment goes when it is left.
const RESTED = {
  dialog: null,
  settingSaid: null,
  raised: false,
  undoSaid: null,
  focus: null,
} as const;

// NT3: a page that is opened again is read again.
const rested = (trail: readonly DreamVisit[]): readonly DreamVisit[] =>
  trail.map((v) => ({ ...v, seen: new Set(), notice: null, refused: null }));

function omit<T>(
  all: Readonly<Record<string, T>>,
  key: string,
): Record<string, T> {
  return Object.fromEntries(Object.entries(all).filter(([k]) => k !== key));
}
