// The settings page's draft and its own checks, and a held config's changes grouped for the card (O9 S7, S8, H3).
import type { ConfigChange } from "../generated/ConfigChange";
import type { ProjectConfig } from "../generated/ProjectConfig";
import {
  MAX_CHECKS,
  MAX_CHECK_NAME_CHARS,
  MAX_COMMAND_CHARS,
  MAX_CRITERIA_CHARS,
  MAX_FOLDER_CHARS,
  MAX_GATE_RETRIES,
  MAX_GLOBS,
  MAX_GLOB_CHARS,
  MAX_INSTALL_CHARS,
  MAX_TIMEOUT_MINUTES,
  MIN_TIMEOUT_MINUTES,
} from "../generated/ProjectConfigConstants";
import {
  CHECK_ATTRIBUTE_LABEL,
  ESCALATION_LABEL,
  FIELD_ERROR_COPY,
} from "./copy";

export type CheckList = "test" | "constraint";
export type GlobList =
  "testFiles" | "checkConfig" | "criticalPaths" | "copyIgnored";

export interface ConfigDraft {
  baseHash: string | null;
  base: ProjectConfig;
  config: ProjectConfig;
}

// A line at a field, keyed by the daemon's name for it, such as `test[0].command`; `missing` ones wait for a Save press.
export interface FieldProblem {
  text: string;
  missing: boolean;
}

export const CHECK_LISTS: CheckList[] = ["test", "constraint"];
export const GLOB_LISTS: GlobList[] = [
  "testFiles",
  "checkConfig",
  "criticalPaths",
  "copyIgnored",
];

const SHOWN_FIELD =
  /^(?:(test|constraint)\[(\d+)\]\.(?:name|command|folder|timeoutMinutes)|(testFiles|checkConfig|criticalPaths|copyIgnored)\[(\d+)\]|test|constraint|testFiles|checkConfig|criticalPaths|copyIgnored|criteria|install|defaultMode|gateRetries|escalation|reviewMinimum)$/;

export function sameConfig(a: ProjectConfig, b: ProjectConfig): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

function chars(text: string): number {
  return Array.from(text).length;
}

// O1 C3: a line break counts once, whether the file has LF or CRLF.
export function criteriaChars(criteria: string): number {
  return chars(criteria.replaceAll("\r\n", "\n"));
}

function lineProblem(text: string, max: number): string | null {
  if (/[\r\n]/.test(text)) {
    return FIELD_ERROR_COPY.oneLine;
  }
  return chars(text) > max ? FIELD_ERROR_COPY.tooLong(max) : null;
}

function within(n: number, min: number, max: number): boolean {
  return Number.isInteger(n) && n >= min && n <= max;
}

// S8: what the window can check without a matcher; the daemon stays the authority.
export function configProblems(
  config: ProjectConfig,
): ReadonlyMap<string, FieldProblem> {
  const out = new Map<string, FieldProblem>();
  const add = (field: string, text: string | null, missing = false) => {
    if (text !== null) {
      out.set(field, { text, missing });
    }
  };
  const names = new Set<string>();
  for (const list of CHECK_LISTS) {
    if (config[list].length > MAX_CHECKS) {
      add(list, FIELD_ERROR_COPY.tooManyChecks);
    }
    config[list].forEach((check, i) => {
      const at = `${list}[${String(i)}]`;
      if (check.name.trim() === "") {
        add(`${at}.name`, FIELD_ERROR_COPY.noName, true);
      } else {
        add(
          `${at}.name`,
          lineProblem(check.name, MAX_CHECK_NAME_CHARS) ??
            (names.has(check.name) ? FIELD_ERROR_COPY.sameName : null),
        );
        names.add(check.name);
      }
      if (check.command.trim() === "") {
        add(`${at}.command`, FIELD_ERROR_COPY.noCommand, true);
      } else {
        add(`${at}.command`, lineProblem(check.command, MAX_COMMAND_CHARS));
      }
      add(`${at}.folder`, lineProblem(check.folder, MAX_FOLDER_CHARS));
      if (
        !within(check.timeoutMinutes, MIN_TIMEOUT_MINUTES, MAX_TIMEOUT_MINUTES)
      ) {
        add(`${at}.timeoutMinutes`, FIELD_ERROR_COPY.minutes);
      }
    });
  }
  for (const list of GLOB_LISTS) {
    if (config[list].length > MAX_GLOBS) {
      add(list, FIELD_ERROR_COPY.tooManyGlobs);
    }
    config[list].forEach((glob, i) => {
      add(`${list}[${String(i)}]`, lineProblem(glob, MAX_GLOB_CHARS));
    });
  }
  if (criteriaChars(config.criteria) > MAX_CRITERIA_CHARS) {
    add("criteria", FIELD_ERROR_COPY.tooLong(MAX_CRITERIA_CHARS));
  }
  add("install", lineProblem(config.install, MAX_INSTALL_CHARS));
  if (!within(config.gateRetries, 0, MAX_GATE_RETRIES)) {
    add("gateRetries", FIELD_ERROR_COPY.retries);
  }
  return out;
}

