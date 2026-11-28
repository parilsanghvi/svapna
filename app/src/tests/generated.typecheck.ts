// T-P1.1-53: the generated protocol types, checked by `tsc --noEmit` (P2,
// K26). Sequence numbers and counts are plain numbers, secrets are strings,
// and the chat event union narrows on `type`. This file only type-checks; it
// is not imported by the app and has no runtime test.
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatEventParams } from "../generated/ChatEventParams";
import type { HelloParams } from "../generated/HelloParams";
import type { HelloResult } from "../generated/HelloResult";
import type { ProviderSetKeyParams } from "../generated/ProviderSetKeyParams";
import type { StopAllTasksResult } from "../generated/StopAllTasksResult";

export const event: ChatEventParams = {
  chatId: "c1",
  seq: 1,
  event: { type: "textDelta" },
};

export const hello: HelloResult = {
  protocolVersion: 1,
  daemonVersion: { semver: "0.0.0", buildId: "unknown" },
  runningTasks: 0,
};

export const helloParams: HelloParams = {
  protocolVersion: 1,
  clientVersion: { semver: "0.0.0", buildId: "unknown" },
  token: "00ff",
};

export const setKey: ProviderSetKeyParams = { provider: "gemini", key: "k" };

export const stopped: StopAllTasksResult = { stopped: 0 };

export const badSeq: ChatEventParams = {
  chatId: "c1",
  // @ts-expect-error seq is a number, never a bigint (P2).
  seq: 1n,
  event: { type: "error" },
};

export const badCount: HelloResult = {
  protocolVersion: 1,
  daemonVersion: { semver: "0.0.0", buildId: "unknown" },
  // @ts-expect-error runningTasks is a number, never a bigint (P2).
  runningTasks: 1n,
};

export function isTextDelta(e: ChatEvent): boolean {
  switch (e.type) {
    case "textDelta":
      return true;
    case "messageStarted":
    case "toolCall":
    case "toolResult":
    case "error":
      return false;
  }
}
