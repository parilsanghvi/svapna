// The numbers of the Usage page's scenes, as in the pictures beside its spec (b6 G).
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ProviderUsage } from "../src/generated/ProviderUsage";
import type { UsageGetResult } from "../src/generated/UsageGetResult";
import type { UsageProvider } from "../src/generated/UsageProvider";
import type { UsageRole } from "../src/generated/UsageRole";

const role = (
  name: string,
  [calls, inputTokens, cachedInputTokens, outputTokens]: [
    number,
    number,
    number,
    number,
  ],
  cacheWriteTokens?: number,
  unknownCalls = 0,
): UsageRole => ({
  role: name,
  calls,
  inputTokens,
  cachedInputTokens,
  outputTokens,
  unknownCalls,
  ...(cacheWriteTokens !== undefined && { cacheWriteTokens }),
});

const every = (roles: UsageRole[]) => ({
  today: roles,
  yesterday: [],
  week: roles,
  allTime: roles,
});

const GEMINI: UsageProvider = {
  provider: "gemini",
  hasKey: true,
  room: "open",
  limits: { calls: 500, damaged: [] },
  used: { calls: 212, tokens: 9_586_527 },
  notRecorded: 0,
  periods: every([
    role("wake", [188, 9_412_380, 8_867_201, 61_944]),
    role("judgeLight", [21, 48_210, 0, 1204]),
    role("completionJudge", [3, 61_877, 0, 912]),
  ]),
};
const CLAUDE: UsageProvider = {
  provider: "claude",
  hasKey: true,
  room: "open",
  limits: { tokens: 5_000_000, damaged: [] },
  used: { calls: 40, tokens: 1_943_814 },
  notRecorded: 0,
  periods: every([
    role("wake", [34, 1_842_113, 1_701_990, 21_377], 98_412, 1),
    role("dream", [6, 71_204, 0, 9120]),
  ]),
};

const page = (
  providers: UsageProvider[],
  more: Partial<UsageGetResult> = {},
): UsageGetResult => ({
  day: "2027-01-02",
  since: "2026-12-06",
  config: "ok",
  providers,
  ...more,
});

const ROLES = ["wake", "summary", "judgeStrong", "completionJudge", "dream"];
const most = (written?: number) =>
  every(
    ROLES.map((name, i) =>
      role(
        name,
        [
          1_234_567 + i * 99_999,
          9_876_543_210 - i * 7,
          9_765_432_109 - i * 9,
          1_298_765_432 + i,
        ],
        written,
        i === 0 ? 12_345 : 0,
      ),
    ),
  );

export const USAGE = {
  normal: page([GEMINI, CLAUDE]),
  worst: page([
    {
      ...GEMINI,
      limits: { calls: 2000, tokens: 10_000_000_000, damaged: [] },
      used: { calls: 1234, tokens: 9_876_543_210 },
      periods: most(),
    },
    {
      ...CLAUDE,
      room: "unreadable",
      limits: { damaged: ["tokens"] },
      used: { calls: 1234, tokens: 11_175_308_642 },
      periods: most(3_765_432_109),
    },
  ]),
  empty: page(
    [GEMINI, CLAUDE].map((p) => ({
      ...p,
      hasKey: false,
      limits: { damaged: [] },
      used: { calls: 0, tokens: 0 },
      periods: every([]),
    })),
  ),
  noRecords: page(
    [GEMINI, CLAUDE].map(({ provider, limits }) => ({
      provider,
      hasKey: true,
      room: "unreadable",
      ...(limits !== undefined && { limits }),
    })),
  ),
  badFile: page(
    [GEMINI, CLAUDE].map((p) => ({
      ...p,
      room: "unreadable",
      limits: { damaged: [] },
    })),
    { config: "unreadable" },
  ),
} satisfies Record<string, UsageGetResult>;

export const totalsOf = ({ providers }: UsageGetResult): ProviderUsage[] =>
  providers.map(({ provider, periods, limits, used, room }) => {
    const sum = (of: (r: UsageRole) => number) =>
      (periods?.today ?? []).reduce((all, r) => all + of(r), 0);
    const written = sum((r) => r.cacheWriteTokens ?? 0);
    return {
      provider,
      calls: sum((r) => r.calls),
      inputTokens: sum((r) => r.inputTokens),
      cachedInputTokens: sum((r) => r.cachedInputTokens),
      outputTokens: sum((r) => r.outputTokens),
      ...(written > 0 && { cacheWriteTokens: written }),
      ...(limits !== undefined && { limits }),
      ...(used !== undefined && { used }),
      room,
    };
  });

export const limitStop: ChatEvent = {
  type: "error",
  kind: "dailyLimit",
  message:
    "You've reached your limit of 500 Gemini calls for today. Finished steps are kept. The count starts over at midnight.",
  limit: { provider: "gemini", unit: "calls", amount: 500 },
};

export const reached = (isNow: boolean): ProviderUsage[] =>
  totalsOf({
    ...USAGE.normal,
    providers: [
      {
        ...GEMINI,
        room: isNow ? "reached" : "open",
        used: { calls: isNow ? 500 : 3, tokens: 9_586_527 },
      },
    ],
  });
