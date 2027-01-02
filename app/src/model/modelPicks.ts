// The window's side of models and keys: what each chat and job uses, a pick until svapna confirms it, and the key card (Claude C5).
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatSetModelResult } from "../generated/ChatSetModelResult";
import type { JobModels } from "../generated/JobModels";
import type { ModelJob } from "../generated/ModelJob";
import type { ModelThinking } from "../generated/ModelThinking";
import type { ProviderHasKeyResult } from "../generated/ProviderHasKeyResult";
import type { ProviderId } from "../generated/ProviderId";
import { type AllowedMethod, reasonOf } from "../relay/types";
import type { ChatView } from "./chat";
import { relayTag } from "./copy";
import { MODEL_COPY } from "./modelCopy";
import {
  PROVIDERS,
  type Standing,
  type Ways,
  isSecondDecline,
  modelAtStop,
  modelName,
  providerOf,
  limitWays,
  waysOn,
} from "./models";
import { THINKING_COPY, levelInUse, thinkingOf } from "./thinking";

// A pick that waits for a key, or for svapna's word after the connection dropped.
export type Pick =
  | { kind: "chat"; chatId: string; model: string }
  | { kind: "job"; job: ModelJob; model: string | null }
  // null for the model's default, which takes the pick back (B5 TL2).
  | { kind: "level"; chatId: string; level: string | null };

// A level needs no key of its own.
export type KeyPick = Exclude<Pick, { kind: "level" }>;

// The lists behind the menu's own one.
export type MenuPage = ModelJob | "thinking";

export type KeyError =
  "wrongProvider" | "notAClaudeKey" | "notAnApiKey" | "notStored";

export interface KeyCard {
  provider: ProviderId;
  // The provider is still the user's to choose: svapna has no key at all.
  isOpen: boolean;
  isReplacing: boolean;
  from: "start" | "stop" | "pick" | "keys";
  pick: KeyPick | null;
  step: "ask" | "saved";
  isBusy: boolean;
  error: KeyError | null;
  // A Claude key was saved from the Gemini card, and this still needs Gemini's.
  hasSavedClaude: boolean;
}

export interface KeyList {
  asks: ProviderId | null;
  isBusy: boolean;
  hasFailed: boolean;
}

export interface ModelsState {
  jobs: JobModels | null;
  chats: Readonly<Record<string, { model: string | null; seq: number }>>;
  pending: Readonly<Record<string, string>>;
  pendingJobs: Readonly<Partial<Record<ModelJob, { to: string | null }>>>;
  // By the chat whose message box says that the connection dropped.
  unsure: Readonly<Record<string, readonly Pick[]>>;
  menu: { chatId: string; page: MenuPage | null } | null;
  thinking: readonly ModelThinking[];
  // The level picked for each chat, null for none.
  levels: Readonly<Record<string, { level: string | null; seq: number }>>;
  pendingLevels: Readonly<Record<string, string>>;
  card: KeyCard | null;
  keyList: KeyList | null;
  storedAt: Readonly<Partial<Record<ProviderId, number>>>;
  // The model picked for dreams while its question is open.
  dreamPick: string | null;
}

export const NO_MODELS: ModelsState = {
  jobs: null,
  chats: {},
  pending: {},
  pendingJobs: {},
  unsure: {},
  menu: null,
  thinking: [],
  levels: {},
  pendingLevels: {},
  card: null,
  keyList: null,
  storedAt: {},
  dreamPick: null,
};

export interface PicksHost {
  req: <T>(method: AllowedMethod, params: object) => Promise<T>;
  storeKey: (provider: ProviderId, key: string) => Promise<void>;
  connection: () => string;
  models: () => ModelsState;
  set: (patch: Partial<ModelsState>) => void;
  hasKey: () => boolean | null;
  setHasKey: (hasKey: boolean | null) => void;
  info: (chatId: string) => ChatInfo | undefined;
  // Whether a provider has room under the user's own daily limit (b6 R3).
  hasRoom: (provider: ProviderId) => boolean;
  openView: () => ChatView | undefined;
  view: (chatId: string) => ChatView | undefined;
  isClosed: (view: ChatView) => boolean;
  close: () => void;
  fail: (chatId: string, text: string) => void;
  settle: (chatId: string) => void;
  resume: (chatId: string) => Promise<void>;
  areDreamsOff: () => boolean;
  toMessageBox: () => void;
}

