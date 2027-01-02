// T-P1.1-53: the generated protocol types, checked only by `tsc --noEmit` (P2, K26; P1.4 M5 fields, stored-only G1, H13 excluded).
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatEventParams } from "../generated/ChatEventParams";
import type { HelloParams } from "../generated/HelloParams";
import type { HelloResult } from "../generated/HelloResult";
import type { ProviderSetKeyParams } from "../generated/ProviderSetKeyParams";
import type { ChatSubscribeParams } from "../generated/ChatSubscribeParams";
import type { ChatResumeResult } from "../generated/ChatResumeResult";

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

// P1.5 T4 removed StopAllTasksResult; the P1.5 types take its place.
export const subscribe: ChatSubscribeParams = { chatId: "c1", afterSeq: 0 };

export const badAfterSeq: ChatSubscribeParams = {
  chatId: "c1",
  // @ts-expect-error afterSeq is a number, never a bigint (P2).
  afterSeq: 1n,
};

export const resumed: ChatResumeResult = { taskId: "t1" };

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

// P1.5 W1, W4 and W21 added cancelRequested, resumed and harnessNote; P2.4 PR1 the six permission events; P2.5 PR1 taskFinished and taskDiscarded; P2.8 taskBroughtBack and taskBringBackHeld; A3 autoVerdict; O3 the five gate events; O6 P2 the two review events; O7 P4 onboardingProposal; catch-up's four events; V2.5 D9 M1 remembered; V2.6 MCP5 D4a toolProgress; Claude C3 and C4 modelChanged, autoCheckOff and agentNote; b7 planProposed and planAccepted; b8 pictureDeleted and pictureFileGone.
export function isTextDelta(e: ChatEvent): boolean {
  switch (e.type) {
    case "textDelta":
      return true;
    case "userMessage":
    case "messageStarted":
    case "partEnd":
    case "toolCall":
    case "toolResult":
    case "toolProgress":
    case "messageEnded":
    case "retrying":
    case "layer1Reask":
    case "taskState":
    case "error":
    case "cancelRequested":
    case "resumed":
    case "harnessNote":
    case "permissionAsked":
    case "permissionAnswered":
    case "permissionCancelled":
    case "permissionRuleUndone":
    case "initGitOffered":
    case "modeChanged":
    case "taskFinished":
    case "taskDiscarded":
    case "taskBroughtBack":
    case "taskBringBackHeld":
    case "autoVerdict":
    case "gateStarted":
    case "gateProgress":
    case "gateFinished":
    case "gateCard":
    case "gateCardAnswered":
    case "reviewCard":
    case "reviewCardAnswered":
    case "pictureDeleted":
    case "pictureFileGone":
    case "onboardingProposal":
    case "caughtUp":
    case "catchUpSkipped":
    case "folderBranch":
    case "chatMoved":
    case "remembered":
    case "modelChanged":
    case "thinkingLevelChanged":
    case "autoCheckOff":
    case "agentNote":
    case "planProposed":
    case "planAccepted":
      return false;
  }
}
