// The Memory page's changes: the drafts, the one write at a time, pinning, and the delete dialog (M5 FM, LN, DR).
import type { MemoryDeletePreviewResult } from "../generated/MemoryDeletePreviewResult";
import type { MemoryHeadResult } from "../generated/MemoryHeadResult";
import type { MemoryRefusedData } from "../generated/MemoryRefusedData";
import type { MemoryScope } from "../generated/MemoryScope";
import type { MemoryStatus } from "../generated/MemoryStatus";
import { type AllowedMethod, reasonOf } from "../relay/types";
import {
  type DeleteDialog,
  type FormPage,
  type MemoryPress,
  type MemoryState,
  type MemoryVisit,
  type PageData,
  formPage,
  sameScope,
  visitOf,
} from "./memory";
import { REFUSED_COPY, type Words, wordsText } from "./memoryCopy";
import {
  type Draft,
  type ErrorPlace,
  type Fresh,
  addRef,
  draftKey,
  draftLine,
  freshOf,
  isKept,
  keepText,
  newDraft,
  reloadText,
  saveRequest,
  saveState,
  settle,
  whereScope,
} from "./memoryDrafts";
import { FORM_COPY, REMOVE_COPY, SAVE_REFUSED } from "./memoryFormCopy";

export type WriteEnd = { answer: unknown } | { error: unknown };

export interface Left {
  from: string | null;
  scroll: number;
  title: string | null;
}

// What the changes need of the pages: their state, one write at a time, and the ways to move and read again.
export interface EditHost {
  m: () => MemoryState;
  patch: (patch: Partial<MemoryState>) => void;
  say: (text: string, atOnce?: boolean) => void;
  connected: () => boolean;
  ask: <T>(method: AllowedMethod, params: object) => Promise<T>;
  write: (
    press: MemoryPress,
    method: AllowedMethod,
    params: object,
    saving?: string,
  ) => Promise<WriteEnd | null>;
  open: (scope: MemoryScope, page: FormPage, left: Left) => void;
  back: () => void;
  visit: (scope: MemoryScope, id: string) => MemoryVisit;
  list: (scope: MemoryScope) => MemoryVisit;
  go: (trail: readonly MemoryVisit[]) => void;
  load: () => void;
  readForm: (scope: MemoryScope, page: FormPage) => Promise<PageData | null>;
  lastKey: () => number;
  refused: (e: unknown) => Partial<MemoryRefusedData>;
  take: (status: MemoryStatus) => void;
  readWords: (e: unknown) => Words;
}

const TOMBSTONE = /(?:^|\/)tombstones\/([^/]+)\.toml$/;

// LD8: whether anything may be written now.
export function canWrite(m: MemoryState, connected: boolean): boolean {
  return connected && m.press === null && m.status?.state === "ok";
}

const GONE: readonly unknown[] = [
  "staleBase",
  "unknownMemory",
  "deletedMemory",
  "unknownVersion",
];

// FM5: whether the user has changed anything, for as long as the draft lives.
const typed = (was: Draft, now: Draft): Draft =>
  now.now === was.now ? now : { ...now, touched: true };

export class MemoryEdits {
  private readonly finished = new Map<string, number>();
  private asked: string | null = null;
  private failures = 0;
  private previews = 0;

  constructor(private readonly host: EditHost) {}

  private draft(key: string): Draft | null {
    return this.host.m().drafts.get(key) ?? null;
  }

  private put(d: Draft): void {
    this.host.patch({ drafts: new Map(this.host.m().drafts).set(d.key, d) });
  }

  private drop(keys: readonly string[]): void {
    const drafts = new Map(this.host.m().drafts);
    for (const key of keys) {
      drafts.delete(key);
      this.finished.set(key, this.host.lastKey());
    }
    this.host.patch({ drafts });
  }

