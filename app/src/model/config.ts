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
import { FIELD_ERROR_COPY } from "./copy";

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

const CHECK_LISTS: CheckList[] = ["test", "constraint"];
const GLOB_LISTS: GlobList[] = [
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

// An added or removed check comes as one entry per attribute (O1 H6), so the card shows them as one line.
export interface ChangeLine {
  first: ConfigChange;
  attributes: ConfigChange[];
}

export function changeLines(changes: ConfigChange[]): ChangeLine[] {
  const lines: ChangeLine[] = [];
  for (const c of changes) {
    const wholeCheck =
      typeof c.check === "string" && c.change !== "changed" ? c : null;
    const last = lines[lines.length - 1];
    if (
      wholeCheck !== null &&
      last !== undefined &&
      last.attributes.length > 0 &&
      last.first.field === c.field &&
      last.first.check === c.check &&
      last.first.change === c.change
    ) {
      last.attributes.push(c);
    } else {
      lines.push({ first: c, attributes: wholeCheck === null ? [] : [c] });
    }
  }
  return lines;
}
