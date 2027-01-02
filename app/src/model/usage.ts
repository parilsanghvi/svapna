// The Usage page: what it read, the limits typed in it, and saving them (b6 G).
import type { LimitUnit } from "../generated/LimitUnit";
import type { ProviderId } from "../generated/ProviderId";
import type { ProviderUsage } from "../generated/ProviderUsage";
import type { UsageGetResult } from "../generated/UsageGetResult";
import type { UsageLimitChange } from "../generated/UsageLimitChange";
import type { UsageLimits } from "../generated/UsageLimits";
import type { UsagePeriods } from "../generated/UsagePeriods";
import type { UsageProvider } from "../generated/UsageProvider";
import type { UsageRole } from "../generated/UsageRole";
import type { UsageTotalsParams } from "../generated/UsageTotalsParams";
import type { UsedToday } from "../generated/UsedToday";
import { type AllowedMethod, isRelayError } from "../relay/types";
import { relayTag, requestErrorCopy } from "./copy";
import { MOST, USAGE_PAGE, jobOf, jobOrder, whole } from "./usageCopy";

export type Period = keyof UsagePeriods;

export const PERIODS: readonly Period[] = [
  "today",
  "yesterday",
  "week",
  "allTime",
];

export const UNITS: readonly LimitUnit[] = ["calls", "tokens"];

export type FieldKey = `${ProviderId}.${LimitUnit}`;

export const fieldKey = (provider: ProviderId, unit: LimitUnit): FieldKey =>
  `${provider}.${unit}`;

// What the user typed in a field; `isCleared` once "Clear it" was pressed on a limit that can't be read (G13).
export interface Typed {
  text: string;
  isCleared: boolean;
}

// Where the focus goes when the page opens (R3); `n` tells two presses apart.
export interface UsageFocus {
  provider: ProviderId;
  unit: LimitUnit;
  n: number;
}

export interface UsageState {
  period: Period;
  result: UsageGetResult | null;
  error: string | null;
  typed: Partial<Record<FieldKey, Typed>>;
  isSaving: boolean;
  isSaved: boolean;
  saveError: string | null;
  focus: UsageFocus | null;
  // Read since the page was opened, so the focus can go to its place for good (R3).
  isFresh: boolean;
}

export const NO_USAGE: UsageState = {
  period: "today",
  result: null,
  error: null,
  typed: {},
  isSaving: false,
  isSaved: false,
  saveError: null,
  focus: null,
  isFresh: false,
};

const SPACES = ", \u00a0\u202f";
const GROUPED = new RegExp(
  `^\\d{1,3}(?:([${SPACES}])(?:\\d{2,3}\\1)*\\d{3})?$`,
);

// G7: the number, null for no limit, or "wrong".
export function limitIn(
  text: string,
  unit: LimitUnit,
): number | null | "wrong" {
  const own = text.trim();
  if (own === "") {
    return null;
  }
  if (!/^\d+$/.test(own) && !GROUPED.test(own)) {
    return "wrong";
  }
  const n = Number(own.replace(/\D/g, ""));
  return n >= 1 && n <= MOST[unit] ? n : "wrong";
}

export interface FieldNow {
  text: string;
  saved: number | undefined;
  // The saved limit can't be read and isn't cleared or typed anew.
  isDamaged: boolean;
  value: number | null | "wrong";
  isChanged: boolean;
}

export function fieldNow(
  limits: UsageLimits,
  unit: LimitUnit,
  typed: Typed | undefined,
): FieldNow {
  const saved = limits[unit];
  const wasDamaged = limits.damaged.includes(unit);
  const text = typed?.text ?? (saved === undefined ? "" : whole(saved));
  const value = limitIn(text, unit);
  const isDamaged = wasDamaged && value === null && typed?.isCleared !== true;
  return {
    text,
    saved,
    isDamaged,
    value,
    isChanged: !isDamaged && (wasDamaged || value !== (saved ?? null)),
  };
}

export const typedFor = (
  s: UsageState,
  provider: ProviderId,
  unit: LimitUnit,
): Typed | undefined => s.typed[fieldKey(provider, unit)];

const fieldsOf = (s: UsageState) =>
  (s.result?.providers ?? []).flatMap(({ provider, limits }) =>
    limits === undefined
      ? []
      : UNITS.map((unit) => ({
          provider,
          unit,
          now: fieldNow(limits, unit, typedFor(s, provider, unit)),
        })),
  );

export const isUnsaved = (s: UsageState): boolean =>
  s.result?.config === "ok" && fieldsOf(s).some(({ now }) => now.isChanged);

