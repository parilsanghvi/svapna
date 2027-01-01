// UI-2 TM2: when a row was stored, in the PC's own format and calendar.
import type { DisplayRow } from "./fold";

export function dateOf(at: unknown): Date | null {
  if (typeof at !== "string" || at === "") {
    return null;
  }
  const date = new Date(at);
  return Number.isNaN(date.getTime()) ? null : date;
}

export function timeCopy(date: Date): string {
  return date.toLocaleTimeString(undefined, { timeStyle: "short" });
}

export function dayCopy(date: Date): string {
  return date.toLocaleDateString(undefined, { dateStyle: "long" });
}

export function momentCopy(date: Date): string {
  return date.toLocaleString(undefined, {
    dateStyle: "full",
    timeStyle: "short",
  });
}

// "today at 14:02", or the day with "on" before it; the year only when it is another one.
export function whenCopy(date: Date, now = new Date()): string {
  if (date.toDateString() === now.toDateString()) {
    return `today at ${timeCopy(date)}`;
  }
  const day = date.toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    ...(date.getFullYear() === now.getFullYear() ? {} : { year: "numeric" }),
  });
  return `on ${day}`;
}

export function atOf(item: DisplayRow): string | undefined {
  switch (item.kind) {
    case "row":
      return item.row.at;
    case "toolGroup":
      return item.group.at;
    case "closing":
      return item.at;
    case "helped":
    case "ways":
      return undefined;
  }
}

// The rows with a date above them, by key; rows inside an open fold are compared from the fold's day and move no date outside it.
export function datesAbove(items: DisplayRow[]): ReadonlyMap<string, Date> {
  const dates = new Map<string, Date>();
  let outside: string | null = null;
  let inside: string | null = null;
  for (const item of items) {
    const date = dateOf(atOf(item));
    const day = date === null ? null : date.toDateString();
    if (item.kind === "toolGroup") {
      inside = day;
    }
    if (date === null) {
      continue;
    }
    if (item.kind === "row" && item.inGroup) {
      if (day !== inside) {
        dates.set(item.key, date);
      }
      inside = day;
    } else {
      if (day !== outside) {
        dates.set(item.key, date);
      }
      outside = day;
    }
  }
  return dates;
}
