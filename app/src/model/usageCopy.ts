// The words of the Usage page, of a stop by a daily limit, and of today's numbers in the status line (b6 G, R, P4).
import type { LimitUnit } from "../generated/LimitUnit";
import type { LimitStop } from "../generated/LimitStop";
import type { ProviderId } from "../generated/ProviderId";
import type { ProviderUsage } from "../generated/ProviderUsage";
import { compact } from "./copy";
import { PROVIDER_NAME } from "./models";

export const MOST: Record<LimitUnit, number> = {
  calls: 1_000_000,
  tokens: 10_000_000_000,
};

export const whole = (n: number): string => n.toLocaleString("en-US");

const calls = (n: number): string => (n === 1 ? "1 call" : `${whole(n)} calls`);

export const USAGE_PAGE = {
  title: "Usage",
  back: "Back",
  period: "Period",
  periods: {
    today: "Today",
    yesterday: "Yesterday",
    week: "This week",
    allTime: "All time",
  },
  since: (day: string) => `Since ${day}`,
  nothingYet: "Nothing used yet.",
  nothing: "Nothing used.",
  noRecords: "svapna can't read its usage records.",
  job: "Job",
  byJob: "By job",
  total: "Total",
  columns: {
    calls: "Calls",
    inputTokens: "Input tokens",
    cachedInputTokens: "From cache",
    cacheWriteTokens: "Written to cache",
    outputTokens: "Output tokens",
  },
  unknown: (n: number) => `${calls(n)} without counts`,
  notRecorded: (n: number) => `${calls(n)} not recorded`,
  limit: "Daily limit",
  limitOf: (provider: ProviderId) => `${PROVIDER_NAME[provider]} daily limit`,
  units: { calls: "Calls a day", tokens: "Tokens a day" },
  noLimit: "No limit",
  unreadable: "Can't be read",
  used: (used: number, limit: number | undefined) =>
    limit === undefined
      ? `${whole(used)} used today`
      : `${whole(used)} of ${whole(limit)} used today`,
  wrong: (unit: LimitUnit) =>
    `Enter a whole number from 1 to ${whole(MOST[unit])}, or leave it empty.`,
  reached:
    "Today's use has reached this already, so svapna stops at the next call.",
  damaged: (provider: ProviderId) =>
    `This limit in config.toml can't be read, so svapna makes no ${PROVIDER_NAME[provider]} calls.`,
  clear: "Clear it",
  clearOf: (provider: ProviderId, unit: LimitUnit) =>
    `Clear ${PROVIDER_NAME[provider]}'s ${unit === "calls" ? "call" : "token"} limit`,
  fileUnreadable:
    "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again.",
  table: "daily_limits",
  tableUnreadable:
    " in config.toml can't be read. Correct it in the file and start svapna again.",
  rules:
    "Limits start over at midnight on this PC. Dreams use at most a fifth of each limit. A call that has begun is always finished, so tokens can end above it. Tokens are input plus output, and input includes what came from the cache.",
  onlyHere:
    "This counts what svapna uses on this PC. Other apps with the same key aren't in it.",
  save: "Save limits",
  unsaved: "Unsaved changes",
  saved: "Saved.",
  discard: "Discard changes",
  notWritten:
    "svapna couldn't write config.toml, so the old limits still hold.",
  notReadable:
    "svapna can't read config.toml any more, so nothing was saved. Correct the file first.",
  change: "Change daily limit",
  today: (parts: readonly string[]) => `Usage today: ${parts.join(". ")}`,
};

const JOBS = {
  chats: "Chats",
  summaries: "Summaries of long chats",
  autoChecks: "Auto mode's checks",
  endCheck: "Check at a task's end",
  dreams: "Dreams",
};

const JOB_OF: Partial<Record<string, string>> = {
  wake: JOBS.chats,
  summary: JOBS.summaries,
  judgeLight: JOBS.autoChecks,
  judgeStrong: JOBS.autoChecks,
  completionJudge: JOBS.endCheck,
  dream: JOBS.dreams,
  dreamSkeptic: JOBS.dreams,
};