  // FM6, DR5: a form left with nothing changed leaves no draft, and DR-15 beside Restore goes with the user.
  kept(m: MemoryState): ReadonlyMap<string, Draft> {
    const left = this.onForm();
    const all =
      left === null || left.failedAt === null
        ? m.drafts
        : new Map(m.drafts).set(left.key, { ...left, failedAt: null });
    const drafts = new Map([...all].filter(([, d]) => isKept(d, m.saving)));
    if (left?.replaces === true && drafts.has(left.key)) {
      return drafts.set(left.key, {
        ...left,
        failedAt: null,
        replaces: false,
      });
    }
    return drafts.size === all.size ? all : drafts;
  }

  // FM8: FM-13b's lines go with the user who leaves Memory.
  told(m: MemoryState): ReadonlyMap<string, Draft> {
    return new Map(
      [...m.drafts].map(([key, d]) => [key, { ...d, failedAt: null }]),
    );
  }

  // FM8: a save that failed while its form wasn't open.
  private failedAway(d: Draft): Draft {
    this.failures += 1;
    return { ...d, failedAt: this.failures };
  }

  // PG3: a form that was saved or discarded is no longer on anyone's way back.
  open(trail: readonly MemoryVisit[]): readonly MemoryVisit[] {
    return trail.filter(
      ({ key, scope, page }) =>
        page.kind !== "form" ||
        key > (this.finished.get(draftKey(scope, page)) ?? 0),
    );
  }

  // LD8, FM6: with a draft the form opens in every state; without one it is a writing button.
  openForm(scope: MemoryScope, page: FormPage, left: Left): void {
    const m = this.host.m();
    const draft = this.draft(draftKey(scope, page));
    if (draft === null && !canWrite(m, this.host.connected())) {
      return;
    }
    this.host.open(scope, draft?.page ?? page, left);
  }

  onForm(): Draft | null {
    const visit = visitOf(this.host.m());
    return visit?.page.kind === "form"
      ? this.draft(draftKey(visit.scope, visit.page))
      : null;
  }

  private isOpen(key: string): boolean {
    return this.onForm()?.key === key;
  }

  change(edit: (d: Draft) => Draft): void {
    const d = this.onForm();
    if (d !== null && this.host.m().saving !== d.key) {
      this.put(typed(d, edit(d)));
    }
  }

  // FM7: what a read of the open form's memory does to its draft; false when there is neither.
  loaded(visit: MemoryVisit, page: FormPage, data: PageData | null): boolean {
    const key = draftKey(visit.scope, page);
    const asked = this.asked === key;
    this.asked = null;
    const fresh = data === null ? null : freshOf(visit.scope, page, data);
    const d = this.draft(key);
    if (d === null) {
      if (fresh !== null) {
        this.put(newDraft(visit.scope, page, fresh));
      }
      return fresh !== null;
    }
    this.settled(d, fresh, asked);
    return true;
  }

  private settled(d: Draft, fresh: Fresh | null, asked: boolean): void {
    const next = settle(d, fresh, asked);
    if (next === "saved") {
      this.done(d, d.page.id ?? "");
      return;
    }
    const told =
      (next.notice !== null &&
        (next.notice !== d.notice || next.pending !== d.pending)) ||
      (next.underGone && !d.underGone) ||
      next.errors !== d.errors;
    const shown =
      asked && told ? { ...next, toProblem: next.toProblem + 1 } : next;
    this.put(
      next.notSaved && !d.notSaved && !this.isOpen(d.key)
        ? this.failedAway(shown)
        : shown,
    );
  }

  keep(): void {
    this.change(keepText);
  }

  reload(): void {
    this.change(reloadText);
  }

  // FM6: at once, and back to the page the form was opened from.
  discard(): void {
    const d = this.onForm();
    const m = this.host.m();
    if (d === null || m.saving === d.key) {
      return;
    }
    this.host.back();
    this.drop([d.key]);
    this.host.patch({ trail: this.open(this.host.m().trail) });
  }

