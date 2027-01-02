// Which model a chat and each job of svapna uses, and what stopped a chat on one (Claude C5 W1 to W5, C3 D5, C4 S5).
import type { DeclineStop } from "../generated/DeclineStop";
import type { LimitStop } from "../generated/LimitStop";
import type { JobModels } from "../generated/JobModels";
import type { ModelJob } from "../generated/ModelJob";
import type { ProviderId } from "../generated/ProviderId";
import type { StopReason } from "../generated/StopReason";
import type { Row } from "./chat";
import { MODEL_COPY, WAY_COPY } from "./modelCopy";
import { solvedCopy } from "./usageCopy";

export interface OfferedModel {
  id: string;
  provider: ProviderId;
  short: string;
  name: string;
}

export const HELIUM = "gemini-helium";

export const OFFERED: readonly OfferedModel[] = [
  { id: HELIUM, provider: "gemini", short: "Helium", name: "Gemini Helium" },
  {
    id: "claude-opus-5-6",
    provider: "claude",
    short: "Opus 5.6",
    name: "Claude Opus 5.6",
  },
  {
    id: "claude-sonnet-5-6",
    provider: "claude",
    short: "Sonnet 5.6",
    name: "Claude Sonnet 5.6",
  },
];

export const PROVIDERS: readonly ProviderId[] = ["gemini", "claude"];

export const PROVIDER_NAME: Record<ProviderId, string> = {
  gemini: "Gemini",
  claude: "Claude",
};

export const PROVIDER_FULL: Record<ProviderId, string> = {
  gemini: "Google Gemini",
  claude: "Anthropic Claude",
};

// The model svapna starts each provider with, also the one it dreams and checks on.
export const START_MODEL: Record<ProviderId, string> = {
  gemini: HELIUM,
  claude: "claude-sonnet-5-6",
};

export const providerOf = (model: string): ProviderId =>
  model.startsWith("claude-") ? "claude" : "gemini";

const offered = (model: string) => OFFERED.find((m) => m.id === model);

export const modelName = (model: string): string =>
  offered(model)?.name ?? model;

export const shortName = (model: string): string =>
  offered(model)?.short ?? model;

const SHOWN = 28;

// W1: a long name keeps its start and its end.
export function cutMiddle(text: string): string {
  const letters = Array.from(text);
  return letters.length <= SHOWN
    ? text
    : `${letters.slice(0, SHOWN / 2).join("")}…${letters.slice(1 - SHOWN / 2).join("")}`;
}

// W3: the model a job uses for a chat of this provider; null while no key gives the chat one.
export function jobModel(
  jobs: JobModels,
  job: ModelJob,
  chat: ProviderId | null,
): string | null {
  const { picked, onGemini, onClaude } = jobs[job];
  if (picked !== null) {
    return picked;
  }
  return chat === null ? null : chat === "claude" ? onClaude : onGemini;
}

// C3 J5: Gemini does every job; Claude only the ones this svapna lets it do.
export const canDo = (
  jobs: JobModels,
  job: ModelJob,
  provider: ProviderId,
): boolean =>
  provider === "gemini" ||
  jobs[job].offered.some((model) => providerOf(model) === provider);

// Auto's checks on Gemini are two models, of which the wire names the one that decides.
export const checkName = (job: ModelJob, model: string): string =>
  job === "autoChecks" && model === HELIUM
    ? MODEL_COPY.checksGemini
    : modelName(model);

export function jobHint(
  jobs: JobModels,
  job: ModelJob,
  chat: ProviderId | null,
  dreamsOff: boolean,
): string {
  const model = jobModel(jobs, job, chat);
  if (model === null) {
    return MODEL_COPY.needsKey;
  }
  const provider = providerOf(model);
  const isFollowing = jobs[job].picked === null && job !== "dreams";
  if (!canDo(jobs, job, provider)) {
    if (!isFollowing) {
      return MODEL_COPY.notYet;
    }
    return job === "autoChecks" ? MODEL_COPY.sameAsks : MODEL_COPY.sameSkips;
  }
  if (!jobs.keys.includes(provider)) {
    return MODEL_COPY.needsKey;
  }
  if (job === "dreams" && dreamsOff) {
    return MODEL_COPY.dreamsOff;
  }
  const name = checkName(job, model);
  return isFollowing ? MODEL_COPY.sameNow(name) : name;
}

// K2: the jobs that stop with a provider's key.
export function jobsOn(
  jobs: JobModels,
  provider: ProviderId,
  dreamsOff: boolean,
): ModelJob[] {
  const all: ModelJob[] = ["autoChecks", "endCheck", "dreams"];
  return all.filter((job) => {
    const { picked } = jobs[job];
    const isOn =
      picked === null ? job !== "dreams" : providerOf(picked) === provider;
    return (
      isOn && canDo(jobs, job, provider) && !(job === "dreams" && dreamsOff)
    );
  });
}

