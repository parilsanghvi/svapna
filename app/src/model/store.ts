// The window's state: connection, sidebar, the open chat and its draft, cards; updated only from relay events and answers (P1.6 S1 to S14, N4).
import { useSyncExternalStore } from "react";
import { AUTO_NOTICE_VERSION } from "../generated/AutoConstants";
import type { AutoNoticeStatusParams } from "../generated/AutoNoticeStatusParams";
import type { BranchAt } from "../generated/BranchAt";
import type { BringBackClash } from "../generated/BringBackClash";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { BringBackKeep } from "../generated/BringBackKeep";
import type { ChatCreateResult } from "../generated/ChatCreateResult";
import type { ChatDeleteResult } from "../generated/ChatDeleteResult";
import type { ChatAutoDegradedParams } from "../generated/ChatAutoDegradedParams";
import type { ChatDeletePreviewResult } from "../generated/ChatDeletePreviewResult";
import type { ChatDeletedParams } from "../generated/ChatDeletedParams";
import type { ChatMode } from "../generated/ChatMode";
import type { ChatMoveBranchResult } from "../generated/ChatMoveBranchResult";
import type { ChatEventParams } from "../generated/ChatEventParams";
import type { ChatFilesResult } from "../generated/ChatFilesResult";
import type { ChatFindResult } from "../generated/ChatFindResult";
import type { ChatSearchResult } from "../generated/ChatSearchResult";
import type { FoundLine } from "../generated/FoundLine";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatListResult } from "../generated/ChatListResult";
import type { ChatQueueChangedParams } from "../generated/ChatQueueChangedParams";
import type { ChatState } from "../generated/ChatState";
import type { ChatRenameResult } from "../generated/ChatRenameResult";
import type { ChatStateChangedParams } from "../generated/ChatStateChangedParams";
import type { ChatSubscribeResult } from "../generated/ChatSubscribeResult";
import type { ChatToolResultResult } from "../generated/ChatToolResultResult";
import type { ToolServersListRead } from "../generated/ToolServersListRead";
import type { ToolServersStatus } from "../generated/ToolServersStatus";
import type { ChatWorkspaceParams } from "../generated/ChatWorkspaceParams";
import type { ConfigWarningParams } from "../generated/ConfigWarningParams";
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import type { HelloResult } from "../generated/HelloResult";
import type { DreamStatus } from "../generated/DreamStatus";
import type { MemoryScope } from "../generated/MemoryScope";
import type { JobModels } from "../generated/JobModels";
import type { NewRule } from "../generated/NewRule";
import type { OnboardingStartResult } from "../generated/OnboardingStartResult";
import type { OutsideResult } from "../generated/OutsideResult";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PermissionScriptTextResult } from "../generated/PermissionScriptTextResult";
import type { PendingChangedParams } from "../generated/PendingChangedParams";
import type { ProjectAskParams } from "../generated/ProjectAskParams";
import type { ProjectConfig } from "../generated/ProjectConfig";
import type { ProjectConfigGetResult } from "../generated/ProjectConfigGetResult";
import type { ProjectConfigSetResult } from "../generated/ProjectConfigSetResult";
import type { ProjectConfigStatusParams } from "../generated/ProjectConfigStatusParams";
import type { ProjectWarningParams } from "../generated/ProjectWarningParams";
import type { ReviewAnswer } from "../generated/ReviewAnswer";
import type { TaskChangesResult } from "../generated/TaskChangesResult";
import type { ReviewDiffResult } from "../generated/ReviewDiffResult";
import type { RulesAddResult } from "../generated/RulesAddResult";
import type { RulesListResult } from "../generated/RulesListResult";
import type { RulesRemoveResult } from "../generated/RulesRemoveResult";
import type { RulesStatusParams } from "../generated/RulesStatusParams";
import type { ShellName } from "../generated/ShellName";
import type { WorkspaceState } from "../generated/WorkspaceState";
import type { SubscriptionEndedParams } from "../generated/SubscriptionEndedParams";
import type { TaskBringBackResult } from "../generated/TaskBringBackResult";
import type { UsageTotalsParams } from "../generated/UsageTotalsParams";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import type {
  AllowedMethod,
  BatchItem,
  ConnectionItem,
  ConnectionState,
  DaemonStatus,
  EventBatch,
  PictureSet,
  Relay,
} from "../relay/types";
import { reasonOf } from "../relay/types";
import {
  type ChatView,
  type MoveSpot,
  applyEvent,
  choicesFor,
  emptyView,
  isReplayed,
  liveAsk,
  modeAt,
  pendingReview,
  waitingGate,
} from "./chat";
import { displayRows, summaryOf } from "./fold";
import {
  type Part,
  backOnBranchParts,
  changedPlaceOf,
  moveErrorParts,
} from "./catchUpCopy";
import {
  type ConfigDraft,
  configProblems,
  sameConfig,
  shownField,
} from "./config";
import {
  DELETE_COPY,
  DROP_COPY,
  PICTURE_COPY,
  REVIEW_COPY,
  RULES_LIST_COPY,
  bringBackErrorCopy,
  gateErrorCopy,
  planErrorCopy,
  onboardingErrorCopy,
  relayTag,
  requestErrorCopy,
  reviewDiffErrorCopy,
  reviewErrorCopy,
  SIDEBAR_COPY,
  settingsErrorCopy,
  taskErrorCopy,
} from "./copy";
import { escapedText } from "./escape";
import { NO_PICKS, type Picks, choicesOf, pick } from "./clash";
import { Draft } from "./draft";
import {
  type Command,
  type Copy,
  DREAMS_ON,
  type DreamPage,
  type DreamsState,
  NO_DREAMS,
  commandOf,
  visitNow,
  textOf,
} from "./dreams";
import {
  type ChatPlace,
  type MemoryOrigin,
  type MemoryPage,
  type MemoryState,
  NO_MEMORY,
  type SettingsReturn,
  visitOf,
} from "./memory";
import { MemoryPages } from "./memoryPages";
import { ModelPicks, type ModelsState, NO_MODELS } from "./modelPicks";
import { modelName } from "./models";
import { MAX_PICTURES, Pictures } from "./pictures";
import { NO_SERVERS, ServersBook, type ServersState } from "./servers";
import { DreamPages, type PagesHost } from "./dreamPages";
import { type Target, learningPage } from "./dreamNote";
import type { AnswerFiles } from "./fileNames";
import { NotedThings } from "./noted";
import { NOTES_COPY, hasMovedOn } from "./notes";
import {
  type ActionId,
  modeOfAction,
  needsDaemon,
  refusedCopy,
  refusedSearch,
  slashCommandOf,
} from "./palette";
import {
  CHANGES_AT_ONCE,
  CHANGES_COPY,
  type ChangesOf,
  type ChangesState,
  cardFiles,
  changesErrorCopy,
  momentOf,
  overCopy,
} from "./changes";
import {
  SEARCH_COPY,
  type SearchState,
  searchCommand,
  wordsAsked,
  wrongWords,
} from "./search";
import {
  type FormEdits,
  type OnboardingDraft,
  type OnboardingForm,
  formConfig,
  formTouched,
  proposedItems,
  sameDraft,
} from "./onboarding";
import {
  type DiffState,
  type DiffStates,
  WHOLE_CHANGE,
  diffStateOf,
  diffsToLoad,
  hideSecrets,
  inspects,
  isWaiting,
  leftToOpen,
  omittedOverall,
  partsToOpen,
  reviewParts,
} from "./review";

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

// O9 G5: an answer to a gate card this window sent, kept until the event folds the card.
export interface GateAnswerState {
  choice: GateCardAnswer | null;
  error: string | null;
}

// b7 PL5: an acceptance this window sent, kept until its event folds the card.
export interface PlanAnswerState {
  isSent: boolean;
  error: string | null;
}

// O9 V6: an answer to a review card this window sent, kept until the event folds the card.
export interface ReviewAnswerState {
  choice: ReviewAnswer | null;
  error: string | null;
}

export interface UndoState {
  phase: "idle" | "sending" | "done" | "gone";
  error: string | null;
}

// P2.8 R2.1: the last refused click's answer, in memory; heldBefore is the named tasks whose divider was held when the click started.
export interface BringBackRefused {
  reason: BringBackHeldReason;
  taskIds: string[];
  heldBefore: ReadonlySet<string>;
}

// Catch-up A4b: the press on the button of `spot`, the branch a refusal found the folder on, and what became of it.
export interface ChatMoving {
  spot: MoveSpot;
  busy: boolean;
  place: BranchAt | null;
  said: Part[] | null;
}

export type TaskAction = "markDone" | "close" | "discard";

export interface DeleteNotice {
  path: string | null;
  unbrought: boolean;
}

export interface RulesAck {
  phase: "idle" | "sending" | "stale";
  hash: string | null;
  error: string | null;
}

// O9 D: what the main pane shows.
export type MainView =
  | { kind: "chat" }
  | { kind: "settings"; projectId: string }
  | {
      kind: "servers";
      projectId: string;
      origin: MemoryOrigin;
      hasForm: boolean;
      // The held change over an open form.
      showsChange: boolean;
    }
  | { kind: "onboardingForm"; projectId: string }
  | { kind: "memory"; scope: MemoryScope; page: MemoryPage }
  | { kind: "dreams"; page: DreamPage }
  | { kind: "search" }
  | { kind: "changes" };

// V2.5 D10b DD: what rests on the chat, and what of it the user ticked.
export interface DeleteAsk {
  phase: "reading" | "ready" | "missing" | "failed";
  preview: ChatDeletePreviewResult | null;
  memories: ReadonlySet<string>;
  items: ReadonlySet<string>;
  busy: boolean;
  error: string | null;
}

const NEW_ASK: DeleteAsk = {
  phase: "reading",
  preview: null,
  memories: new Set(),
  items: new Set(),
  busy: false,
  error: null,
};

// O9 C1, C5: what the open chat's setup card offers; `looking` while it isn't known whether a draft waits.
export type SetupCard = "looking" | "setUp" | "draft";

export interface OnboardingCall {
  busy: boolean;
  error: string | null;
}

const IDLE_CALL: OnboardingCall = { busy: false, error: null };

export interface ProjectConfigEntry {
  status: ProjectConfigStatusParams;
  config: ProjectConfig | null;
}

// O9 S7 to S9: a settings page's Save and what it last answered; `checked` once a Save press found missing values.
export interface ConfigForm {
  saving: boolean;
  reloading: boolean;
  saved: boolean;
  checked: boolean;
  moved: boolean;
  error: { field: string | null; text: string } | null;
  loadError: string | null;
}

const EMPTY_FORM: ConfigForm = {
  saving: false,
  reloading: false,
  saved: false,
  checked: false,
  moved: false,
  error: null,
  loadError: null,
};

// O9 H3: `stale` holds the hash that failed, so a newer status frees Acknowledge at once.
export interface ConfigAck {
  busy: boolean;
  stale: { hash: string | null } | null;
  error: string | null;
}

export interface RulesForm {
  busy: boolean;
  error: { at: "load" | "list" | "add" | "pattern"; text: string } | null;
}

// A4 N, M5: the open notice; ackOnly when the chat is already in Auto with noticeChanged (I2, Z2); no chat from the settings page (O9 S5).
export interface AutoNoticeState {
  chatId: string | null;
  projectId: string;
  ackOnly: boolean;
  skips: boolean;
  setsDefault: boolean;
  // The plan whose mode after Accept it is about (b7 CD1).
  planId: string | null;
  busy: boolean;
  error: string | null;
  token: number;
}

// A4 S4: the whole text of a cut script, fetched once per card.
export type ScriptText =
  | { state: "loading" }
  | { state: "done"; content: string }
  | { state: "error" };

export type AutoAvailability = "off" | "dev" | "on";

// pol6 RN2: a chat's name field, kept while it is open, saving or failed.
export interface ChatRename {
  from: string;
  text: string;
  phase: "open" | "saving" | "failed";
}

// What a request in a chat was for; sending and queueing are one kind (pol2 WE2).
export type RequestKind = "send" | "resume" | "mode" | "model" | "picture";

export interface ComposerError {
  kind: RequestKind;
  text: string;
  // Tells two failures with the same words apart.
  n: number;
  // The chat wasn't on screen when it failed.
  isAway: boolean;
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
  finished: Readonly<Record<string, true>>;
  openChatId: string | null;
  workingSince: { chatId: string; at: number } | null;
  views: Record<string, ChatView>;
  asks: Record<string, ProjectAskParams>;
  pendingAsk: { askId: string; folder: string } | null;
  folderWarnings: Record<string, ProjectWarningParams>;
  banner: string | null;
  // B1 DR3: something is dragged over the window and a drop would count.
  folderDrag: boolean;
  composerErrors: Record<string, ComposerError>;
  // The chats with "not sent" on their row, by the failure's number (pol2 WE4).
  unsent: Record<string, number>;
  // The stop whose Try again was pressed, until that press fails (pol1 TB4).
  tryingAgain: Record<string, string>;
  hasKey: boolean | null;
  keyCardClosedAt: string | null;
  models: ModelsState;
  // The models that read pictures (b8 MG8).
  pictureModels: readonly string[];
  toolResults: Record<string, string>;
  // What a use of an MCP tool sent and got, by the same key (V2.6 MCP5 D5).
  outsideResults: Record<string, OutsideResult>;
  answers: Record<string, AnswerState>;
  gateAnswers: Record<string, GateAnswerState>;
  planAnswers: Record<string, PlanAnswerState>;
  // The mode chosen beside Accept, by plan (b7 CD1).
  planModes: Record<string, ChatMode>;
  reviewAnswers: Record<string, ReviewAnswerState>;
  reviewOpened: Record<string, ReadonlySet<string>>;
  reviewUnfolded: Record<string, ReadonlySet<string>>;
  reviewDiffs: Record<string, DiffStates>;
  undos: Record<string, UndoState>;
  workspacePaths: Record<string, string>;
  reveal: string | null;
  revealReview: string | null;
  modes: Record<string, { mode: ChatMode; seq: number }>;
  modePending: Record<string, true>;
  workspaces: Record<string, ChatWorkspaceParams>;
  taskBusy: Record<string, TaskAction>;
  taskErrors: Record<string, string>;
  bringBackBusy: Record<string, true>;
  bringBackErrors: Record<string, string>;
  bringBackRefused: Record<string, BringBackRefused>;
  bringBackPicks: Record<string, Picks>;
  moves: Record<string, ChatMoving>;
  rowWanted: Record<string, string>;
  // B2 FC: the find bar over the open chat; `seq` is the message a search result named, `opened` counts the presses.
  // `into` is the row whose result find stands in.
  finding: {
    text: string;
    seq: number | null;
    opened: number;
    into: string | null;
  } | null;
  search: SearchState | null;
  // b4 CV: what the changes page shows; null while it is closed.
  changes: ChangesState | null;
  discardConfirm: string | null;
  deleteConfirm: string | null;
  deleteAsk: DeleteAsk;
  deleteNotice: DeleteNotice | null;
  rules: Record<string, RulesStatusParams>;
  rulesAck: Record<string, RulesAck>;
  toolGroups: Record<string, Record<string, true>>;
  toolLines: Record<string, Record<string, true>>;
  renames: Record<string, ChatRename>;
  autoAvailability: AutoAvailability;
  noticeAcks: Record<string, number | null>;
  degraded: Record<string, readonly string[]>;
  autoNotice: AutoNoticeState | null;
  autoSkip: Record<string, true>;
  scriptTexts: Record<string, ScriptText>;
  mainView: MainView;
  projectConfigs: Record<string, ProjectConfigEntry>;
  configDrafts: Record<string, ConfigDraft>;
  configForms: Record<string, ConfigForm>;
  configAcks: Record<string, ConfigAck>;
  rulesLists: Record<string, RulesListResult>;
  rulesForms: Record<string, RulesForm>;
  installStops: Record<string, true>;
  shell: ShellName | null;
  onboardingCalls: Record<string, OnboardingCall>;
  onboardingDrafts: Record<string, OnboardingDraft | null>;
  onboardingForm: OnboardingForm | null;
  settingsReturn: SettingsReturn;
  // The section of the settings page to come back to.
  settingsPlace: "servers" | null;
  servers: ServersState;
  draftDeleted: boolean;
  // UI-2 UC6: the chats whose own unused delete is unanswered.
  leaving: Record<string, true>;
  composerFocus: number;
  memory: MemoryState;
  chatPlace: ChatPlace | null;
  dreams: DreamsState;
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
  finished: {},
  openChatId: null,
  workingSince: null,
  views: {},
  asks: {},
  pendingAsk: null,
  folderWarnings: {},
  banner: null,
  composerErrors: {},
  unsent: {},
  tryingAgain: {},
  hasKey: null,
  keyCardClosedAt: null,
  models: NO_MODELS,
  pictureModels: [],
  toolResults: {},
  outsideResults: {},
  answers: {},
  gateAnswers: {},
  planAnswers: {},
  planModes: {},
  reviewAnswers: {},
  reviewOpened: {},
  reviewUnfolded: {},
  reviewDiffs: {},
  undos: {},
  workspacePaths: {},
  reveal: null,
  revealReview: null,
  modes: {},
  modePending: {},
  workspaces: {},
  taskBusy: {},
  taskErrors: {},
  bringBackBusy: {},
  bringBackErrors: {},
  bringBackRefused: {},
  bringBackPicks: {},
  moves: {},
  rowWanted: {},
  finding: null,
  search: null,
  changes: null,
  discardConfirm: null,
  deleteConfirm: null,
  deleteAsk: NEW_ASK,
  deleteNotice: null,
  rules: {},
  rulesAck: {},
  toolGroups: {},
  toolLines: {},
  renames: {},
  autoAvailability: "off",
  noticeAcks: {},
  degraded: {},
  autoNotice: null,
  autoSkip: {},
  scriptTexts: {},
  mainView: { kind: "chat" },
  projectConfigs: {},
  configDrafts: {},
  configForms: {},
  configAcks: {},
  rulesLists: {},
  rulesForms: {},
  installStops: {},
  shell: null,
  onboardingCalls: {},
  onboardingDrafts: {},
  onboardingForm: null,
  settingsReturn: "chat",
  settingsPlace: null,
  servers: NO_SERVERS,
  draftDeleted: false,
  leaving: {},
  composerFocus: 0,
  folderDrag: false,
  memory: NO_MEMORY,
  chatPlace: null,
  dreams: NO_DREAMS,
};

const READ_ONLY_STATES: (WorkspaceState | null | undefined)[] = [
  "readOnly",
  "failed",
  "damaged",
];

const TASK_METHOD = {
  markDone: "task.markDone",
  close: "task.close",
  discard: "task.discard",
} as const;

function without<T>(rec: Record<string, T>, key: string): Record<string, T> {
  return Object.fromEntries(Object.entries(rec).filter(([k]) => k !== key));
}

// pol2 WE2: a chat that was at rest has begun to run.
function startsRun(
  before: SidebarEntry | undefined,
  now: SidebarEntry | undefined,
): boolean {
  const isBusy = (entry: SidebarEntry | undefined) =>
    entry?.info.state === "running" || entry?.info.state === "interrupted";
  return before !== undefined && !isBusy(before) && isBusy(now);
}

function toggled(set: ReadonlySet<string>, key: string): ReadonlySet<string> {
  const next = new Set(set);
  if (!next.delete(key)) {
    next.add(key);
  }
  return next;
}

// O9 V4: a file's place on a card, which may list it in more than one section.
export function reviewFileKey(sectionId: string, path: string): string {
  return `${sectionId}\n${path}`;
}