const REFUSED: Partial<Record<string, KeyError>> = {
  wrongProvider: "wrongProvider",
  notAClaudeKey: "notAClaudeKey",
  notAnApiKey: "notAnApiKey",
};

const ALL_JOBS = ["autoChecks", "endCheck", "dreams"] as const;

const placeOf = (pick: Pick): string =>
  pick.kind === "job" ? `job:${pick.job}` : `${pick.kind}:${pick.chatId}`;

const valueOf = (pick: Pick): string | null =>
  pick.kind === "level" ? pick.level : pick.model;

function without<T>(rec: Readonly<Record<string, T>>, key: string) {
  return Object.fromEntries(Object.entries(rec).filter(([k]) => k !== key));
}

// b6 R8.
function setupWays({ rows, stopId }: ChatView): Ways | null {
  const row = rows.find(({ id }) => id === stopId);
  return row?.kind === "stop" && row.limit !== null
    ? limitWays(row.limit, false)
    : null;
}

const newCard = (
  provider: ProviderId,
  from: KeyCard["from"],
  more: Partial<KeyCard> = {},
): KeyCard => ({
  provider,
  isOpen: false,
  isReplacing: false,
  from,
  pick: null,
  step: "ask",
  isBusy: false,
  error: null,
  hasSavedClaude: false,
  ...more,
});

export class ModelPicks {
  private auto: { key: string; card: KeyCard } | null = null;
  private waysMade: { of: readonly unknown[]; ways: Ways | null } | null = null;

  // Picks sent and neither answered nor seen made, by chat and by job; one stays here also when another window's change hides it.
  private readonly sent = new Map<string, { pick: Pick; at: string }>();
  // How often svapna has said what the jobs use.
  private told = 0;
  private closings = 0;

  constructor(private readonly host: PicksHost) {}

  private get m() {
    return this.host.models();
  }

  private isConnected(): boolean {
    return this.host.connection() === "connected";
  }

  // --- What svapna uses ---

  modelOf(chatId: string): string | null {
    return this.m.chats[chatId]?.model ?? this.host.info(chatId)?.model ?? null;
  }

  // B5 TL1, TL4: the levels of the chat's model with the one in use; null for a model without any.
  thinkingAt(
    chatId: string,
  ): { of: ModelThinking; level: string; isUsual: boolean } | null {
    const of = thinkingOf(this.m.thinking, this.modelOf(chatId));
    if (of === null || this.host.info(chatId)?.kind === "onboarding") {
      return null;
    }
    const level = levelInUse(of, this.levelPicked(chatId));
    return { of, level, isUsual: level === of.defaultLevel };
  }

  private levelPicked(chatId: string): string | null {
    const known = this.m.levels[chatId];
    return known === undefined
      ? (this.host.info(chatId)?.thinkingPick ?? null)
      : known.level;
  }

  keys(): readonly ProviderId[] {
    return this.m.jobs?.keys ?? (this.host.hasKey() === true ? ["gemini"] : []);
  }

  needsKey(model: string): boolean {
    return this.m.jobs !== null && !this.keys().includes(providerOf(model));
  }