// G3: a provider with a key, any use or a limit.
export function isListed(p: UsageProvider): boolean {
  const { limits } = p;
  return (
    p.hasKey ||
    (p.used?.calls ?? 0) > 0 ||
    (p.periods?.allTime.length ?? 0) > 0 ||
    (limits !== undefined &&
      (limits.calls !== undefined ||
        limits.tokens !== undefined ||
        limits.damaged.length > 0))
  );
}

export interface JobRow {
  job: string;
  calls: number;
  inputTokens: number;
  cachedInputTokens: number;
  cacheWriteTokens: number | null;
  outputTokens: number;
  unknownCalls: number;
}

function sumOf(job: string, roles: readonly UsageRole[]): JobRow {
  const sum = (of: (role: UsageRole) => number) =>
    roles.reduce((all, role) => all + of(role), 0);
  return {
    job,
    calls: sum((r) => r.calls),
    inputTokens: sum((r) => r.inputTokens),
    cachedInputTokens: sum((r) => r.cachedInputTokens),
    cacheWriteTokens: roles.some((r) => r.cacheWriteTokens != null)
      ? sum((r) => r.cacheWriteTokens ?? 0)
      : null,
    outputTokens: sum((r) => r.outputTokens),
    unknownCalls: sum((r) => r.unknownCalls),
  };
}

// G4: the roles put together into jobs, and the total of them all.
export function jobsOf(roles: readonly UsageRole[]): {
  rows: JobRow[];
  total: JobRow;
} {
  const used = roles.filter((role) => role.calls > 0);
  const jobs = [...new Set(used.map(({ role }) => jobOf(role)))];
  const rows = jobs
    .map((job) =>
      sumOf(
        job,
        used.filter(({ role }) => jobOf(role) === job),
      ),
    )
    .toSorted(
      (a, b) => jobOrder(a.job) - jobOrder(b.job) || (a.job < b.job ? -1 : 1),
    );
  return { rows, total: sumOf(USAGE_PAGE.total, used) };
}

const atNoon = (day: string): Date => new Date(`${day}T12:00:00`);

const dateCopy = (date: Date, hasYear: boolean): string =>
  date.toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    ...(hasYear ? { year: "numeric" } : {}),
  });

// G2: what "This week" and "All time" begin with.
export function sinceCopy(
  { day, since }: UsageGetResult,
  period: Period,
): string | null {
  if (period === "allTime") {
    return since === undefined
      ? null
      : USAGE_PAGE.since(dateCopy(atNoon(since), true));
  }
  if (period !== "week") {
    return null;
  }
  const monday = atNoon(day);
  monday.setDate(monday.getDate() - ((monday.getDay() + 6) % 7));
  const name = monday.toLocaleDateString(undefined, { weekday: "long" });
  return USAGE_PAGE.since(`${name}, ${dateCopy(monday, false)}`);
}

// R3: what the newest totals say of a provider; one they don't list has neither calls nor a limit.
export const usageAt = (
  usage: UsageTotalsParams | null,
  provider: ProviderId,
): ProviderUsage | undefined =>
  usage?.providers.find((p) => p.provider === provider);

// R3: the field that ran out or can't be read; calls when it is both.
export function unitOut(
  limits: UsageLimits | undefined,
  used: UsedToday | undefined,
): LimitUnit {
  const isOut = (unit: LimitUnit) =>
    limits !== undefined &&
    (limits.damaged.includes(unit) ||
      (used?.[unit] ?? 0) >= (limits[unit] ?? Infinity));
  return !isOut("calls") && isOut("tokens") ? "tokens" : "calls";
}

function saveErrorCopy(e: unknown): string {
  if (!isRelayError(e) || relayTag(e) !== null) {
    return requestErrorCopy(e);
  }
  return e.code === -32010 ? USAGE_PAGE.notReadable : USAGE_PAGE.notWritten;
}

const RETRY_MS = 5000;

export interface UsageHost {
  req: <T>(method: AllowedMethod, params: object) => Promise<T>;
  connected: () => boolean;
  isOpen: () => boolean;
  usage: () => UsageState;
  set: (patch: Partial<UsageState>) => void;
}

export class UsagePages {
  private isReading = false;
  private isStale = false;
  private retry: ReturnType<typeof setTimeout> | null = null;
  private focuses = 0;

  constructor(private readonly host: UsageHost) {}

