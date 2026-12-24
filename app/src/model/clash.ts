// Issue 304: which version of each clashing file the user picked, by path, with the hashes they were shown.
import type { BringBackChoice } from "../generated/BringBackChoice";
import type { BringBackClash } from "../generated/BringBackClash";
import type { BringBackKeep } from "../generated/BringBackKeep";

export type Picks = ReadonlyMap<string, BringBackChoice>;

export const NO_PICKS: Picks = new Map();

function fits(pick: BringBackChoice, clash: BringBackClash): boolean {
  return (
    (pick.mine ?? null) === (clash.mine ?? null) &&
    (pick.theirs ?? null) === (clash.theirs ?? null)
  );
}

export function picked(
  picks: Picks,
  clash: BringBackClash,
): BringBackKeep | null {
  const pick = picks.get(clash.path);
  return pick !== undefined && fits(pick, clash) ? pick.keep : null;
}

export function pick(
  picks: Picks,
  clashes: readonly BringBackClash[],
  keep: BringBackKeep,
): Picks {
  const next = new Map(picks);
  for (const { path, mine, theirs } of clashes) {
    next.set(path, { path, keep, mine, theirs });
  }
  return next;
}

// A6: files chosen before that are different now.
export function changedAgain(
  picks: Picks,
  clashes: readonly BringBackClash[],
): string[] {
  return clashes
    .filter((c) => {
      const pick = picks.get(c.path);
      return pick !== undefined && !fits(pick, c);
    })
    .map((c) => c.path);
}

export function choicesOf(
  picks: Picks,
  clashes: readonly BringBackClash[],
): BringBackChoice[] {
  return clashes.flatMap((c) => {
    const pick = picks.get(c.path);
    return pick !== undefined && fits(pick, c) ? [pick] : [];
  });
}