  onList(
    chats: readonly ChatInfo[],
    jobs: JobModels | null | undefined,
    thinking: readonly ModelThinking[] | null | undefined,
  ): void {
    for (const { chatId, thinkingPick, lastSeq } of chats) {
      this.onLevel(chatId, thinkingPick ?? null, lastSeq);
    }
    this.host.set({ thinking: thinking ?? [] });
    const known = { ...this.m.chats };
    let pending = this.m.pending;
    for (const { chatId, model, lastSeq } of chats) {
      const was = known[chatId];
      if (was === undefined || lastSeq >= was.seq) {
        this.seen({ kind: "chat", chatId, model: model ?? "" });
        if (was !== undefined && was.model !== (model ?? null)) {
          pending = without(pending, chatId);
        }
        known[chatId] = { model: model ?? null, seq: lastSeq };
      }
    }
    this.host.set({ chats: known, pending });
    if (jobs != null) {
      this.onJobs(jobs);
    }
    this.confirm();
  }

  onJobs(jobs: JobModels): void {
    this.told += 1;
    this.host.set({ jobs });
    for (const job of ALL_JOBS) {
      this.seen({ kind: "job", job, model: jobs[job].picked });
    }
    if (jobs.keys.length > 0) {
      this.host.setHasKey(true);
    }
    this.confirm();
    this.endAnswered(jobs.keys);
  }

  // W5: another window stored the key this card asks for, so the pick that waited for it goes on.
  private endAnswered(keys: readonly ProviderId[]): void {
    const { card } = this.m;
    if (card === null || card.isBusy || card.step !== "ask") {
      return;
    }
    const isThere = card.isOpen
      ? keys.length > 0
      : keys.includes(card.provider);
    if (!isThere || card.isReplacing || card.from === "keys") {
      return;
    }
    this.host.set({ card: null });
    if (card.pick !== null) {
      void this.pick(card.pick);
    }
  }

  onModel(chatId: string, model: string | null, seq: number): void {
    const known = this.m.chats[chatId];
    if (known !== undefined && known.seq > seq) {
      return;
    }
    this.seen({ kind: "chat", chatId, model: model ?? "" });
    this.host.set({
      chats: { ...this.m.chats, [chatId]: { model, seq } },
      ...(known?.model === model
        ? {}
        : { pending: without(this.m.pending, chatId) }),
    });
    this.confirm();
  }

  onLevel(chatId: string, level: string | null, seq: number): void {
    const known = this.m.levels[chatId];
    if (known !== undefined && known.seq > seq) {
      return;
    }
    this.seen({ kind: "level", chatId, level });
    this.host.set({
      levels: { ...this.m.levels, [chatId]: { level, seq } },
      ...(known?.level === level
        ? {}
        : { pendingLevels: without(this.m.pendingLevels, chatId) }),
    });
    this.confirm();
  }

  onChatGone(chatId: string): void {
    const { chats, pending, unsure, menu, levels, pendingLevels } = this.m;
    this.host.set({
      levels: without(levels, chatId),
      pendingLevels: without(pendingLevels, chatId),
      chats: without(chats, chatId),
      pending: without(pending, chatId),
      unsure: without(unsure, chatId),
      menu: menu?.chatId === chatId ? null : menu,
    });
  }

  // V3: the line about a dropped connection goes once the change turns out to be made.
  private confirm(): void {
    for (const [chatId, picks] of Object.entries(this.m.unsure)) {
      const left = picks.filter((pick) => !this.isMade(pick));
      if (left.length === 0) {
        this.forget(chatId);
      } else if (left.length < picks.length) {
        this.host.set({ unsure: { ...this.m.unsure, [chatId]: left } });
      }
    }
  }

  private isMade(pick: Pick): boolean {
    switch (pick.kind) {
      case "chat":
        return this.modelOf(pick.chatId) === pick.model;
      case "level":
        return this.levelPicked(pick.chatId) === pick.level;
      case "job":
        return this.m.jobs?.[pick.job].picked === pick.model;
    }
  }

  // The line above the message box goes, with what it was about.
  private forget(chatId: string): void {
    this.host.set({ unsure: without(this.m.unsure, chatId) });
    this.host.settle(chatId);
  }