export function sameFolder(a: string, b: string): boolean {
  const key = (p: string) =>
    p
      .replace(/[\\/]+$/, "")
      .replace(/\//g, "\\")
      .toLowerCase();
  return key(a) === key(b);
}

// pol6 RN3: what the daemon cleans to nothing.
const NOTHING_TO_SEE =
  /^(?:\u034f|[\s\p{Cc}\u00ad\u061c\u180e\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff])*$/u;

const NONE: ReadonlySet<string> = new Set();
const NO_DIFFS: DiffStates = new Map();

function allHidden(
  diffs: Record<string, DiffStates>,
): Record<string, DiffStates> {
  return Object.fromEntries(
    Object.entries(diffs).map(([cardId, of]) => [cardId, hideSecrets(of)]),
  );
}
const DIFFS_AT_ONCE = 4;
const NO_CAUSES: readonly string[] = [];
const DROPPED = { code: -32000, message: "", data: { relay: "disconnected" } };

// O9 C5: one replay of a finished onboarding chat, read for its proposal.
interface DraftLook {
  chatId: string;
  until: number | null;
  lastSeq: number;
  draft: OnboardingDraft | null;
  done: (ended: "read" | "failed" | "dropped") => void;
}

export class AppStore {
  private state: AppState = initial;
  private readonly listeners = new Set<() => void>();
  private inBatch = false;
  private untold = false;
  private readonly drafts = new Map<string, Draft>();
  private readonly unqueueing = new Set<string>();
  private listInFlight = false;
  private readonly waitingSince = new Map<string, number>();
  private waitCounter = 0;
  // UI-3 FD2: the chats this connection knows to be running.
  private readonly runningNow = new Set<string>();
  private readonly deleting = new Set<string>();
  private readonly deletedIds = new Set<string>();
  private readonly shownRenames = new Set<string>();
  private readonly fetching = new Set<string>();
  private readonly seenAskIds = new Set<string>();
  private listedSinceConnect = false;
  private isListed = false;
  private noticeToken = 0;
  private loadToken = 0;
  private readonly configLoads = new Map<string, number>();
  private readonly rulesLoads = new Map<string, number>();
  private readonly configReplacing = new Set<string>();
  private cardConfigFor: string | null = null;
  private movePressed: string | null = null;
  private draftLook: DraftLook | null = null;
  private draftLookFailed = false;
  // UI-2 UC7: unused chats left with typed text, still subscribed; each stops listening to its draft.
  private readonly held = new Map<string, () => void>();
  private searches = 0;
  private changesOpened = 0;
  private readonly sending = new Set<string>();
  private clearing = false;
  private failures = 0;
  // How often each chat was seen to begin running.
  private readonly runs = new Map<string, number>();
  private readonly left = new Set<string>();
  private swept = false;
  private connectionNo = 0;
  // The chats whose queue this connection has told of (b8 ST5).
  private readonly freshQueues = new Set<string>();
  // The deleted pictures whose file is known to be gone (b8 ST8).
  private readonly goneFiles = new Set<string>();
  private readonly pictures: Pictures = new Pictures({
    req: (method, params) => this.req(method, params),
    addDropped: (token, index, chatId) =>
      this.relay.addDroppedPicture(token, index, chatId),
    draft: (chatId) => this.draft(chatId),
    drafts: () => this.drafts,
    tell: (chatId, text) => {
      if (text === null) {
        this.settle(chatId, "picture");
      } else {
        this.failWith(chatId, "picture", text);
      }
    },
    arrived: (chatId, text) => {
      const draft = this.draft(chatId);
      if (draft.display() === text) {
        this.clearDraft(draft);
      }
      this.settle(chatId, "send");
    },
  });
  readonly memory: MemoryPages = new MemoryPages({
    req: (method, params) => this.req<unknown>(method, params),
    connected: () => this.state.connection === "connected",
    memory: () => this.state.memory,
    set: (memory) => {
      this.setMemory(memory);
    },
    leave: (origin) => {
      this.leaveMemory(origin);
    },
    changed: () => {
      this.dreaming.onMemory();
    },
  });

  private readonly dreamsHost: PagesHost = {
    req: (method, params) => this.req(method, params),
    connected: () => this.state.connection === "connected",
    dreams: () => this.state.dreams,
    set: (patch) => {
      this.setDreams(patch);
    },
    say: (text, atOnce) => {
      const n = (this.state.dreams.said?.n ?? 0) + 1;
      this.setDreams({ said: { n, text, atOnce } });
    },
    leave: (origin) => {
      this.leaveMemory(origin);
    },
    toMemory: (scope, page, field, origin) => {
      this.memory.start(scope, origin, page, null, field);
    },
    toMemoryAgain: (isChanged) => {
      this.memory.reload(isChanged);
    },
    toMessageBox: () => {
      this.focusMessageBox();
    },
    rejected: (scope, id, ids) => {
      this.memory.edits.rejected(scope, id, ids);
    },
  };
  readonly picks: ModelPicks = new ModelPicks({
    req: (method, params) => this.req(method, params),
    storeKey: (provider, key) => this.relay.setKey(provider, key),
    connection: () => this.state.connection,
    models: () => this.state.models,
    set: (patch) => {
      this.set({ models: { ...this.state.models, ...patch } });
    },
    hasKey: () => this.state.hasKey,
    setHasKey: (hasKey) => {
      this.set({ hasKey });
    },
    info: (chatId) => this.state.sidebar[chatId]?.info,
    openView: () => {
      const open = this.state.openChatId;
      return open === null ? undefined : this.state.views[open];
    },
    view: (chatId) => this.state.views[chatId],
    isClosed: (view) =>
      this.state.keyCardClosedAt === `${view.chatId}:${String(view.lastSeq)}`,
    close: () => {
      this.closeKeyCard();
    },
    fail: (chatId, text) => {
      this.failWith(chatId, "model", text);
    },
    settle: (chatId) => {
      this.settle(chatId, "model");
    },
    resume: (chatId) => this.resume(chatId),
    areDreamsOff: () => this.areDreamsOff(),
    toMessageBox: () => {
      this.focusMessageBox();
    },
  });
  readonly dreaming: DreamPages = new DreamPages(this.dreamsHost);
  readonly noted: NotedThings = new NotedThings(this.dreamsHost);

  readonly mcp: ServersBook = new ServersBook({
    req: (method, params) => this.req(method, params),
    connected: () => this.state.connection === "connected",
    servers: () => this.state.servers,
    set: (servers) => {
      this.set({ servers });
    },
    shown: () => this.serversProject() ?? this.settingsProject(),
    page: () => this.serversProject(),
    chat: () => this.heldShown(),
  });
  // An open form with unsaved input; it asks before anything takes its place (V2.6 MCP5).
  private hold: ((go: () => unknown) => void) | null = null;
  private isLeaving = false;
  private askClose: ((go: () => void) => void) | null = null;

  constructor(
    readonly relay: Relay,
    { dreams = DREAMS_ON }: { dreams?: boolean } = {},
  ) {
    this.state = { ...this.state, dreams: { ...NO_DREAMS, on: dreams } };
  }

  private setDreams(patch: Partial<DreamsState>): void {
    const dreams = { ...this.state.dreams, ...patch };
    const page = visitNow(dreams)?.page;
    const { mainView } = this.state;
    const isShown =
      patch.trail === undefined ||
      page === undefined ||
      (mainView.kind === "dreams" && mainView.page === page);
    this.set(
      isShown
        ? { dreams }
        : { dreams, draftDeleted: false, mainView: { kind: "dreams", page } },
    );
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): AppState => this.state;

  private set(patch: Partial<AppState>): void {
    if (
      patch.mainView !== undefined &&
      patch.mainView.kind !== "memory" &&
      this.state.mainView.kind === "memory"
    ) {
      patch = { ...patch, memory: this.memory.closed() };
    }
    if (
      patch.mainView !== undefined &&
      patch.mainView.kind !== "dreams" &&
      this.state.mainView.kind === "dreams"
    ) {
      const dreams = patch.dreams ?? this.state.dreams;
      patch = { ...patch, dreams: { ...dreams, ...this.dreaming.closed() } };
    }
    if (
      patch.mainView !== undefined &&
      patch.mainView.kind !== "settings" &&
      typeof this.state.settingsReturn === "object"
    ) {
      patch = { ...patch, settingsReturn: "chat" };
    }
    // B2 R5: the find bar goes with its chat.
    if (
      (patch.mainView !== undefined && patch.mainView.kind !== "chat") ||
      (patch.openChatId !== undefined &&
        patch.openChatId !== this.state.openChatId)
    ) {
      patch = { finding: null, ...patch };
    }
    // b4 CV9: the text of hidden files goes with the page.
    if (
      patch.mainView !== undefined &&
      patch.mainView.kind !== "changes" &&
      this.state.mainView.kind === "changes"
    ) {
      patch = {
        reviewDiffs: allHidden(this.state.reviewDiffs),
        ...patch,
        changes: null,
      };
    }
    patch = this.leftSearch(patch);
    this.state = { ...this.state, ...patch };
    const shown = this.shownChat();
    if (shown !== null && this.state.finished[shown] === true) {
      this.state.finished = without(this.state.finished, shown);
    }
    if (shown !== null && this.state.unsent[shown] !== undefined) {
      this.state.unsent = without(this.state.unsent, shown);
    }
    this.tell();
  }

  // UI-4 SP7a: the parts that show the state hear of a batch once, at its end.
  private tell(): void {
    if (this.inBatch) {
      this.untold = true;
      return;
    }
    this.untold = false;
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
      const made = new Draft();
      made.subscribe(() => {
        if (made.isEmpty()) {
          this.noted.leaveRefusal(chatId);
          if (!this.clearing) {
            this.settle(chatId, null);
          }
        }
      });
      this.drafts.set(chatId, made);
      d = made;
    }
    return d;
  }

  // A box emptied by svapna itself doesn't settle the chat's error (pol2 WE2).
  private clearDraft(draft: Draft): void {
    this.clearing = true;
    draft.clear();
    this.clearing = false;
  }

  // pol2 WE2: a run that begins ends the chat's error.
  private noteRun(chatId: string, before: SidebarEntry | undefined): void {
    if (startsRun(before, this.state.sidebar[chatId])) {
      this.runs.set(chatId, this.runsOf(chatId) + 1);
      this.settle(chatId, null);
    }
  }

  private runsOf(chatId: string): number {
    return this.runs.get(chatId) ?? 0;
  }

  // Only the answer was lost: the chat began to run after the request went out.
  private hasArrived(chatId: string, e: unknown, runs: number): boolean {
    return relayTag(e) === "disconnected" && this.runsOf(chatId) !== runs;
  }

  // pol2 WE1, WE4: the error stays with its chat, and an unsent message out of sight marks its row.
  private fail(chatId: string, kind: RequestKind, e: unknown): void {
    this.failWith(chatId, kind, requestErrorCopy(e));
  }

  private failWith(chatId: string, kind: RequestKind, text: string): void {
    const isAway = this.shownChat() !== chatId;
    if (
      this.deletedIds.has(chatId) ||
      (isAway && this.state.sidebar[chatId] === undefined)
    ) {
      return;
    }
    this.failures += 1;
    const n = this.failures;
    const { composerErrors, unsent } = this.state;
    this.set({
      composerErrors: {
        ...composerErrors,
        [chatId]: { kind, text, n, isAway },
      },
      unsent:
        kind === "send" && isAway
          ? { ...unsent, [chatId]: unsent[chatId] ?? n }
          : unsent,
    });
  }

  // pol2 WE2: a request that worked ends the error of its own kind; `null` ends any.
  private settle(chatId: string, kind: RequestKind | null): void {
    const { composerErrors, unsent } = this.state;
    const error = composerErrors[chatId];
    const patch: Partial<AppState> = {};
    if (error !== undefined && (kind === null || error.kind === kind)) {
      patch.composerErrors = without(composerErrors, chatId);
    }
    if (unsent[chatId] !== undefined && (kind === null || kind === "send")) {
      patch.unsent = without(unsent, chatId);
    }
    if (Object.keys(patch).length > 0) {
      this.set(patch);
    }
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
    this.inBatch = true;
    try {
      for (const item of batch.items) {
        this.applyItem(item);
      }
    } finally {
      this.inBatch = false;
      if (this.untold) {
        this.tell();
      }
    }
    void this.relay.ackEvents(batch.batchId);
  }

  private applyItem(item: BatchItem): void {
    if (item.kind === "connection") {
      this.onConnection(item);
    } else if (item.kind === "waitingClicked") {
      this.openWaitingAsk(item.pendingAskId);
    } else if (item.kind === "folderDrag") {
      this.set({ folderDrag: item.over && this.takesDrop() });
    } else if (item.kind === "closeHeld") {
      this.closeAsked();
    } else if (item.kind === "folderDropped") {
      this.folderDropped(item.path, item.slow);
    } else if (item.kind === "picturesDropped") {
      this.picturesDropped(item.set);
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
      patch.leaving = {};
      patch.tryingAgain = {};
      this.connectionNo += 1;
    }
    this.set(patch);
    if (item.state !== "connected" && was === "connected") {
      this.memory.onDisconnected();
      this.noted.onDisconnected();
      this.dreaming.onDisconnected();
      this.picks.onDisconnected();
      this.freshQueues.clear();
      this.pictures.onDisconnected();
      this.set({ deleteAsk: { ...this.state.deleteAsk, busy: false } });
    }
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

  // UI-3 FD2, FD3: only a live end sets the dot; a new run, a pill or the chat's deletion clears it.
  private finishedAfter(
    finished: AppState["finished"],
    info: ChatInfo,
    live: boolean,
  ): AppState["finished"] {
    const wasRunning = this.runningNow.has(info.chatId);
    if (info.state === "running") {
      this.runningNow.add(info.chatId);
    } else {
      this.runningNow.delete(info.chatId);
    }
    if (info.state !== "idle" || isWaiting(info)) {
      return finished[info.chatId] === true
        ? without(finished, info.chatId)
        : finished;
    }
    return live && wasRunning ? { ...finished, [info.chatId]: true } : finished;
  }

  // S9, C21: a fresh list rebuilds the sidebar, the key is checked, and the open chat catches up from its last seq.
  private onConnected(): void {
    this.listedSinceConnect = false;
    this.runningNow.clear();
    this.cardConfigFor = null;
    this.draftLookFailed = false;
    this.draftLook?.done("dropped");
    const settings = this.settingsProject();
    const configs = this.configProject();
    this.set({
      rules: {},
      rulesAck: {},
      projectConfigs: Object.fromEntries(
        Object.entries(this.state.projectConfigs).filter(
          ([id]) => id === configs,
        ),
      ),
      configAcks: {},
      onboardingDrafts: {},
      // C21: a daemon that lost its last records lists an older seq, so nothing seen before the reconnect outranks the list.
      modes: Object.fromEntries(
        Object.entries(this.state.modes).map(([id, m]) => [
          id,
          { ...m, seq: -1 },
        ]),
      ),
    });
    void this.loadList(true);
    this.picks.onConnected();
    this.pictures.onConnected();
    if (configs !== null) {
      void this.loadConfig(configs);
    }
    if (settings !== null) {
      void this.loadRules(settings);
    }
    this.memory.onConnected();
    this.noted.onConnected();
    this.dreaming.onConnected();
    this.mcp.onConnected();
    if (
      this.state.deleteConfirm !== null &&
      this.state.deleteAsk.phase === "reading"
    ) {
      void this.readDeletePreview();
    }
    const open = this.state.openChatId;
    for (const chatId of [
      ...(open === null ? [] : [open]),
      ...this.held.keys(),
    ]) {
      this.setView(chatId, (v) => ({
        ...v,
        resubscribing: false,
        resubscribeAgain: false,
      }));
      void this.subscribeChat(chatId);
    }
  }

  async loadList(rebuild: boolean): Promise<void> {
    if (this.listInFlight) {
      return;
    }
    this.listInFlight = true;
    try {
      const list = await this.req<ChatListResult>("chat.list", {});
      const available = list.autoAvailability;
      const autoAvailability: AutoAvailability =
        available === "dev" || available === "on" ? available : "off";
      const noticeAcks = { ...this.state.noticeAcks };
      const degraded = { ...this.state.degraded };
      for (const info of list.chats) {
        noticeAcks[info.projectId] = info.autoNoticeVersion;
        degraded[info.chatId] = info.autoDegraded;
        for (const id of [info.pendingAskId, info.pendingReviewId]) {
          if (typeof id === "string") {
            this.seenAskIds.add(id);
          }
        }
      }
      this.listedSinceConnect = true;
      this.isListed = true;
      const sidebar: Record<string, SidebarEntry> = rebuild
        ? {}
        : { ...this.state.sidebar };
      for (const info of list.chats) {
        if (this.deletedIds.has(info.chatId)) {
          continue;
        }
        const known = sidebar[info.chatId];
        const newer =
          known === undefined ||
          info.lastSeq > known.info.lastSeq ||
          (info.lastSeq === known.info.lastSeq && known.source === "list");
        if (newer) {
          sidebar[info.chatId] = { info, source: "list" };
        } else if (info.lastSeq === known.info.lastSeq) {
          // Sidebar T1, T3: a note doesn't carry every field, so a list at the same seq fills the ones it lacks.
          sidebar[info.chatId] = {
            ...known,
            info: {
              ...known.info,
              title: known.info.title ?? info.title ?? null,
              projectPath: known.info.projectPath ?? info.projectPath ?? null,
              lastActivityAt:
                known.info.lastActivityAt ?? info.lastActivityAt ?? null,
            },
          };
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
        this.noteWaiting(info.chatId, isWaiting(info));
      }
      const modes = { ...this.state.modes };
      let modePending = { ...this.state.modePending };
      let autoSkip = { ...this.state.autoSkip };
      // From the list itself: a note raises a sidebar entry's lastSeq but keeps the mode it had before.
      for (const info of list.chats) {
        const known = modes[info.chatId];
        if (known === undefined || info.lastSeq >= known.seq) {
          if (known !== undefined && known.mode !== info.mode) {
            modePending = without(modePending, info.chatId);
            autoSkip = without(autoSkip, info.chatId);
          }
          modes[info.chatId] = { mode: info.mode, seq: info.lastSeq };
        }
      }
      let finished: AppState["finished"] = Object.fromEntries(
        Object.entries(this.state.finished).filter(
          ([chatId]) => sidebar[chatId] !== undefined,
        ),
      );
      const before = this.state.sidebar;
      for (const { info } of Object.values(sidebar)) {
        finished = this.finishedAfter(finished, info, false);
      }
      this.set({
        sidebar,
        finished,
        modes,
        modePending,
        autoSkip,
        autoAvailability,
        noticeAcks,
        degraded,
        shell: list.shell ?? null,
        pictureModels: list.pictureModels ?? [],
      });
      this.picks.onList(list.chats, list.models, list.thinking);
      const { composerErrors, unsent, openChatId } = this.state;
      for (const id of Object.keys({ ...composerErrors, ...unsent })) {
        if (sidebar[id] === undefined && id !== openChatId) {
          this.settle(id, null);
        }
      }
      for (const id of Object.keys(sidebar)) {
        this.noteRun(id, before[id]);
      }
      this.draftLookFailed = false;
      for (const chatId of [...this.held.keys()]) {
        this.checkHeld(chatId);
      }
      if (!this.swept) {
        this.swept = true;
        void this.sweepUnused(list.chats.map((info) => info.chatId));
      }
    } catch {
      // The next connection or state change reloads it.
    } finally {
      this.listInFlight = false;
    }
    this.checkSetupCard();
  }

  private onNotification(method: string, params: unknown): void {
    switch (method) {
      case "chat.event":
        this.onChatEvent(params as ChatEventParams);
        return;
      case "memory.status":
        this.memory.onStatus(params);
        this.dreaming.onMemory();
        return;
      case "dream.status":
        this.dreaming.onStatus(params as DreamStatus);
        return;
      case "dream.changed":
        this.dreaming.onChanged();
        return;
      case "toolServers.changed":
        this.mcp.onChanged(params as ToolServersStatus);
        this.reloadShownRules();
        return;
      case "toolServers.listRead":
        this.mcp.onListRead(params as ToolServersListRead);
        this.reloadShownRules();
        return;
      case "pending.changed":
        this.noted.onChanged((params as PendingChangedParams).projectId);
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
        this.set({
          workspaces: { ...this.state.workspaces, [w.chatId]: w },
          workspacePaths:
            typeof w.path === "string"
              ? { ...this.state.workspacePaths, [w.chatId]: w.path }
              : this.state.workspacePaths,
        });
        return;
      }
      case "chat.deleted": {
        const { chatId } = params as ChatDeletedParams;
        this.removeChat(chatId, this.deleting.has(chatId));
        return;
      }
      case "rules.status":
        this.onRulesStatus(params as RulesStatusParams);
        return;
      case "projectConfig.status":
        this.onConfigStatus(params as ProjectConfigStatusParams);
        return;
      case "autoNotice.status": {
        const p = params as AutoNoticeStatusParams;
        this.set({
          noticeAcks: {
            ...this.state.noticeAcks,
            [p.projectId]: p.acknowledgedVersion,
          },
        });
        return;
      }
      case "chat.autoDegraded": {
        const p = params as ChatAutoDegradedParams;
        this.set({
          degraded: { ...this.state.degraded, [p.chatId]: p.causes },
        });
        return;
      }
      case "models.changed":
        this.picks.onJobs(params as JobModels);
        return;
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
    if (known !== undefined && p.lastSeq < known.info.lastSeq) {
      return;
    }
    if (p.pendingAsk) {
      this.noteAutoWait(p.pendingAskId, p.pendingAskMode);
    }
    this.noteAutoWait(p.pendingReviewId, p.pendingReviewMode);
    if (known === undefined) {
      void this.loadList(false);
      return;
    }
    // O7 H5, R9: a note carries no openTask, and an onboarding run ends idle only when its draft closed the task.
    const closedByDraft =
      known.info.kind === "onboarding" && p.state === "idle";
    const info: ChatInfo = {
      ...known.info,
      state: p.state,
      lastSeq: p.lastSeq,
      pendingAsk: p.pendingAsk,
      lastActivityAt: p.lastActivityAt ?? known.info.lastActivityAt ?? null,
      title: p.title === "" ? null : (p.title ?? known.info.title ?? null),
      pendingAskId: p.pendingAskId ?? null,
      pendingAskMode: p.pendingAskMode ?? null,
      pendingReviewId: p.pendingReviewId ?? null,
      pendingReviewMode: p.pendingReviewMode ?? null,
      pendingGateCardId: p.pendingGateCardId ?? null,
      waitsFor: p.waitsFor ?? null,
      openTask: known.info.openTask && !closedByDraft,
      model: p.model ?? known.info.model,
      provider: p.provider ?? known.info.provider,
    };
    if (p.model != null) {
      this.picks.onModel(p.chatId, p.model, p.lastSeq);
    }
    this.noteWaiting(p.chatId, isWaiting(info));
    this.set({
      workingSince: this.workingSince(p, known.info.state),
      finished: this.finishedAfter(this.state.finished, info, true),
      sidebar: {
        ...this.state.sidebar,
        [p.chatId]: { info, source: "note" },
      },
    });
    this.noteRun(p.chatId, known);
    this.checkHeld(p.chatId);
    this.checkSetupCard();
  }

  // A4 W2, W3, O9 V10: a live Auto prompt or review asks Rust for one notification per id; ids seen at connect, or before chat.list's answer after one, never notify (Q22).
  private noteAutoWait(
    id: string | null | undefined,
    mode: ChatMode | null | undefined,
  ): void {
    if (typeof id !== "string" || id === "" || this.seenAskIds.has(id)) {
      return;
    }
    this.seenAskIds.add(id);
    if (this.listedSinceConnect && mode === "auto") {
      void this.relay.notifyWaiting(id).catch(() => undefined);
    }
  }

  // U6: the open chat's run start, only when this window saw it start while visible.
  private workingSince(
    p: ChatStateChangedParams,
    was: ChatState,
  ): AppState["workingSince"] {
    const current = this.state.workingSince;
    if (p.chatId !== this.state.openChatId) {
      return current;
    }
    if (p.state !== "running") {
      return null;
    }
    if (was !== "running" && document.visibilityState === "visible") {
      return { chatId: p.chatId, at: Date.now() };
    }
    return current?.chatId === p.chatId ? current : null;
  }

  // S5, N5: only the chat on screen applies events; seq == last + 1 only, older ignored, a gap re-subscribes with one in flight.
  private onChatEvent(p: ChatEventParams): void {
    if (p.event.type === "pictureFileGone") {
      this.pictureFileGone(p.chatId, p.event.id);
      return;
    }
    this.readDraft(p);
    const view = this.state.views[p.chatId];
    if (
      view === undefined ||
      !this.follows(p.chatId) ||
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
      applyEvent(v, p.seq, p.event, performance.now(), p.storedAt),
    );
    if (
      view.review !== null &&
      view.review !== this.state.views[p.chatId]?.review
    ) {
      this.forgetReview(view.review);
    }
    // M5 SN5: a new task; the tasks a subscribe replays are asked for once, when it answers.
    if (
      this.state.views[p.chatId]?.taskIds !== view.taskIds &&
      view.replayTo !== null &&
      p.seq > view.replayTo &&
      !view.resubscribing
    ) {
      this.readTaskNotices(p.chatId);
    }
    if (this.state.views[p.chatId]?.taskIds !== view.taskIds) {
      this.set({ moves: without({ ...this.state.moves }, p.chatId) });
    }
    this.loadReviewParts();
    if (p.event.type === "chatMoved" && this.movePressed === p.chatId) {
      this.movePressed = null;
      this.goToRow(p.chatId, `s${String(p.seq)}`);
    }
    if (p.event.type === "modeChanged" || p.event.type === "planAccepted") {
      this.noteMode(p.chatId, p.event.mode, p.seq);
    }
    if (p.event.type === "modelChanged") {
      this.picks.onModel(p.chatId, p.event.model, p.seq);
    }
    if (p.event.type === "thinkingLevelChanged") {
      this.picks.onLevel(p.chatId, p.event.level, p.seq);
    }
    this.checkHeld(p.chatId);
    this.checkSetupCard();
    this.findLostPictures(p.chatId);
  }

  private pictureFileGone(chatId: string, id: string): void {
    this.goneFiles.add(id);
    this.setView(chatId, (v) => ({
      ...v,
      picturesHeld: without(v.picturesHeld, id),
    }));
  }

  // b8 ST5: only once the chat's queue and records are in.
  private findLostPictures(chatId: string): void {
    const view = this.state.views[chatId];
    if (
      view !== undefined &&
      this.freshQueues.has(chatId) &&
      !view.resubscribing &&
      view.replayTo !== null &&
      view.lastSeq >= view.replayTo
    ) {
      this.pictures.findLost(
        chatId,
        [...view.pending, ...view.returned],
        (id) => view.pictureRows[id] !== undefined,
      );
    }
  }

  // M1: the indicator follows ChatInfo.mode and modeChanged, the highest seq winning (P1.6 S2).
  private noteMode(chatId: string, mode: ChatMode, seq: number): void {
    const known = this.state.modes[chatId];
    if (known !== undefined && known.seq > seq) {
      return;
    }
    let modePending = { ...this.state.modePending };
    modePending = without(modePending, chatId);
    this.set({
      modes: { ...this.state.modes, [chatId]: { mode, seq } },
      modePending,
      autoSkip: without({ ...this.state.autoSkip }, chatId),
    });
  }

  private onSubscriptionEnded(p: SubscriptionEndedParams): void {
    if (this.draftLook?.chatId === p.chatId) {
      this.draftLook.done("dropped");
    }
    const view = this.state.views[p.chatId];
    if (view === undefined || view.deleted || !this.follows(p.chatId)) {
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
    this.checkHeld(p.chatId);
    this.freshQueues.add(p.chatId);
    this.findLostPictures(p.chatId);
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
          await this.pictures.takeBack(chatId, entry);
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
    if (view === undefined || view.resubscribing || view.deleted) {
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
        picturesHeld: Object.fromEntries(
          (r.picturesHeld ?? [])
            .filter((id) => !this.goneFiles.has(id))
            .map((id) => [id, true as const]),
        ),
      }));
      this.findLostPictures(chatId);
      if (again) {
        void this.subscribeChat(chatId);
      }
      this.loadReviewParts();
      this.checkSetupCard();
      this.readTaskNotices(chatId);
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

  // M5 SN5: an onboarding chat uses no memory.
  private readTaskNotices(chatId: string): void {
    if (this.state.sidebar[chatId]?.info.kind !== "onboarding") {
      void this.memory.readNotices(chatId);
    }
  }

  // S5, N5, C5: only the chat on screen is subscribed; a chat coming back keeps its rows and catches up.
  holdLeaving(hold: ((go: () => unknown) => void) | null): void {
    this.hold = hold;
  }

  // The user leaves the form; one that is still there afterwards, such as after a folder that wasn't picked, is held again.
  async leaveHeld(go: () => unknown): Promise<void> {
    this.isLeaving = true;
    try {
      await go();
    } finally {
      this.isLeaving = false;
    }
  }

  // Whether an open form keeps the page; it goes on with `go` once the user leaves the form.
  private isHeldBack(go: () => unknown): boolean {
    if (this.hold === null || this.isLeaving) {
      return false;
    }
    this.hold(go);
    return true;
  }

  openChat(chatId: string): void {
    if (
      this.isHeldBack(() => {
        this.openChat(chatId);
      })
    ) {
      return;
    }
    if (this.state.mainView.kind !== "chat" || this.state.draftDeleted) {
      this.set({ mainView: { kind: "chat" }, draftDeleted: false });
    }
    const previous = this.state.openChatId;
    if (previous === chatId) {
      return;
    }
    this.hideReviewSecrets();
    this.cardConfigFor = null;
    this.movePressed = null;
    this.clearCallError(this.state.sidebar[chatId]?.info.projectId);
    if (previous !== null) {
      if (this.draftLook?.chatId === previous) {
        this.draftLook.done("dropped");
      }
    }
    const unused = previous !== null && this.canDelete(previous);
    if (previous !== null) {
      this.leave(previous);
    }
    this.held.get(chatId)?.();
    this.held.delete(chatId);
    const views =
      this.state.views[chatId] === undefined
        ? { ...this.state.views, [chatId]: emptyView(chatId) }
        : this.state.views;
    this.set({
      openChatId: chatId,
      workingSince: null,
      views,
      banner: null,
      reveal: this.state.reveal === chatId ? chatId : null,
      revealReview:
        this.state.reveal === chatId ? this.state.revealReview : null,
    });
    if (this.state.connection === "connected") {
      void this.subscribeChat(chatId);
    }
    if (unused) {
      void this.deleteUnused(previous);
    }
  }

  private follows(chatId: string): boolean {
    return chatId === this.state.openChatId || this.held.has(chatId);
  }

  // UI-2 UC1, but for what is typed and for history still loading.
  private hasNoMessage(chatId: string): boolean {
    return !this.sending.has(chatId) && this.nothingSent(chatId);
  }

  private nothingSent(chatId: string): boolean {
    const info = this.state.sidebar[chatId]?.info;
    const view = this.state.views[chatId];
    return (
      info?.kind === "chat" &&
      info.title == null &&
      this.state.renames[chatId] === undefined &&
      info.state !== "running" &&
      info.state !== "interrupted" &&
      (view === undefined ||
        (!view.deleted &&
          view.pending.length === 0 &&
          view.returned.length === 0 &&
          !view.rows.some(
            (row) => row.kind === "user" || row.kind === "noted",
          )))
    );
  }

  private canDelete(chatId: string): boolean {
    return (
      this.state.connection === "connected" &&
      this.isNewChat(chatId) &&
      this.hasNoMessage(chatId) &&
      this.draft(chatId).isEmpty()
    );
  }

  // UI-2 UC7: a first message still being sent counts as typed text, since it comes back if the send fails.
  private holdsText(chatId: string): boolean {
    return (
      this.nothingSent(chatId) &&
      (this.sending.has(chatId) || !this.draft(chatId).isEmpty())
    );
  }

  // P1.6 S5, UI-2 UC7: a chat left behind is unsubscribed, unless it is unused and holds typed text.
  private leave(chatId: string): void {
    if (this.holdsText(chatId)) {
      this.held.set(
        chatId,
        this.draft(chatId).subscribe(() => {
          this.checkHeld(chatId);
        }),
      );
      return;
    }
    void this.req("chat.unsubscribe", { chatId }).catch(() => undefined);
  }

  private checkHeld(chatId: string): void {
    const stop = this.held.get(chatId);
    if (stop === undefined || this.holdsText(chatId)) {
      return;
    }
    stop();
    this.held.delete(chatId);
    if (this.state.connection === "connected") {
      void this.req("chat.unsubscribe", { chatId }).catch(() => undefined);
    }
  }

  // UI-2 UC3, UC6: the daemon checks that the chat is unused; whatever it answers, nothing is said. False when the connection dropped.
  private async deleteUnused(chatId: string): Promise<boolean> {
    if (this.state.leaving[chatId] === true) {
      return true;
    }
    this.left.add(chatId);
    this.set({ leaving: { ...this.state.leaving, [chatId]: true } });
    try {
      const r = await this.req<ChatDeleteResult>("chat.delete", {
        chatId,
        ifUnused: true,
      });
      if (r.deleted) {
        this.removeChat(chatId, false);
      }
      return true;
    } catch (e) {
      return relayTag(e) !== "disconnected";
    } finally {
      this.set({ leaving: without(this.state.leaving, chatId) });
    }
  }

  // UI-2 UC2: the unused chats the first list shows, one after another; a dropped connection ends it.
  private async sweepUnused(chatIds: string[]): Promise<void> {
    const connectionNo = this.connectionNo;
    for (const chatId of chatIds) {
      if (this.connectionNo !== connectionNo) {
        return;
      }
      if (
        !this.left.has(chatId) &&
        !this.follows(chatId) &&
        this.hasNoMessage(chatId) &&
        this.draft(chatId).isEmpty() &&
        !(await this.deleteUnused(chatId))
      ) {
        return;
      }
    }
  }

  // UI-2 UC2: the open chat, when it is unused, in this folder, and has its copy or is getting it.
  private staysOn(folder: string): boolean {
    const chatId = this.state.openChatId;
    const info = chatId === null ? undefined : this.state.sidebar[chatId]?.info;
    if (
      chatId === null ||
      info === undefined ||
      !sameFolder(info.folder, folder) ||
      !this.hasCopy(chatId) ||
      !this.hasNoMessage(chatId) ||
      !this.draft(chatId).isEmpty() ||
      this.state.leaving[chatId] === true
    ) {
      return false;
    }
    this.openChat(chatId);
    this.set({
      pendingAsk: null,
      banner: null,
      composerFocus: this.state.composerFocus + 1,
    });
    return true;
  }

  // S3: the native folder picker, then chat.create; a pending ask shows the project card; nothing while not connected.
  async newChat(): Promise<void> {
    if (this.isHeldBack(() => this.newChat())) {
      return;
    }
    if (this.state.connection !== "connected") {
      return;
    }
    const folder = await this.relay.pickFolder();
    if (folder === null || this.staysOn(folder)) {
      return;
    }
    await this.createIn(folder);
  }

  // F3: a new chat in a folder that is already open, with no picker, then S3; nothing while not connected.
  async newChatIn(folder: string): Promise<void> {
    if (this.isHeldBack(() => this.newChatIn(folder))) {
      return;
    }
    if (this.state.connection !== "connected" || this.staysOn(folder)) {
      return;
    }
    await this.createIn(folder);
  }

  // The page hears no pointer during a drag, so one that moves means the drag is over (B1 DR3).
  endDrag(): void {
    this.set({ folderDrag: false });
  }

  private takesDrop(): boolean {
    return (
      this.state.connection === "connected" &&
      document.querySelector("dialog[open]") === null
    );
  }

  // B1 DR1, DR2, DR4: one dropped folder does what picking it does.
  private folderDropped(path: string | null, slow: boolean): void {
    this.set({ folderDrag: false });
    if (!this.takesDrop()) {
      return;
    }
    if (path === null) {
      this.set({ banner: slow ? DROP_COPY.slow : DROP_COPY.notOne });
      return;
    }
    void this.newChatIn(path);
  }

  // b8 IN3: the chat whose message box is on screen and takes pictures.
  pictureChat(): string | null {
    return this.state.connection === "connected" ? this.pictureBox() : null;
  }

  private pictureBox(): string | null {
    const chatId = this.shownChat();
    const info = chatId === null ? undefined : this.state.sidebar[chatId]?.info;
    return chatId !== null &&
      info?.kind === "chat" &&
      this.state.views[chatId]?.deleted !== true &&
      this.state.leaving[chatId] !== true &&
      !this.isReadOnly(chatId)
      ? chatId
      : null;
  }

  private picturesDropped(set: PictureSet): void {
    this.set({ folderDrag: false });
    if (!this.takesDrop()) {
      return;
    }
    const chatId = this.pictureChat();
    if (chatId === null) {
      this.set({ banner: DROP_COPY.notOne });
      return;
    }
    this.pictures.addSet(chatId, set);
    this.focusMessageBox();
  }

  private async pickPictures(chatId: string): Promise<void> {
    const set = await this.relay.pickPictures().catch(() => null);
    if (set !== null) {
      this.pictures.addSet(chatId, set);
      this.focusMessageBox();
    }
  }

  addPictures(chatId: string, files: readonly File[]): void {
    if (this.pictureChat() === chatId) {
      this.pictures.addFiles(chatId, files);
    }
  }

  takePictureOut(chatId: string, key: number): void {
    this.pictures.takeOut(chatId, key);
  }

  usePictureAgain(chatId: string, pictureId: string): void {
    this.pictures.useAgain(chatId, pictureId);
    this.focusMessageBox();
  }

  // b8 WA2: a picture of the chat by an address that ends with the returned call.
  showPicture(
    chatId: string,
    pictureId: string,
    onDone: (address: string | null, error: unknown) => void,
  ): () => void {
    return this.pictures.show(chatId, pictureId, onDone);
  }

  // b8 ST8: what went wrong, or null.
  async deletePicture(
    chatId: string,
    pictureId: string,
  ): Promise<string | null> {
    try {
      await this.req("chat.deletePicture", { chatId, pictureId });
      return null;
    } catch (e) {
      return requestErrorCopy(e);
    }
  }

  // b8 ST4, MG8: why a message with pictures can't go now; an empty text while one is still read.
  pictureStop(chatId: string): string | null {
    const draft = this.draft(chatId);
    const pictures = draft.getPictures();
    if (pictures.length === 0) {
      return null;
    }
    if (pictures.length > MAX_PICTURES) {
      return PICTURE_COPY.overFull(pictures.length - MAX_PICTURES);
    }
    const model = this.picks.modelOf(chatId);
    if (model === null || !this.state.pictureModels.includes(model)) {
      return PICTURE_COPY.cantRead(
        model === null ? "This chat's model" : modelName(model),
      );
    }
    if (
      pictures.some((p) => !p.isReady) ||
      this.pictures.isUnanswered(chatId)
    ) {
      return "";
    }
    return draft.isBlank() ? PICTURE_COPY.needsWords : null;
  }

  // B1 UP3, UP4: the newest message in the chat's records, or none while they are still read or messages are queued.
  lastSent(chatId: string): readonly UserMessageSpan[] | null {
    const view = this.state.views[chatId];
    const row = view?.rows.findLast((r) => r.kind === "user");
    const read =
      view !== undefined &&
      view.replayTo !== null &&
      view.lastSeq >= view.replayTo;
    return row?.kind === "user" && read && view.pending.length === 0
      ? row.spans
      : null;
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
      this.left.add(r.chatId);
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

  // O9 C1: the open chat takes messages, holds none yet and can be written to, once its replay is in.
  private isFreshChat(chatId: string): boolean {
    return this.isNewChat(chatId) && !this.isReadOnly(chatId);
  }

  // O9 C1's test without its read-only part (UI-1 NC2).
  // T3, O9 G2, UI-2 GC6, B2 PA2: what the user may do with this chat's task now.
  offeredTaskActions(chatId: string): readonly TaskAction[] {
    const info = this.state.sidebar[chatId]?.info;
    const view = this.state.views[chatId];
    const running = info?.state === "running";
    if (
      info === undefined ||
      info.kind === "onboarding" ||
      info.state === "interrupted" ||
      view?.deleted === true ||
      !(view?.taskOpen ?? info.openTask) ||
      (running && view?.gate == null)
    ) {
      return [];
    }
    const gateWaits = isReplayed(view)
      ? waitingGate(view) !== null
      : info.pendingGateCardId != null;
    return [
      ...(gateWaits ? [] : (["markDone"] as const)),
      ...(running ? [] : (["close"] as const)),
      ...(running || this.isReadOnly(chatId) ? [] : (["discard"] as const)),
    ];
  }

  // B2 PA2: the actions that can be done now, the connection aside.
  actionsNow(): readonly ActionId[] {
    const { openChatId, sidebar, taskBusy, modePending, views } = this.state;
    const info = openChatId === null ? undefined : sidebar[openChatId]?.info;
    const isChat = info?.kind === "chat";
    const tasks =
      openChatId === null || taskBusy[openChatId] !== undefined
        ? []
        : this.offeredTaskActions(openChatId);
    const mode =
      openChatId !== null && isChat && views[openChatId]?.deleted !== true
        ? this.modeOf(openChatId)
        : null;
    const canSwitch =
      openChatId !== null && mode !== null && modePending[openChatId] !== true;
    return [
      "newChat",
      ...(info === undefined ? [] : (["newHere"] as const)),
      ...(this.waitingChats().length === 0 ? [] : (["waiting"] as const)),
      ...tasks,
      ...(canSwitch
        ? (
            ["mode:plan", "mode:ask", "mode:acceptEdits", "mode:auto"] as const
          ).filter(
            (id) =>
              modeOfAction(id) !== mode &&
              (id !== "mode:auto" || this.autoOffered()),
          )
        : []),
      ...(openChatId !== null &&
      isChat &&
      this.picks.thinkingAt(openChatId) !== null
        ? (["thinking"] as const)
        : []),
      ...(this.pictureBox() === null ? [] : (["addPicture"] as const)),
      ...(isChat ? (["settings"] as const) : []),
      "memory",
      ...(this.state.dreams.on ? (["dreams"] as const) : []),
      "apiKeys",
      "sidebar",
      "log",
    ];
  }

  // B2 PA3: each action as its own button does it; the sidebar is the window's.
  act(id: ActionId, toggleSidebar: () => void): void {
    if (
      !this.actionsNow().includes(id) ||
      (needsDaemon(id) && this.state.connection !== "connected")
    ) {
      return;
    }
    const chatId = this.state.openChatId;
    const mode = modeOfAction(id);
    if (
      chatId !== null &&
      (mode !== null || id === "markDone" || id === "close" || id === "discard")
    ) {
      this.openChat(chatId);
      if (mode !== null) {
        void this.chooseMode(chatId, mode);
      } else if (id === "discard") {
        this.openDiscard(chatId);
      } else if (id === "markDone" || id === "close") {
        void this.taskAction(chatId, id);
      }
      return;
    }
    switch (id) {
      case "newChat":
        void this.newChat();
        break;
      case "newHere":
        void this.newChatHere();
        break;
      case "waiting":
        this.openLongestWaiting();
        break;
      case "settings": {
        const info =
          chatId === null ? undefined : this.state.sidebar[chatId]?.info;
        if (info !== undefined) {
          this.openSettings(info.projectId);
        }
        break;
      }
      case "thinking":
        if (chatId !== null) {
          this.openChat(chatId);
          this.picks.openMenu(chatId, "thinking");
        }
        break;
      case "addPicture":
        if (chatId !== null) {
          void this.pickPictures(chatId);
        }
        break;
      case "memory":
        this.openMemory({ kind: "user" });
        break;
      case "dreams":
        this.openDreams();
        break;
      case "apiKeys":
        this.picks.openKeys();
        break;
      case "sidebar":
        toggleSidebar();
        break;
      case "log":
        this.openLog();
        break;
    }
  }

  isNewChat(chatId: string): boolean {
    const view = this.state.views[chatId];
    return (
      this.state.sidebar[chatId]?.info.kind === "chat" &&
      view !== undefined &&
      !view.deleted &&
      !view.resubscribing &&
      view.replayTo !== null &&
      view.lastSeq >= view.replayTo &&
      !view.rows.some((row) => row.kind === "user")
    );
  }

  private onboardingChats(projectId: string): ChatInfo[] {
    return Object.values(this.state.sidebar)
      .map((entry) => entry.info)
      .filter(
        (info) => info.kind === "onboarding" && info.projectId === projectId,
      )
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt));
  }

  // O9 C5: the finished onboarding chats that may hold a draft, newest first; `chat.list` says which.
  private draftChats(projectId: string): ChatInfo[] {
    return this.onboardingChats(projectId).filter(
      (info) => info.state === "idle" && !info.openTask && info.lastSeq > 0,
    );
  }

  setupCard(chatId: string): SetupCard | null {
    const projectId = this.state.sidebar[chatId]?.info.projectId;
    if (projectId === undefined || !this.isFreshChat(chatId)) {
      return null;
    }
    const entry = this.state.projectConfigs[projectId];
    if (
      entry === undefined ||
      entry.config === null ||
      entry.status.exists ||
      entry.status.state !== "ok"
    ) {
      return null;
    }
    const active = this.onboardingChats(projectId).some(
      (info) =>
        info.state === "running" ||
        (info.lastSeq === 0 && this.isPreparing(info.chatId)),
    );
    if (active) {
      return null;
    }
    for (const info of this.draftChats(projectId)) {
      const draft = this.state.onboardingDrafts[info.chatId];
      if (draft === undefined) {
        return "looking";
      }
      if (draft !== null) {
        return "draft";
      }
    }
    return "setUp";
  }

  waitingDraft(projectId: string): OnboardingDraft | null {
    for (const info of this.draftChats(projectId)) {
      const draft = this.state.onboardingDrafts[info.chatId];
      if (draft != null) {
        return draft;
      }
    }
    return null;
  }

  // O9 C1, C5: an open fresh chat reads its project's config once, then looks for a draft that waits.
  private checkSetupCard(): void {
    const chatId = this.state.openChatId;
    if (
      chatId === null ||
      this.state.connection !== "connected" ||
      !this.isFreshChat(chatId)
    ) {
      return;
    }
    const projectId = this.state.sidebar[chatId]?.info.projectId;
    if (projectId === undefined) {
      return;
    }
    if (this.cardConfigFor !== chatId) {
      this.cardConfigFor = chatId;
      void this.loadConfig(projectId, true);
      return;
    }
    if (
      this.setupCard(chatId) === "looking" &&
      this.draftLook === null &&
      !this.draftLookFailed
    ) {
      const next = this.draftChats(projectId).find(
        (info) => this.state.onboardingDrafts[info.chatId] === undefined,
      );
      if (next !== undefined) {
        void this.lookForDraft(next.chatId);
      }
    }
  }

  // O9 C5, the one exception to P1.6 N5: a finished onboarding chat's records, read once and unsubscribed when the replay ends.
  private async lookForDraft(chatId: string): Promise<void> {
    const ended = new Promise<"read" | "failed" | "dropped">((done) => {
      this.draftLook = { chatId, until: null, lastSeq: 0, draft: null, done };
    });
    const look = this.draftLook;
    if (look === null) {
      return;
    }
    this.req<ChatSubscribeResult>("chat.subscribe", { chatId, afterSeq: 0 })
      .then((r) => {
        look.until = r.lastSeq;
        if (look.lastSeq >= r.lastSeq) {
          look.done("read");
        }
      })
      .catch(() => {
        look.done("dropped");
      });
    const how = await ended;
    this.draftLook = null;
    if (how !== "dropped" && this.state.openChatId !== chatId) {
      void this.req("chat.unsubscribe", { chatId }).catch(() => undefined);
    }
    if (how === "read") {
      this.set({
        onboardingDrafts: {
          ...this.state.onboardingDrafts,
          [chatId]: look.draft,
        },
      });
    } else {
      this.draftLookFailed = true;
    }
    this.checkSetupCard();
  }

  private readDraft(p: ChatEventParams): void {
    if (
      p.event.type === "onboardingProposal" &&
      p.chatId === this.state.openChatId
    ) {
      const { chatId, seq, event } = p;
      this.set({
        onboardingDrafts: {
          ...this.state.onboardingDrafts,
          [chatId]: { chatId, seq, proposal: event.proposal },
        },
      });
    }
    const look = this.draftLook;
    if (look?.chatId !== p.chatId || p.seq <= look.lastSeq) {
      return;
    }
    if (p.seq !== look.lastSeq + 1) {
      look.done("failed");
      return;
    }
    look.lastSeq = p.seq;
    if (p.event.type === "onboardingProposal") {
      look.draft = {
        chatId: p.chatId,
        seq: p.seq,
        proposal: p.event.proposal,
      };
    }
    if (look.until !== null && look.lastSeq >= look.until) {
      look.done("read");
    }
  }

  onboardingCall(projectId: string): OnboardingCall {
    return this.state.onboardingCalls[projectId] ?? IDLE_CALL;
  }

  private setCall(projectId: string, call: OnboardingCall): void {
    this.set({
      onboardingCalls: { ...this.state.onboardingCalls, [projectId]: call },
    });
  }

  private clearCallError(projectId: string | undefined): void {
    if (projectId !== undefined && this.onboardingCall(projectId).error) {
      this.setCall(projectId, {
        ...this.onboardingCall(projectId),
        error: null,
      });
    }
  }

  // O9 C3, S13, N1: from a click; the new onboarding chat opens.
  async startOnboarding(projectId: string, folder: string): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.onboardingCall(projectId).busy
    ) {
      return;
    }
    this.setCall(projectId, { busy: true, error: null });
    try {
      const r = await this.req<OnboardingStartResult>("onboarding.start", {
        folder,
      });
      this.setCall(projectId, IDLE_CALL);
      await this.loadList(false);
      this.openChat(r.chatId);
    } catch (e) {
      this.setCall(projectId, { busy: false, error: onboardingErrorCopy(e) });
      const reason = reasonOf(e);
      if (reason === "configHeld" || reason === "configUnreadable") {
        void this.loadConfig(projectId, true);
      }
    }
  }

  // O9 C4, F9: Skip writes every default, which `projectConfig.get` gave for a project with no file.
  async skipOnboarding(projectId: string): Promise<boolean> {
    const entry = this.state.projectConfigs[projectId];
    if (
      this.state.connection !== "connected" ||
      this.onboardingCall(projectId).busy ||
      entry === undefined ||
      entry.config === null ||
      entry.status.exists ||
      entry.status.state !== "ok"
    ) {
      return false;
    }
    const { config } = entry;
    this.setCall(projectId, { busy: true, error: null });
    try {
      const { hash } = await this.req<ProjectConfigSetResult>(
        "projectConfig.set",
        { projectId, baseHash: null, config },
      );
      this.setCall(projectId, IDLE_CALL);
      this.noteWritten(projectId, null, hash, config);
      return true;
    } catch (e) {
      const moved = reasonOf(e) === "hashMismatch";
      this.setCall(projectId, {
        busy: false,
        error: moved ? null : settingsErrorCopy(e),
      });
      void this.loadConfig(projectId, true);
      return false;
    }
  }

  // This window's own write, shown at once unless a newer status already came.
  private noteWritten(
    projectId: string,
    baseHash: string | null,
    hash: string,
    config: ProjectConfig,
  ): void {
    const now = this.state.projectConfigs[projectId];
    if (now === undefined) {
      return;
    }
    const status =
      now.status.hash === baseHash
        ? { ...now.status, hash, exists: true }
        : now.status;
    this.setConfigEntry(projectId, {
      status,
      config: status.hash === hash ? config : now.config,
    });
  }

  // UI-1 DF4: opening this draft would drop another one's edits.
  dropsEdits(draft: OnboardingDraft): boolean {
    const form = this.state.onboardingForm;
    return form !== null && !sameDraft(form.draft, draft) && formTouched(form);
  }

  // O9 F1, B4: the same draft opened again keeps what the user did on it, until Accept, Skip or Close.
  openDraft(returnChatId: string, draft: OnboardingDraft): void {
    const projectId = this.state.sidebar[draft.chatId]?.info.projectId;
    if (projectId === undefined) {
      return;
    }
    const known = this.state.onboardingForm;
    const same = known !== null && sameDraft(known.draft, draft);
    this.clearCallError(projectId);
    this.hideReviewSecrets();
    this.set({
      mainView: { kind: "onboardingForm", projectId },
      draftDeleted: false,
      onboardingForm: same
        ? { ...known, returnChatId }
        : {
            projectId,
            returnChatId,
            draft,
            base: null,
            edits: {
              items: proposedItems(draft.proposal),
              removed: {},
              criteria: null,
              knobs: {},
            },
            added: 0,
            checked: false,
            busy: false,
            reloading: false,
            moved: false,
            error: null,
          },
    });
    void this.loadConfig(projectId);
  }

  private patchDraftForm(patch: Partial<OnboardingForm>): void {
    const form = this.state.onboardingForm;
    if (form !== null) {
      this.set({ onboardingForm: { ...form, ...patch } });
    }
  }

  editDraftForm(edit: (edits: FormEdits, next: number) => FormEdits): void {
    const form = this.state.onboardingForm;
    if (form !== null) {
      this.patchDraftForm({
        edits: edit(form.edits, form.added),
        added: form.added + 1,
        error: null,
      });
    }
  }

  // O9 F2, UI-1 DF5: the base follows every `get` that isn't held, but for one that lands during Accept; the user's own edits stay.
  private rebaseDraftForm(
    projectId: string,
    { status, config }: ProjectConfigEntry,
  ): void {
    const form = this.state.onboardingForm;
    if (form?.projectId !== projectId) {
      return;
    }
    if (status.state !== "ok" || config === null) {
      this.patchDraftForm({ reloading: false });
    } else if (form.busy || form.base?.hash === status.hash) {
      this.patchDraftForm({ reloading: false, moved: false });
    } else {
      this.patchDraftForm({
        base: { hash: status.hash, config },
        reloading: false,
        moved: false,
        error: null,
      });
    }
  }

  reloadDraftForm(): void {
    const form = this.state.onboardingForm;
    if (form !== null && this.state.connection === "connected") {
      this.patchDraftForm({ reloading: true });
      void this.loadConfig(form.projectId);
    }
  }

  // O9 F8, N1, N4: Accept sends the values shown, never the proposal; false when the form's own checks stopped it.
  async acceptDraft(): Promise<boolean> {
    const form = this.state.onboardingForm;
    if (
      form?.base == null ||
      form.busy ||
      this.state.connection !== "connected" ||
      this.state.projectConfigs[form.projectId]?.status.state !== "ok"
    ) {
      return true;
    }
    const { projectId, base, draft } = form;
    const current = () => {
      const now = this.state.onboardingForm;
      return now !== null && sameDraft(now.draft, draft);
    };
    const { config } = formConfig(base.config, form.edits);
    if (configProblems(config).size > 0) {
      this.patchDraftForm({ checked: true });
      return false;
    }
    this.patchDraftForm({ busy: true, error: null });
    try {
      const { hash } = await this.req<ProjectConfigSetResult>(
        "projectConfig.set",
        { projectId, baseHash: base.hash, config },
      );
      this.noteWritten(projectId, base.hash, hash, config);
      this.dropDraft(projectId);
      if (!current()) {
        return true;
      }
      const shown = this.formProject() === projectId;
      this.set({ onboardingForm: null });
      if (shown) {
        this.openSettings(projectId);
      }
    } catch (e) {
      if (!current()) {
        return true;
      }
      const reason = reasonOf(e);
      if (reason === "hashMismatch") {
        this.patchDraftForm({ busy: false, moved: true });
        void this.loadConfig(projectId);
        return true;
      }
      const field =
        reason === "invalidConfig"
          ? (e as { data?: { field?: unknown } }).data?.field
          : null;
      this.patchDraftForm({
        busy: false,
        error: {
          field: shownField(field, config),
          text: settingsErrorCopy(e),
        },
      });
      if (
        reason === "configHeld" ||
        reason === "configUnreadable" ||
        this.state.projectConfigs[projectId]?.status.hash !== base.hash
      ) {
        void this.loadConfig(projectId);
      }
    }
    return true;
  }

  // O9 F9: with no settings file Skip writes the defaults first; either way the chat that opened the form comes back.
  async leaveDraftForm(skip: boolean): Promise<void> {
    const form = this.state.onboardingForm;
    if (
      form === null ||
      (skip && !(await this.skipOnboarding(form.projectId)))
    ) {
      return;
    }
    const now = this.state.onboardingForm;
    if (now === null || !sameDraft(now.draft, form.draft)) {
      return;
    }
    const shown = this.formProject() === form.projectId;
    this.set({ onboardingForm: null });
    if (!shown) {
      return;
    }
    if (this.state.sidebar[form.returnChatId] !== undefined) {
      this.openChat(form.returnChatId);
    } else {
      this.set({ mainView: { kind: "chat" } });
    }
  }

  private formProject(): string | null {
    const view = this.state.mainView;
    return view.kind === "onboardingForm" ? view.projectId : null;
  }

  // The project whose settings the main pane shows, on the page or on the form.
  private configProject(): string | null {
    return this.settingsProject() ?? this.formProject();
  }

  // To the change of the MCP servers' list, from a chat.
  openHeldServers(): void {
    const project = this.heldShown();
    if (project !== null) {
      this.openServers(project);
    }
  }

  // UI-1 HC3: the project whose held settings the main pane already names.
  heldShown(): string | null {
    const { mainView, openChatId, sidebar, views } = this.state;
    if (mainView.kind !== "chat") {
      return this.configProject();
    }
    return openChatId === null || views[openChatId]?.deleted === true
      ? null
      : (sidebar[openChatId]?.info.projectId ?? null);
  }

  isPreparing(chatId: string): boolean {
    return this.workspaceState(chatId) === "preparing";
  }

  // O9 I1: the chat's install is running.
  installing(chatId: string): boolean {
    const w = this.state.workspaces[chatId];
    return w?.state === "preparing" && w.stage === "installing";
  }

  // O9 I1: Stop and Esc stop the install, one call at a time.
  async stopInstall(chatId: string): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.state.installStops[chatId] === true
    ) {
      return;
    }
    this.set({
      installStops: { ...this.state.installStops, [chatId]: true },
    });
    await this.cancel(chatId);
    this.set({ installStops: without(this.state.installStops, chatId) });
  }

  async resume(chatId: string): Promise<void> {
    const runs = this.runsOf(chatId);
    try {
      await this.req("chat.resume", { chatId });
      this.settle(chatId, "resume");
    } catch (e) {
      if (!this.hasArrived(chatId, e, runs)) {
        this.fail(chatId, "resume", e);
      }
    }
  }

  // pol1 TB1, TB2, TB8: the stops that trying again can help, while they are the chat's newest and the chat is stopped.
  // Off, or never answered; not while that isn't known.
  areDreamsOff(): boolean {
    const { settings } = this.state.dreams;
    return settings !== null && settings.enabled !== true;
  }

  stopToTry(chatId: string): string | null {
    const info = this.state.sidebar[chatId]?.info;
    const view = this.state.views[chatId];
    const canHelp =
      info?.kind === "chat" &&
      info.state === "stopped" &&
      view?.taskOpen === true &&
      (view.lastStop === "transient" ||
        view.lastStop === "rateLimited" ||
        view.lastStop === "interruptedByRestart") &&
      this.picks.waysOf(chatId) === null;
    return canHelp ? view.stopId : null;
  }

  // pol1 TB3 to TB5: one press, one chat.resume; a chat that already runs or was closed is no error.
  async tryAgain(chatId: string, stopId: string): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.state.tryingAgain[chatId] === stopId ||
      this.stopToTry(chatId) !== stopId
    ) {
      return;
    }
    const runs = this.runsOf(chatId);
    this.set({ tryingAgain: { ...this.state.tryingAgain, [chatId]: stopId } });
    try {
      await this.req("chat.resume", { chatId });
      this.settle(chatId, "resume");
    } catch (e) {
      if (this.state.tryingAgain[chatId] === stopId) {
        this.set({ tryingAgain: without(this.state.tryingAgain, chatId) });
      }
      if (reasonOf(e) !== "notResumable" && !this.hasArrived(chatId, e, runs)) {
        this.fail(chatId, "resume", e);
      }
    }
  }

  // Claude C5 C3: Continue on a stop whose cause is gone; one press, one chat.resume.
  async goOn(chatId: string, stopId: string): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.state.tryingAgain[chatId] === stopId
    ) {
      return;
    }
    this.set({ tryingAgain: { ...this.state.tryingAgain, [chatId]: stopId } });
    await this.resume(chatId);
    if (this.state.tryingAgain[chatId] === stopId) {
      this.set({ tryingAgain: without(this.state.tryingAgain, chatId) });
    }
    this.focusMessageBox();
  }

  isOnScreen(chatId: string): boolean {
    return this.shownChat() === chatId;
  }

  focusMessageBox(): void {
    this.set({ composerFocus: this.state.composerFocus + 1 });
  }

  // S6, S7, Q9, C18: Enter sends, queues while running, or resumes a cut-off chat with an empty composer; the draft waits while not connected.
  async submit(chatId: string): Promise<void> {
    if (this.state.leaving[chatId] === true || this.sending.has(chatId)) {
      return;
    }
    const draft = this.draft(chatId);
    const pictures = draft.getPictures();
    if (pictures.length > 0 && this.isOwnCommand(draft)) {
      this.noted.refuseCommand(chatId, [PICTURE_COPY.noCommand]);
      return;
    }
    if (this.ranSlash(chatId, draft) || this.state.connection !== "connected") {
      return;
    }
    const state = this.chatState(chatId);
    const view = this.state.views[chatId];
    if (this.pictureStop(chatId) !== null) {
      return;
    }
    if (draft.isBlank()) {
      if (
        draft.isEmpty() &&
        state === "stopped" &&
        view?.lastStop === "interruptedByRestart"
      ) {
        const stopId = this.stopToTry(chatId);
        await (stopId === null
          ? this.resume(chatId)
          : this.tryAgain(chatId, stopId));
      }
      return;
    }
    const spans = draft.spans();
    const command = commandOf(
      textOf(spans),
      this.state.dreams.on && draft.isTypedCommand(),
    );
    if (command !== null) {
      await this.runCommand(chatId, command, draft);
      return;
    }
    const sent = draft.display();
    const ids = pictures.flatMap((p) => (p.picture ? [p.picture.id] : []));
    const withPictures = ids.length > 0 ? { pictures: ids } : {};
    const queue = state === "running" || state === "interrupted";
    const runs = this.runsOf(chatId);
    const { connectionNo } = this;
    this.sending.add(chatId);
    try {
      if (queue) {
        await this.req("chat.queue", { chatId, spans, ...withPictures });
      } else {
        try {
          await this.req("chat.send", {
            chatId,
            message: spans,
            ...withPictures,
          });
        } catch (e) {
          if (reasonOf(e) !== "chatBusy") {
            throw e;
          }
          await this.req("chat.queue", { chatId, spans, ...withPictures });
        }
      }
      for (const { key } of pictures) {
        draft.dropPicture(key);
      }
      if (draft.display() === sent) {
        this.clearDraft(draft);
      }
      this.settle(chatId, "send");
    } catch (e) {
      if (reasonOf(e) === "stopped" || this.hasArrived(chatId, e, runs)) {
        this.settle(chatId, "send");
      } else {
        this.fail(chatId, "send", e);
      }
      if (relayTag(e) === "disconnected" && ids.length > 0) {
        this.pictures.onUnanswered(chatId, sent, pictures);
        // The news of the lost connection may come after this error.
        if (this.connectionNo === connectionNo) {
          this.freshQueues.delete(chatId);
        }
        this.findLostPictures(chatId);
      }
    } finally {
      this.sending.delete(chatId);
      this.checkHeld(chatId);
    }
  }

  // b8 WI8: what the box holds would run as one of svapna's own commands.
  private isOwnCommand(draft: Draft): boolean {
    const spans = draft.spans();
    const text = textOf(spans);
    const isTyped = draft.isTypedCommand();
    return (
      searchCommand(spans, draft.isFilled("/search")) !== null ||
      (isTyped && slashCommandOf(text) !== null) ||
      commandOf(text, this.state.dreams.on && isTyped) !== null
    );
  }

  // B2 PA9: a command that can't be carried out now stays in the box, with the reason.
  private ranSlash(chatId: string, draft: Draft): boolean {
    const spans = draft.spans();
    const isOn = this.state.connection === "connected";
    const words = searchCommand(spans, draft.isFilled("/search"));
    if (words !== null) {
      if (words === "" || !isOn) {
        this.noted.refuseCommand(chatId, [refusedSearch(words)]);
      } else {
        this.clearDraft(draft);
        this.openSearch(words);
      }
      return true;
    }
    const slash = draft.isTypedCommand() ? slashCommandOf(textOf(spans)) : null;
    if (slash === null) {
      return false;
    }
    const { action } = slash;
    if (this.actionsNow().includes(action) && (isOn || !needsDaemon(action))) {
      this.clearDraft(draft);
      this.act(action, () => undefined);
    } else {
      this.noted.refuseCommand(chatId, [refusedCopy(slash)]);
    }
    return true;
  }

  // V2.5 D10b CP: a command goes out at once, whatever the chat does, and never as a message.
  private async runCommand(
    chatId: string,
    command: Command,
    draft: Draft,
  ): Promise<void> {
    if (command.kind === "empty") {
      this.noted.nothingToNote(chatId);
      return;
    }
    if (command.kind === "dreamNow") {
      this.clearDraft(draft);
      this.openDreams();
      await this.dreaming.dreamNow();
      return;
    }
    const sent = draft.display();
    this.sending.add(chatId);
    try {
      const isNoted = await this.noted.remember(
        chatId,
        draft.spans(),
        () => this.state.openChatId === chatId,
      );
      if (isNoted && draft.display() === sent) {
        this.clearDraft(draft);
      }
    } finally {
      this.sending.delete(chatId);
      this.checkHeld(chatId);
    }
  }

  // CP2: the project's memory page, with what was noted there in view.
  seeNoted(chatId: string, itemId: string | null, row: string | null): void {
    const projectId = this.state.sidebar[chatId]?.info.projectId;
    if (projectId === undefined) {
      return;
    }
    this.noted.see(projectId, itemId ?? "");
    this.openMemory(
      { kind: "project", projectId },
      row === null ? null : { chatId, row, key: `noted:${row}` },
    );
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
    const pending = this.state.views[chatId]?.pending ?? [];
    const entry = pending.find((e) => e.queueId === queueId) ?? {
      queueId,
      spans: [],
    };
    try {
      await (intoDraft
        ? this.pictures.takeBack(chatId, entry)
        : this.pictures.removeQueued(chatId, entry));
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

  // O9 G5, G8, N1: from a click; true once the daemon took it.
  async answerGate(
    chatId: string,
    cardId: string,
    answer: GateCardAnswer,
  ): Promise<boolean> {
    if (
      this.state.connection !== "connected" ||
      (this.state.gateAnswers[cardId]?.choice ?? null) !== null
    ) {
      return false;
    }
    this.setGateAnswer(cardId, { choice: answer, error: null });
    try {
      await this.req("gate.answer", { chatId, cardId, answer });
      return true;
    } catch (e) {
      this.setGateAnswer(cardId, { choice: null, error: gateErrorCopy(e) });
      return false;
    }
  }

  private setPlanMode(planId: string, mode: ChatMode): void {
    this.set({ planModes: { ...this.state.planModes, [planId]: mode } });
  }

  // b7 CD1: the mode after Accept; Auto's notice comes first.
  choosePlanMode(chatId: string, planId: string, mode: ChatMode): void {
    if (mode !== "auto") {
      this.setPlanMode(planId, mode);
    } else if (this.autoOffered() && this.state.autoNotice === null) {
      if (this.noticeAcknowledged(chatId)) {
        this.setPlanMode(planId, mode);
      } else {
        this.openNotice(chatId, true, false, planId);
      }
    }
  }

  private setPlanAnswer(planId: string, a: PlanAnswerState): void {
    this.set({ planAnswers: { ...this.state.planAnswers, [planId]: a } });
  }

  // b7 PL5, CD3: from the button itself; true once the daemon took it.
  async acceptPlan(
    chatId: string,
    planId: string,
    mode: ChatMode,
  ): Promise<boolean> {
    if (
      this.state.connection !== "connected" ||
      this.state.planAnswers[planId]?.isSent === true
    ) {
      return false;
    }
    this.setPlanAnswer(planId, { isSent: true, error: null });
    try {
      await this.req("plan.accept", { chatId, planId, mode });
      return true;
    } catch (e) {
      this.setPlanAnswer(planId, { isSent: false, error: planErrorCopy(e) });
      return false;
    }
  }

  private setGateAnswer(cardId: string, a: GateAnswerState): void {
    this.set({ gateAnswers: { ...this.state.gateAnswers, [cardId]: a } });
  }

  // O9 V5: a section unfolds and folds; at `inspect` a flagged one unfolds with its files, whose diffs load, failed ones again.
  toggleReviewSection(chatId: string, cardId: string, sectionId: string): void {
    this.set({
      reviewOpened: {
        ...this.state.reviewOpened,
        [cardId]: new Set([
          ...(this.state.reviewOpened[cardId] ?? NONE),
          sectionId,
        ]),
      },
    });
    this.toggleReviewUnfolded(cardId, sectionId);
    const unfolded = this.state.reviewUnfolded[cardId] ?? NONE;
    const card = pendingReview(this.state.views[chatId]);
    const part =
      card?.cardId === cardId && unfolded.has(sectionId)
        ? partsToOpen(card).find((p) => p.id === sectionId)
        : undefined;
    if (part === undefined) {
      return;
    }
    const paths = part.paths.map(({ path }) => path);
    const diffs = new Map(this.state.reviewDiffs[cardId]);
    for (const path of paths) {
      if (diffs.get(path)?.state === "error") {
        diffs.delete(path);
      }
    }
    this.set({
      reviewUnfolded: {
        ...this.state.reviewUnfolded,
        [cardId]: new Set([
          ...unfolded,
          ...paths.map((path) => reviewFileKey(sectionId, path)),
        ]),
      },
      reviewDiffs: { ...this.state.reviewDiffs, [cardId]: diffs },
    });
    this.loadReviewParts();
  }

  // O9 V5, N1: the unfolded flagged sections of the card on screen, a few diffs at a time; what is left follows from the state, so nothing outlives the card.
  private loadReviewParts(): void {
    const chatId = this.state.openChatId;
    const view = chatId === null ? undefined : this.state.views[chatId];
    const card = pendingReview(view);
    if (
      chatId === null ||
      card === null ||
      view?.deleted === true ||
      view?.resubscribing === true ||
      this.state.connection !== "connected"
    ) {
      return;
    }
    const unfolded = this.state.reviewUnfolded[card.cardId];
    if (unfolded === undefined) {
      return;
    }
    const diffs = this.state.reviewDiffs[card.cardId] ?? NO_DIFFS;
    for (const path of diffsToLoad(card, unfolded, diffs, DIFFS_AT_ONCE)) {
      void this.loadReviewDiff(chatId, card.cardId, path, false);
    }
  }

  toggleReviewFile(
    chatId: string,
    cardId: string,
    sectionId: string,
    path: string,
  ): void {
    const key = reviewFileKey(sectionId, path);
    this.toggleReviewUnfolded(cardId, key);
    if (this.state.reviewUnfolded[cardId]?.has(key) === true) {
      void this.loadReviewDiff(chatId, cardId, path, false);
    }
  }

  private toggleReviewUnfolded(cardId: string, key: string): void {
    this.set({
      reviewUnfolded: {
        ...this.state.reviewUnfolded,
        [cardId]: toggled(this.state.reviewUnfolded[cardId] ?? NONE, key),
      },
    });
  }

  // O9 V4, N1: one diff at a time per file, a failed one again only when the user reopens it; `reveal` only from "Show this file".
  async loadReviewDiff(
    chatId: string,
    cardId: string,
    path: string,
    reveal: boolean,
  ): Promise<void> {
    const known = this.state.reviewDiffs[cardId]?.get(path);
    if (
      reveal ? known?.state !== "hidden" : (known?.state ?? "error") !== "error"
    ) {
      return;
    }
    const hidden = known?.state === "hidden" ? known : null;
    const failed = (text: string): DiffState =>
      hidden === null ? { state: "error", text } : { ...hidden, error: text };
    if (this.state.connection !== "connected") {
      this.setReviewDiff(cardId, path, failed(REVIEW_COPY.loadFailed));
      return;
    }
    const loading: DiffState = { state: "loading", reveal: hidden };
    this.setReviewDiff(cardId, path, loading);
    let next: DiffState;
    let dropped = false;
    try {
      const r = await this.req<ReviewDiffResult>("review.diff", {
        chatId,
        cardId,
        path,
        ...(reveal ? { reveal } : {}),
      });
      next = diffStateOf(r, reveal) ?? failed(REVIEW_COPY.loadFailed);
    } catch (e) {
      next = failed(reviewDiffErrorCopy(e));
      dropped = relayTag(e) === "disconnected";
    }
    if (this.state.reviewDiffs[cardId]?.get(path) === loading) {
      this.setReviewDiff(cardId, path, next);
    }
    // A dropped connection can answer before its event arrives; the subscribe after a reconnect goes on with the rest.
    if (!dropped) {
      this.loadReviewParts();
    }
  }

  private setReviewDiff(cardId: string, path: string, diff: DiffState): void {
    this.set({
      reviewDiffs: {
        ...this.state.reviewDiffs,
        [cardId]: new Map([
          ...(this.state.reviewDiffs[cardId] ?? []),
          [path, diff],
        ]),
      },
    });
  }

  private hideReviewSecrets(): void {
    this.set({ reviewDiffs: allHidden(this.state.reviewDiffs) });
  }

  private forgetReview(cardId: string): void {
    this.set({
      reviewOpened: without(this.state.reviewOpened, cardId),
      reviewUnfolded: without(this.state.reviewUnfolded, cardId),
      reviewDiffs: without(this.state.reviewDiffs, cardId),
    });
  }

  // O9 V6, N1, N7: from a click, once every flagged section or the whole change is opened; true once the daemon took it.
  async answerReview(
    chatId: string,
    cardId: string,
    answer: ReviewAnswer,
  ): Promise<boolean> {
    const card = pendingReview(this.state.views[chatId]);
    const state = this.chatState(chatId);
    if (
      this.state.connection !== "connected" ||
      card?.cardId !== cardId ||
      state === "running" ||
      state === "interrupted" ||
      (this.state.reviewAnswers[cardId]?.choice ?? null) !== null
    ) {
      return false;
    }
    const bringsBack = answer === "bringBack";
    if (
      bringsBack &&
      leftToOpen(
        card,
        this.state.reviewOpened[cardId],
        this.state.reviewDiffs[cardId],
      ).length > 0
    ) {
      return false;
    }
    const opened = inspects(card)
      ? reviewParts(card)
          .filter((p) => p.flagged)
          .map((p) => p.id)
      : null;
    const heldNow = this.heldTasks(chatId);
    this.setReviewAnswer(cardId, { choice: answer, error: null });
    if (bringsBack) {
      this.set({
        bringBackBusy: { ...this.state.bringBackBusy, [chatId]: true },
        bringBackErrors: without({ ...this.state.bringBackErrors }, chatId),
        bringBackRefused: without({ ...this.state.bringBackRefused }, chatId),
      });
    }
    let taken = true;
    try {
      const r = await this.req<TaskBringBackResult>("review.answer", {
        chatId,
        cardId,
        answer,
        ...(bringsBack && opened !== null ? { opened } : {}),
      });
      if (bringsBack) {
        this.noteBringBack(chatId, r, heldNow);
      }
    } catch (e) {
      taken = false;
      this.setReviewAnswer(cardId, {
        choice: null,
        error: reviewErrorCopy(e, opened?.includes(WHOLE_CHANGE) === true),
      });
    }
    if (bringsBack) {
      this.set({
        bringBackBusy: without({ ...this.state.bringBackBusy }, chatId),
      });
    }
    return taken;
  }

  private setReviewAnswer(cardId: string, a: ReviewAnswerState): void {
    this.set({ reviewAnswers: { ...this.state.reviewAnswers, [cardId]: a } });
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

  // P2.6 P7, O9 V9: Ctrl+J opens the chat waiting longest and brings its card into view; nothing when none waits.
  // pol3 CE5: from a chat that waits, on to the next one.
  openLongestWaiting(): void {
    const waiting = this.waitingChats();
    const shown = this.shownChat();
    const at = shown === null ? -1 : waiting.indexOf(shown);
    this.revealFirst([...waiting.slice(at + 1), ...waiting.slice(0, at + 1)]);
  }

  private shownChat(): string | null {
    const { mainView, openChatId } = this.state;
    return mainView.kind === "chat" ? openChatId : null;
  }

  // UI-1 SB5: the waiting chats but the one on screen.
  waitingElsewhere(): string[] {
    const shown = this.shownChat();
    return this.waitingChats().filter((chatId) => chatId !== shown);
  }

  // pol2 WE6: the chats out of sight with an unsent message and nothing waiting, the longest unsent first.
  private unsentElsewhere(): string[] {
    const { unsent, sidebar } = this.state;
    const waiting = this.waitingChats();
    return Object.entries(unsent)
      .filter(([id]) => sidebar[id] !== undefined && !waiting.includes(id))
      .sort(([, a], [, b]) => a - b)
      .map(([id]) => id);
  }

  // UI-1 SB5, pol2 WE6: how many chats out of sight need the user, and whether a message of any of them is unsent.
  needsElsewhere(): number {
    return this.waitingElsewhere().length + this.unsentElsewhere().length;
  }

  hasUnsentElsewhere(): boolean {
    const { unsent, sidebar } = this.state;
    return Object.keys(unsent).some((id) => sidebar[id] !== undefined);
  }

  openNeedsElsewhere(): void {
    const [waiting] = this.waitingElsewhere();
    const [unsent] = this.unsentElsewhere();
    if (waiting !== undefined) {
      this.reveal(waiting);
    } else if (unsent !== undefined) {
      this.openChat(unsent);
    }
  }

  private revealFirst([chatId]: string[]): void {
    if (chatId !== undefined) {
      this.reveal(chatId);
    }
  }

  // The longest-waiting chat first.
  private waitingChats(): string[] {
    const since = (chatId: string) => this.waitingSince.get(chatId) ?? Infinity;
    return Object.values(this.state.sidebar)
      .filter(
        ({ info }) => isWaiting(info) && this.waitingSince.has(info.chatId),
      )
      .map(({ info }) => info.chatId)
      .sort((a, b) => since(a) - since(b));
  }

  // A4 W4: a notification click opens its chat as Ctrl+J does; an answered or gone prompt opens nothing.
  openWaitingAsk(pendingAskId: string): void {
    const chat = Object.values(this.state.sidebar).find(
      ({ info }) => info.pendingAsk && info.pendingAskId === pendingAskId,
    );
    if (chat !== undefined) {
      this.reveal(chat.info.chatId);
      return;
    }
    const review = Object.values(this.state.sidebar).find(
      ({ info }) => info.pendingReviewId === pendingAskId,
    );
    if (review !== undefined) {
      this.reveal(review.info.chatId, pendingAskId);
    }
  }

  // O9 V8: with a review card's id, the view waits for that card to be drawn.
  private reveal(chatId: string, reviewCardId: string | null = null): void {
    if (
      this.isHeldBack(() => {
        this.reveal(chatId, reviewCardId);
      })
    ) {
      return;
    }
    this.set({ reveal: chatId, revealReview: reviewCardId });
    this.openChat(chatId);
  }

  revealed(): void {
    this.set({ reveal: null, revealReview: null });
  }

  placed(): void {
    this.set({ chatPlace: null });
  }

  // TF2: a tool group's open state, per chat by its first row's id, for as long as the app runs.
  toggleToolGroup(chatId: string, groupId: string): void {
    const groups = this.state.toolGroups[chatId] ?? {};
    const next =
      groups[groupId] === true
        ? without(groups, groupId)
        : { ...groups, [groupId]: true as const };
    this.set({ toolGroups: { ...this.state.toolGroups, [chatId]: next } });
  }

  toggleToolLine(chatId: string, rowId: string): void {
    const lines = this.state.toolLines[chatId] ?? {};
    const next =
      lines[rowId] === true
        ? without(lines, rowId)
        : { ...lines, [rowId]: true as const };
    this.set({ toolLines: { ...this.state.toolLines, [chatId]: next } });
  }

  // pol5 KY4: closes every open tool group and call, or opens the groups when none is open.
  toggleToolDetails(chatId: string): void {
    const { views, toolGroups, toolLines } = this.state;
    const lines = toolLines[chatId] ?? {};
    const shown = displayRows(
      views[chatId]?.rows ?? [],
      this.chatState(chatId) === "running",
      toolGroups[chatId] ?? {},
      this.state.undos,
      {
        model: this.picks.modelOf(chatId),
        stopId: views[chatId]?.stopId ?? null,
        ways: this.picks.waysOf(chatId),
      },
    );
    const isAnyOpen = shown.some((d) =>
      d.kind === "toolGroup"
        ? d.open
        : d.kind === "row" && lines[d.row.id] === true,
    );
    const groups = shown.flatMap((d) =>
      d.kind === "toolGroup" && !isAnyOpen
        ? [[d.group.id, true as const] as const]
        : [],
    );
    this.set({
      toolGroups: { ...toolGroups, [chatId]: Object.fromEntries(groups) },
      toolLines: { ...toolLines, [chatId]: {} },
    });
  }

  // pol6 RN1: not for a setup chat, and not with an older daemon.
  canRename(chatId: string): boolean {
    return (
      this.state.connection === "connected" &&
      this.state.notice !== "olderDaemonBusy" &&
      this.state.renames[chatId]?.phase !== "saving" &&
      this.state.sidebar[chatId]?.info.kind === "chat"
    );
  }

  startRename(chatId: string): void {
    if (!this.canRename(chatId) || this.state.renames[chatId] !== undefined) {
      return;
    }
    const from = this.state.sidebar[chatId]?.info.title ?? "";
    this.setRename(chatId, { from, text: from, phase: "open" });
  }

  editRename(chatId: string, text: string): void {
    const rename = this.state.renames[chatId];
    if (rename !== undefined && rename.phase !== "saving") {
      this.setRename(chatId, { ...rename, text });
    }
  }

  cancelRename(chatId: string): void {
    if (this.state.renames[chatId]?.phase !== "saving") {
      this.set({ renames: without(this.state.renames, chatId) });
    }
  }

  renameShown(chatId: string, isShown: boolean): void {
    if (isShown) {
      this.shownRenames.add(chatId);
    } else {
      this.shownRenames.delete(chatId);
    }
  }

  private setRename(chatId: string, rename: ChatRename): void {
    this.set({ renames: { ...this.state.renames, [chatId]: rename } });
  }

  // pol6 RN2, RN2a, RN8: Enter or leaving the field; after a failure only Enter tries again.
  async saveRename(chatId: string, byEnter: boolean): Promise<void> {
    const rename = this.state.renames[chatId];
    if (
      rename === undefined ||
      rename.phase === "saving" ||
      (rename.phase === "failed" && !byEnter)
    ) {
      return;
    }
    if (
      rename.text === rename.from ||
      (!byEnter && NOTHING_TO_SEE.test(rename.text))
    ) {
      this.cancelRename(chatId);
      return;
    }
    this.setRename(chatId, { ...rename, phase: "saving" });
    try {
      const { title } = await this.req<ChatRenameResult>("chat.rename", {
        chatId,
        name: rename.text,
      });
      const entry = this.state.sidebar[chatId];
      this.set({
        renames: without(this.state.renames, chatId),
        ...(entry !== undefined && {
          sidebar: {
            ...this.state.sidebar,
            [chatId]: {
              ...entry,
              info: { ...entry.info, title: title ?? null },
            },
          },
        }),
      });
    } catch (e) {
      const info = this.state.sidebar[chatId]?.info;
      if (info === undefined || reasonOf(e) === "unknownChat") {
        this.set({ renames: without(this.state.renames, chatId) });
        return;
      }
      this.setRename(chatId, { ...rename, phase: "failed" });
      if (!this.shownRenames.has(chatId)) {
        const title = info.title ?? info.folder;
        this.set({
          banner: SIDEBAR_COPY.renameFailedAt(escapedText(title, true)),
        });
      }
    }
  }

  modeOf(chatId: string): ChatMode | null {
    return (
      this.state.modes[chatId]?.mode ??
      this.state.sidebar[chatId]?.info.mode ??
      null
    );
  }

  // A4 M3, Q16: only the current notice version counts as acknowledged.
  noticeAcknowledged(chatId: string): boolean {
    const projectId = this.state.sidebar[chatId]?.info.projectId;
    return (
      projectId !== undefined &&
      this.state.noticeAcks[projectId] === AUTO_NOTICE_VERSION
    );
  }

  // A4 I2: the lasting causes the indicator shows, only while the chat is in Auto.
  degradedOf(chatId: string): readonly string[] {
    if (this.modeOf(chatId) !== "auto") {
      return NO_CAUSES;
    }
    return (
      this.state.degraded[chatId] ??
      this.state.sidebar[chatId]?.info.autoDegraded ??
      NO_CAUSES
    );
  }

  // A4 C5, B3, Q5: whether a prompt at `seq` was raised while the chat was in Auto.
  raisedInAuto(chatId: string, seq: number): boolean {
    return (
      modeAt(this.state.views[chatId], seq, this.modeOf(chatId)) === "auto"
    );
  }

  // A4 M1 to M6, P2.6 M1, N1, L4: Shift+Tab sends the next mode; one change in flight; the indicator waits for modeChanged (Q1).
  async cycleMode(chatId: string): Promise<void> {
    const mode = this.modeOf(chatId);
    if (
      this.state.connection !== "connected" ||
      mode === null ||
      this.state.modePending[chatId] === true ||
      this.state.autoNotice !== null
    ) {
      return;
    }
    let next: ChatMode;
    if (mode !== "acceptEdits") {
      next = mode === "ask" ? "acceptEdits" : "ask";
    } else if (this.state.autoAvailability === "off") {
      next = "ask";
    } else if (this.state.autoSkip[chatId] === true) {
      this.set({ autoSkip: without({ ...this.state.autoSkip }, chatId) });
      next = "ask";
    } else if (this.noticeAcknowledged(chatId)) {
      next = "auto";
    } else {
      this.openNotice(chatId, false, true);
      return;
    }
    await this.setMode(chatId, next);
  }

  autoOffered(): boolean {
    const offer = this.state.autoAvailability;
    return offer === "on" || offer === "dev";
  }

  // UI-1 MO4, MO5: the mode menu's choice; Auto's notice comes first, and Shift+Tab's skip is neither read nor set.
  async chooseMode(chatId: string, to: ChatMode): Promise<void> {
    const mode = this.modeOf(chatId);
    if (
      this.state.connection !== "connected" ||
      mode === null ||
      this.state.modePending[chatId] === true ||
      this.state.autoNotice !== null ||
      (to === "auto" && !this.autoOffered())
    ) {
      return;
    }
    if (to === mode) {
      if (this.degradedOf(chatId).includes("noticeChanged")) {
        this.openNotice(chatId, true, false);
      }
      return;
    }
    if (to === "auto" && !this.noticeAcknowledged(chatId)) {
      this.openNotice(chatId, false, false);
      return;
    }
    await this.setMode(chatId, to);
  }

  private async setMode(chatId: string, mode: ChatMode): Promise<boolean> {
    this.set({ modePending: { ...this.state.modePending, [chatId]: true } });
    try {
      await this.req("chat.setMode", { chatId, mode });
      this.settle(chatId, "mode");
      return true;
    } catch (e) {
      this.set({ modePending: without(this.state.modePending, chatId) });
      this.fail(chatId, "mode", e);
      return false;
    }
  }

  private openNotice(
    chatId: string,
    ackOnly: boolean,
    skips: boolean,
    planId: string | null = null,
  ): void {
    const projectId = this.state.sidebar[chatId]?.info.projectId;
    if (projectId === undefined) {
      return;
    }
    this.noticeToken += 1;
    this.set({
      autoNotice: {
        chatId,
        projectId,
        ackOnly,
        skips,
        setsDefault: false,
        planId,
        busy: false,
        error: null,
        token: this.noticeToken,
      },
    });
  }

  // O9 S5, S6: the notice for a project, with no chat; accepting it sets the draft's default only when Auto was picked.
  openProjectNotice(projectId: string, setsDefault: boolean): void {
    if (
      this.state.autoAvailability === "off" ||
      this.state.autoNotice !== null
    ) {
      return;
    }
    this.noticeToken += 1;
    this.set({
      autoNotice: {
        chatId: null,
        projectId,
        ackOnly: true,
        skips: false,
        setsDefault,
        planId: null,
        busy: false,
        error: null,
        token: this.noticeToken,
      },
    });
  }

  // A4 M4, Z1: Not now or Esc changes nothing; from Accept edits the next Shift+Tab skips Auto once.
  closeNotice(): void {
    const n = this.state.autoNotice;
    if (n === null) {
      return;
    }
    this.set({
      autoNotice: null,
      autoSkip:
        !n.skips || n.chatId === null
          ? this.state.autoSkip
          : { ...this.state.autoSkip, [n.chatId]: true },
    });
  }

  // A4 M5, X1, Q15: acknowledge, then set Auto unless the chat is already there; Not now meanwhile sends nothing more.
  async turnOnAuto(): Promise<void> {
    const n = this.state.autoNotice;
    if (n === null || n.busy || this.state.connection !== "connected") {
      return;
    }
    const current = () =>
      this.state.autoNotice?.token === n.token ? this.state.autoNotice : null;
    this.set({ autoNotice: { ...n, busy: true, error: null } });
    try {
      await this.req("autoNotice.acknowledge", {
        projectId: n.projectId,
        version: AUTO_NOTICE_VERSION,
      });
    } catch (e) {
      const open = current();
      if (open !== null) {
        this.set({
          autoNotice: { ...open, busy: false, error: requestErrorCopy(e) },
        });
      }
      return;
    }
    if (n.chatId === null) {
      this.set({
        noticeAcks: {
          ...this.state.noticeAcks,
          [n.projectId]: AUTO_NOTICE_VERSION,
        },
      });
    }
    if (current() === null) {
      return;
    }
    if (n.setsDefault) {
      this.setDefaultMode(n.projectId, "auto");
    }
    if (!n.ackOnly && n.chatId !== null) {
      await this.setMode(n.chatId, "auto");
    }
    if (n.planId !== null) {
      this.setPlanMode(n.planId, "auto");
    }
    if (current() !== null) {
      this.set({ autoNotice: null });
    }
  }

  // A4 S4, Q10: the whole text of a cut script, fetched once per card; while disconnected nothing is sent and the load error shows.
  async loadScriptText(
    chatId: string,
    askId: string,
    path: string,
  ): Promise<void> {
    const key = scriptKey(chatId, askId, path);
    const known = this.state.scriptTexts[key];
    if (known !== undefined && known.state !== "error") {
      return;
    }
    if (this.state.connection !== "connected") {
      this.setScriptText(key, { state: "error" });
      return;
    }
    this.setScriptText(key, { state: "loading" });
    try {
      const r = await this.req<PermissionScriptTextResult>(
        "permission.scriptText",
        { chatId, askId, path },
      );
      this.setScriptText(key, { state: "done", content: r.content });
    } catch {
      this.setScriptText(key, { state: "error" });
    }
  }

  private setScriptText(key: string, t: ScriptText): void {
    this.set({ scriptTexts: { ...this.state.scriptTexts, [key]: t } });
  }

  workspaceState(chatId: string): WorkspaceState | null {
    return (
      this.state.workspaces[chatId]?.state ??
      this.state.sidebar[chatId]?.info.workspaceState ??
      null
    );
  }

  // UI-1 NC2: the chat's own copy is ready or being made.
  hasCopy(chatId: string): boolean {
    const state = this.workspaceState(chatId);
    return state === "ready" || state === "preparing";
  }

  isReadOnly(chatId: string): boolean {
    return READ_ONLY_STATES.includes(this.workspaceState(chatId));
  }

  // T3, T5, N1, L4: Mark done, Close task and Discard, each from a click; errors keep the buttons.
  async taskAction(chatId: string, action: TaskAction): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.state.taskBusy[chatId] !== undefined
    ) {
      return;
    }
    let errors = { ...this.state.taskErrors };
    errors = without(errors, chatId);
    this.set({
      taskBusy: { ...this.state.taskBusy, [chatId]: action },
      taskErrors: errors,
    });
    let error: string | null = null;
    try {
      await this.req(TASK_METHOD[action], { chatId });
    } catch (e) {
      error = taskErrorCopy(e);
    }
    let busy = { ...this.state.taskBusy };
    busy = without(busy, chatId);
    this.set({
      taskBusy: busy,
      taskErrors:
        error === null
          ? this.state.taskErrors
          : { ...this.state.taskErrors, [chatId]: error },
    });
  }

  // P2.8 H2, H3: "Bring back now", from a click while connected; the outcome arrives as the chat's event, errors stay by the button.
  async bringBack(
    chatId: string,
    clashes: readonly BringBackClash[] = [],
  ): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.state.bringBackBusy[chatId] !== undefined
    ) {
      return;
    }
    const heldNow = this.heldTasks(chatId);
    const choices = choicesOf(
      this.state.bringBackPicks[chatId] ?? NO_PICKS,
      clashes,
    );
    this.set({
      bringBackBusy: { ...this.state.bringBackBusy, [chatId]: true },
      bringBackErrors: without({ ...this.state.bringBackErrors }, chatId),
      bringBackRefused: without({ ...this.state.bringBackRefused }, chatId),
    });
    let error: string | null = null;
    try {
      const r = await this.req<TaskBringBackResult>("task.bringBack", {
        chatId,
        ...(choices.length > 0 ? { choices } : {}),
      });
      this.noteBringBack(chatId, r, heldNow);
    } catch (e) {
      error = bringBackErrorCopy(e);
    }
    this.set({
      bringBackBusy: without({ ...this.state.bringBackBusy }, chatId),
      bringBackErrors:
        error === null
          ? this.state.bringBackErrors
          : { ...this.state.bringBackErrors, [chatId]: error },
    });
  }

  // Catch-up M1, A4b: moves the chat, from a click while connected, to the branch the button named.
  async moveBranch(
    chatId: string,
    spot: MoveSpot,
    place: BranchAt,
  ): Promise<void> {
    if (
      this.state.connection !== "connected" ||
      this.state.moves[chatId]?.busy === true
    ) {
      return;
    }
    const folder = this.state.sidebar[chatId]?.info.folder ?? "";
    const own = this.state.workspaces[chatId]?.chatBranch ?? null;
    const set = (patch: Partial<ChatMoving>) => {
      const was = this.state.moves[chatId];
      this.set({
        moves: {
          ...this.state.moves,
          [chatId]: {
            spot,
            busy: false,
            place: was?.spot === spot ? was.place : null,
            said: null,
            ...patch,
          },
        },
      });
    };
    set({ busy: true });
    this.movePressed = chatId;
    try {
      const { moved } = await this.req<ChatMoveBranchResult>(
        "chat.moveBranch",
        { chatId, branch: place.branch, headCommit: place.headCommit },
      );
      if (!moved) {
        this.movePressed = null;
      }
      set({
        said: moved || own === null ? null : backOnBranchParts(folder, own),
      });
      if (!moved) {
        this.goToRow(chatId, spot.row);
      }
    } catch (e) {
      this.movePressed = null;
      const changed = changedPlaceOf(e);
      set({
        said: moveErrorParts(e, folder),
        ...(changed !== null && { place: changed }),
      });
    }
  }

  // Catch-up A4b, A5: a row to bring into view with the focus.
  goToRow(chatId: string, row: string): void {
    this.set({ rowWanted: { [chatId]: row } });
  }

  wentToRow(): void {
    this.set({ rowWanted: {} });
  }

  openFind(marked: string, seq: number | null = null): void {
    const { openChatId, mainView, finding, views } = this.state;
    if (
      mainView.kind !== "chat" ||
      openChatId === null ||
      views[openChatId]?.deleted === true
    ) {
      return;
    }
    const text = marked === "" ? (finding?.text ?? "") : marked;
    const opened = (finding?.opened ?? 0) + 1;
    const into = finding?.into ?? null;
    this.set({ finding: { text, seq, opened, into } });
  }

  setFind(text: string): void {
    if (this.state.finding !== null) {
      this.set({ finding: { ...this.state.finding, text, seq: null } });
    }
  }

  findGoesInto(rowId: string | null): void {
    const { finding } = this.state;
    if (finding !== null && finding.into !== rowId) {
      this.set({ finding: { ...finding, into: rowId } });
    }
  }

  closeFind(): void {
    this.set({ finding: null });
  }

  // SE3, SE6: another page or chat ends a running search, and the way back to its results.
  private leftSearch(patch: Partial<AppState>): Partial<AppState> {
    const search = patch.search ?? this.state.search;
    const view = patch.mainView ?? this.state.mainView;
    if (search === null || view.kind === "search") {
      return patch;
    }
    const isRunning = search.phase === "running";
    if (isRunning) {
      this.searches += 1;
      this.endSearch();
    }
    const chatId = patch.openChatId ?? this.state.openChatId;
    const isWayBack = view.kind === "chat" && chatId === search.backFrom;
    return isRunning || (search.backFrom !== null && !isWayBack)
      ? {
          ...patch,
          search: {
            ...search,
            phase: isRunning ? "idle" : search.phase,
            backFrom: isWayBack ? search.backFrom : null,
          },
        }
      : patch;
  }

  private endSearch(): void {
    void this.req("chat.stopSearch", {}).catch(() => undefined);
  }

  private setSearch(patch: Partial<SearchState>): void {
    if (this.state.search !== null) {
      this.set({ search: { ...this.state.search, ...patch } });
    }
  }

  openSearch(words: string): void {
    if (
      this.isHeldBack(() => {
        this.openSearch(words);
      })
    ) {
      return;
    }
    const { mainView, search } = this.state;
    const origin =
      mainView.kind === "search" && search !== null
        ? search.origin
        : this.whereNow();
    this.hideReviewSecrets();
    this.set({
      mainView: { kind: "search" },
      search: {
        text: words,
        phase: "idle",
        result: null,
        error: null,
        origin,
        from: null,
        scroll: 0,
        backFrom: null,
      },
    });
    void this.runSearch();
  }

  // SE1: Back leads to the very page the search was opened from.
  private whereNow(): MemoryOrigin {
    switch (this.state.mainView.kind) {
      case "memory":
        return { kind: "memory", left: this.memory.left() };
      case "dreams":
        return { kind: "dreams", left: this.dreaming.left() };
      case "servers": {
        const { projectId, origin } = this.state.mainView;
        return { kind: "servers", projectId, origin };
      }
      default:
        return this.originNow(null);
    }
  }

  setSearchText(text: string): void {
    this.setSearch({ text, error: null });
  }

  // SE3, SE4: a newer search takes the place of the one before, whose answer is then dropped.
  async runSearch(): Promise<void> {
    const text = this.state.search?.text ?? "";
    const error =
      wrongWords(text) ??
      (this.state.connection === "connected" ? null : SEARCH_COPY.offline);
    if (error !== null) {
      this.setSearch({ error });
      return;
    }
    this.searches += 1;
    const mine = this.searches;
    this.setSearch({ phase: "running", result: null, error: null, from: null });
    try {
      const result = await this.req<ChatSearchResult>("chat.search", {
        query: wordsAsked(text),
      });
      if (this.searches === mine) {
        this.setSearch({ phase: "done", result });
      }
    } catch (e) {
      if (this.searches === mine) {
        this.setSearch({ phase: "idle", error: requestErrorCopy(e) });
      }
    }
  }

  stopSearch(): void {
    if (this.state.search?.phase === "running") {
      this.endSearch();
    }
  }

  leaveSearch(): void {
    const { search } = this.state;
    if (search !== null) {
      this.leaveMemory(search.origin);
    }
  }

  // SE6: the chat at that message, with the first word found in the line in the find bar.
  openFound(
    chatId: string,
    hit: FoundLine | null,
    from: string,
    scroll: number,
  ): void {
    this.openChat(chatId);
    this.setSearch({ from, scroll, backFrom: chatId });
    const [range] = hit?.ranges ?? [];
    if (hit !== null && range !== undefined) {
      this.openFind(hit.line.slice(range.start, range.end), hit.seq);
    }
  }

  backToSearch(): void {
    if (this.state.search !== null) {
      this.set({ mainView: { kind: "search" } });
    }
  }

  // CV6, CV7: from a file's link, or from a gate card without one; false when there is nothing to show.
  openChanges(
    chatId: string,
    of: ChangesOf,
    first: string | null,
    place: ChatPlace | null,
  ): boolean {
    const view = this.state.views[chatId];
    if (
      this.state.openChatId !== chatId ||
      view === undefined ||
      overCopy(view, of) !== null
    ) {
      return false;
    }
    this.hideReviewSecrets();
    this.changesOpened += 1;
    const card = of.kind === "card" ? pendingReview(view) : null;
    const files = card === null ? [] : cardFiles(card);
    const summary =
      card !== null && card.tasks.length > 1
        ? CHANGES_COPY.tasks(card.tasks.length)
        : of.kind === "finished"
          ? summaryOf(view.rows, of.taskId)
          : (card?.tasks[0]?.summary ?? null);
    const at = files.findIndex((file) => file.path === first);
    this.set({
      mainView: { kind: "changes" },
      changes: {
        key: this.changesOpened,
        chatId,
        of,
        place,
        first,
        summary,
        files,
        total: files.length,
        atLeast:
          card === null ? 0 : omittedOverall(card.sections, files.length),
        phase: card === null ? "reading" : "done",
        error: null,
        more: "idle",
        shown:
          Math.max(1, Math.ceil((at + 1) / CHANGES_AT_ONCE)) * CHANGES_AT_ONCE,
        open: new Set(first === null ? [] : [first]),
        start: momentOf(view),
        diffs: NO_DIFFS,
      },
    });
    if (card === null) {
      void this.loadChanges();
    } else if (first !== null) {
      void this.loadChange(first, false);
    }
    return true;
  }

  // FN1: from a file's name in an answer.
  openNamed = (files: AnswerFiles, path: string, key: string): void => {
    const { taskId, row } = files;
    const chatId = this.state.openChatId;
    if (chatId !== null) {
      this.openChanges(chatId, { kind: "finished", taskId }, path, {
        chatId,
        row,
        key,
      });
    }
  };

  private setChanges(key: number, patch: Partial<ChangesState>): boolean {
    const { changes } = this.state;
    if (changes?.key !== key) {
      return false;
    }
    this.set({ changes: { ...changes, ...patch } });
    return true;
  }

  // CV3: the next files, and on until the one it was opened for is among them.
  private async loadChanges(): Promise<void> {
    const { changes } = this.state;
    if (changes === null || changes.of.kind === "card") {
      return;
    }
    const { key, chatId, of, first, files } = changes;
    const isStart = changes.phase === "reading";
    let error = CHANGES_COPY.offline;
    if (this.state.connection === "connected") {
      try {
        const r = await this.req<TaskChangesResult>("task.changes", {
          chatId,
          taskId: of.taskId,
          from: files.length,
        });
        const now = [...files, ...r.files];
        const goesOn = r.files.length > 0 && now.length < r.total;
        const isThere = now.some((file) => file.path === first);
        const isLooking = first !== null && !isThere && goesOn;
        if (
          !this.setChanges(key, {
            files: now,
            total: r.total,
            phase: "done",
            more: isLooking ? "reading" : "idle",
          })
        ) {
          return;
        }
        if (isLooking) {
          await this.loadChanges();
        } else if (isStart || isThere) {
          this.loadFirst(key);
        }
        return;
      } catch (e) {
        error = changesErrorCopy(reasonOf(e), CHANGES_COPY.listFailed);
      }
    }
    if (!isStart) {
      this.setChanges(key, { more: "failed" });
      return;
    }
    const end = this.state.views[chatId]?.rows.find(
      (r) => r.kind === "taskEnd" && r.taskId === of.taskId,
    );
    const kept = end?.kind === "taskEnd" ? end : null;
    this.setChanges(key, {
      phase: "failed",
      error,
      files: kept?.files ?? [],
      total: kept?.filesChanged ?? 0,
    });
    this.loadFirst(key);
  }

  private loadFirst(key: number): void {
    const { changes } = this.state;
    const { first = null, files = [] } = changes ?? {};
    if (
      changes?.key === key &&
      first !== null &&
      files.some((file) => file.path === first) &&
      !changes.diffs.has(first)
    ) {
      void this.loadChange(first, false);
    }
  }

  moreChanges(): void {
    const { changes } = this.state;
    if (changes === null || changes.more === "reading") {
      return;
    }
    if (changes.of.kind === "card") {
      this.setChanges(changes.key, { shown: changes.shown + CHANGES_AT_ONCE });
      return;
    }
    this.setChanges(changes.key, { more: "reading" });
    void this.loadChanges();
  }

  // CV5: a diff is asked for when its fold opens, a failed one again.
  toggleChange(path: string): void {
    const { changes } = this.state;
    if (changes === null) {
      return;
    }
    const open = toggled(changes.open, path);
    this.setChanges(changes.key, { open });
    if (open.has(path)) {
      void this.loadChange(path, false);
    }
  }

  async loadChange(path: string, reveal: boolean): Promise<void> {
    const { changes } = this.state;
    if (
      changes === null ||
      overCopy(this.state.views[changes.chatId], changes.of) !== null
    ) {
      return;
    }
    const { key, chatId, of } = changes;
    if (of.kind === "card") {
      await this.loadReviewDiff(chatId, of.cardId, path, reveal);
      return;
    }
    const known = changes.diffs.get(path);
    const hidden = known?.state === "hidden" ? known : null;
    if (reveal ? hidden === null : (known?.state ?? "error") !== "error") {
      return;
    }
    const failed = (text: string): DiffState =>
      hidden === null ? { state: "error", text } : { ...hidden, error: text };
    const put = (diff: DiffState) => {
      const diffs = new Map(this.state.changes?.diffs);
      this.setChanges(key, { diffs: diffs.set(path, diff) });
    };
    if (this.state.connection !== "connected") {
      put(failed(REVIEW_COPY.loadFailed));
      return;
    }
    put({ state: "loading", reveal: hidden });
    try {
      const r = await this.req<ReviewDiffResult>("task.diff", {
        chatId,
        taskId: of.taskId,
        path,
        ...(reveal ? { reveal } : {}),
      });
      put(diffStateOf(r, reveal) ?? failed(REVIEW_COPY.loadFailed));
    } catch (e) {
      put(failed(changesErrorCopy(reasonOf(e), REVIEW_COPY.loadFailed)));
    }
  }

  // NT4: the window asks before it closes while `ask` is set; `go` is what closes it after all.
  holdClosing(ask: ((go: () => void) => void) | null): void {
    this.askClose = ask;
    void this.relay
      .holdClose(ask === null ? "free" : "hold")
      .catch(() => undefined);
  }

  private closeAsked(): void {
    const close = () => {
      void this.relay.holdClose("close").catch(() => undefined);
    };
    if (this.askClose === null) {
      close();
    } else {
      this.askClose(close);
    }
  }

  // NT1: a note can be written without a connection too.
  takesNotes(): boolean {
    const { changes, views } = this.state;
    return (
      changes !== null &&
      !hasMovedOn(
        views[changes.chatId],
        this.chatState(changes.chatId),
        changes,
      )
    );
  }

  // NT2: why Send is off.
  notesOff(): string | null {
    return !this.takesNotes()
      ? NOTES_COPY.movedOn
      : this.state.connection === "connected"
        ? null
        : NOTES_COPY.offline;
  }

  // NT2, NT3: the notes as one pasted message; why it couldn't go out, or null once it has.
  async sendNotes(text: string): Promise<string | null> {
    const { chatId } = this.state.changes ?? {};
    const off = this.notesOff();
    if (chatId === undefined || off !== null) {
      return off ?? NOTES_COPY.notSent;
    }
    if (this.state.leaving[chatId] === true || this.sending.has(chatId)) {
      return NOTES_COPY.notSent;
    }
    const runs = this.runsOf(chatId);
    this.sending.add(chatId);
    try {
      await this.req("chat.send", {
        chatId,
        message: [{ text, origin: "pasted" }],
      });
    } catch (e) {
      if (!this.hasArrived(chatId, e, runs)) {
        return reasonOf(e) === "chatBusy"
          ? NOTES_COPY.movedOn
          : requestErrorCopy(e);
      }
    } finally {
      this.sending.delete(chatId);
      this.checkHeld(chatId);
    }
    return null;
  }

  // CV7; NT8: at the chat's newest message once notes were sent.
  leaveChanges(toNewest = false): void {
    if (
      this.isHeldBack(() => {
        this.leaveChanges(toNewest);
      })
    ) {
      return;
    }
    const { changes } = this.state;
    if (changes !== null) {
      this.leaveMemory({
        kind: "chat",
        place: toNewest ? null : changes.place,
      });
    }
    if (toNewest) {
      this.focusMessageBox();
    }
  }

  // AT5: null when they can't be told.
  async filesOf(
    chatId: string,
    query: string,
  ): Promise<ChatFilesResult | null> {
    try {
      return await this.req<ChatFilesResult>("chat.files", { chatId, query });
    } catch {
      return null;
    }
  }

  // FC7: null when it can't be told, also for a question that a newer one replaced.
  async findInResults(
    chatId: string,
    query: string,
  ): Promise<ChatFindResult | null> {
    try {
      return await this.req<ChatFindResult>("chat.find", { chatId, query });
    } catch {
      return null;
    }
  }

  // Issue 304 P4, A6: a pick lives in the app until its change is brought back.
  pickVersion(
    chatId: string,
    clashes: readonly BringBackClash[],
    keep: BringBackKeep,
  ): void {
    const picks = this.state.bringBackPicks[chatId] ?? NO_PICKS;
    this.set({
      bringBackPicks: {
        ...this.state.bringBackPicks,
        [chatId]: pick(picks, clashes, keep),
      },
    });
  }

  private heldTasks(chatId: string): Set<string> {
    const held = new Set<string>();
    for (const row of this.state.views[chatId]?.rows ?? []) {
      if (row.kind === "taskEnd" && row.bringBack?.state === "held") {
        held.add(row.taskId);
      }
    }
    return held;
  }

  private taskRowWanted(
    chatId: string,
    { taskIds }: TaskBringBackResult,
  ): Partial<AppState> {
    const row = this.state.views[chatId]?.rows.findLast(
      (r) => r.kind === "taskEnd" && r.taskId === taskIds.at(-1),
    );
    return row === undefined ? {} : { rowWanted: { [chatId]: row.id } };
  }

  // P2.8 R2.1, O9 V8: a refusal's reason for the divider, or the review card that has to be answered first.
  private noteBringBack(
    chatId: string,
    r: TaskBringBackResult,
    heldNow: ReadonlySet<string>,
  ): void {
    if (r.broughtBack) {
      this.set({
        bringBackPicks: without({ ...this.state.bringBackPicks }, chatId),
      });
      return;
    }
    if (r.reason != null) {
      this.set({
        bringBackRefused: {
          ...this.state.bringBackRefused,
          [chatId]: {
            reason: r.reason,
            taskIds: r.taskIds,
            heldBefore: new Set(r.taskIds.filter((id) => heldNow.has(id))),
          },
        },
        ...(r.reason === "otherBranch" && this.taskRowWanted(chatId, r)),
      });
    }
    if (r.reviewCardId != null && this.state.openChatId === chatId) {
      this.set({ reveal: chatId, revealReview: r.reviewCardId });
    }
  }

  openDiscard(chatId: string): void {
    this.set({ discardConfirm: chatId });
  }

  closeDiscard(): void {
    this.set({ discardConfirm: null });
  }

  // T4, Q22: the confirmation sends only from a click while connected.
  async confirmDiscard(): Promise<void> {
    const chatId = this.state.discardConfirm;
    if (chatId === null || this.state.connection !== "connected") {
      return;
    }
    this.set({ discardConfirm: null });
    await this.taskAction(chatId, "discard");
  }

  askDelete(chatId: string): void {
    this.set({ deleteConfirm: chatId, deleteAsk: NEW_ASK });
    void this.readDeletePreview();
  }

  async readDeletePreview(): Promise<void> {
    const chatId = this.state.deleteConfirm;
    if (chatId === null || this.state.connection !== "connected") {
      return;
    }
    const ask: DeleteAsk = { ...this.state.deleteAsk, phase: "reading" };
    this.set({ deleteAsk: ask });
    let read: Pick<DeleteAsk, "phase" | "preview">;
    try {
      const preview = await this.req<ChatDeletePreviewResult>(
        "chat.deletePreview",
        { chatId },
      );
      read = { phase: "ready", preview };
    } catch (e) {
      if (relayTag(e) === "disconnected") {
        return;
      }
      const isMissing = reasonOf(e) === "dreamStateUnavailable";
      read = { phase: isMissing ? "missing" : "failed", preview: null };
    }
    if (this.state.deleteAsk === ask && this.state.deleteConfirm === chatId) {
      this.set({ deleteAsk: { ...ask, ...read } });
    }
  }

  tickDelete(list: "memories" | "items", id: string, isOn: boolean): void {
    const { deleteAsk } = this.state;
    const ids = new Set(deleteAsk[list]);
    if (isOn) {
      ids.add(id);
    } else {
      ids.delete(id);
    }
    this.set({ deleteAsk: { ...deleteAsk, [list]: ids } });
  }

  closeDelete(): void {
    this.set({ deleteConfirm: null });
  }

  // X1 to X3, Q22: Delete chat confirms once, then sends chat.delete; unknownChat counts as deleted.
  async confirmDelete(): Promise<void> {
    const { deleteConfirm: chatId, deleteAsk } = this.state;
    if (
      chatId === null ||
      this.state.connection !== "connected" ||
      deleteAsk.busy ||
      deleteAsk.phase === "reading"
    ) {
      return;
    }
    this.set({ deleteAsk: { ...deleteAsk, busy: true, error: null } });
    this.deleting.add(chatId);
    try {
      const r = await this.req<ChatDeleteResult>("chat.delete", {
        chatId,
        memories: [...deleteAsk.memories],
        items: [...deleteAsk.items],
      });
      this.removeChat(chatId, true);
      if (typeof r.keptPath === "string") {
        this.set({
          deleteNotice: {
            path: r.keptPath,
            unbrought:
              r.keptReason === undefined ||
              r.keptReason === null ||
              r.keptReason === "unbroughtWork",
          },
        });
      } else if (!r.cloneDeleted) {
        this.set({ deleteNotice: { path: null, unbrought: false } });
      }
    } catch (e) {
      const reason = reasonOf(e);
      const isOpen = this.state.deleteConfirm === chatId;
      if (reason === "unknownChat") {
        this.removeChat(chatId, true);
      } else if (reason === "chatBusy") {
        this.set({
          banner: DELETE_COPY.busy,
          ...(isOpen ? { deleteConfirm: null } : {}),
        });
      } else if (relayTag(e) !== "disconnected") {
        const error = requestErrorCopy(e);
        this.set(
          isOpen
            ? { deleteAsk: { ...this.state.deleteAsk, busy: false, error } }
            : { banner: error },
        );
      }
    } finally {
      this.deleting.delete(chatId);
    }
  }

  dismissDeleteNotice(): void {
    this.set({ deleteNotice: null });
  }

  // X4, Q15: this window's own delete closes the view; another window's leaves "This chat was deleted" and never re-subscribes.
  private removeChat(chatId: string, own: boolean): void {
    this.deletedIds.add(chatId);
    let sidebar = { ...this.state.sidebar };
    sidebar = without(sidebar, chatId);
    this.waitingSince.delete(chatId);
    this.runningNow.delete(chatId);
    this.runs.delete(chatId);
    this.picks.onChatGone(chatId);
    this.pictures.onChatGone(chatId);
    this.held.get(chatId)?.();
    this.held.delete(chatId);
    const patch: Partial<AppState> = {
      sidebar,
      finished: without(this.state.finished, chatId),
      composerErrors: without(this.state.composerErrors, chatId),
      unsent: without(this.state.unsent, chatId),
      tryingAgain: without(this.state.tryingAgain, chatId),
      renames: without(this.state.renames, chatId),
    };
    if (this.state.openChatId === chatId) {
      if (own) {
        patch.openChatId = null;
      } else {
        const view = this.state.views[chatId];
        if (view !== undefined) {
          patch.views = {
            ...this.state.views,
            [chatId]: { ...view, deleted: true },
          };
        }
      }
    }
    if (this.state.deleteConfirm === chatId) {
      patch.deleteConfirm = null;
    }
    if (this.state.discardConfirm === chatId) {
      patch.discardConfirm = null;
    }
    const draftGone = this.state.onboardingForm?.draft.chatId === chatId;
    const formShown = this.state.mainView.kind === "onboardingForm";
    if (draftGone) {
      patch.onboardingForm = null;
      if (this.state.settingsReturn === "form") {
        patch.settingsReturn = "start";
      }
    }
    this.set(patch);
    if (draftGone && formShown) {
      this.openStart();
      this.set({ draftDeleted: true });
    }
  }

  private openStart(): void {
    const chatId = this.state.openChatId;
    this.set({ mainView: { kind: "chat" }, openChatId: null });
    if (chatId !== null && !this.deletedIds.has(chatId)) {
      this.leave(chatId);
    }
  }

  // UI-1 SP1: back to what the page was opened from, or the start screen when that is gone.
  leaveSettings(): void {
    if (this.settingsProject() === null) {
      return;
    }
    const { settingsReturn, onboardingForm: form, openChatId } = this.state;
    if (typeof settingsReturn === "object") {
      if ("card" in settingsReturn) {
        this.memory.restore(settingsReturn);
      } else {
        this.dreaming.restore(settingsReturn);
      }
    } else if (settingsReturn === "form" && form !== null) {
      this.set({
        mainView: { kind: "onboardingForm", projectId: form.projectId },
      });
      void this.loadConfig(form.projectId);
    } else if (
      settingsReturn === "start" ||
      (openChatId !== null && this.state.views[openChatId]?.deleted === true)
    ) {
      this.openStart();
    } else {
      this.set({ mainView: { kind: "chat" } });
    }
  }

  // M5 PG2: the open page is the last of Back's history.
  private setMemory(memory: MemoryState): void {
    const visit = visitOf(memory);
    const { mainView } = this.state;
    const same =
      visit === null ||
      (mainView.kind === "memory" &&
        mainView.scope === visit.scope &&
        mainView.page === visit.page);
    this.set(
      same
        ? { memory }
        : {
            memory,
            draftDeleted: false,
            mainView: { kind: "memory", scope: visit.scope, page: visit.page },
          },
    );
  }

  // M5 PG1, PG3: the page opens in place of what was there, which Back returns to.
  // TL3: `page` and `place` when a chat's own link opens it.
  openMemory(
    scope: MemoryScope,
    place: ChatPlace | null = null,
    page: MemoryPage = { kind: "list" },
    title: string | null = null,
  ): void {
    if (
      this.isHeldBack(() => {
        this.openMemory(scope, place, page, title);
      })
    ) {
      return;
    }
    this.hideReviewSecrets();
    this.dreaming.leftNote();
    this.memory.start(scope, this.originNow(place), page, title);
  }

  // PG3, DP1: what Back leads to from a page that starts a way of its own.
  private originNow(place: ChatPlace | null): MemoryOrigin {
    const {
      mainView,
      openChatId,
      onboardingForm: form,
      settingsReturn,
      memory,
      dreams,
    } = this.state;
    switch (mainView.kind) {
      case "memory":
      case "dreams": {
        let { origin } = mainView.kind === "memory" ? memory : dreams;
        while (origin.kind === "memory" || origin.kind === "dreams") {
          ({ origin } = origin.left);
        }
        return origin;
      }
      case "search":
        return this.state.search?.origin ?? { kind: "start" };
      case "changes": {
        const { chatId, of, place: from } = this.state.changes ?? {};
        return chatId === undefined || of === undefined
          ? { kind: "chat", place: null }
          : { kind: "changes", chatId, of, place: from ?? null };
      }
      case "settings":
        return {
          kind: "settings",
          projectId: mainView.projectId,
          back: settingsReturn,
        };
      case "servers":
        return mainView.origin;
      default:
        return mainView.kind === "onboardingForm" && form !== null
          ? { kind: "form" }
          : openChatId === null
            ? { kind: "start" }
            : { kind: "chat", place };
    }
  }

  // V2.5 D10b CS1: the question stands in an empty new chat, behind the project's setup, and only once both reads answered.
  asksForDreams(chatId: string): boolean {
    const { on, settings } = this.state.dreams;
    return (
      on &&
      settings?.ask === true &&
      this.isListed &&
      this.isNewChat(chatId) &&
      this.setupCard(chatId) === null
    );
  }

  // CS2: whether there is a chat that something was said in.
  hasOldChats(): boolean {
    return Object.keys(this.state.sidebar).some(
      (id) => !this.nothingSent(id) || this.sending.has(id),
    );
  }

  // V2.5 D10b DP1: in place of what was there, as the Memory page.
  openDreams(): void {
    if (
      this.isHeldBack(() => {
        this.openDreams();
      })
    ) {
      return;
    }
    this.hideReviewSecrets();
    this.dreaming.leftNote();
    this.dreaming.start({ kind: "dreams" }, this.originNow(null));
  }

  // NT2: a line of the note, or its "See all".
  fromNote(target: Target, key: string, index: number): void {
    const origin = this.originNow(null);
    this.hideReviewSecrets();
    this.dreaming.pressedInNote(key, index);
    if (target.to === "dream") {
      this.dreaming.start(target.page, origin);
    } else {
      this.memory.start(target.scope, origin, target.page, null, target.field);
    }
  }

  // WL2: one learning over the Memory page, which Back leads to.
  openLearning(id: string, title: string, from: string): void {
    this.dreaming.start(learningPage(id, null, { title }), {
      kind: "memory",
      left: this.memory.left(from),
    });
  }

  // NT2: one of the copies a merge left, deleted from the dream page that shows it.
  deleteCopy({ id, scope }: Copy, title: string): void {
    void this.memory.askDeleteFrom(
      { kind: "dreams", left: this.dreaming.left(`copy:${id}`) },
      scope,
      { id, title },
    );
  }

  private leaveMemory(origin: MemoryOrigin): void {
    const { onboardingForm: form, openChatId, views } = this.state;
    if (origin.kind === "dreams") {
      this.dreaming.restore(origin.left);
    } else if (origin.kind === "memory") {
      this.memory.restore(origin.left);
    } else if (origin.kind === "servers") {
      this.showServers(origin.projectId, origin.origin);
    } else if (origin.kind === "changes") {
      if (!this.openChanges(origin.chatId, origin.of, null, origin.place)) {
        this.leaveMemory({ kind: "chat", place: origin.place });
      }
    } else if (origin.kind === "settings") {
      const { projectId } = origin;
      this.set({
        mainView: { kind: "settings", projectId },
        settingsReturn: this.settingsBack(origin.back),
      });
      void this.loadConfig(projectId);
      void this.loadRules(projectId);
      void this.mcp.load(projectId);
    } else if (origin.kind === "form" && form !== null) {
      const { projectId } = form;
      this.set({ mainView: { kind: "onboardingForm", projectId } });
      void this.loadConfig(projectId);
    } else if (
      origin.kind === "chat" &&
      openChatId !== null &&
      views[openChatId]?.deleted !== true
    ) {
      this.set({ mainView: { kind: "chat" }, chatPlace: origin.place });
      this.dreaming.backAtNote();
    } else {
      this.openStart();
      this.dreaming.backAtNote();
    }
  }

  // R1: one line per project that isn't ok; a newer status ends a stale acknowledge (Q19).
  private onRulesStatus(p: RulesStatusParams): void {
    let rules = { ...this.state.rules };
    let rulesAck = { ...this.state.rulesAck };
    if (p.state === "ok") {
      rules = without(rules, p.projectId);
      rulesAck = without(rulesAck, p.projectId);
    } else {
      rules[p.projectId] = p;
      const ack = rulesAck[p.projectId];
      if (ack !== undefined && ack.hash !== p.hash) {
        rulesAck = without(rulesAck, p.projectId);
      }
    }
    this.set({ rules, rulesAck });
    if (this.settingsProject() === p.projectId) {
      void this.loadRules(p.projectId);
    }
  }

  // R2, N1, L4: Acknowledge sends the hash shown; hashMismatch waits for the newer status (Q19).
  async acknowledge(projectId: string): Promise<void> {
    const status = this.state.rules[projectId];
    const ack = this.state.rulesAck[projectId];
    if (
      this.state.connection !== "connected" ||
      status?.state !== "changedOutside" ||
      (ack !== undefined && ack.phase !== "idle")
    ) {
      return;
    }
    const hash = status.hash;
    this.setAck(projectId, { phase: "sending", hash, error: null });
    try {
      await this.req("rules.acknowledge", { projectId, hash });
      if (this.state.rules[projectId]?.hash === hash) {
        let rules = { ...this.state.rules };
        rules = without(rules, projectId);
        this.set({ rules });
      }
      let rulesAck = { ...this.state.rulesAck };
      rulesAck = without(rulesAck, projectId);
      this.set({ rulesAck });
    } catch (e) {
      if (reasonOf(e) === "hashMismatch") {
        if (this.state.rules[projectId]?.hash === hash) {
          this.setAck(projectId, { phase: "stale", hash, error: null });
        } else {
          let rulesAck = { ...this.state.rulesAck };
          rulesAck = without(rulesAck, projectId);
          this.set({ rulesAck });
        }
        return;
      }
      this.setAck(projectId, {
        phase: "idle",
        hash,
        error: requestErrorCopy(e),
      });
    }
  }

  private setAck(projectId: string, a: RulesAck): void {
    this.set({ rulesAck: { ...this.state.rulesAck, [projectId]: a } });
  }

  settingsProject(): string | null {
    const view = this.state.mainView;
    return view.kind === "settings" ? view.projectId : null;
  }

  // O9 S1, S3: the page opens in place of the chat, which stays subscribed behind it.
  openSettings(projectId: string): void {
    if (
      this.settingsProject() === projectId ||
      this.isHeldBack(() => {
        this.openSettings(projectId);
      })
    ) {
      return;
    }
    this.clearCallError(projectId);
    this.hideReviewSecrets();
    const settingsReturn = this.returnFromSettings();
    this.set({
      mainView: { kind: "settings", projectId },
      settingsPlace: null,
      draftDeleted: false,
      settingsReturn,
      configForms: {
        ...this.state.configForms,
        [projectId]: {
          ...this.configForm(projectId),
          saved: false,
          checked: false,
        },
      },
      rulesForms: {
        ...this.state.rulesForms,
        [projectId]: { ...this.rulesForm(projectId), error: null },
      },
    });
    void this.loadConfig(projectId);
    void this.loadRules(projectId);
    void this.mcp.load(projectId);
  }

  serversProject(): string | null {
    const view = this.state.mainView;
    return view.kind === "servers" ? view.projectId : null;
  }

  // V2.6 MCP5: the MCP servers page; Back leads to what it was opened from.
  openServers(projectId: string): void {
    if (this.state.mainView.kind === "servers") {
      return;
    }
    this.hideReviewSecrets();
    this.showServers(projectId, this.originNow(null));
  }

  private showServers(projectId: string, origin: MemoryOrigin): void {
    this.set({
      mainView: {
        kind: "servers",
        projectId,
        origin,
        hasForm: false,
        showsChange: false,
      },
      draftDeleted: false,
    });
    this.mcp.open(projectId);
  }

  // "See the change": over an open form, or on the page itself.
  showServerChange(shows: boolean): void {
    const { mainView } = this.state;
    if (mainView.kind === "servers") {
      this.set({ mainView: { ...mainView, showsChange: shows } });
    }
  }

  noteServerForm(hasForm: boolean): void {
    const { mainView } = this.state;
    if (mainView.kind === "servers") {
      this.set({ mainView: { ...mainView, hasForm, showsChange: false } });
    }
  }

  wantsServerChange(): boolean {
    const { mainView, servers } = this.state;
    return (
      mainView.kind === "servers" &&
      mainView.origin.kind !== "settings" &&
      servers.status !== null &&
      servers.status.state !== "ok"
    );
  }

  leaveServers(): void {
    const { mainView } = this.state;
    if (mainView.kind === "servers") {
      this.set({ settingsPlace: "servers" });
      this.leaveMemory(mainView.origin);
    }
  }

  // M5 PG3: a memory page whose Back leads to settings adds no step.
  private returnFromSettings(): SettingsReturn {
    const { mainView, memory, dreams, onboardingForm, settingsReturn } =
      this.state;
    switch (mainView.kind) {
      case "settings":
        return settingsReturn;
      case "servers":
        return mainView.origin.kind === "settings"
          ? this.settingsBack(mainView.origin.back)
          : "chat";
      case "memory":
        return memory.trail.length === 1 && memory.origin.kind === "settings"
          ? this.settingsBack(memory.origin.back)
          : this.memory.left();
      case "dreams":
        return dreams.trail.length === 1 && dreams.origin.kind === "settings"
          ? this.settingsBack(dreams.origin.back)
          : this.dreaming.left();
      case "onboardingForm":
        return onboardingForm === null ? "chat" : "form";
      case "chat":
      case "search":
      case "changes":
        return "chat";
    }
  }

  private settingsBack(back: SettingsReturn): SettingsReturn {
    return back === "form" && this.state.onboardingForm === null
      ? "start"
      : back;
  }

  configForm(projectId: string): ConfigForm {
    return this.state.configForms[projectId] ?? EMPTY_FORM;
  }

  private patchForm(projectId: string, patch: Partial<ConfigForm>): void {
    this.set({
      configForms: {
        ...this.state.configForms,
        [projectId]: { ...this.configForm(projectId), ...patch },
      },
    });
  }

  private setConfigEntry(projectId: string, entry: ProjectConfigEntry): void {
    this.set({
      projectConfigs: { ...this.state.projectConfigs, [projectId]: entry },
    });
  }

  // O9 S3, H1: only the newest answer counts, and none replaces a draft unless Reload asked for it.
  private async loadConfig(projectId: string, quiet = false): Promise<void> {
    if (this.state.connection !== "connected") {
      return;
    }
    this.loadToken += 1;
    const token = this.loadToken;
    this.configLoads.set(projectId, token);
    try {
      const r = await this.req<ProjectConfigGetResult>("projectConfig.get", {
        projectId,
      });
      if (this.configLoads.get(projectId) !== token) {
        return;
      }
      this.setConfigEntry(projectId, { status: r.status, config: r.config });
      this.rebaseDraftForm(projectId, r);
      if (this.configReplacing.delete(projectId)) {
        this.dropDraft(projectId);
      }
      this.patchForm(projectId, { loadError: null, reloading: false });
    } catch (e) {
      if (this.configLoads.get(projectId) !== token) {
        return;
      }
      this.configReplacing.delete(projectId);
      this.patchForm(projectId, {
        loadError:
          quiet && this.configProject() !== projectId
            ? null
            : settingsErrorCopy(e),
        reloading: false,
      });
      if (this.state.onboardingForm?.projectId === projectId) {
        this.patchDraftForm({ reloading: false });
      }
    }
    this.configLoads.delete(projectId);
    this.checkSetupCard();
  }

  private onConfigStatus(p: ProjectConfigStatusParams): void {
    const known = this.state.projectConfigs[p.projectId];
    this.setConfigEntry(p.projectId, {
      status: p,
      config: p.state === "unreadable" ? null : (known?.config ?? null),
    });
    if (p.state === "ok") {
      this.set({ configAcks: without(this.state.configAcks, p.projectId) });
    }
    if (
      this.configProject() === p.projectId ||
      this.state.onboardingForm?.projectId === p.projectId ||
      this.configLoads.has(p.projectId)
    ) {
      void this.loadConfig(p.projectId, true);
    } else if (!p.exists) {
      this.cardConfigFor = null;
      this.checkSetupCard();
    }
  }

  private dropDraft(projectId: string): void {
    this.set({ configDrafts: without(this.state.configDrafts, projectId) });
    this.patchForm(projectId, { moved: false, checked: false, error: null });
  }

  // O9 S7: an edit starts a draft from the values shown, and one that undoes every change ends it.
  editConfig(
    projectId: string,
    edit: (c: ProjectConfig) => ProjectConfig,
  ): void {
    const entry = this.state.projectConfigs[projectId];
    let draft = this.state.configDrafts[projectId];
    if (draft === undefined) {
      if (entry?.config == null) {
        return;
      }
      draft = {
        baseHash: entry.status.hash,
        base: entry.config,
        config: entry.config,
      };
    }
    const config = edit(draft.config);
    if (sameConfig(config, draft.base)) {
      this.dropDraft(projectId);
      this.patchForm(projectId, { saved: false });
      return;
    }
    this.set({
      configDrafts: {
        ...this.state.configDrafts,
        [projectId]: { ...draft, config },
      },
    });
    this.patchForm(projectId, { saved: false, error: null });
  }

  // O9 S5, N6: Auto needs availability and the current notice.
  pickDefaultMode(projectId: string, mode: ChatMode): void {
    if (mode === "auto") {
      if (this.state.autoAvailability === "off") {
        return;
      }
      if (this.state.noticeAcks[projectId] !== AUTO_NOTICE_VERSION) {
        this.openProjectNotice(projectId, true);
        return;
      }
    }
    this.setDefaultMode(projectId, mode);
  }

  private setDefaultMode(projectId: string, defaultMode: ChatMode): void {
    if (this.formProject() === projectId) {
      this.editDraftForm((edits) => ({
        ...edits,
        knobs: { ...edits.knobs, defaultMode },
      }));
    } else {
      this.editConfig(projectId, (c) => ({ ...c, defaultMode }));
    }
  }

  discardConfig(projectId: string): void {
    this.dropDraft(projectId);
  }

  // O9 S9: the draft goes only once the new values are here.
  reloadConfig(projectId: string): void {
    if (this.state.connection !== "connected") {
      return;
    }
    this.configReplacing.add(projectId);
    this.patchForm(projectId, { reloading: true });
    void this.loadConfig(projectId);
  }

  // O9 S7 to S9: Save sends every field from a click; false when the page's own checks stopped it.
  async saveConfig(projectId: string): Promise<boolean> {
    const draft = this.state.configDrafts[projectId];
    if (
      this.state.connection !== "connected" ||
      draft === undefined ||
      this.state.projectConfigs[projectId]?.status.state !== "ok" ||
      this.configForm(projectId).saving
    ) {
      return true;
    }
    if (configProblems(draft.config).size > 0) {
      this.patchForm(projectId, { checked: true });
      return false;
    }
    const { baseHash, config } = draft;
    this.patchForm(projectId, { saving: true, saved: false, error: null });
    try {
      const { hash } = await this.req<ProjectConfigSetResult>(
        "projectConfig.set",
        { projectId, baseHash, config },
      );
      this.onSaved(projectId, draft, hash);
    } catch (e) {
      this.onSaveRefused(projectId, config, e);
    }
    return true;
  }

  private onSaved(projectId: string, sent: ConfigDraft, hash: string): void {
    this.noteWritten(projectId, sent.baseHash, hash, sent.config);
    const draft = this.state.configDrafts[projectId];
    if (draft === undefined || sameConfig(draft.config, sent.config)) {
      this.dropDraft(projectId);
    } else {
      this.set({
        configDrafts: {
          ...this.state.configDrafts,
          [projectId]: {
            baseHash: hash,
            base: sent.config,
            config: draft.config,
          },
        },
      });
    }
    this.patchForm(projectId, { saving: false, saved: true, moved: false });
    void this.loadConfig(projectId);
  }

  private onSaveRefused(
    projectId: string,
    config: ProjectConfig,
    e: unknown,
  ): void {
    const reason = reasonOf(e);
    if (reason === "hashMismatch") {
      this.patchForm(projectId, { saving: false, moved: true });
      return;
    }
    const field =
      reason === "invalidConfig"
        ? (e as { data?: { field?: unknown } }).data?.field
        : null;
    this.patchForm(projectId, {
      saving: false,
      error: { field: shownField(field, config), text: settingsErrorCopy(e) },
    });
    if (reason === "configHeld" || reason === "configUnreadable") {
      void this.loadConfig(projectId);
    }
  }

  // O9 H3, N1: Acknowledge sends the hash shown, from a click.
  async acknowledgeConfig(projectId: string): Promise<void> {
    const status = this.state.projectConfigs[projectId]?.status;
    const ack = this.state.configAcks[projectId];
    if (
      this.state.connection !== "connected" ||
      status?.state !== "changedOutside" ||
      ack?.busy === true ||
      ack?.stale?.hash === status.hash
    ) {
      return;
    }
    const { hash } = status;
    const setAck = (a: ConfigAck) => {
      this.set({ configAcks: { ...this.state.configAcks, [projectId]: a } });
    };
    setAck({ busy: true, stale: null, error: null });
    try {
      await this.req("projectConfig.acknowledge", { projectId, hash });
      const now = this.state.projectConfigs[projectId];
      if (now?.status.state === "changedOutside" && now.status.hash === hash) {
        this.setConfigEntry(projectId, {
          ...now,
          status: { ...now.status, state: "ok", changes: null },
        });
      }
      this.set({ configAcks: without(this.state.configAcks, projectId) });
      this.patchForm(projectId, { error: null });
    } catch (e) {
      const reason = reasonOf(e);
      if (reason === "hashMismatch") {
        setAck({ busy: false, stale: { hash }, error: null });
      } else if (reason === "configUnreadable") {
        setAck({ busy: false, stale: null, error: null });
        void this.loadConfig(projectId);
      } else {
        setAck({ busy: false, stale: null, error: settingsErrorCopy(e) });
      }
    }
  }

  rulesForm(projectId: string): RulesForm {
    return this.state.rulesForms[projectId] ?? { busy: false, error: null };
  }

  private setRulesForm(projectId: string, f: RulesForm): void {
    this.set({ rulesForms: { ...this.state.rulesForms, [projectId]: f } });
  }

  // The rules list says how a rule's server is and whether it has the tool (V2.6 MCP5 B10).
  private reloadShownRules(): void {
    const project = this.settingsProject();
    if (project !== null) {
      void this.loadRules(project);
    }
  }

  // O9 R1: the project's rules, only the newest answer counting.
  private async loadRules(projectId: string): Promise<void> {
    if (this.state.connection !== "connected") {
      return;
    }
    this.loadToken += 1;
    const token = this.loadToken;
    this.rulesLoads.set(projectId, token);
    try {
      const r = await this.req<RulesListResult>("rules.list", { projectId });
      if (this.rulesLoads.get(projectId) === token) {
        this.set({
          rulesLists: { ...this.state.rulesLists, [projectId]: r },
        });
        const form = this.rulesForm(projectId);
        if (form.error?.at === "load") {
          this.setRulesForm(projectId, { ...form, error: null });
        }
      }
    } catch (e) {
      if (this.rulesLoads.get(projectId) === token) {
        this.setRulesForm(projectId, {
          ...this.rulesForm(projectId),
          error: { at: "load", text: settingsErrorCopy(e) },
        });
      }
    }
  }

  // O9 R6: no edits while the rules wait for an acknowledgement or a fix.
  rulesHeld(projectId: string): boolean {
    const list = this.state.rulesLists[projectId];
    return (
      this.state.rules[projectId] !== undefined ||
      (list !== undefined && list.state !== "ok")
    );
  }

  private canEditRules(projectId: string): boolean {
    return (
      this.state.connection === "connected" &&
      !this.rulesForm(projectId).busy &&
      !this.rulesHeld(projectId)
    );
  }

  private noteRulesHash(projectId: string, hash: string): void {
    const list = this.state.rulesLists[projectId];
    if (list !== undefined) {
      this.set({
        rulesLists: {
          ...this.state.rulesLists,
          [projectId]: { ...list, hash },
        },
      });
    }
  }

  // O9 R4, N1: from the confirmation's click only.
  async removeRule(projectId: string, ruleId: string): Promise<void> {
    if (!this.canEditRules(projectId)) {
      return;
    }
    this.setRulesForm(projectId, { busy: true, error: null });
    let error: RulesForm["error"] = null;
    try {
      const r = await this.req<RulesRemoveResult>("rules.remove", {
        projectId,
        ruleId,
      });
      if (typeof r.hash === "string") {
        this.noteRulesHash(projectId, r.hash);
      }
    } catch (e) {
      error = {
        at: "list",
        text:
          reasonOf(e) === "unknownRule"
            ? RULES_LIST_COPY.gone
            : settingsErrorCopy(e),
      };
    }
    this.setRulesForm(projectId, { busy: false, error });
    void this.loadRules(projectId);
  }

  // O9 R5, N5: a deny or ask rule from the form; true once it is written.
  async addRule(projectId: string, rule: NewRule): Promise<boolean> {
    const list = this.state.rulesLists[projectId];
    if (list === undefined || !this.canEditRules(projectId)) {
      return false;
    }
    this.setRulesForm(projectId, { busy: true, error: null });
    let error: RulesForm["error"] = null;
    try {
      const r = await this.req<RulesAddResult>("rules.add", {
        projectId,
        baseHash: list.hash,
        rule,
      });
      this.noteRulesHash(projectId, r.hash);
    } catch (e) {
      const reason = reasonOf(e);
      error =
        reason === "invalidRule"
          ? { at: "pattern", text: RULES_LIST_COPY.invalid }
          : {
              at: "add",
              text:
                reason === "hashMismatch"
                  ? RULES_LIST_COPY.moved
                  : settingsErrorCopy(e),
            };
    }
    this.setRulesForm(projectId, { busy: false, error });
    void this.loadRules(projectId);
    return error === null;
  }

  async fetchToolResult(
    chatId: string,
    seq: number,
    isOutside = false,
  ): Promise<void> {
    const key = `${chatId}:${String(seq)}`;
    if (key in this.state.toolResults || this.fetching.has(key)) {
      return;
    }
    this.fetching.add(key);
    let text: string;
    try {
      const r = await this.req<ChatToolResultResult>("chat.toolResult", {
        chatId,
        seq,
        ...(isOutside && { withKept: true }),
      });
      if (r.outside != null) {
        const { outside } = r;
        this.set({
          outsideResults: { ...this.state.outsideResults, [key]: outside },
        });
      }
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
    } finally {
      this.fetching.delete(key);
    }
    this.set({ toolResults: { ...this.state.toolResults, [key]: text } });
  }

  private closeKeyCard(): void {
    const open = this.state.openChatId;
    const view = open === null ? undefined : this.state.views[open];
    this.set({
      keyCardClosedAt:
        open === null ? "none" : `${open}:${String(view?.lastSeq ?? 0)}`,
      hasKey: this.state.hasKey === false ? null : this.state.hasKey,
    });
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

export function scriptKey(chatId: string, askId: string, path: string): string {
  return JSON.stringify([chatId, askId, path]);
}

export function useAppState<T>(store: AppStore, select: (s: AppState) => T): T {
  const read = () => select(store.getSnapshot());
  return useSyncExternalStore(store.subscribe, read, read);
}
