// The app against a stand-in with models, keys and Claude's chats (Claude C5), one scene a picture: `?s=`. Never built or shipped.
import { createRoot } from "react-dom/client";
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatInfo } from "../src/generated/ChatInfo";
import type { ChatMode } from "../src/generated/ChatMode";
import type { DreamSettingsResult } from "../src/generated/DreamSettingsResult";
import type { JobModel } from "../src/generated/JobModel";
import type { JobModels } from "../src/generated/JobModels";
import type { ModelJob } from "../src/generated/ModelJob";
import type { ModelThinking } from "../src/generated/ModelThinking";
import type { ProviderId } from "../src/generated/ProviderId";
import type { ProviderUsage } from "../src/generated/ProviderUsage";
import type { MenuPage } from "../src/model/modelPicks";
import { HELIUM, START_MODEL, providerOf } from "../src/model/models";
import { AppStore } from "../src/model/store";
import type {
  AllowedMethod,
  BatchItem,
  DaemonStatus,
  EventBatch,
  Relay,
} from "../src/relay/types";
import { App } from "../src/ui/App";
import "../src/styles.css";

const query = new URLSearchParams(location.search);
const isWorst = query.has("worst");
if (query.has("big")) {
  document.documentElement.style.setProperty("--text-root", "28px");
}

const OPUS = "claude-opus-5-6";
const SONNET = START_MODEL.claude;
const LONG_MODEL =
  `gemini-4-${"hydrogen-preview-with-a-long-name-".repeat(6)}`.slice(0, 200);
const NOTE =
  "The redirect target is read from the session, but logout() clears the session two lines earlier. That explains why a deep link always ends at /home. Before I change the order I want to see who else calls logout(), because the admin pages may rely on the session being empty at that point. If they do, the safer fix is to keep the target in a local variable and leave the order as it is, which also keeps the change to one file and makes the test for it short.";
import { USAGE, limitStop, reached, totalsOf } from "./usage";
const REMARK = "Let me see who else calls logout().";
const REMARK_2 = "Nobody relies on it. I'll read the target first.";
const ANSWER =
  "The redirect target was read after the session was cleared, so it was always empty. I now read it first and added a test for a deep link.";
const WHY = "It asks for working exploit code against a named service.";
const LONG_WHY =
  "It asks for working exploit code against a named service, and the files read so far name its owner. ".repeat(
    12,
  );
const HELLO = {
  protocolVersion: 4,
  daemonVersion: { semver: "0.1.0", buildId: "e0b0976c1f2a" },
  runningTasks: 0,
};

let made = 0;
const next = () => String((made += 1));

const ask = (): ChatEvent[] => [
  {
    type: "userMessage",
    messageId: `u${next()}`,
    spans: [
      {
        text: "The login page sends people to /home even when they came from a deep link. Fix it and add a test.",
        origin: "typed",
      },
    ],
  },
  { type: "taskState", taskId: "t1", state: "running" },
];

type Call = [name: string, args: Record<string, string>, display: string];
const READ: Call = [
  "read_file",
  { path: "src/auth/login.ts" },
  "Read src/auth/login.ts",
];
const SEARCH: Call = [
  "search",
  { pattern: "logout(" },
  "Searched for “logout(” · 4 matches",
];
const EDIT: Call = [
  "edit_file",
  { path: "src/auth/login.ts" },
  "Edited src/auth/login.ts",
];
const RUN: Call = [
  "run_shell",
  { command: "npm test" },
  "Ran npm test · passed",
];

// One message as the daemon stores it: its text, its call, then its notes.
function message(
  part: { text?: string; note?: string; call?: Call },
  isEnded = true,
): ChatEvent[] {
  const messageId = `m${next()}`;
  const callId = `k${messageId}`;
  const { text, note, call } = part;
  return [
    { type: "messageStarted", messageId, role: "model" },
    ...(text === undefined
      ? []
      : [
          { type: "textDelta" as const, messageId, partIndex: 1, text },
          { type: "partEnd" as const, messageId, partIndex: 1 },
        ]),
    ...(call === undefined
      ? []
      : [
          {
            type: "toolCall" as const,
            messageId,
            partIndex: 2,
            callId,
            name: call[0],
            args: call[1],
          },
        ]),
    ...(note === undefined
      ? []
      : [{ type: "agentNote" as const, messageId, partIndex: 0, text: note }]),
    ...(isEnded
      ? [{ type: "messageEnded" as const, messageId, finishReason: "STOP" }]
      : []),
    ...(call === undefined || !isEnded
      ? []
      : [
          {
            type: "toolResult" as const,
            callId,
            name: call[0],
            outcome: "ok" as const,
            display: call[2],
          },
        ]),
  ];
}