  // FM4: the branch and commit of the project's folder as it is now.
  async addReference(): Promise<void> {
    const d = this.onForm();
    if (d?.scope.kind !== "project" || !this.host.connected()) {
      return;
    }
    const { key, scope } = d;
    const land = (edit: (d: Draft) => Draft) => {
      const now = this.draft(key);
      if (now !== null) {
        this.put(typed(now, edit(now)));
      }
    };
    try {
      const head = await this.host.ask<MemoryHeadResult>("memory.head", {
        projectId: scope.projectId,
      });
      land((now) => ({
        ...addRef(now, {
          branch: head.branch ?? "",
          commit: head.commit,
          typed: false,
        }),
        head: null,
      }));
    } catch (e) {
      const reason = reasonOf(e);
      land((now) =>
        reason === "noHead"
          ? {
              ...addRef(now, { branch: "", commit: "", typed: true }),
              head: [FORM_COPY.noHead],
            }
          : {
              ...now,
              head:
                reason === "noCommits"
                  ? [FORM_COPY.noCommits]
                  : reason === "unknownProject"
                    ? this.writeWords(e)
                    : this.host.readWords(e),
            },
      );
    }
  }

  // MX1, FM8: one press, one write.
  async save(): Promise<void> {
    const d = this.onForm();
    if (
      d === null ||
      !saveState(d, canWrite(this.host.m(), this.host.connected())).on
    ) {
      return;
    }
    this.put({ ...d, words: null, notSaved: false, replaces: false });
    const { method, params } = saveRequest(d);
    const end = await this.host.write("save", method, params, d.key);
    if (end === null) {
      return;
    }
    if ("answer" in end) {
      const { id } = end.answer as { id?: string };
      this.done(d, id ?? d.page.id ?? "");
    } else {
      this.saveFailed(d.key, end.error);
    }
  }

  // FM9: the answer never came, and the next read says what became of it.
  lost(key: string): void {
    const d = this.draft(key);
    if (d !== null) {
      this.put({ ...d, lost: true });
    }
  }

  // FM8, FM9: a save whose form isn't on screen is looked up by itself.
  async onConnected(): Promise<void> {
    for (const d of [...this.host.m().drafts.values()]) {
      if (d.lost && !this.isOpen(d.key)) {
        await this.refresh(d.key, false);
      }
    }
  }

  private async refresh(key: string, asked: boolean): Promise<void> {
    const d = this.draft(key);
    if (d === null) {
      return;
    }
    let fresh: Fresh | null = null;
    try {
      const data = await this.host.readForm(d.scope, d.page);
      if (data === null) {
        return;
      }
      fresh = freshOf(d.scope, d.page, data);
    } catch (e) {
      if (!GONE.includes(reasonOf(e))) {
        return;
      }
    }
    const now = this.draft(key);
    if (now === null || this.isOpen(key)) {
      return;
    }
    this.settled(now, fresh, asked);
    const after = this.draft(key);
    const said = after === null ? null : draftLine(after);
    if (said !== null) {
      this.host.say(wordsText(said), true);
    }
  }

  // FM2, FM3, FM8, DR5: where a save that worked leads, when its form is still open.
  private done(d: Draft, id: string): void {
    const open = this.isOpen(d.key);
    this.drop([d.key]);
    const trail = [...this.open(this.host.m().trail)];
    const { form } = d.page;
    if (open && (form === "add" || form === "edit" || form === "restore")) {
      const isIt = (v: MemoryVisit | undefined) =>
        v?.page.kind === "memory" && v.page.id === id;
      while (
        form === "restore" &&
        trail[trail.length - 1]?.page.kind === "version"
      ) {
        trail.pop();
      }
      if (form === "restore" && isIt(trail[trail.length - 1])) {
        trail.pop();
      }
      if (!isIt(trail[trail.length - 1])) {
        trail.push(this.host.visit(whereScope(d), id));
      }
    }
    if (open) {
      this.host.go(trail);
    } else {
      this.host.patch({ trail });
    }
    this.host.say(FORM_COPY.saved);
    this.host.load();
  }

