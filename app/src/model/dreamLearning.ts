// One thing a night learned: its state in words, and the parts that must be on screen before Accept works (V2.5 D10b DP3, NT3).
import type { DreamItem } from "../generated/DreamItem";
import type { DreamLearning } from "../generated/DreamLearning";
import type { DreamOutcome } from "../generated/DreamOutcome";
import { DREAM_COPY, type DreamKey, counted, say } from "./dreamCopy";
import { dayOf } from "./dreamNote";
import type { DreamVisit, Shown } from "./dreams";
import type { Words } from "./memoryCopy";

const WAITS_DAYS = 30;

const OF_MEMORIES: readonly DreamOutcome[] = [
  "live",
  "benched",
  "needsYou",
  "hidden",
];

export function ofRun(one: DreamLearning, commit: string | null): Shown {
  const isMemory =
    one.now === "live" ||
    one.now === "benched" ||
    ((one.now === "rejected" || one.now === "deleted") &&
      OF_MEMORIES.includes(one.outcome));
  return { ...one, commit, isMemory };
}

export function ofItem(
  { state, outcome, ...one }: DreamItem,
  commit: string | null,
): Shown {
  return {
    ...one,
    now: state === "rejectedByUser" ? "rejected" : state,
    outcome: outcome ?? "notYet",
    commit,
    isMemory: state === "benched",
  };
}

// DP2, DP3: what it is now; `wasHeld` when this page saw it wait for the user.
const inSentence = (key: DreamKey): string =>
  DREAM_COPY[key].charAt(0).toLowerCase() + DREAM_COPY[key].slice(1);

export function nowKey(
  one: Pick<DreamLearning, "now" | "held" | "outcome">,
  wasHeld = false,
): DreamKey {
  if (one.now !== "benched") {
    return `DP3.now.${one.now}`;
  }
  return one.held
    ? "DP3.now.needsYou"
    : wasHeld || one.outcome === "needsYou"
      ? "DP3.now.accepted"
      : "DP3.now.benched";
}

// DP2: the outcome of that night, and what became of it since.
export function outcomeWords(one: DreamLearning): Words {
  const same: Partial<Record<DreamOutcome, boolean>> = {
    live: one.now === "live",
    benched: one.now === "benched",
    needsYou: one.now === "benched" && one.held,
    notYet: one.now === "open",
    refused: one.now === "refused",
    dropped: one.now === "deleted",
    deleted: one.now === "deleted",
    hidden: one.now === "benched",
  };
  const isPast = one.outcome === "needsYou" && !one.held;
  const outcome: DreamKey = isPast
    ? "DP2.out.needsYou.past"
    : `DP2.out.${one.outcome}`;
  return same[one.outcome] === true
    ? say(outcome)
    : say("DP2.since", DREAM_COPY[outcome], inSentence(nowKey(one)));
}

export function reasonWords(one: Shown): Words {
  const { reason, title } = one;
  if (one.held) {
    return say("NT3.why");
  }
  const own = `DP3.reason.${reason ?? ""}`;
  const gone = `NT2.gone.${reason ?? ""}`;
  return own in DREAM_COPY
    ? say(own as DreamKey)
    : gone in DREAM_COPY
      ? say(
          gone as DreamKey,
          title === null ? DREAM_COPY["NT2.untitled"] : { title },
        )
      : say("DP3.reason.other");
}

export function sourceKey(origin: string): DreamKey {
  switch (origin) {
    case "userTyped":
      return "DP3.typed";
    case "userReply":
      return "DP3.answered";
    case "userPasted":
      return "DP3.pasted";
    case "repo":
      return "DP3.repo";
    case "harnessFact":
      return "DP3.svapnaSaw";
    default:
      return "DP3.otherSource";
  }
}

// NT3: when it starts, when svapna drops it, and what it may do.
export function decideLines(one: Shown): Words[] {
  const { daysLeft, day } = one;
  const last = day === undefined ? null : dayOf(day);
  last?.setDate(last.getDate() + WAITS_DAYS);
  return [
    ...(daysLeft === undefined ? [] : [counted("NT3.starts", daysLeft)]),
    ...(last === null
      ? []
      : [
          say(
            "NT3.expires",
            last.toLocaleDateString(undefined, { dateStyle: "medium" }),
          ),
        ]),
    say("NT3.allowRules"),
  ];
}

export interface Parts {
  title: string | null;
  summary: string | null;
  openWhen: string | null;
  body: string | null;
  sources: string[];
  decide: string;
}

// A part is all that it shows, so a change of any of it makes a new one; the same words twice are two parts.
export function partsOf(one: Shown): Parts {
  const part = (name: string, text: string | null | undefined) =>
    text == null ? null : `${name}:${text}`;
  const times = new Map<string, number>();
  return {
    title: part("title", one.title),
    summary: part("summary", one.summary),
    openWhen: part("openWhen", one.openWhen),
    body: part("body", one.body),
    sources: one.sources.map((source) => {
      const { origin, day, chat, text, question = null } = source;
      const own = JSON.stringify([origin, day, chat, text, question]);
      const n = (times.get(own) ?? 0) + 1;
      times.set(own, n);
      return `source:${String(n)}:${own}`;
    }),
    decide: `decide:${JSON.stringify([one.daysLeft ?? null, one.day ?? null])}`,
  };
}

// How many parts are still to come on screen; one that svapna can't show never comes.
export function missingParts({ learning, seen }: DreamVisit): number {
  if (learning === null) {
    return 1;
  }
  const { title, summary, openWhen, body, sources, decide } = partsOf(learning);
  return [title, summary, openWhen, body, decide, ...sources].filter(
    (key) => key === null || !seen.has(key),
  ).length;
}

export const canReject = (one: Shown): boolean =>
  one.kind !== "index" && ["live", "benched", "open"].includes(one.now);