const done = (): ChatEvent[] => [
  ...message({ text: ANSWER }),
  { type: "taskState", taskId: "t1", state: "finished" },
];
const work = () => [
  ...ask(),
  ...message({ call: READ }),
  ...message({ call: SEARCH }),
];
const noted = () => [
  ...ask(),
  ...message({ call: READ }),
  ...message({ note: NOTE, text: REMARK, call: SEARCH }),
  ...message({ text: REMARK_2, call: EDIT }),
  ...message({ call: RUN }),
  ...done(),
];
const talk = () => [...work(), ...message({ call: EDIT }), ...done()];
const moved = (model: string, before: string): ChatEvent => ({
  type: "modelChanged",
  model,
  before,
});
type Stop = Extract<ChatEvent, { type: "error" }>;
const stopped = (stop: Omit<Stop, "type">): ChatEvent[] => [
  { type: "error", ...stop },
  { type: "taskState", taskId: "t1", state: "stopped", reason: stop.kind },
];
const declined = (
  explanation: string | null,
  needsGemini: boolean,
  model = OPUS,
) =>
  stopped({
    kind: "declined",
    message: "Claude declined this request.",
    declined: { explanation, model, needsGemini },
  });
const noKey = (
  provider: ProviderId | null,
  cause: "keyMissing" | "keyRejected" = "keyMissing",
) =>
  stopped({
    kind: "authFailed",
    message: "The key is missing.",
    auth: { cause, provider },
  });
const waits = (provider: ProviderId): ChatEvent => ({
  type: "retrying",
  attempt: 1,
  waitSeconds: 12,
  reason: "rateLimited",
  provider,
});

interface Scene {
  model?: string | null;
  start?: string;
  keys?: ProviderId[];
  events?: () => ChatEvent[];
  state?: ChatInfo["state"];
  mode?: ChatMode;
  // Claude may do every job (steps 6 and 8).
  isReleased?: boolean;
  picked?: Partial<Record<ModelJob, string | null>>;
  dreams?: Partial<DreamSettingsResult>;
  usage?: ProviderUsage[];
  answers?: Partial<Record<string, () => Promise<unknown>>>;
  keyError?: string;
  // The thinking level picked (B5 TL1).
  level?: string;
  pasted?: string;
  hasOpenTask?: boolean;
  then?: (store: AppStore, relay: ModelsRelay) => unknown;
}

const BOTH: ProviderId[] = ["gemini", "claude"];
const CLAUDE_LEVELS = ["low", "medium", "high", "xhigh", "max"];
const THINKING: ModelThinking[] = [
  {
    model: HELIUM,
    levels: ["minimal", "low", "medium", "high", "xhigh"],
    defaultLevel: "high",
  },
  { model: OPUS, levels: CLAUDE_LEVELS, defaultLevel: "medium" },
  { model: SONNET, levels: CLAUDE_LEVELS, defaultLevel: "medium" },
];
const never = () => new Promise(() => undefined);
const refuse = (reason: string | null) => () =>
  Promise.reject(
    Object.assign(new Error("no"), {
      code: -32602,
      message: "no",
      ...(reason !== null && { data: { reason } }),
    }),
  );
const menu =
  (page: MenuPage | null = null) =>
  (store: AppStore) => {
    store.picks.openMenu("c1", page);
  };
const pick = (model: string) => (store: AppStore) =>
  store.picks.setModel("c1", model);
const askKey = (model: string, job?: ModelJob) => (store: AppStore) =>
  job === undefined
    ? store.picks.setModel("c1", model)
    : store.picks.setJob(job, model);