  // PB5: the one line of a refused write, or null when the refusal is shown another way.
  private writeWords(e: unknown): Words | null {
    switch (reasonOf(e)) {
      case "notReady":
      case "busy":
        return [REFUSED_COPY.busy];
      case "secretsUnavailable":
        return [SAVE_REFUSED.noSecrets];
      case "tooLarge":
        return [FORM_COPY.tooLong];
      case "tooManyChanges":
        return [SAVE_REFUSED.tooMany];
      case "unknownProject":
        return [SAVE_REFUSED.unknownProject];
      case "held":
      case "unavailable":
      case "cancelled":
        return null;
      default:
        return this.host.readWords(e);
    }
  }

  private saveFailed(key: string, e: unknown): void {
    const was = this.draft(key);
    if (was === null) {
      return;
    }
    const open = this.isOpen(key);
    const d = open ? was : this.failedAway(was);
    this.put(d);
    const reason = reasonOf(e);
    const at = (place: ErrorPlace, text: string) => {
      this.put({
        ...d,
        errors: { ...d.errors, [place]: [text] },
        toProblem: d.toProblem + 1,
      });
      if (!open) {
        this.host.say(text, true);
      }
    };
    if (GONE.includes(reason)) {
      if (open) {
        this.asked = key;
        this.host.load();
      } else {
        void this.refresh(key, true);
      }
      return;
    }
    switch (reason) {
      case "checkFailed": {
        const { problems, more } = this.host.refused(e);
        const all = problems ?? [];
        this.put({
          ...d,
          problems: all,
          more: more ?? 0,
          toProblem: d.toProblem + 1,
        });
        this.host.say(
          REFUSED_COPY.problemCount(all.length + (more ?? 0)),
          true,
        );
        return;
      }
      case "badParent":
        at("under", SAVE_REFUSED.parent);
        return;
      case "badEntries":
        at("entries", SAVE_REFUSED.entries);
        if (open) {
          this.host.load();
        }
        return;
      case "badBody":
        at("body", SAVE_REFUSED.body);
        return;
      default: {
        const words = this.writeWords(e);
        this.put({ ...d, words, problems: [], more: 0 });
        if (words !== null && !open) {
          this.host.say(wordsText(words), true);
        }
      }
    }
  }

  // DR1, DR6: at once, from the page as it is drawn.
  async pin(): Promise<void> {
    const visit = visitOf(this.host.m());
    const node = visit?.data?.node?.node;
    const base = visit?.data?.commit;
    if (
      visit === null ||
      node === undefined ||
      typeof base !== "string" ||
      !canWrite(this.host.m(), this.host.connected())
    ) {
      return;
    }
    const pinned = !node.pinned;
    const end = await this.host.write("pin", "memory.pin", {
      base,
      scope: visit.scope,
      id: node.id,
      pinned,
    });
    if (end === null) {
      return;
    }
    if ("answer" in end) {
      this.showPinned(visit.key, pinned, end.answer);
      this.host.say(FORM_COPY.saved);
      this.host.load();
      return;
    }
    const reason = reasonOf(end.error);
    const words =
      reason === "staleBase"
        ? [FORM_COPY.pinAgain]
        : GONE.includes(reason)
          ? null
          : this.writeWords(end.error);
    this.refuse("pin", words);
    if (GONE.includes(reason)) {
      this.host.load();
    }
  }

  private refuse(press: MemoryPress, words: Words | null): void {
    if (words !== null) {
      this.host.patch({ refused: { press, words } });
    }
  }

  // DR1: the button says the new state at once, so a quick second press isn't drawn from the old one.
  private showPinned(key: number, pinned: boolean, answer: unknown): void {
    const { commit } = answer as { commit?: string };
    this.host.patch({
      trail: this.host.m().trail.map((v) => {
        const now = v.data?.node;
        return v.key !== key || v.data === null || now == null
          ? v
          : {
              ...v,
              data: {
                ...v.data,
                commit: commit ?? v.data.commit,
                node: { ...now, node: { ...now.node, pinned } },
              },
            };
      }),
    });
  }