  private seen(pick: Pick): void {
    const waits = this.sent.get(placeOf(pick));
    if (waits !== undefined && valueOf(waits.pick) === valueOf(pick)) {
      this.sent.delete(placeOf(pick));
    }
  }

  // Whether this pick was still waiting for svapna's word.
  private answered(pick: Pick): boolean {
    const place = placeOf(pick);
    return this.sent.get(place)?.pick === pick && this.sent.delete(place);
  }

  onConnected(): void {
    const { chats, levels } = this.m;
    this.host.set({
      chats: Object.fromEntries(
        Object.entries(chats).map(([id, c]) => [id, { ...c, seq: -1 }]),
      ),
      levels: Object.fromEntries(
        Object.entries(levels).map(([id, l]) => [id, { ...l, seq: -1 }]),
      ),
    });
    void this.checkKeys();
  }

  onDisconnected(): void {
    const { menu, card, keyList } = this.m;
    this.host.set({
      menu: null,
      pending: {},
      pendingJobs: {},
      pendingLevels: {},
      card: card === null ? null : { ...card, isBusy: false },
      keyList: keyList === null ? null : { ...keyList, isBusy: false },
    });
    if (menu !== null) {
      this.host.toMessageBox();
    }
    const lost = [...this.sent.values()];
    this.sent.clear();
    for (const { at, pick } of lost) {
      this.isLost(at, pick);
    }
  }

  private isLost(chatId: string, pick: Pick): void {
    const others = this.m.unsure[chatId] ?? [];
    this.host.set({
      unsure: { ...this.m.unsure, [chatId]: [...others, pick] },
    });
    this.host.fail(
      chatId,
      pick.kind === "level" ? THINKING_COPY.dropped : MODEL_COPY.dropped,
    );
  }

  // --- The menu ---

  openMenu(chatId: string, page: MenuPage | null = null): void {
    this.host.set({ menu: { chatId, page } });
  }

  closeMenu(): void {
    this.host.set({ menu: null });
  }

  async pick(pick: Pick): Promise<void> {
    switch (pick.kind) {
      case "chat":
        await this.setModel(pick.chatId, pick.model);
        break;
      case "job":
        await this.setJob(pick.job, pick.model);
        break;
      case "level":
        break;
    }
  }

  // B5 TL2: pending until svapna confirms it, as a model's pick.
  async setLevel(chatId: string, level: string): Promise<void> {
    const at = this.thinkingAt(chatId);
    const wanted = level === at?.of.defaultLevel ? null : level;
    if (
      !this.isConnected() ||
      at === null ||
      this.m.pendingLevels[chatId] !== undefined ||
      wanted === this.levelPicked(chatId)
    ) {
      return;
    }
    this.forget(chatId);
    const pick: Pick = { kind: "level", chatId, level: wanted };
    this.sent.set(placeOf(pick), { pick, at: chatId });
    this.host.set({
      pendingLevels: { ...this.m.pendingLevels, [chatId]: level },
    });
    try {
      await this.host.req("chat.setThinkingLevel", { chatId, level });
      this.answered(pick);
    } catch (e) {
      const isWaiting = this.answered(pick);
      const { pendingLevels } = this.m;
      if (pendingLevels[chatId] === level) {
        this.host.set({ pendingLevels: without(pendingLevels, chatId) });
      }
      if (relayTag(e) !== "disconnected") {
        this.host.fail(chatId, THINKING_COPY.failed);
      } else if (isWaiting) {
        this.isLost(chatId, pick);
      }
    }
  }