const saveKey =
  (first: (store: AppStore) => unknown) => async (store: AppStore) => {
    await first(store);
    const field = document.querySelector<HTMLInputElement>(".key-input");
    if (field !== null) {
      field.value = scene?.pasted ?? "a-made-up-key-for-the-picture";
      field.form?.requestSubmit();
    }
  };
const keys = (asks: ProviderId | null) => async (store: AppStore) => {
  store.picks.openKeys();
  if (asks !== null) {
    await new Promise((go) => setTimeout(go, 60));
    store.picks.askRemove(asks);
  }
};
const unfold = async () => {
  await new Promise((go) => setTimeout(go, 60));
  document.querySelector<HTMLElement>(".tool-group button")?.click();
};

const PASTED = ["sk", "ant", "made", "up", "for", "the", "picture"].join("-");

const USED: ProviderUsage[] = [
  {
    provider: "gemini",
    calls: 184,
    inputTokens: 2_300_000,
    cachedInputTokens: 1_100_000,
    outputTokens: 48_200,
    room: "open",
  },
  {
    provider: "claude",
    calls: 31,
    inputTokens: 640_000,
    cachedInputTokens: 510_000,
    cacheWriteTokens: 92_000,
    outputTokens: 12_400,
    room: "open",
  },
];
const ON = {
  enabled: true,
  agreed: ["gemini"],
} satisfies Partial<DreamSettingsResult>;
const TO_SONNET = { dream: SONNET, dreamSkeptic: SONNET };

const typeLimits = async (store: AppStore) => {
  store.openUsage();
  await new Promise((go) => setTimeout(go, 100));
  store.usagePages.pick("allTime");
  store.usagePages.type("gemini", "calls", "1,5");
  store.usagePages.type("gemini", "tokens", "10,000,000,001");
  store.usagePages.type("claude", "calls", "1000");
};
const usageScene = (
  at: keyof typeof USAGE,
  then: Scene["then"] = (store) => {
    store.openUsage();
  },
): Scene => ({
  usage: totalsOf(USAGE[at]),
  answers: { "usage.get": () => Promise.resolve(USAGE[at]) },
  then,
});
const atLimit: Scene = {
  state: "stopped",
  hasOpenTask: true,
  events: () => [
    ...work(),
    limitStop,
    {
      type: "taskState",
      taskId: "t1",
      state: "stopped",
      reason: "dailyLimit",
    },
  ],
};