  opened(at: { provider: ProviderId; unit: LimitUnit } | null): void {
    this.focuses += 1;
    const now = this.host.usage();
    const changed = fieldsOf(now).filter((field) => field.now.isChanged);
    const keys = new Set<string>(
      changed.map(({ provider, unit }) => fieldKey(provider, unit)),
    );
    const typed = Object.entries(now.typed).filter(([key]) => keys.has(key));
    this.host.set({
      typed: now.result === null ? now.typed : Object.fromEntries(typed),
      period: "today",
      isSaved: false,
      saveError: null,
      focus: at === null ? null : { ...at, n: this.focuses },
      isFresh: false,
    });
    void this.read();
  }

  // G11: one read at a time; what changes meanwhile is read right after it.
  async read(): Promise<void> {
    if (!this.host.isOpen() || !this.host.connected()) {
      return;
    }
    if (this.isReading) {
      this.isStale = true;
      return;
    }
    this.isReading = true;
    this.isStale = false;
    if (this.retry !== null) {
      clearTimeout(this.retry);
      this.retry = null;
    }
    try {
      const result = await this.host.req<UsageGetResult>("usage.get", {});
      const now = this.host.usage();
      this.host.set({
        result,
        error: null,
        isFresh: now.isFresh || !this.isStale,
        saveError: isUnsaved({ ...now, result }) ? now.saveError : null,
      });
      if (result.providers.some((p) => p.periods === undefined)) {
        this.readLater();
      }
    } catch (e) {
      if (relayTag(e) !== "disconnected") {
        this.host.set({ error: requestErrorCopy(e) });
        this.readLater();
      }
    } finally {
      this.isReading = false;
    }
    await this.readAgain();
  }

  private async readAgain(): Promise<void> {
    if (this.isStale) {
      await this.read();
    }
  }

  private readLater(): void {
    this.retry = setTimeout(() => {
      this.retry = null;
      void this.read();
    }, RETRY_MS);
  }

  pick(period: Period): void {
    this.host.set({ period });
  }

  type(provider: ProviderId, unit: LimitUnit, text: string): void {
    const { typed } = this.host.usage();
    const key = fieldKey(provider, unit);
    const isCleared = typed[key]?.isCleared ?? false;
    this.put({ ...typed, [key]: { text, isCleared } });
  }

  clear(provider: ProviderId, unit: LimitUnit): void {
    const { typed } = this.host.usage();
    const now = { text: "", isCleared: true };
    this.put({ ...typed, [fieldKey(provider, unit)]: now });
  }

  discard(): void {
    this.put({});
  }

  private put(typed: UsageState["typed"]): void {
    this.host.set({ typed, isSaved: false, saveError: null });
  }

  // G7: only the fields the user changed, in one write; false when one of them is wrong and nothing was sent.
  async save(): Promise<boolean> {
    const before = this.host.usage();
    if (before.isSaving || !this.host.connected() || !isUnsaved(before)) {
      return true;
    }
    const changes: UsageLimitChange[] = [];
    for (const { provider, unit, now } of fieldsOf(before)) {
      if (now.value === "wrong") {
        return false;
      }
      if (now.isChanged) {
        changes.push({ provider, unit, value: now.value });
      }
    }
    this.host.set({ isSaving: true, isSaved: false, saveError: null });
    try {
      await this.host.req("usage.setLimits", { changes });
      this.took(changes, before.typed);
      void this.read();
    } catch (e) {
      this.host.set({ isSaving: false, saveError: saveErrorCopy(e) });
    }
    return true;
  }

  // The saved limits hold from now on; what was typed while they were saved stays.
  private took(
    changes: readonly UsageLimitChange[],
    sent: UsageState["typed"],
  ): void {
    const { result, typed } = this.host.usage();
    const kept = Object.entries(typed).filter(
      ([key, now]) => sent[key as FieldKey] !== now,
    );
    const providers = result?.providers.map((p) => {
      if (p.limits === undefined) {
        return p;
      }
      const own = changes.filter(({ provider }) => provider === p.provider);
      const limits: UsageLimits = {
        damaged: p.limits.damaged.filter(
          (unit) => !own.some((change) => change.unit === unit),
        ),
      };
      for (const unit of UNITS) {
        const change = own.find((one) => one.unit === unit);
        const limit = change === undefined ? p.limits[unit] : change.value;
        if (limit != null) {
          limits[unit] = limit;
        }
      }
      return { ...p, limits };
    });
    this.host.set({
      ...(result === null || providers === undefined
        ? {}
        : { result: { ...result, providers } }),
      typed: Object.fromEntries(kept),
      isSaving: false,
      isSaved: kept.length === 0,
    });
  }
}