  // W5, W6: without a key the card comes first; else the pick shows as pending until svapna confirms it.
  async setModel(chatId: string, model: string): Promise<void> {
    if (
      !this.isConnected() ||
      this.m.pending[chatId] !== undefined ||
      model === this.modelOf(chatId)
    ) {
      return;
    }
    if (this.needsKey(model)) {
      this.askKey({ kind: "chat", chatId, model });
      return;
    }
    this.forget(chatId);
    const pick: Pick = { kind: "chat", chatId, model };
    this.sent.set(placeOf(pick), { pick, at: chatId });
    this.host.set({ pending: { ...this.m.pending, [chatId]: model } });
    try {
      const answer = await this.host.req<ChatSetModelResult>("chat.setModel", {
        chatId,
        model,
      });
      this.answered(pick);
      if (answer.newChatsKeepTheirs === true) {
        this.host.fail(chatId, MODEL_COPY.newChats);
      }
    } catch (e) {
      const isWaiting = this.answered(pick);
      this.endWaiting(chatId, model);
      if (relayTag(e) !== "disconnected") {
        const now = this.modelOf(chatId);
        this.host.fail(
          chatId,
          MODEL_COPY.failed(now === null ? null : modelName(now)),
        );
      } else if (isWaiting) {
        this.isLost(chatId, pick);
      }
    }
  }

  private endWaiting(chatId: string, model: string): void {
    if (this.m.pending[chatId] === model) {
      this.host.set({ pending: without(this.m.pending, chatId) });
    }
  }

  // `isAgain` sends the model that is set already, which takes other names out of config.toml (Claude C8 P1).
  async setJob(
    job: ModelJob,
    model: string | null,
    isAgain = false,
  ): Promise<void> {
    const { jobs, pendingJobs } = this.m;
    const chatId = this.host.openView()?.chatId;
    const isQuestion = job === "dreams" && this.host.areDreamsOff();
    if (
      !this.isConnected() ||
      jobs === null ||
      pendingJobs[job] !== undefined ||
      (jobs[job].picked === model && !isQuestion && !isAgain)
    ) {
      return;
    }
    if (model !== null && this.needsKey(model)) {
      this.askKey({ kind: "job", job, model });
      return;
    }
    if (isQuestion) {
      this.host.set({ dreamPick: model });
      return;
    }
    const pick: Pick = { kind: "job", job, model };
    if (chatId !== undefined) {
      this.forget(chatId);
      this.sent.set(placeOf(pick), { pick, at: chatId });
    }
    const { told } = this;
    this.host.set({ pendingJobs: { ...pendingJobs, [job]: { to: model } } });
    let failed: unknown = null;
    try {
      await this.host.req("models.set", { job, model });
    } catch (e) {
      failed = e;
    }
    const isWaiting = this.answered(pick);
    this.endJob(job);
    if (failed === null) {
      const now = this.m.jobs ?? jobs;
      // What svapna has said since then is newer than this answer.
      if (told === this.told) {
        this.host.set({
          jobs: { ...now, [job]: { ...now[job], picked: model } },
        });
      }
    } else if (reasonOf(failed) === "needsYes") {
      this.host.set({ dreamPick: model });
    } else if (relayTag(failed) !== "disconnected") {
      if (chatId !== undefined) {
        this.host.fail(chatId, MODEL_COPY.jobFailed);
      }
    } else if (isWaiting && chatId !== undefined) {
      this.isLost(chatId, pick);
    }
  }

  private endJob(job: ModelJob): void {
    this.host.set({ pendingJobs: without(this.m.pendingJobs, job) });
  }

  closeDreamPick(): void {
    this.host.set({ dreamPick: null });
    this.host.toMessageBox();
  }

  // --- The ways on from a stop ---

  // C5 C3: worked out again only when something it stands on has changed.
  waysOf(chatId: string): Ways | null {
    const view = this.host.view(chatId);
    const info = this.host.info(chatId);
    const { storedAt } = this.m;
    const now = this.modelOf(chatId);
    const keys = this.keys();
    const room = PROVIDERS.filter((id) => this.host.hasRoom(id));
    const of = [
      view?.rows,
      view?.stopId,
      view?.taskOpen,
      info?.kind,
      info?.state,
      now,
      keys.join(),
      storedAt,
      room.join(),
    ];
    const made = this.waysMade;
    if (made?.of.every((part, i) => part === of[i]) === true) {
      return made.ways;
    }
    const isStopped = view !== undefined && info?.state === "stopped";
    const isOver = info?.kind === "chat" && view?.taskOpen === true;
    const ways = !isStopped
      ? null
      : isOver
        ? this.waysAt(view, now)
        : info.kind === "onboarding"
          ? setupWays(view)
          : null;
    this.waysMade = { of, ways };
    return ways;
  }