const SCENES: Record<string, Scene> = {
  "a-closed": {},
  "a-menu": { then: menu() },
  "a-running": {
    events: work,
    state: "running",
    keys: ["gemini"],
    then: menu(),
  },
  "a-claude": { model: OPUS, then: menu() },
  "a-released": { model: OPUS, isReleased: true, then: menu() },
  "a-none": { model: null, keys: [], events: () => [], then: menu() },
  "a-other": { model: LONG_MODEL, start: LONG_MODEL, then: menu() },
  "a-checks": { then: menu("autoChecks") },
  "a-checks-released": {
    isReleased: true,
    keys: ["gemini"],
    then: menu("autoChecks"),
  },
  "a-only-claude": {
    model: SONNET,
    keys: ["claude"],
    isReleased: true,
    then: menu(),
  },
  "a-only-claude-dreams": {
    model: SONNET,
    keys: ["claude"],
    isReleased: true,
    then: menu("dreams"),
  },
  "a-checks-by-hand": {
    isReleased: true,
    picked: { autoChecks: "gemini-4-hydrogen" },
    then: menu("autoChecks"),
  },
  "a-crowded": {
    model: LONG_MODEL,
    start: LONG_MODEL,
    keys: ["gemini"],
    events: work,
    state: "running",
    then: menu(),
  },
  "a-thinking": { then: menu("thinking") },
  "a-thinking-low": { level: "low", then: menu("thinking") },
  "a-thinking-run": {
    model: OPUS,
    level: "xhigh",
    events: work,
    state: "running",
    then: menu("thinking"),
  },
  "a-low": { level: "low" },
  "a-extra-high": { model: OPUS, level: "xhigh" },
  "a-thinking-pending": {
    answers: { "chat.setThinkingLevel": never },
    then: (store) => store.picks.setLevel("c1", "low"),
  },
  "a-thinking-failed": {
    answers: { "chat.setThinkingLevel": refuse(null) },
    then: (store) => store.picks.setLevel("c1", "low"),
  },
  "a-dreams": { isReleased: true, dreams: ON, then: menu("dreams") },
  "a-dreams-off": { dreams: { enabled: false }, then: menu() },
  "a-pending": { answers: { "chat.setModel": never }, then: pick(OPUS) },
  "a-failed": { answers: { "chat.setModel": refuse(null) }, then: pick(OPUS) },
  "a-failed-new": {
    answers: {
      "chat.setModel": () => Promise.resolve({ newChatsKeepTheirs: true }),
    },
    then: pick(OPUS),
  },
  "a-failed-job": {
    isReleased: true,
    answers: { "models.set": refuse(null) },
    then: (store) => store.picks.setJob("endCheck", SONNET),
  },
  "a-offline": {
    answers: { "chat.setModel": never },
    then: (store, relay) => {
      void store.picks.setModel("c1", OPUS);
      relay.drop();
    },
  },
  "b-claude": { keys: ["gemini"], then: askKey(OPUS) },
  "b-first": { model: null, keys: [], events: () => [] },
  "b-for-checks": {
    model: SONNET,
    keys: ["claude"],
    then: askKey(HELIUM, "autoChecks"),
  },
  "b-for-dreams": {
    model: SONNET,
    keys: ["claude"],
    then: askKey(HELIUM, "dreams"),
    picked: { dreams: SONNET },
  },
  "b-replace": {
    then: (store) => {
      store.picks.addKey("claude", true);
    },
  },
  "b-looks-claude": {
    model: null,
    keys: [],
    events: () => [],
    pasted: PASTED,
    then: saveKey(() => undefined),
  },
  "b-replaces": {
    model: SONNET,
    keys: ["claude"],
    pasted: PASTED,
    then: saveKey(askKey(HELIUM)),
  },
  "b-gemini": { model: SONNET, keys: ["claude"], then: askKey(HELIUM) },
  "b-for-end": {
    model: SONNET,
    keys: ["claude"],
    then: askKey(HELIUM, "endCheck"),
  },
  "b-for-dreams-yes": {
    model: SONNET,
    keys: ["claude"],
    dreams: ON,
    then: askKey(HELIUM, "dreams"),
    picked: { dreams: SONNET },
  },
  "b-not-claude": {
    keys: ["gemini"],
    keyError: "notAClaudeKey",
    then: saveKey(askKey(OPUS)),
  },
  "b-not-api": {
    keys: ["gemini"],
    keyError: "notAnApiKey",
    then: saveKey(askKey(OPUS)),
  },
  "b-not-stored": {
    keys: ["gemini"],
    keyError: "internal",
    then: saveKey(askKey(OPUS)),
  },
  "b-offline": {
    keys: ["gemini"],
    then: async (store, relay) => {
      await store.picks.setModel("c1", OPUS);
      relay.drop();
    },
  },
  "b-saved": {
    model: SONNET,
    keys: ["gemini"],
    events: () => [...ask(), ...noKey("claude")],
    state: "stopped",
    then: saveKey(() => undefined),
  },
  "c-keys": { keys: ["gemini"], then: keys(null) },
  "c-keys-both": { then: keys(null) },
  "c-keys-empty": { keys: [], model: null, events: () => [], then: keys(null) },
  "c-remove-claude": { then: keys("claude") },
  "c-remove-claude-jobs": {
    isReleased: true,
    picked: { endCheck: SONNET, dreams: SONNET },
    dreams: { ...ON, agreed: ["claude"], models: TO_SONNET },
    then: keys("claude"),
  },
  "c-remove-gemini": { dreams: ON, then: keys("gemini") },
  "d-switched": {
    model: OPUS,
    events: () => [...talk(), moved(OPUS, HELIUM)],
  },
  "d-moved": {
    events: () => [
      ...work(),
      waits("claude"),
      moved(HELIUM, OPUS),
      ...message({ call: READ }, false),
    ],
    state: "running",
  },
  "d-waiting": {
    model: OPUS,
    events: () => [...work(), waits("claude")],
    state: "running",
  },
  "d-notes-one-look": { model: OPUS, events: noted },
  "d-notes-one-look-open": { model: OPUS, events: noted, then: unfold },
  "d-notes-one-look-run": {
    model: OPUS,
    state: "running",
    events: () => [
      ...work(),
      ...message({ text: REMARK_2, call: EDIT }, false),
    ],
  },
  "d-notes-one-look-long": {
    model: OPUS,
    state: "running",
    events: () => [
      ...ask(),
      ...message({ call: READ }),
      ...message({ note: NOTE, call: SEARCH }, false),
    ],
  },
  "d-streaming": {
    model: OPUS,
    state: "running",
    events: () => [
      ...ask(),
      ...message({ call: READ }),
      ...message({ text: REMARK.slice(0, 24) }, false),
    ],
  },
  "d-many-notes": {
    model: OPUS,
    events: () => [
      ...ask(),
      ...Array.from({ length: 30 }, () =>
        message({ note: NOTE, call: SEARCH }),
      ).flat(),
      ...done(),
    ],
  },
  "e-declined": {
    model: OPUS,
    state: "stopped",
    events: () => [...work(), ...declined(isWorst ? LONG_WHY : WHY, true)],
  },
  "e-declined-result": {
    model: OPUS,
    state: "stopped",
    events: () => [...work(), ...declined(null, false)],
  },
  "e-declined-no-gemini": {
    model: OPUS,
    keys: ["claude"],
    state: "stopped",
    events: () => [...work(), ...declined(null, true)],
  },
  "e-declined-on-gemini": {
    state: "stopped",
    events: () => [...work(), ...declined(WHY, true), moved(HELIUM, OPUS)],
  },
  "e-declined-on-claude": {
    model: SONNET,
    state: "stopped",
    events: () => [...work(), ...declined(WHY, true), moved(SONNET, OPUS)],
  },
  "e-declined-on-claude-only": {
    model: SONNET,
    keys: ["claude"],
    state: "stopped",
    events: () => [...work(), ...declined(WHY, true), moved(SONNET, OPUS)],
  },
  "e-no-key-at-all": {
    model: SONNET,
    keys: [],
    state: "stopped",
    events: () => [...ask(), ...noKey(null)],
    then: (store) => {
      store.picks.closeCard();
    },
  },
  "e-declined-both": {
    model: SONNET,
    state: "stopped",
    events: () => [
      ...work(),
      ...declined(null, false),
      moved(SONNET, OPUS),
      ...declined(null, true, SONNET),
    ],
  },
  "e-declined-half": {
    model: OPUS,
    state: "stopped",
    events: () => [
      ...work(),
      ...message({
        text: "The redirect target is read after the session was cleared. To show it, I would first",
      }),
      ...declined(null, true),
    ],
  },
  "e-no-key": {
    model: SONNET,
    keys: ["gemini"],
    state: "stopped",
    events: () => [...ask(), ...noKey("claude")],
    then: (store) => {
      store.picks.closeCard();
    },
  },
  "e-no-key-added": {
    model: SONNET,
    state: "stopped",
    events: () => [...ask(), ...noKey("claude")],
  },
  "e-bad-key": {
    model: SONNET,
    state: "stopped",
    events: () => [...work(), ...noKey("claude", "keyRejected")],
    then: (store) => {
      store.picks.closeCard();
    },
  },
  "e-check-off": {
    model: OPUS,
    mode: "auto",
    state: "stopped",
    events: () => [
      ...ask(),
      { type: "autoCheckOff", cause: "notReady", model: SONNET },
      ...message({ call: READ }),
      ...done(),
    ],
  },
  "f-dreams-claude": {
    isReleased: true,
    dreams: ON,
    answers: { "models.set": refuse("needsYes") },
    then: (store) => store.picks.setJob("dreams", SONNET),
  },
  "f-pick-first": {
    isReleased: true,
    dreams: { enabled: false },
    then: (store) => store.picks.setJob("dreams", SONNET),
  },
  "f-dreams-gemini": {
    isReleased: true,
    picked: { dreams: SONNET },
    dreams: { ...ON, agreed: ["claude"], models: TO_SONNET },
    answers: { "models.set": refuse("needsYes") },
    then: (store) => store.picks.setJob("dreams", HELIUM),
  },
  "f-first": { events: () => [], dreams: { ask: true } },
  "f-config": {
    events: () => [],
    isReleased: true,
    dreams: { ...ON, ask: true, providers: ["claude"], models: TO_SONNET },
  },
  "g-usage": { model: OPUS, usage: USED },
  "g-usage-gemini": { usage: USED },
  "g-usage-claude-only": { model: OPUS, usage: USED.slice(1) },
  "h-page": usageScene("normal"),
  "h-page-dream": usageScene("normal", (store) => {
    store.openUsage("gemini");
  }),
  "h-page-worst": usageScene("worst", typeLimits),
  "h-page-refused": {
    ...usageScene("normal", async (store) => {
      store.openUsage();
      await new Promise((go) => setTimeout(go, 100));
      store.usagePages.type("claude", "calls", "40");
      await store.usagePages.save();
    }),
    answers: {
      "usage.get": () => Promise.resolve(USAGE.normal),
      "usage.setLimits": refuse(null),
    },
  },
  "h-page-empty": usageScene("empty"),
  "h-page-records": usageScene("noRecords"),
  "h-page-file": usageScene("badFile"),
  "h-stop": { ...atLimit, usage: reached(true) },
  "h-stop-solved": { ...atLimit, usage: reached(false) },
};

