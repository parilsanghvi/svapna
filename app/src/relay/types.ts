// The window's only way to the daemon: the relay's commands (P1.6 A2). A fake relay for tests implements this interface.
import type { ChatAddPictureResult } from "../generated/ChatAddPictureResult";
import type { ConfigWarningParams } from "../generated/ConfigWarningParams";
import type { HelloResult } from "../generated/HelloResult";
import type { UsageTotalsParams } from "../generated/UsageTotalsParams";

export const ALLOWED_METHODS = [
  "project.resolve",
  "project.answer",
  "chat.create",
  "chat.send",
  "chat.list",
  "chat.cancel",
  "chat.subscribe",
  "chat.unsubscribe",
  "chat.resume",
  "chat.queue",
  "chat.unqueue",
  "chat.toolResult",
  "chat.find",
  "chat.search",
  "chat.stopSearch",
  "chat.files",
  "chat.delete",
  "chat.setMode",
  "chat.setModel",
  "chat.setThinkingLevel",
  "models.set",
  "chat.rename",
  "permission.answer",
  "rules.list",
  "rules.add",
  "rules.remove",
  "rules.acknowledge",
  "toolServers.list",
  "toolServers.tools",
  "toolServers.refresh",
  "toolServers.add",
  "toolServers.edit",
  "toolServers.setOn",
  "toolServers.remove",
  "toolServers.acceptChange",
  "toolServers.putBack",
  "task.markDone",
  "task.close",
  "task.discard",
  "task.bringBack",
  "chat.moveBranch",
  "gate.answer",
  "plan.accept",
  "review.answer",
  "review.diff",
  "task.changes",
  "task.diff",
  "provider.hasKey",
  "provider.removeKey",
  "autoNotice.acknowledge",
  "permission.scriptText",
  "projectConfig.get",
  "projectConfig.set",
  "projectConfig.acknowledge",
  "onboarding.start",
  "memory.getStatus",
  "memory.scopes",
  "memory.graph",
  "memory.node",
  "memory.history",
  "memory.version",
  "memory.deleted",
  "memory.outsideChange",
  "memory.outsideFile",
  "memory.checkOutside",
  "memory.create",
  "memory.edit",
  "memory.pin",
  "memory.relink",
  "memory.group",
  "memory.deletePreview",
  "memory.delete",
  "memory.restorePreview",
  "memory.restore",
  "memory.acknowledge",
  "memory.revert",
  "memory.startFresh",
  "memory.recheck",
  "memory.checkCodeRefs",
  "memory.cancelCheck",
  "memory.head",
  "memory.counts",
  "memory.chatNotices",
  "pending.add",
  "pending.list",
  "pending.drop",
  "project.preferences",
  "project.setPreferences",
  "dream.settings",
  "dream.consent",
  "dream.notes",
  "dream.noteSeen",
  "dream.accept",
  "dream.reject",
  "dream.dropRejection",
  "dream.undoPreview",
  "dream.undo",
  "dream.items",
  "dream.run",
  "dream.setSettings",
  "dream.status",
  "dream.now",
  "dream.stop",
  "dream.runs",
  "dream.memory",
  "dream.marks",
  "dream.report",
  "dream.startFresh",
  "chat.deletePreview",
  "chat.addPicture",
  "chat.dropPicture",
  "chat.deletePicture",
  "chat.picture",
] as const;

export type AllowedMethod = (typeof ALLOWED_METHODS)[number];

export type ConnectionState =
  "connecting" | "connected" | "reconnecting" | "died" | "error" | "quit";

export interface ConnectedDetail {
  daemon: HelloResult;
  notice: "olderDaemonBusy" | "daemonClosesWithApp" | null;
}

export interface ErrorDetail {
  error: string;
  message: string;
  daemon: HelloResult | null;
}

export interface ConnectionItem {
  kind: "connection";
  state: ConnectionState;
  detail: ConnectedDetail | ErrorDetail | null;
}

export interface NotificationItem {
  kind: "notification";
  method: string;
  params: unknown;
}

// A4 W4: a click on the waiting notification for this pending ask.
export interface WaitingClickedItem {
  kind: "waitingClicked";
  pendingAskId: string;
}

// B1 DR5: something is dragged over the window, or no longer.
export interface FolderDragItem {
  kind: "folderDrag";
  over: boolean;
}

// B1 DR5: the one folder dropped; no path when it was anything else, or when it didn't answer in time.
export interface FolderDroppedItem {
  kind: "folderDropped";
  path: string | null;
  slow: boolean;
}

// b8 IN3: dropped or picked files by a token, without a path; each of them can be added once.
export interface PictureSet {
  token: number;
  count: number;
}

export interface PicturesDroppedItem {
  kind: "picturesDropped";
  set: PictureSet;
}

// b4 NT4: the window was asked to close while notes weren't sent.
export interface CloseHeldItem {
  kind: "closeHeld";
}

// b4 NT4: the next close asks first, or closes as ever, or the window closes now.
export type HoldClose = "hold" | "free" | "close";

export type BatchItem =
  | ConnectionItem
  | NotificationItem
  | WaitingClickedItem
  | FolderDragItem
  | FolderDroppedItem
  | PicturesDroppedItem
  | CloseHeldItem;

export interface EventBatch {
  batchId: number;
  items: BatchItem[];
}

export interface DaemonStatus {
  connection: { state: ConnectionState; detail: ConnectionItem["detail"] };
  daemon: HelloResult | null;
  dataFolder: { path: string; isDefault: boolean };
  configWarning: ConfigWarningParams | null;
  usage: UsageTotalsParams | null;
  notices: string[];
}

// A daemon error as is, or the relay's own (refusal: -32601 "method not allowed"; data.relay tags the others).
export interface RelayError {
  code: number;
  message: string;
  data?: unknown;
}

export interface Relay {
  daemonRequest(method: AllowedMethod, params: object): Promise<unknown>;
  setKey(provider: string, key: string): Promise<void>;
  daemonStatus(): Promise<DaemonStatus>;
  attachEvents(onBatch: (batch: EventBatch) => void): Promise<void>;
  ackEvents(batchId: number): Promise<void>;
  daemonRestart(): Promise<DaemonStatus>;
  quitOldDaemon(): Promise<DaemonStatus>;
  openDiagnosticsLog(): Promise<void>;
  pickFolder(): Promise<string | null>;
  openUrl(url: string): Promise<void>;
  // A4 W1, W2: Rust shows one notification per id, never while the window is focused.
  notifyWaiting(pendingAskId: string): Promise<void>;
  holdClose(hold: HoldClose): Promise<void>;
  pickPictures(): Promise<PictureSet | null>;
  addDroppedPicture(
    token: number,
    index: number,
    chatId: string,
  ): Promise<ChatAddPictureResult>;
}

export function isRelayError(e: unknown): e is RelayError {
  return (
    typeof e === "object" &&
    e !== null &&
    typeof (e as { code?: unknown }).code === "number" &&
    typeof (e as { message?: unknown }).message === "string"
  );
}

// The `data.reason` of a -32602 answer, if any.
export function reasonOf(e: unknown): string | null {
  if (!isRelayError(e) || typeof e.data !== "object" || e.data === null) {
    return null;
  }
  const reason = (e.data as { reason?: unknown }).reason;
  return typeof reason === "string" ? reason : null;
}
