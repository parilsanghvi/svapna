// T-P1.1-53: the generated protocol types, checked by `tsc --noEmit` (P2,
// K26). Sequence numbers and counts are plain numbers, secrets are strings,
// and the chat event union narrows on `type`. This file only type-checks; it
// is not imported by the app and has no runtime test. P1.4 (M5) filled the
// event kinds with fields; the stored-only fields (G1, H13) are not in the
// type (test fix, P1.4 test agent).
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatEventParams } from "../generated/ChatEventParams";
import type { HelloParams } from "../generated/HelloParams";
import type { HelloResult } from "../generated/HelloResult";
import type { ProviderSetKeyParams } from "../generated/ProviderSetKeyParams";
import type { StopAllTasksResult } from "../generated/StopAllTasksResult";

export const event: ChatEventParams = {
  chatId: "c1",
  seq: 1,
  event: { type: "textDelta", messageId: "m1", partIndex: 0, text: "hi" },
};

export const partEnd: ChatEvent = {
  type: "partEnd",
  messageId: "m1",
  partIndex: 0,
  // @ts-expect-error partEnd.text is stored only, never sent (H13).
  text: "hi",
};

export const toolResult: ChatEvent = {
  type: "toolResult",
  callId: "call_1",
  name: "list",
  outcome: "notRun",
  display: "list: not run",
  // @ts-expect-error toolResult.modelCopy is stored only (G1).
  modelCopy: {},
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
  event: { type: "error", kind: "transient", message: "x" },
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
    case "userMessage":
    case "messageStarted":
    case "partEnd":
    case "toolCall":
    case "toolResult":
    case "messageEnded":
    case "retrying":
    case "layer1Reask":
    case "taskState":
    case "error":
      return false;
  }
}
