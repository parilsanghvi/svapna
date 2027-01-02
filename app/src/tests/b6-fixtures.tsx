// b6 fixtures: a made-up meter with limits beside claude5's daemon, and the Usage page as a person uses it (usage-and-limits-tests.md "Fixtures").
import { act, fireEvent } from "@testing-library/react";
import { beforeEach, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { LimitStop } from "../generated/LimitStop";
import type { LimitUnit } from "../generated/LimitUnit";
import type { ProviderId } from "../generated/ProviderId";
import type { ProviderUsage } from "../generated/ProviderUsage";
import type { UsageConfig } from "../generated/UsageConfig";
import type { UsageGetResult } from "../generated/UsageGetResult";
import type { UsageLimitChange } from "../generated/UsageLimitChange";
import type { UsageLimits } from "../generated/UsageLimits";
import type { UsagePeriods } from "../generated/UsagePeriods";
import type { UsageProvider } from "../generated/UsageProvider";
import type { UsageRole } from "../generated/UsageRole";
import type { UsageRoom } from "../generated/UsageRoom";
import type { UsageTotalsParams } from "../generated/UsageTotalsParams";
import type { UsedToday } from "../generated/UsedToday";
import {
  BOTH,
  HELIUM,
  type Opts,
  SONNET,
  START,
  type Win,
  button,
  click,
  message,
  must,
  stopped,
  text,
  win,
} from "./claude5-fixtures";
import { type FakeRelay, note, push, settle } from "./harness";

export const NAME: Record<ProviderId, string> = {
  gemini: "Gemini",
  claude: "Claude",
};
export const otherOf = (p: ProviderId): ProviderId =>
  p === "gemini" ? "claude" : "gemini";
export const MODEL_OF: Record<ProviderId, string> = {
  gemini: HELIUM,
  claude: SONNET,
};

// --- The words, typed here from the spec ---

export const TC = (p: ProviderId, n = "500", what = "calls") =>
  `You've reached your limit of ${n} ${NAME[p]} ${what} for today. Finished steps are kept. The count starts over at midnight.`;
export const TD = (p: ProviderId) =>
  `svapna can't read your daily limit for ${NAME[p]} in config.toml, so it makes no ${NAME[p]} calls. Set the limit again or clear it.`;
export const TN =
  "svapna can't read your daily limits in config.toml, so it makes no Gemini or Claude calls. Correct them in the file and start svapna again.";
export const TF =
  "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again.";
export const TM = (p: ProviderId) =>
  `svapna can't read what it used today, so it can't keep your daily limit for ${NAME[p]}. Finished steps are kept.`;
export const NO_TABLE =
  "daily_limits in config.toml can't be read. Correct it in the file and start svapna again.";
export const NO_RECORDS = "svapna can't read its usage records.";
export const DAMAGED = (p: ProviderId) =>
  `This limit in config.toml can't be read, so svapna makes no ${NAME[p]} calls.`;
export const WRONG = (unit: LimitUnit) =>
  `Enter a whole number from 1 to ${unit === "calls" ? "1,000,000" : "10,000,000,000"}, or leave it empty.`;
export const REACHED =
  "Today's use has reached this already, so svapna stops at the next call.";
export const SOLVED = (p: ProviderId, n = "500", what = "calls") =>
  `Stopped at your limit of ${n} ${NAME[p]} ${what}. Finished steps are kept. You can go on now.`;
export const SOLVED_UNREAD = (p: ProviderId) =>
  `Stopped because svapna couldn't read your daily limit for ${NAME[p]}. Finished steps are kept. You can go on now.`;
export const CHANGE = "Change daily limit";
export const GO_ON = "Continue";
export const SAVE = "Save limits";
export const DISCARD = "Discard changes";
export const CLEAR = "Clear it";
export const LABEL: Record<LimitUnit, string> = {
  calls: "Calls a day",
  tokens: "Tokens a day",
};

// --- The meter ---

export const role = (
  name: string,
  calls: number,
  more: Partial<UsageRole> = {},
): UsageRole => ({
  role: name,
  calls,
  inputTokens: calls * 1000,
  cachedInputTokens: 0,
  outputTokens: calls * 100,
  unknownCalls: 0,
  ...more,
});

export const periods = (
  today: UsageRole[],
  more: Partial<UsagePeriods> = {},
): UsagePeriods => ({
  today,
  yesterday: [],
  week: today,
  allTime: today,
  ...more,
});

// One provider as the daemon holds it: no `used` stands for a meter that can't be read.
export interface Held {
  hasKey: boolean;
  limits: UsageLimits | undefined;
  used: UsedToday | undefined;
  notRecorded: number;
  periods: UsagePeriods;
}

const NONE: UsageLimits = { damaged: [] };

export const held = (patch: Partial<Held> = {}): Held => ({
  hasKey: true,
  limits: NONE,
  used: { calls: 212, tokens: 233_200 },
  notRecorded: 0,
  periods: periods([role("wake", 212)]),
  ...patch,
});
export const unused = (patch: Partial<Held> = {}): Held =>
  held({ used: { calls: 0, tokens: 0 }, periods: periods([]), ...patch });

export class Meter {
  day = "2027-01-02";
  since: string | undefined = "2026-12-06";
  config: UsageConfig = "ok";
  of: Record<ProviderId, Held> = { gemini: held(), claude: unused() };

  // The daemon's own check (L1, L10 to L12).
  room(p: ProviderId): UsageRoom {
    const { limits, used } = this.of[p];
    if (limits === undefined) {
      return "open";
    }
    if (this.config !== "ok" || limits.damaged.length > 0) {
      return "unreadable";
    }
    const { calls, tokens } = limits;
    if (calls === undefined && tokens === undefined) {
      return "open";
    }
    if (used === undefined) {
      return "unreadable";
    }
    return used.calls >= (calls ?? Infinity) ||
      used.tokens >= (tokens ?? Infinity)
      ? "reached"
      : "open";
  }

  limit(p: ProviderId, limits: Partial<UsageLimits>): void {
    this.of[p] = { ...this.of[p], limits: { ...NONE, ...limits } };
  }

  use(p: ProviderId, calls: number, tokens = calls * 1100): void {
    this.of[p] = {
      ...this.of[p],
      used: { calls, tokens },
      periods: periods([role("wake", calls)]),
    };
  }

  lose(p: ProviderId): void {
    this.of[p] = { ...this.of[p], used: undefined };
  }

  midnight(day = "2027-01-03"): void {
    this.day = day;
    for (const p of BOTH) {
      const was = this.of[p];
      this.of[p] = {
        ...was,
        used: { calls: 0, tokens: 0 },
        notRecorded: 0,
        periods: { ...was.periods, today: [], yesterday: was.periods.today },
      };
    }
  }

  get(): UsageGetResult {
    return {
      day: this.day,
      ...(this.since !== undefined && { since: this.since }),
      config: this.config,
      providers: BOTH.map((provider): UsageProvider => {
        const one = this.of[provider];
        return {
          provider,
          hasKey: one.hasKey,
          room: this.room(provider),
          ...(one.limits !== undefined && {
            limits: this.config === "ok" ? one.limits : NONE,
          }),
          ...(one.used !== undefined && {
            used: one.used,
            notRecorded: one.notRecorded,
            periods: one.periods,
          }),
        };
      }),
    };
  }

  totals(): UsageTotalsParams {
    const providers = BOTH.map((provider): ProviderUsage => {
      const one = this.of[provider];
      const sum = (of: (r: UsageRole) => number) =>
        one.used === undefined
          ? 0
          : one.periods.today.reduce((all, r) => all + of(r), 0);
      return {
        provider,
        calls: sum((r) => r.calls),
        inputTokens: sum((r) => r.inputTokens),
        cachedInputTokens: sum((r) => r.cachedInputTokens),
        outputTokens: sum((r) => r.outputTokens),
        ...(one.limits !== undefined && { limits: one.limits }),
        ...(one.used !== undefined && { used: one.used }),
        room: this.room(provider),
      };
    });
    return { day: this.day, providers };
  }

  save(changes: UsageLimitChange[]): void {
    for (const { provider, unit, value } of changes) {
      const limits = { ...(this.of[provider].limits ?? NONE) };
      limits.damaged = limits.damaged.filter((one) => one !== unit);
      if (value === null) {
        Reflect.deleteProperty(limits, unit);
      } else {
        limits[unit] = value;
      }
      this.limit(provider, limits);
    }
  }
}

export type Use = Win & { m: Meter };

const totals = (m: Meter) => note("usage.totals", m.totals());

// The window on a daemon that answers from this meter and tells of every change.
export async function use(
  change: (m: Meter) => void = () => undefined,
  o: Opts = {},
): Promise<Use> {
  const m = new Meter();
  change(m);
  const configure = (fr: FakeRelay): void => {
    fr.on("usage.get", () => m.get());
    fr.on("usage.setLimits", (p) => {
      m.save(p.changes as UsageLimitChange[]);
      fr.push([totals(m)]);
      return {};
    });
    o.configure?.(fr);
  };
  const s = { ...(await win({ ...o, configure })), m };
  await push(s, [totals(m)]);
  return s;
}

// What another window or the daemon itself does, and what this one is told of it.
export async function change(
  s: Use,
  does: (m: Meter) => void = () => undefined,
): Promise<void> {
  does(s.m);
  await push(s, [totals(s.m)]);
}

// --- Chats stopped by it ---

const WORK = [...START, ...message({ call: "read_file" })];

export const limitStop = (
  limit: LimitStop,
  words = "The daemon's own words.",
): ChatEvent[] =>
  stopped(limit.amount === undefined ? "limitUnreadable" : "dailyLimit", {
    message: words,
    limit,
  });
export const callsOut = (p: ProviderId, amount = 500): ChatEvent[] =>
  limitStop({ provider: p, unit: "calls", amount }, TC(p, String(amount)));
export const unread = (p: ProviderId, words = TD(p)): ChatEvent[] =>
  limitStop({ provider: p }, words);

// A chat of this provider that stopped with these events.
export const stuck = (
  p: ProviderId,
  events: ChatEvent[],
  given: (m: Meter) => void,
  o: Opts = {},
): Promise<Use> =>
  use(given, {
    model: MODEL_OF[p],
    ...o,
    info: { state: "stopped", ...o.info },
    events: [...WORK, ...events],
  });
export const spent =
  (p: ProviderId, calls = 500) =>
  (m: Meter): void => {
    m.use(p, calls);
    m.limit(p, { calls });
  };

// --- The page ---

export const USAGE = (): HTMLElement | null =>
  document.querySelector<HTMLElement>("section.usage-page");
export const usagePage = (): HTMLElement => must(USAGE(), "the Usage page");
export const line = (): HTMLButtonElement =>
  must(
    document.querySelector<HTMLButtonElement>(".statusbar button.usage"),
    "the numbers in the status line",
  );
export const openPage = (): Promise<void> => click(line());

export const named = (el: Element): string =>
  el.getAttribute("aria-label") ??
  (el.getAttribute("aria-labelledby") ?? "")
    .split(" ")
    .map((id) => text(document.getElementById(id)))
    .join(" ");

export const section = (p: ProviderId): HTMLElement =>
  must(
    [...usagePage().querySelectorAll<HTMLElement>("section")].find(
      (one) => text(one.querySelector("h2")) === NAME[p],
    ),
    `${NAME[p]}'s section`,
  );
export const sections = (): string[] =>
  [...usagePage().querySelectorAll("h2")].map(text);

export const field = (p: ProviderId, unit: LimitUnit): HTMLTextAreaElement => {
  const label = [...section(p).querySelectorAll("label")].find(
    (one) => text(one) === LABEL[unit],
  );
  return must(
    label === undefined
      ? null
      : (document.getElementById(label.htmlFor) as HTMLTextAreaElement | null),
    `${NAME[p]}'s ${LABEL[unit]}`,
  );
};
export const fields = (): HTMLTextAreaElement[] => [
  ...usagePage().querySelectorAll("textarea"),
];

// What a screen reader says after the field's name.
export const about = (el: Element): string[] =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(" ")
    .filter((id) => id !== "")
    .map((id) => text(must(document.getElementById(id), id)));

export function enter(el: HTMLElement, value: string): void {
  act(() => {
    el.focus();
  });
  fireEvent.input(el, { target: { value } });
}
export async function fill(
  p: ProviderId,
  unit: LimitUnit,
  value: string,
): Promise<void> {
  enter(field(p, unit), value);
  await settle();
}

export const saveButton = (): HTMLButtonElement => button(SAVE, usagePage());
export const canSave = (): boolean => !saveButton().disabled;
export const barSays = (): string =>
  text(usagePage().querySelector(".save-bar [role=status]"));
export const barError = (): string | null => {
  const el = usagePage().querySelector(".save-bar .field-error");
  return el === null ? null : text(el);
};
export const save = (): Promise<void> => click(saveButton());
export const sent = (s: Use): unknown[] =>
  s.fr.requests("usage.setLimits").map((p) => p.changes);

export const pickPeriod = (name: string): Promise<void> =>
  click(button(name, usagePage()));

// A provider's table as rows of words, the heads first.
export const cells = (p: ProviderId): string[][] =>
  [...must(section(p).querySelector("table"), "the table").rows].map((row) =>
    [...row.cells].map(text),
  );

export function useUsageEnv(): void {
  beforeEach(() => {
    Element.prototype.scrollTo = () => undefined;
    Element.prototype.scrollIntoView = () => undefined;
  });
}

// A PC with this setting of numbers and dates: what asks for no language of its own gets it.
export function speaks(locale: string): void {
  const given = Intl.NumberFormat;
  vi.spyOn(Number.prototype, "toLocaleString").mockImplementation(function (
    this: number,
    ...[asked, options]: Parameters<number["toLocaleString"]>
  ) {
    return new given(asked ?? locale, options).format(this);
  });
}
