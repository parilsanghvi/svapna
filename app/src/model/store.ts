// The window's state: connection, sidebar, the open chat and its draft, cards; updated only from relay events and answers (P1.6 S1 to S14, N4).
import { useSyncExternalStore } from "react";
import type { ChatCreateResult } from "../generated/ChatCreateResult";
import type { ChatEventParams } from "../generated/ChatEventParams";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatListResult } from "../generated/ChatListResult";
import type { ChatQueueChangedParams } from "../generated/ChatQueueChangedParams";
import type { ChatState } from "../generated/ChatState";
import type { ChatStateChangedParams } from "../generated/ChatStateChangedParams";
import type { ChatSubscribeResult } from "../generated/ChatSubscribeResult";
import type { ChatToolResultResult } from "../generated/ChatToolResultResult";
import type { ChatUnqueueResult } from "../generated/ChatUnqueueResult";
import type { ChatWorkspaceParams } from "../generated/ChatWorkspaceParams";
import type { ConfigWarningParams } from "../generated/ConfigWarningParams";
import type { HelloResult } from "../generated/HelloResult";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { ProjectAskParams } from "../generated/ProjectAskParams";
import type { ProjectWarningParams } from "../generated/ProjectWarningParams";
import type { ProviderHasKeyResult } from "../generated/ProviderHasKeyResult";
import type { SubscriptionEndedParams } from "../generated/SubscriptionEndedParams";
import type { UsageTotalsParams } from "../generated/UsageTotalsParams";
import type {
  AllowedMethod,
  BatchItem,
  ConnectionItem,
  ConnectionState,
  DaemonStatus,
  EventBatch,
  Relay,
} from "../relay/types";
import { reasonOf } from "../relay/types";
import {
  type ChatView,
  applyEvent,
  choicesFor,
  emptyView,
  liveAsk,
} from "./chat";
import { requestErrorCopy } from "./copy";
import { Draft } from "./draft";

export interface SidebarEntry {
  info: ChatInfo;
  // Which source set the state: a notification wins a tie with a list (S2).
  source: "list" | "note";
}

// A card's answer this window sent: pending until the daemon's event folds the card (P2.6 P4).
export interface AnswerState {
  choice: PermissionAnswer | null;
  accepted: boolean;
  error: string | null;
}

export interface UndoState {
  phase: "idle" | "sending" | "done" | "gone";
  error: string | null;
}

export interface AppState {
  connection: ConnectionState;
  connectionDetail: ConnectionItem["detail"];
  daemon: HelloResult | null;
  dataFolder: { path: string; isDefault: boolean } | null;
  configWarning: ConfigWarningParams | null;
  configWarningDismissed: boolean;
  usage: UsageTotalsParams | null;
  notice: string | null;
  noticeDismissed: boolean;
  sidebar: Record<string, SidebarEntry>;
  openChatId: string | null;
  views: Record<string, ChatView>;
  asks: Record<string, ProjectAskParams>;
  pendingAsk: { askId: string; folder: string } | null;
  folderWarnings: Record<string, ProjectWarningParams>;
  banner: string | null;
  composerError: string | null;
  hasKey: boolean | null;
  keyCardClosedAt: string | null;
  keySaved: boolean;
  toolResults: Record<string, string>;
  answers: Record<string, AnswerState>;
  undos: Record<string, UndoState>;
  workspacePaths: Record<string, string>;
  reveal: string | null;
}

const initial: AppState = {
  connection: "connecting",
  connectionDetail: null,
  daemon: null,
  dataFolder: null,
  configWarning: null,
  configWarningDismissed: false,
  usage: null,
  notice: null,
  noticeDismissed: false,
  sidebar: {},
  openChatId: null,
  views: {},
  asks: {},
  pendingAsk: null,
  folderWarnings: {},
  banner: null,
  composerError: null,
  hasKey: null,
  keyCardClosedAt: null,
  keySaved: false,
  toolResults: {},
  answers: {},
  undos: {},
  workspacePaths: {},
  reveal: null,
};

const PROVIDER = "gemini";
const DROPPED = { code: -32000, message: "", data: { relay: "disconnected" } };

export class AppStore {
  private state: AppState = initial;
  private readonly listeners = new Set<() => void>();
  private readonly drafts = new Map<string, Draft>();
  private readonly unqueueing = new Set<string>();
  private listInFlight = false;
  private readonly waitingSince = new Map<string, number>();
  private waitCounter = 0;