const name = query.get("s") ?? "a-closed";
const scene = SCENES[name];
if (scene === undefined) {
  throw new Error(`no such scene: ${name}`);
}
const model = scene.model === undefined ? HELIUM : scene.model;
const events = (scene.events ?? talk)();

function job(id: ModelJob): JobModel {
  const picked = scene?.picked?.[id];
  return {
    picked: picked ?? (id === "dreams" ? HELIUM : null),
    onGemini: HELIUM,
    onClaude: SONNET,
    offered: scene?.isReleased === true ? [HELIUM, SONNET] : [HELIUM],
  };
}
const jobs: JobModels = {
  autoChecks: job("autoChecks"),
  endCheck: job("endCheck"),
  dreams: job("dreams"),
  keys: scene.keys ?? BOTH,
};
const chat: ChatInfo = {
  chatId: "c1",
  projectId: "p1",
  folder: "C:\\work\\northwind-api",
  title: "Fix the login redirect",
  kind: "chat",
  state: scene.state ?? "idle",
  createdAt: "2026-12-31T09:00:00Z",
  lastSeq: events.length,
  mode: scene.mode ?? "ask",
  pendingAsk: false,
  openTask: scene.hasOpenTask ?? false,
  autoNoticeVersion: null,
  autoDegraded: [],
  workspaceState: "ready",
  model,
  provider: model === null ? null : providerOf(model),
  startModel: scene.start ?? null,
  thinkingPick: scene.level ?? null,
};
const settings: DreamSettingsResult = {
  enabled: null,
  ask: false,
  nightlyTokens: 150_000,
  usualTokens: 80_000,
  keepAwake: false,
  models: { dream: HELIUM, dreamSkeptic: HELIUM },
  providers: ["gemini"],
  agreed: [],
  prices: [
    {
      model: HELIUM,
      usualLow: 22,
      usualHigh: 45,
      output: 750,
      asOf: "27 Dec 2026",
    },
    {
      model: SONNET,
      usualLow: 80,
      usualHigh: 80,
      output: 1000,
      asOf: "31 Dec 2026",
    },
  ],
  ...scene.dreams,
};