  private waysAt(view: ChatView, now: string | null): Ways | null {
    const at = view.rows.findLastIndex((row) => row.id === view.stopId);
    const row = view.rows[at];
    if (row?.kind !== "stop") {
      return null;
    }
    const provider = now === null ? row.auth?.provider : providerOf(now);
    const stored = provider == null ? undefined : this.m.storedAt[provider];
    const standing: Standing = {
      then: modelAtStop(view.rows, at, now),
      now,
      keys: this.keys(),
      isStored:
        stored !== undefined &&
        row.at !== undefined &&
        stored > Date.parse(row.at),
      isSecond: isSecondDecline(view.rows, at),
      hasRoom: provider != null && this.host.hasRoom(provider),
    };
    return waysOn(row, standing);
  }

  // --- The keys ---

  // K1: the card comes by itself only when neither provider has a key.
  private async checkKeys(): Promise<void> {
    try {
      let hasKey = false;
      for (const provider of PROVIDERS) {
        const answer = await this.host.req<ProviderHasKeyResult>(
          "provider.hasKey",
          { provider },
        );
        hasKey ||= answer.hasKey;
        if (hasKey) {
          break;
        }
      }
      this.host.setHasKey(hasKey);
    } catch {
      this.host.setHasKey(null);
    }
  }

  private askKey(pick: KeyPick): void {
    const provider = providerOf(pick.model ?? "");
    this.host.set({ card: newCard(provider, "pick", { pick }) });
  }

  // From the button of a stop.
  askKeyForStop(chatId: string, isReplacing: boolean): void {
    const now = this.modelOf(chatId);
    this.host.set({
      card: newCard(now === null ? "gemini" : providerOf(now), "stop", {
        isOpen: now === null,
        isReplacing,
      }),
    });
  }

  card(): KeyCard | null {
    const connection = this.host.connection();
    if (connection === "died" || connection === "error") {
      return null;
    }
    if (this.m.card !== null) {
      return this.m.card;
    }
    const found = connection === "connected" ? this.unasked() : null;
    if (found === null) {
      this.auto = null;
      return null;
    }
    if (this.auto?.key !== found.key) {
      this.auto = found;
    }
    return this.auto.card;
  }

  // The card nobody asked for: at the first start, and when the open chat's run stopped for a key.
  private unasked(): { key: string; card: KeyCard } | null {
    if (this.host.hasKey() === false) {
      return {
        key: "start",
        card: newCard("gemini", "start", { isOpen: true }),
      };
    }
    const view = this.host.openView();
    if (view?.lastStop !== "authFailed" || this.host.isClosed(view)) {
      return null;
    }
    const row = view.rows.findLast((r) => r.id === view.stopId);
    const auth = row?.kind === "stop" ? row.auth : null;
    const now = this.modelOf(view.chatId);
    const first = auth === null ? null : this.waysOf(view.chatId)?.actions[0];
    if (auth !== null && first !== "addKey" && first !== "replaceKey") {
      return null;
    }
    const provider = auth?.provider ?? (now === null ? null : providerOf(now));
    return {
      key: `${view.chatId}:${String(view.stopId)}:${String(provider)}`,
      card: newCard(provider ?? "gemini", "stop", {
        isOpen: auth !== null && provider === null,
        isReplacing: first === "replaceKey",
      }),
    };
  }

  private patchCard(patch: Partial<KeyCard>): void {
    const card = this.card();
    if (card !== null) {
      this.host.set({ card: { ...card, ...patch } });
    }
  }

  chooseProvider(provider: ProviderId): void {
    this.patchCard({ provider, error: null });
  }

