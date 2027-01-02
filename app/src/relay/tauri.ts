// The Tauri implementation of the relay interface: commands through invoke, events through one Channel (P1.6 A2, A3).
import { Channel, invoke } from "@tauri-apps/api/core";
import type { ChatAddPictureResult } from "../generated/ChatAddPictureResult";
import type {
  AllowedMethod,
  DaemonStatus,
  EventBatch,
  HoldClose,
  PictureSet,
  Relay,
} from "./types";

export function tauriRelay(): Relay {
  return {
    daemonRequest: (method: AllowedMethod, params: object) =>
      invoke<unknown>("daemon_request", { method, params }),
    setKey: (provider: string, key: string) =>
      invoke<undefined>("set_key", { provider, key }).then(() => undefined),
    daemonStatus: () => invoke<DaemonStatus>("daemon_status"),
    attachEvents: (onBatch: (batch: EventBatch) => void) => {
      const channel = new Channel<EventBatch>(onBatch);
      return invoke<undefined>("attach_events", { channel }).then(
        () => undefined,
      );
    },
    ackEvents: (batchId: number) =>
      invoke<undefined>("ack_events", { batchId }).then(() => undefined),
    daemonRestart: () => invoke<DaemonStatus>("daemon_restart"),
    quitOldDaemon: () => invoke<DaemonStatus>("quit_old_daemon"),
    openDiagnosticsLog: () =>
      invoke<undefined>("open_diagnostics_log").then(() => undefined),
    pickFolder: () => invoke<string | null>("pick_folder"),
    openUrl: (url: string) =>
      invoke<undefined>("open_url", { url }).then(() => undefined),
    notifyWaiting: (pendingAskId: string) =>
      invoke<undefined>("notify_waiting", { pendingAskId }).then(
        () => undefined,
      ),
    holdClose: (hold: HoldClose) =>
      invoke<undefined>("hold_close", { hold }).then(() => undefined),
    pickPictures: () => invoke<PictureSet | null>("pick_pictures"),
    addDroppedPicture: (token: number, index: number, chatId: string) =>
      invoke<ChatAddPictureResult>("add_dropped_picture", {
        token,
        index,
        chatId,
      }),
  };
}