class ModelsRelay implements Relay {
  private onBatch: ((batch: EventBatch) => void) | null = null;
  private batchId = 1;

  private push(items: BatchItem[]): void {
    this.onBatch?.({ batchId: this.batchId++, items });
  }

  drop(): void {
    this.push([{ kind: "connection", state: "reconnecting", detail: null }]);
  }

  holdClose(): Promise<void> {
    return Promise.resolve();
  }

  daemonRequest(method: AllowedMethod, params: object): Promise<unknown> {
    const answer = scene?.answers?.[method];
    if (answer !== undefined) {
      if (method === "chat.setModel" && name === "a-failed-new") {
        const { model: to } = params as { model: string };
        this.tell(events.length, [moved(to, HELIUM)]);
      }
      return answer();
    }
    switch (method) {
      case "chat.list":
        return Promise.resolve({
          chats: [chat],
          autoAvailability: "on",
          shell: "gitBash",
          models: jobs,
          thinking: THINKING,
        });
      case "provider.hasKey": {
        const { provider } = params as { provider: ProviderId };
        return Promise.resolve({ hasKey: jobs.keys.includes(provider) });
      }
      case "chat.subscribe":
        queueMicrotask(() => {
          this.tell(0, events);
        });
        return Promise.resolve({ lastSeq: events.length });
      case "dream.settings":
        return Promise.resolve(settings);
      case "projectConfig.get":
        return Promise.resolve({
          status: {
            projectId: "p1",
            state: "ok",
            exists: true,
            hash: "0".repeat(64),
            file: "C:\\svapna\\projects\\p1.config.toml",
            unknownKeys: [],
          },
          config: {
            test: [],
            constraint: [],
            criteria: "",
            testFiles: [],
            checkConfig: [],
            criticalPaths: [],
            copyIgnored: [],
            install: "",
            defaultMode: "ask",
            gateRetries: 2,
            escalation: "ask",
            reviewMinimum: "auto",
          },
        });
      case "pending.list":
        return Promise.resolve({ items: [] });
      case "dream.notes":
        return Promise.resolve({ notes: [], needsYou: [], left: 0 });
      default:
        return Promise.resolve({});
    }
  }