  constructor(readonly relay: Relay) {}

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): AppState => this.state;

  private set(patch: Partial<AppState>): void {
    this.state = { ...this.state, ...patch };
    for (const l of this.listeners) {
      l();
    }
  }

  private setView(chatId: string, f: (v: ChatView) => ChatView): void {
    const view = this.state.views[chatId];
    if (view === undefined) {
      return;
    }
    this.set({ views: { ...this.state.views, [chatId]: f(view) } });
  }

  private req<T>(method: AllowedMethod, params: object): Promise<T> {
    return this.relay.daemonRequest(method, params) as Promise<T>;
  }

  draft(chatId: string): Draft {
    let d = this.drafts.get(chatId);
    if (d === undefined) {
      d = new Draft();
      this.drafts.set(chatId, d);
    }
    return d;
  }

  chatState(chatId: string): ChatState | null {
    return this.state.sidebar[chatId]?.info.state ?? null;
  }

  async start(): Promise<void> {
    await this.relay.attachEvents((batch) => {
      this.applyBatch(batch);
    });
    const status = await this.relay.daemonStatus();
    this.applyStatus(status);
  }

  private applyStatus(status: DaemonStatus): void {
    this.set({
      dataFolder: status.dataFolder,
      configWarning: status.configWarning ?? this.state.configWarning,
      usage: status.usage ?? this.state.usage,
      daemon: status.daemon ?? this.state.daemon,
      notice: status.notices[0] ?? this.state.notice,
    });
    this.onConnection({
      kind: "connection",
      state: status.connection.state,
      detail: status.connection.detail,
    });
  }

  private applyBatch(batch: EventBatch): void {
    for (const item of batch.items) {
      this.applyItem(item);
    }
    void this.relay.ackEvents(batch.batchId);
  }

  private applyItem(item: BatchItem): void {
    if (item.kind === "connection") {
      this.onConnection(item);
    } else {
      this.onNotification(item.method, item.params);
    }
  }

  private onConnection(item: ConnectionItem): void {
    const was = this.state.connection;
    const patch: Partial<AppState> = {
      connection: item.state,
      connectionDetail: item.detail,
    };
    if (
      item.state === "connected" &&
      item.detail !== null &&
      "notice" in item.detail
    ) {
      patch.daemon = item.detail.daemon;
      patch.notice = item.detail.notice;
      if (
        item.detail.notice === null ||
        item.detail.notice !== this.state.notice
      ) {
        patch.noticeDismissed = false;
      }
    }
    if (item.state !== "connected" && was === "connected") {
      patch.answers = this.revertUnsent();
    }
    this.set(patch);
    if (item.state === "connected" && was !== "connected") {
      this.onConnected();
    }
  }

  // P2.6 P4: a dropped connection sends a card that wasn't accepted back to waiting, with a one-line error.
  private revertUnsent(): Record<string, AnswerState> {
    const answers: Record<string, AnswerState> = {};
    for (const [askId, a] of Object.entries(this.state.answers)) {
      answers[askId] =
        a.choice !== null && !a.accepted
          ? { choice: null, accepted: false, error: requestErrorCopy(DROPPED) }
          : a;
    }
    return answers;
  }

  // P2.6 P7: the order this window saw chats start waiting, for Ctrl+J.
  private noteWaiting(chatId: string, pending: boolean): void {
    if (!pending) {
      this.waitingSince.delete(chatId);
    } else if (!this.waitingSince.has(chatId)) {
      this.waitCounter += 1;
      this.waitingSince.set(chatId, this.waitCounter);
    }
  }

  // S9, C21: a fresh list rebuilds the sidebar, the key is checked, and the open chat catches up from its last seq.
  private onConnected(): void {
    void this.loadList(true);
    void this.checkKey();
    const open = this.state.openChatId;
    if (open !== null) {
      this.setView(open, (v) => ({
        ...v,
        resubscribing: false,
        resubscribeAgain: false,
      }));
      void this.subscribeChat(open);
    }
  }

  private async checkKey(): Promise<void> {
    try {
      const r = await this.req<ProviderHasKeyResult>("provider.hasKey", {
        provider: PROVIDER,
      });
      this.set({ hasKey: r.hasKey });
    } catch {
      this.set({ hasKey: null });
    }
  }

  async loadList(rebuild: boolean): Promise<void> {
    if (this.listInFlight) {
      return;
    }
    this.listInFlight = true;
    try {
      const list = await this.req<ChatListResult>("chat.list", {});
      const sidebar: Record<string, SidebarEntry> = rebuild
        ? {}
        : { ...this.state.sidebar };
      for (const info of list.chats) {
        const known = sidebar[info.chatId];
        const newer =
          known === undefined ||
          info.lastSeq > known.info.lastSeq ||
          (info.lastSeq === known.info.lastSeq && known.source === "list");
        if (newer) {
          sidebar[info.chatId] = { info, source: "list" };
        }
      }
      for (const chatId of [...this.waitingSince.keys()]) {
        if (sidebar[chatId] === undefined) {
          this.waitingSince.delete(chatId);
        }
      }
      const byAge = Object.values(sidebar).sort((a, b) =>
        a.info.createdAt.localeCompare(b.info.createdAt),
      );
      for (const { info } of byAge) {
        this.noteWaiting(info.chatId, info.pendingAsk);
      }
      this.set({ sidebar });
    } catch {
      // The next connection or state change reloads it.
    } finally {
      this.listInFlight = false;
    }
  }

  private onNotification(method: string, params: unknown): void {
    switch (method) {
      case "chat.event":
        this.onChatEvent(params as ChatEventParams);
        return;
      case "chat.stateChanged":
        this.onStateChanged(params as ChatStateChangedParams);
        return;
      case "chat.queueChanged":
        this.onQueueChanged(params as ChatQueueChangedParams);
        return;
      case "chat.subscriptionEnded":
        this.onSubscriptionEnded(params as SubscriptionEndedParams);
        return;
      case "chat.workspace": {
        const w = params as ChatWorkspaceParams;
        if (typeof w.path === "string") {
          this.set({
            workspacePaths: {
              ...this.state.workspacePaths,
              [w.chatId]: w.path,
            },
          });
        }
        return;
      }
      case "usage.totals":
        this.set({ usage: params as UsageTotalsParams });
        return;
      case "daemon.configWarning":
        this.set({
          configWarning: params as ConfigWarningParams,
          configWarningDismissed: false,
        });
        return;
      case "project.ask": {
        const ask = params as ProjectAskParams;
        this.set({ asks: { ...this.state.asks, [ask.askId]: ask } });
        return;
      }
      case "project.warning": {
        const warning = params as ProjectWarningParams;
        this.set({
          folderWarnings: {
            ...this.state.folderWarnings,
            [warning.folder]: warning,
          },
        });
        return;
      }
      default:
        return;
    }
  }

  // S2, C21: the highest lastSeq wins and a notification wins a tie; an unknown chat reloads the list.
  private onStateChanged(p: ChatStateChangedParams): void {
    const known = this.state.sidebar[p.chatId];
    if (known === undefined) {
      void this.loadList(false);
      return;
    }
    if (p.lastSeq < known.info.lastSeq) {
      return;
    }
    this.noteWaiting(p.chatId, p.pendingAsk);
    this.set({
      sidebar: {
        ...this.state.sidebar,
        [p.chatId]: {
          info: {
            ...known.info,
            state: p.state,
            lastSeq: p.lastSeq,
            pendingAsk: p.pendingAsk,
          },
          source: "note",
        },
      },
    });
  }

  // S5, N5: only the chat on screen applies events; seq == last + 1 only, older ignored, a gap re-subscribes with one in flight.
  private onChatEvent(p: ChatEventParams): void {
    const view = this.state.views[p.chatId];
    if (
      view === undefined ||
      p.chatId !== this.state.openChatId ||
      p.seq <= view.lastSeq
    ) {
      return;
    }
    if (p.seq > view.lastSeq + 1) {
      if (!view.resubscribing) {
        void this.subscribeChat(p.chatId);
      }
      return;
    }
    this.setView(p.chatId, (v) =>
      applyEvent(v, p.seq, p.event, performance.now()),
    );
  }

  private onSubscriptionEnded(p: SubscriptionEndedParams): void {
    const view = this.state.views[p.chatId];
    if (view === undefined || p.chatId !== this.state.openChatId) {
      return;
    }
    if (view.resubscribing) {
      this.setView(p.chatId, (v) => ({ ...v, resubscribeAgain: true }));
      return;
    }
    void this.subscribeChat(p.chatId);
  }

  private onQueueChanged(p: ChatQueueChangedParams): void {
    if (this.state.views[p.chatId] === undefined) {
      return;
    }
    this.setView(p.chatId, (v) => ({
      ...v,
      pending: p.pending,
      returned: p.returned,
      queueNotice: v.queueNotice || p.notice === "queueUnreadable",
    }));
    this.restoreReturned(p.chatId);
  }

  // Q7, C17: only the open chat's returned entries come back into its draft, in order, each once.
  private restoreReturned(chatId: string): void {
    if (chatId !== this.state.openChatId) {
      return;
    }
    const view = this.state.views[chatId];
    if (view === undefined) {
      return;
    }
    const entries = view.returned.filter(
      (e) => !this.unqueueing.has(e.queueId),
    );
    void (async () => {
      for (const entry of entries) {
        this.unqueueing.add(entry.queueId);
        try {
          const r = await this.req<ChatUnqueueResult>("chat.unqueue", {
            chatId,
            queueId: entry.queueId,
          });
          this.draft(chatId).appendRestored(r.spans);
        } catch {
          // Another window took it, or it was delivered.
        } finally {
          this.unqueueing.delete(entry.queueId);
        }
      }
    })();
  }

  // P1.5 P1, S5, C4: one subscribe in flight; seqAhead reloads the chat from 0.
  private async subscribeChat(chatId: string): Promise<void> {
    const view = this.state.views[chatId];
    if (view === undefined || view.resubscribing) {
      return;
    }
    this.setView(chatId, (v) => ({
      ...v,
      resubscribing: true,
      resubscribeAgain: false,
    }));
    try {
      const r = await this.req<ChatSubscribeResult>("chat.subscribe", {
        chatId,
        afterSeq: view.lastSeq,
      });
      const again = this.state.views[chatId]?.resubscribeAgain ?? false;
      this.setView(chatId, (v) => ({
        ...v,
        resubscribing: false,
        resubscribeAgain: false,
        replayTo: r.lastSeq,
      }));
      if (again) {
        void this.subscribeChat(chatId);
      }
    } catch (e) {
      this.setView(chatId, (v) => ({ ...v, resubscribing: false }));
      if (reasonOf(e) === "seqAhead") {
        this.set({
          views: { ...this.state.views, [chatId]: { ...emptyView(chatId) } },
        });
        void this.subscribeChat(chatId);
      }
    }
  }

  // S5, N5, C5: only the chat on screen is subscribed; a chat coming back keeps its rows and catches up.
  openChat(chatId: string): void {
    const previous = this.state.openChatId;
    if (previous === chatId) {
      return;
    }
    if (previous !== null) {
      void this.req("chat.unsubscribe", { chatId: previous }).catch(
        () => undefined,
      );
    }
    const views =
      this.state.views[chatId] === undefined
        ? { ...this.state.views, [chatId]: emptyView(chatId) }
        : this.state.views;
    this.set({
      openChatId: chatId,
      views,
      composerError: null,
      banner: null,
      reveal: this.state.reveal === chatId ? chatId : null,
    });
    if (this.state.connection === "connected") {
      void this.subscribeChat(chatId);
    }
  }

  // S3: the native folder picker, then chat.create; a pending ask shows the project card; nothing while not connected.
  async newChat(): Promise<void> {
    if (this.state.connection !== "connected") {
      return;
    }
    const folder = await this.relay.pickFolder();
    if (folder === null) {
      return;
    }
    await this.createIn(folder);
  }

  // F3: a new chat in a folder that is already open, with no picker, then S3; nothing while not connected.
  async newChatIn(folder: string): Promise<void> {
    if (this.state.connection !== "connected") {
      return;
    }
    await this.createIn(folder);
  }

  // F3: Ctrl+Shift+N starts a new chat in the open chat's folder.
  async newChatHere(): Promise<void> {
    const open = this.state.openChatId;
    const folder =
      open === null ? undefined : this.state.sidebar[open]?.info.folder;
    if (folder === undefined) {
      return;
    }
    await this.newChatIn(folder);
  }

  private async createIn(folder: string): Promise<void> {
    try {
      const r = await this.req<ChatCreateResult>("chat.create", { folder });
      this.set({ pendingAsk: null, banner: null });
      await this.loadList(false);
      this.openChat(r.chatId);
    } catch (e) {
      if (reasonOf(e) === "projectAskPending") {
        const data = (e as { data?: { askId?: unknown } }).data;
        if (typeof data?.askId === "string") {
          this.set({ pendingAsk: { askId: data.askId, folder } });
          return;
        }
      }
      this.set({ banner: requestErrorCopy(e), pendingAsk: null });
    }
  }

  async answerAsk(choice: string): Promise<void> {
    const pending = this.state.pendingAsk;
    if (pending === null) {
      return;
    }
    try {
      await this.req("project.answer", { askId: pending.askId, choice });
      await this.createIn(pending.folder);
    } catch (e) {
      this.set({ banner: requestErrorCopy(e), pendingAsk: null });
    }
  }

  closeAsk(): void {
    this.set({ pendingAsk: null });
  }

  async cancel(chatId: string): Promise<void> {
    try {
      await this.req("chat.cancel", { chatId });
    } catch {
      // Already stopped.
    }
  }

  async resume(chatId: string): Promise<void> {
    try {
      await this.req("chat.resume", { chatId });
      this.set({ composerError: null });
    } catch (e) {
      this.set({ composerError: requestErrorCopy(e) });
    }
  }

  // S6, S7, Q9, C18: Enter sends, queues while running, or resumes a cut-off chat with an empty composer; the draft waits while not connected.
  async submit(chatId: string): Promise<void> {
    if (this.state.connection !== "connected") {
      return;
    }
    const draft = this.draft(chatId);
    const state = this.chatState(chatId);
    const view = this.state.views[chatId];
    if (draft.isBlank()) {
      if (
        draft.isEmpty() &&
        state === "stopped" &&
        view?.lastStop === "interruptedByRestart"
      ) {
        await this.resume(chatId);
      }
      return;
    }
    const spans = draft.spans();
    const sent = draft.display();
    const queue = state === "running" || state === "interrupted";
    try {
      if (queue) {
        await this.req("chat.queue", { chatId, spans });
      } else {
        try {
          await this.req("chat.send", { chatId, message: spans });
        } catch (e) {
          if (reasonOf(e) !== "chatBusy") {
            throw e;
          }
          await this.req("chat.queue", { chatId, spans });
        }
      }
      if (draft.display() === sent) {
        draft.clear();
      }
      this.set({ composerError: null });
    } catch (e) {
      this.set({ composerError: requestErrorCopy(e) });
    }
  }

  async unqueue(
    chatId: string,
    queueId: string,
    intoDraft: boolean,
  ): Promise<void> {
    if (this.unqueueing.has(queueId)) {
      return;
    }
    this.unqueueing.add(queueId);
    try {
      const r = await this.req<ChatUnqueueResult>("chat.unqueue", {
        chatId,
        queueId,
      });
      if (intoDraft) {
        this.draft(chatId).appendRestored(r.spans);
      }
    } catch {
      // Already delivered.
    } finally {
      this.unqueueing.delete(queueId);
    }
  }

  // P2.6 P4, N1, L4: only from a key press or click; nothing while disconnected or while an answer is pending.
  async answer(
    chatId: string,
    askId: string,
    choice: PermissionAnswer,
  ): Promise<void> {
    if (this.state.connection !== "connected") {
      return;
    }
    const ask = liveAsk(this.state.views[chatId]);
    if (
      ask?.askId !== askId ||
      (this.state.answers[askId]?.choice ?? null) !== null
    ) {
      return;
    }
    if (!choicesFor(ask).includes(choice)) {
      return;
    }
    this.setAnswer(askId, { choice, accepted: false, error: null });
    try {
      await this.req("permission.answer", { chatId, askId, answer: choice });
      this.setAnswer(askId, { choice, accepted: true, error: null });
    } catch (e) {
      if (reasonOf(e) === "notPending") {
        this.setAnswer(askId, { choice, accepted: true, error: null });
        return;
      }
      this.setAnswer(askId, {
        choice: null,
        accepted: false,
        error: requestErrorCopy(e),
      });
    }
  }

  private setAnswer(askId: string, a: AnswerState): void {
    this.set({ answers: { ...this.state.answers, [askId]: a } });
  }

  // P2.6 P6: Undo removes the rule the answer wrote, from a click only.
  async undo(chatId: string, askId: string, ruleId: string): Promise<void> {
    const projectId = this.state.sidebar[chatId]?.info.projectId;
    const phase = this.state.undos[askId]?.phase ?? "idle";
    if (
      this.state.connection !== "connected" ||
      projectId === undefined ||
      phase !== "idle"
    ) {
      return;
    }
    this.setUndo(askId, { phase: "sending", error: null });
    try {
      await this.req("rules.remove", { projectId, ruleId, chatId, askId });
      this.setUndo(askId, { phase: "done", error: null });
    } catch (e) {
      if (reasonOf(e) === "unknownRule") {
        this.setUndo(askId, { phase: "gone", error: null });
        return;
      }
      this.setUndo(askId, { phase: "idle", error: requestErrorCopy(e) });
    }
  }

  private setUndo(askId: string, u: UndoState): void {
    this.set({ undos: { ...this.state.undos, [askId]: u } });
  }

  // P2.6 P7: Ctrl+J opens the chat waiting longest and brings its card into view; nothing when none waits.
  openLongestWaiting(): void {
    let best: string | null = null;
    let bestAt = Infinity;
    for (const { info } of Object.values(this.state.sidebar)) {
      const at = this.waitingSince.get(info.chatId);
      if (info.pendingAsk && at !== undefined && at < bestAt) {
        best = info.chatId;
        bestAt = at;
      }
    }
    if (best === null) {
      return;
    }
    this.set({ reveal: best });
    this.openChat(best);
  }

  revealed(): void {
    this.set({ reveal: null });
  }

  async fetchToolResult(chatId: string, seq: number): Promise<void> {
    const key = `${chatId}:${String(seq)}`;
    if (this.state.toolResults[key] !== undefined) {
      return;
    }
    let text: string;
    try {
      const r = await this.req<ChatToolResultResult>("chat.toolResult", {
        chatId,
        seq,
      });
      const copy = r.modelCopy as {
        output?: unknown;
        message?: unknown;
      } | null;
      if (typeof copy?.output === "string") {
        text = copy.output;
      } else if (typeof copy?.message === "string") {
        text = copy.message;
      } else {
        text = JSON.stringify(r.modelCopy, null, 2);
      }
    } catch (e) {
      text = requestErrorCopy(e);
    }
    this.set({ toolResults: { ...this.state.toolResults, [key]: text } });
  }

  // S8, N3: the key goes straight to set_key and is never kept.
  async setKey(key: string): Promise<boolean> {
    try {
      await this.relay.setKey(PROVIDER, key);
      this.set({ hasKey: true, keySaved: true });
      return true;
    } catch (e) {
      this.set({ banner: requestErrorCopy(e) });
      return false;
    }
  }

  // C22: Continue resumes the open chat's stopped task, or just closes the card.
  async continueAfterKey(): Promise<void> {
    const open = this.state.openChatId;
    const view = open === null ? undefined : this.state.views[open];
    this.closeKeyCard();
    if (
      open !== null &&
      view?.lastStop !== null &&
      view?.lastStop !== undefined
    ) {
      await this.resume(open);
    }
  }

  closeKeyCard(): void {
    const open = this.state.openChatId;
    const view = open === null ? undefined : this.state.views[open];
    this.set({
      keyCardClosedAt:
        open === null ? "none" : `${open}:${String(view?.lastSeq ?? 0)}`,
      hasKey: this.state.hasKey === false ? null : this.state.hasKey,
      keySaved: false,
    });
  }

  keyCardOpen(): boolean {
    const s = this.state;
    if (s.connection !== "connected") {
      return false;
    }
    if (s.hasKey === false || s.keySaved) {
      return true;
    }
    const open = s.openChatId;
    const view = open === null ? undefined : s.views[open];
    if (open === null || view?.lastStop !== "authFailed") {
      return false;
    }
    return s.keyCardClosedAt !== `${open}:${String(view.lastSeq)}`;
  }

  dismissConfigWarning(): void {
    this.set({ configWarningDismissed: true });
  }

  dismissNotice(): void {
    this.set({ noticeDismissed: true });
  }

  dismissBanner(): void {
    this.set({ banner: null });
  }

  dismissQueueNotice(chatId: string): void {
    this.setView(chatId, (v) => ({ ...v, queueNotice: false }));
  }

  async restart(): Promise<void> {
    this.applyStatus(await this.relay.daemonRestart());
  }

  async quitOldDaemon(): Promise<void> {
    try {
      this.applyStatus(await this.relay.quitOldDaemon());
    } catch (e) {
      this.set({ banner: requestErrorCopy(e) });
    }
  }

  openLog(): void {
    void this.relay.openDiagnosticsLog().catch(() => undefined);
  }

  openUrl = (url: string): void => {
    void this.relay.openUrl(url).catch(() => undefined);
  };
}

export function useAppState<T>(store: AppStore, select: (s: AppState) => T): T {
  return useSyncExternalStore(store.subscribe, () =>
    select(store.getSnapshot()),
  );
}
