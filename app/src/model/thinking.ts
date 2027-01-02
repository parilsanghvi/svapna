// How hard a chat's model thinks: the user's pick for the chat, and the level in use on its model now (B5 TL1, TL4).
import type { ModelThinking } from "../generated/ModelThinking";

const ORDER = ["minimal", "low", "medium", "high", "xhigh", "max"];

const SHOWN: Partial<Record<string, string>> = { xhigh: "extra high" };

export const THINKING_COPY = {
  title: "Thinking",
  usual: "default",
  note: "Higher thinks longer and costs more. After a change, the next answer costs more too, because the model reads the whole chat anew.",
  next: "The next step thinks at the new level.",
  failed: "The thinking level couldn't be changed.",
  dropped:
    "The connection dropped before svapna confirmed the new thinking level. Check it once svapna is connected again.",
  tip: (model: string, level: string) => `${model}, thinking: ${level}`,
};

export const levelName = (level: string): string => SHOWN[level] ?? level;

export const thinkingOf = (
  all: readonly ModelThinking[],
  model: string | null,
): ModelThinking | null => all.find((t) => t.model === model) ?? null;

// The same rule as the daemon's `level_of`: the pick, else the highest level below it, else the default.
export function levelInUse(of: ModelThinking, pick: string | null): string {
  const picked = pick === null ? -1 : ORDER.indexOf(pick);
  const fits = (level: string) => {
    const at = ORDER.indexOf(level);
    return at !== -1 && at <= picked;
  };
  return of.levels.findLast(fits) ?? of.defaultLevel;
}