  // DR2: the dialog opens at once and says what goes once the daemon has.
  askDelete(): void {
    const m = this.host.m();
    const visit = visitOf(m);
    const node = visit?.data?.node?.node;
    if (
      visit === null ||
      node === undefined ||
      !canWrite(m, this.host.connected())
    ) {
      return;
    }
    this.askDeleteOf(visit.scope, node);
  }

  // V2.5 D10b NT2: a dream page deletes a copy with the same dialog.
  askDeleteOf(
    scope: MemoryScope,
    { id, title }: { id: string; title: string },
  ): void {
    if (!canWrite(this.host.m(), this.host.connected())) {
      return;
    }
    this.host.patch({
      refused: null,
      dialog: {
        kind: "delete",
        scope,
        id,
        title,
        phase: "reading",
        words: null,
        preview: null,
        choice: "keep",
        again: false,
        secrets: new Map(),
        problems: [],
        more: 0,
      },
    });
    void this.readPreview(false);
  }

  private get dialog(): DeleteDialog | null {
    const { dialog } = this.host.m();
    return dialog?.kind === "delete" ? dialog : null;
  }

  private patchDialog(patch: Partial<DeleteDialog>): void {
    const { dialog } = this;
    if (dialog !== null) {
      this.host.patch({ dialog: { ...dialog, ...patch } });
    }
  }

  // LD4, DR6: memory moved under the open dialog; a preview still on its way is compared when it comes.
  moved(): void {
    const { dialog } = this;
    const { press, status } = this.host.m();
    if (
      dialog !== null &&
      press === null &&
      dialog.phase !== "reading" &&
      (dialog.preview?.commit ?? null) !== (status?.commit ?? null)
    ) {
      this.host.patch({ refused: null });
      void this.readPreview(dialog.preview !== null);
    }
  }

  async readPreview(again: boolean): Promise<void> {
    const { dialog } = this;
    if (dialog === null || !this.host.connected()) {
      return;
    }
    this.previews += 1;
    const n = this.previews;
    const { scope, id } = dialog;
    this.patchDialog({ phase: "reading", words: null });
    let patch: Partial<DeleteDialog>;
    try {
      patch = {
        phase: "ready",
        preview: await this.preview(scope, id, n),
        choice: "keep",
        again,
        secrets: new Map(),
        problems: [],
        more: 0,
      };
    } catch (e) {
      if (GONE.includes(reasonOf(e)) && n === this.previews) {
        this.gone();
        return;
      }
      patch = { phase: "failed", words: this.host.readWords(e) };
    }
    if (n === this.previews && this.dialog?.id === id) {
      this.patchDialog(patch);
    }
  }

  private async preview(
    scope: MemoryScope,
    id: string,
    n: number,
  ): Promise<MemoryDeletePreviewResult> {
    const { status } = this.host.m();
    const preview = await this.host.ask<MemoryDeletePreviewResult>(
      "memory.deletePreview",
      { scope, id },
    );
    const now = this.host.m().status;
    return n === this.previews &&
      this.dialog !== null &&
      now !== status &&
      (now?.commit ?? null) !== preview.commit
      ? this.preview(scope, id, n)
      : preview;
  }

  // HC8's way for a memory that went meanwhile: the page as it now is.
  private gone(): void {
    this.host.patch({ dialog: null, refused: null });
    this.host.load();
  }

  choose(choice: DeleteDialog["choice"]): void {
    if (this.host.m().press === null) {
      this.patchDialog({ choice });
    }
  }