// S8: where the page shows an `invalidConfig`'s field; `null` for none or one the page doesn't show.
export function shownField(
  field: unknown,
  config: ProjectConfig,
): string | null {
  const m = typeof field === "string" ? SHOWN_FIELD.exec(field) : null;
  if (m === null) {
    return null;
  }
  const list = (m[1] ?? m[3]) as CheckList | GlobList | undefined;
  if (list === undefined) {
    return m[0];
  }
  return Number(m[2] ?? m[4]) < config[list].length ? m[0] : list;
}

// A check's entries of one kind, or one other change, with the marks of them all (UI-1 HC5).
export interface ChangeGroup {
  first: ConfigChange;
  entries: ConfigChange[];
  loosens: boolean;
  runs: boolean;
}

interface Marks {
  loosens: boolean;
  runs: boolean;
}

const UNMARKED: Marks = { loosens: false, runs: false };
const LOOSENS: Marks = { loosens: true, runs: false };
const RUNS: Marks = { loosens: false, runs: true };

// From the loosest value to the strictest.
const STRICTNESS: Partial<Record<string, string[]>> = {
  reviewMinimum: ["auto", "approve", "inspect"],
  defaultMode: ["auto", "acceptEdits", "ask"],
};

const ESCALATIONS = Object.keys(ESCALATION_LABEL);

function checkMarks(c: ConfigChange): Marks {
  if (c.attribute === "order") {
    return UNMARKED;
  }
  const known = CHECK_ATTRIBUTE_LABEL[c.attribute ?? ""] !== undefined;
  if (typeof c.check !== "string") {
    return LOOSENS;
  }
  if (c.change === "added") {
    return { loosens: !known, runs: true };
  }
  if (c.change === "changed" && known) {
    return c.attribute === "command" || c.attribute === "folder"
      ? { loosens: true, runs: true }
      : UNMARKED;
  }
  return LOOSENS;
}

// HC5's table; anything this window doesn't know counts as able to loosen a guard.
export function changeMarks(c: ConfigChange): Marks {
  if (!["added", "removed", "changed"].includes(c.change)) {
    return LOOSENS;
  }
  const before = c.before ?? "";
  const after = c.after ?? "";
  switch (c.field) {
    case "test":
    case "constraint":
      return checkMarks(c);
    case "install":
      return after === "" ? UNMARKED : RUNS;
    case "criteria":
      return before.trim() === "" ? UNMARKED : LOOSENS;
    case "testFiles":
    case "checkConfig":
    case "criticalPaths":
      return c.change === "added" ? UNMARKED : LOOSENS;
    case "copyIgnored":
      return c.change === "removed" ? UNMARKED : LOOSENS;
    case "reviewMinimum":
    case "defaultMode": {
      const order = STRICTNESS[c.field] ?? [];
      const from = order.indexOf(before);
      const to = order.indexOf(after);
      return from < 0 || to < from ? LOOSENS : UNMARKED;
    }
    case "gateRetries":
      return UNMARKED;
    case "escalation":
      return ESCALATIONS.includes(before) && ESCALATIONS.includes(after)
        ? UNMARKED
        : LOOSENS;
    default:
      return LOOSENS;
  }
}

function groupKey(c: ConfigChange, i: number): string {
  return typeof c.check === "string" && c.attribute !== "order"
    ? JSON.stringify([c.field, c.check, c.change])
    : String(i);
}

// HC5: a check's entries stay together, marked groups come first, and each part keeps the daemon's order.
export function changeGroups(changes: ConfigChange[]): ChangeGroup[] {
  const groups = new Map<string, ChangeGroup>();
  changes.forEach((c, i) => {
    const key = groupKey(c, i);
    const { loosens, runs } = changeMarks(c);
    const known = groups.get(key);
    if (known === undefined) {
      groups.set(key, { first: c, entries: [c], loosens, runs });
    } else {
      known.entries.push(c);
      known.loosens ||= loosens;
      known.runs ||= runs;
    }
  });
  const all = [...groups.values()];
  const marked = (g: ChangeGroup) => g.loosens || g.runs;
  return [...all.filter(marked), ...all.filter((g) => !marked(g))];
}