  private tell(from: number, list: ChatEvent[]): void {
    this.push(
      list.map((event, i) => ({
        kind: "notification",
        method: "chat.event",
        params: {
          chatId: "c1",
          seq: from + i + 1,
          event,
          storedAt: "2026-12-31T09:00:00Z",
        },
      })),
    );
  }

  attachEvents(onBatch: (batch: EventBatch) => void): Promise<void> {
    this.onBatch = onBatch;
    return Promise.resolve();
  }

  daemonStatus(): Promise<DaemonStatus> {
    return Promise.resolve({
      connection: {
        state: "connected",
        detail: { daemon: HELLO, notice: null },
      },
      daemon: HELLO,
      dataFolder: { path: "E:\\svapna-home", isDefault: true },
      configWarning: null,
      usage: {
        date: "2026-12-31",
        providers: scene?.usage ?? USED.slice(0, 1),
      },
      notices: [],
    } as unknown as DaemonStatus);
  }

  setKey = () =>
    scene?.keyError === undefined
      ? Promise.resolve()
      : refuse(scene.keyError)().then(() => undefined);
  ackEvents = () => Promise.resolve();
  daemonRestart = () => this.daemonStatus();
  quitOldDaemon = () => this.daemonStatus();
  openDiagnosticsLog = () => Promise.resolve();
  pickFolder = () => Promise.resolve(null);
  openUrl = () => Promise.resolve();
  notifyWaiting = () => Promise.resolve();
}

const root = document.getElementById("root");
if (root === null) {
  throw new Error("preview/models.html has no #root element");
}
const relay = new ModelsRelay();
const store = new AppStore(relay, { dreams: true });
createRoot(root).render(<App store={store} />);
window.setTimeout(() => {
  store.openChat("c1");
  window.setTimeout(() => {
    void Promise.resolve(scene.then?.(store, relay)).finally(() => {
      window.setTimeout(() => {
        document.documentElement.dataset.ready = "yes";
      }, 150);
    });
    if (scene.answers !== undefined) {
      window.setTimeout(() => {
        document.documentElement.dataset.ready = "yes";
      }, 300);
    }
  }, 150);
}, 100);