  // K3: a change in the field ends what was said about the key before.
  keyEdited(): void {
    if (this.card()?.error != null) {
      this.patchCard({ error: null });
    }
  }

  keyIsClaudes(): void {
    this.patchCard({ error: "wrongProvider" });
  }

  // N3: the key goes straight on and is never kept here; true once it is stored.
  async save(key: string, as?: ProviderId): Promise<boolean> {
    const card = this.card();
    if (card === null || card.isBusy || !this.isConnected()) {
      return false;
    }
    const provider = as ?? card.provider;
    const { closings } = this;
    this.patchCard({ isBusy: true, error: null });
    try {
      await this.host.storeKey(provider, key);
    } catch (e) {
      const error = REFUSED[reasonOf(e) ?? ""] ?? "notStored";
      if (closings === this.closings) {
        this.patchCard({ isBusy: false, error });
      }
      return false;
    }
    const { jobs, storedAt } = this.m;
    this.host.setHasKey(true);
    this.host.set({
      storedAt: { ...storedAt, [provider]: Date.now() },
      ...(jobs !== null &&
        !jobs.keys.includes(provider) && {
          jobs: { ...jobs, keys: [...jobs.keys, provider] },
        }),
    });
    if (closings === this.closings) {
      await this.afterSave(card, provider);
    }
    return true;
  }

  private async afterSave(card: KeyCard, provider: ProviderId): Promise<void> {
    if (card.from === "keys") {
      this.host.set({ card: null });
      this.openKeys();
      return;
    }
    if (provider !== card.provider && !card.isOpen) {
      this.patchCard({ isBusy: false, hasSavedClaude: true });
      return;
    }
    if (card.pick !== null) {
      this.host.set({ card: null });
      await this.pick(card.pick);
      return;
    }
    if (this.host.openView()?.lastStop == null) {
      this.closeCard();
      return;
    }
    this.patchCard({ isBusy: false, step: "saved" });
  }

  // C22: Continue goes on with the open chat's stopped task.
  async goOn(): Promise<void> {
    const view = this.host.openView();
    this.closeCard();
    if (view?.lastStop != null) {
      await this.host.resume(view.chatId);
    }
  }

  // Closed, a pick that waited for the key is dropped (W5).
  closeCard(): void {
    const from = this.card()?.from;
    this.closings += 1;
    this.host.set({ card: null });
    if (from === "keys") {
      this.openKeys();
    } else {
      this.host.close();
    }
  }

  // --- API keys, from the command palette ---

  openKeys(): void {
    this.host.set({
      keyList: { asks: null, isBusy: false, hasFailed: false },
    });
  }

  closeKeys(): void {
    this.host.set({ keyList: null });
  }

  addKey(provider: ProviderId, isReplacing: boolean): void {
    this.host.set({
      keyList: null,
      card: newCard(provider, "keys", { isReplacing }),
    });
  }

  askRemove(asks: ProviderId | null): void {
    this.host.set({ keyList: { asks, isBusy: false, hasFailed: false } });
  }

  async removeKey(provider: ProviderId): Promise<void> {
    const { keyList } = this.m;
    if (keyList?.asks !== provider || keyList.isBusy || !this.isConnected()) {
      return;
    }
    this.host.set({ keyList: { ...keyList, isBusy: true, hasFailed: false } });
    try {
      await this.host.req("provider.removeKey", { provider });
    } catch {
      if (this.m.keyList !== null) {
        this.host.set({
          keyList: { asks: provider, isBusy: false, hasFailed: true },
        });
      }
      return;
    }
    const { jobs } = this.m;
    const keys = this.keys().filter((name) => name !== provider);
    this.host.set({
      ...(jobs !== null && { jobs: { ...jobs, keys } }),
      ...(this.m.keyList !== null && {
        keyList: { asks: null, isBusy: false, hasFailed: false },
      }),
    });
    if (keys.length === 0) {
      this.host.setHasKey(null);
    }
  }
}