export type Way =
  | "write"
  | "switch"
  | "switchGemini"
  | "addKey"
  | "replaceKey"
  | "continue"
  | "tryAgain"
  | "changeLimit";

export interface Ways {
  // What stands in place of the stop's own words; null keeps them.
  text: string | null;
  isSolved: boolean;
  actions: Way[];
}

type StopRow = Extract<Row, { kind: "stop" }>;

// Where a chat stands after a stop: the model it stopped on and the one it has now.
export interface Standing {
  then: string | null;
  now: string | null;
  keys: readonly ProviderId[];
  // The key was stored again after this stop.
  isStored: boolean;
  // Another Claude model declined the same results just before.
  isSecond: boolean;
  // The provider of the chat's model has room under the user's own daily limit (b6 R3).
  hasRoom: boolean;
}

const MOVED_ON: ReadonlySet<StopReason> = new Set<StopReason>([
  "quotaExhausted",
  "rateLimited",
  "requestTooLarge",
  "modelNotFound",
  "blocked",
  "invalidRequest",
  "transient",
  "userStopped",
  "contextLimit",
]);

const goOn = (text: string | null = null): Ways => ({
  text,
  isSolved: true,
  actions: ["continue"],
});

function declinedWays(d: DeclineStop, at: Standing): Ways {
  const { now, then } = at;
  const hasGemini = at.keys.includes("gemini");
  const mayGoOn =
    now !== null &&
    (d.needsGemini ? providerOf(now) === "gemini" : now !== d.model);
  if (mayGoOn) {
    return goOn();
  }
  if (!d.needsGemini) {
    return { text: null, isSolved: false, actions: ["write", "switch"] };
  }
  const actions: Way[] = hasGemini ? ["write", "switchGemini"] : ["write"];
  if (at.isSecond) {
    const text = hasGemini ? WAY_COPY.both : WAY_COPY.bothOnlyNew;
    return { text, isSolved: false, actions };
  }
  const again = hasGemini ? WAY_COPY.onlyGemini : WAY_COPY.onlyNew;
  return { text: now === then ? null : again, isSolved: false, actions };
}

function keyWays(row: StopRow, at: Standing): Ways | null {
  const isMoved = at.now !== at.then;
  const cause = row.auth?.cause ?? null;
  const provider =
    at.now === null ? (row.auth?.provider ?? null) : providerOf(at.now);
  const hasKey =
    provider === null ? at.keys.length > 0 : at.keys.includes(provider);
  if (hasKey && isMoved && at.then !== null) {
    return goOn();
  }
  if (hasKey && (at.isStored || cause === "keyMissing")) {
    return goOn(WAY_COPY.saved);
  }
  if (cause === null) {
    return null;
  }
  if (cause === "keyUnreadable" && hasKey) {
    return { text: null, isSolved: false, actions: ["tryAgain", "replaceKey"] };
  }
  if (cause === "keyRejected" && hasKey && provider !== null) {
    const text = WAY_COPY.badKey(provider);
    return { text, isSolved: false, actions: ["replaceKey"] };
  }
  const text =
    provider === null
      ? WAY_COPY.noKeyAtAll
      : WAY_COPY.noKey(PROVIDER_NAME[provider]);
  return { text, isSolved: false, actions: ["addKey"] };
}

// b6 R3, R8: a setup run can't go on, so it only leads to the limit.
export const limitWays = (limit: LimitStop, canGoOn: boolean): Ways =>
  canGoOn
    ? goOn(solvedCopy(limit))
    : { text: null, isSolved: false, actions: ["changeLimit"] };

// The ways on from the chat's newest stop; null leaves it as it is shown today.
export function waysOn(row: StopRow, at: Standing): Ways | null {
  if (row.reason === "declined") {
    return row.declined === null
      ? { text: null, isSolved: false, actions: ["write"] }
      : declinedWays(row.declined, at);
  }
  if (row.reason === "authFailed") {
    return keyWays(row, at);
  }
  if (row.limit !== null) {
    return limitWays(row.limit, at.hasRoom);
  }
  return at.now !== at.then && MOVED_ON.has(row.reason) ? goOn() : null;
}

// The model the chat stopped on: the one before the first change after that stop.
export function modelAtStop(
  rows: readonly Row[],
  stop: number,
  now: string | null,
): string | null {
  const change = rows.slice(stop + 1).find((row) => row.kind === "model");
  return change?.kind === "model" ? change.before : now;
}

// Whether only changes of model stand between this decline and one of tool results by another Claude model.
export function isSecondDecline(rows: readonly Row[], stop: number): boolean {
  const own = rows[stop];
  const quiet = (kind: Row["kind"] | undefined) =>
    kind === "model" || kind === "note" || kind === "agentNote";
  let at = stop - 1;
  while (quiet(rows[at]?.kind)) {
    at -= 1;
  }
  const before = rows[at];
  return (
    own?.kind === "stop" &&
    own.declined?.needsGemini === true &&
    before?.kind === "stop" &&
    before.declined?.needsGemini === false
  );
}