  // DR2, DR3: names the preview it was drawn from, and how many go with it.
  async remove(): Promise<void> {
    const { dialog } = this;
    const preview = dialog?.preview ?? null;
    if (dialog === null || preview === null || !mayDelete(dialog)) {
      return;
    }
    const { scope, id, choice } = dialog;
    const count = preview.orphans.length + preview.orphansMore;
    const end = await this.host.write("delete", "memory.delete", {
      base: preview.commit,
      scope,
      id,
      ...(count === 0
        ? {}
        : {
            orphans:
              choice === "keep"
                ? { kind: "keep", under: preview.keepUnder ?? "root" }
                : { kind: "delete", count },
          }),
    });
    if (end === null) {
      return;
    }
    if ("answer" in end) {
      const { ids } = end.answer as { ids?: string[] };
      this.removed(scope, id, ids ?? [id]);
    } else {
      this.removeFailed(end.error);
    }
  }

  // V2.5 D10b MP2: said to be wrong on its own page, which ends as a delete does.
  rejected(scope: MemoryScope, id: string, ids: string[]): void {
    this.removed(scope, id, ids, null);
  }

  // DR4, FM6: back to the list, and the drafts of what is gone go with it.
  private removed(
    scope: MemoryScope,
    id: string,
    ids: string[],
    said: string | null = REMOVE_COPY.done,
  ): void {
    const m = this.host.m();
    this.drop(
      [...m.drafts.values()]
        .filter(
          (d) =>
            sameScope(d.scope, scope) &&
            d.page.id !== null &&
            ids.includes(d.page.id),
        )
        .map((d) => d.key),
    );
    const { trail } = this.host.m();
    const page = visitOf(m)?.page;
    const at = trail.map((v) => v.page.kind).lastIndexOf("list");
    const list = trail[at];
    this.host.patch({ dialog: null });
    if (page?.kind === "memory" && page.id === id) {
      this.host.go(
        list === undefined
          ? [this.host.list(scope)]
          : [...trail.slice(0, at), { ...list, from: null, scroll: 0 }],
      );
    } else {
      this.host.patch({ trail: this.open(trail) });
    }
    if (said !== null) {
      this.host.say(said);
    }
    this.host.load();
  }

  private removeFailed(e: unknown): void {
    const reason = reasonOf(e);
    if (reason === "staleBase" || reason === "wouldOrphan") {
      if (this.dialog === null) {
        this.refuse("delete", [REMOVE_COPY.again]);
        this.host.load();
      } else if (this.dialog.phase !== "reading") {
        void this.readPreview(true);
      }
      return;
    }
    if (GONE.includes(reason)) {
      this.gone();
      return;
    }
    if (reason === "checkFailed" && this.dialog !== null) {
      const { problems, more } = this.host.refused(e);
      const secrets = new Map(this.dialog.secrets);
      const others = (problems ?? []).filter((p) => {
        const id = TOMBSTONE.exec(p.path)?.[1];
        if (p.code !== "secret" || id === undefined) {
          return true;
        }
        secrets.set(id, p.name ?? null);
        return false;
      });
      this.patchDialog({ secrets, problems: others, more: more ?? 0 });
      this.host.say(
        REFUSED_COPY.problemCount((problems ?? []).length + (more ?? 0)),
        true,
      );
      return;
    }
    this.refuse(
      "delete",
      reason === "checkFailed" ? [REFUSED_COPY.failed] : this.writeWords(e),
    );
  }

  // DR-14: the edit form of the memory whose title was refused.
  editTitle(id: string, left: Left): void {
    const { dialog } = this;
    if (dialog !== null) {
      this.host.patch({ dialog: null, refused: null });
      this.openForm(dialog.scope, formPage("edit", id), left);
    }
  }
}

// DR2: Delete is off while the choice on screen takes a memory whose title was refused.
export function mayDelete(d: DeleteDialog): boolean {
  return d.phase === "ready" && refusedTitles(d).length === 0;
}

export function refusedTitles(
  d: DeleteDialog,
): { id: string; name: string | null }[] {
  return [...d.secrets]
    .filter(([id]) => id === d.id || d.choice === "delete")
    .map(([id, name]) => ({ id, name }));
}