const JOB_ORDER: readonly string[] = Object.values(JOBS);

// G4: a role this build doesn't know stands under its own name, after the jobs.
export const jobOf = (role: string): string => JOB_OF[role] ?? role;

export const jobOrder = (job: string): number => {
  const at = JOB_ORDER.indexOf(job);
  return at < 0 ? JOB_ORDER.length : at;
};

const amount = ({ provider, unit, amount: n = 0 }: LimitStop): string =>
  `${whole(n)} ${PROVIDER_NAME[provider]} ${unit === "tokens" ? "token" : "call"}${n === 1 ? "" : "s"}`;

// R3: the words of a stop that is solved.
export const solvedCopy = (limit: LimitStop): string =>
  limit.amount === undefined
    ? `Stopped because svapna couldn't read your daily limit for ${PROVIDER_NAME[limit.provider]}. Finished steps are kept. You can go on now.`
    : `Stopped at your limit of ${amount(limit)}. Finished steps are kept. You can go on now.`;

const MOST_DIGITS = 9;

interface Scale {
  by: number;
  unit: string;
}

const scaleOf = (n: number): Scale =>
  n < 1000
    ? { by: 1, unit: "" }
    : n < 1_000_000
      ? { by: 1000, unit: "k" }
      : { by: 1_000_000, unit: "M" };

function cut(n: number, digits: number) {
  const { by, unit } = scaleOf(n);
  const step = 10 ** digits;
  const value = Math.floor((n * step) / by) / step;
  return { value: value * by, text: `${String(value)}${unit}` };
}

// P4: both are rounded down, and the limit gets the digits it takes to show which of them is higher, two at least if it needs them.
export function usedOf(used: number, limit: number): string {
  for (let digits = 1; digits < MOST_DIGITS; digits += 1) {
    const u = cut(used, used < limit ? 1 : digits);
    const l = cut(limit, digits);
    const isPlain = digits > 1 || l.value === limit;
    if (isPlain && (used >= limit || u.value < l.value)) {
      return `${u.text} of ${l.text}`;
    }
  }
  return `${whole(used)} of ${whole(limit)}`;
}

// b6 PR3: a provider is told of for its limit, and for what can't be read, also before its first call.
export const saysOfLimit = ({ limits, used, room }: ProviderUsage): boolean =>
  limits !== undefined &&
  (used === undefined ||
    room !== "open" ||
    limits.calls !== undefined ||
    limits.tokens !== undefined ||
    limits.damaged.length > 0);

// Claude C5 U1, U2, b6 P4: one provider's part of the line, named when it says something of a limit or when both are there.
export function providerUsageCopy(u: ProviderUsage, isNamed: boolean): string {
  const { limits, used, room } = u;
  const name = PROVIDER_NAME[u.provider as ProviderId];
  if (limits !== undefined && used === undefined) {
    return `${name} usage can't be read`;
  }
  const isBad = room === "unreadable" || (limits?.damaged.length ?? 0) > 0;
  const hasLimit = limits?.calls !== undefined || limits?.tokens !== undefined;
  const written =
    u.cacheWriteTokens == null
      ? ""
      : `, ${compact(u.cacheWriteTokens)} written`;
  return [
    ...(isBad ? [`${name} limit can't be read`] : []),
    `${!isBad && (isNamed || hasLimit) ? `${name} ` : ""}${
      limits?.calls !== undefined && used !== undefined
        ? `${usedOf(used.calls, limits.calls)} ${limits.calls === 1 ? "call" : "calls"}`
        : u.calls === 1
          ? "1 call"
          : `${compact(u.calls)} calls`
    }`,
    ...(limits?.tokens !== undefined && used !== undefined
      ? [`${usedOf(used.tokens, limits.tokens)} tokens`]
      : []),
    `${compact(u.inputTokens)} in (${compact(u.cachedInputTokens)} cached${written})`,
    `${compact(u.outputTokens)} out`,
  ].join(" \u00b7 ");
}
