// The onboarding draft and its form: what the user ticked, edited and added over the project's settings, and the config Accept sends (O9 F).
import type { ProjectCheck } from "../generated/ProjectCheck";
import type { ProjectConfig } from "../generated/ProjectConfig";
import {
  DEFAULT_FOLDER,
  DEFAULT_TIMEOUT_MINUTES,
} from "../generated/ProjectConfigConstants";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import {
  CHECK_LISTS,
  type CheckList,
  GLOB_LISTS,
  type GlobList,
} from "./config";
import { FORM_COPY } from "./copy";

// A proposal and the event that holds it.
export interface OnboardingDraft {
  chatId: string;
  seq: number;
  proposal: ProjectConfigProposal;
}

export function sameDraft(a: OnboardingDraft, b: OnboardingDraft): boolean {
  return a.chatId === b.chatId && a.seq === b.seq;
}

export type TextList = GlobList | "install";

interface ItemState {
  id: string;
  suggested: boolean;
  ticked: boolean;
  edited: boolean;
}

export type CheckItem = ItemState & { list: CheckList; check: ProjectCheck };
export type TextItem = ItemState & { list: TextList; text: string };
export type FormItem = CheckItem | TextItem;

export type FormKnobs = Pick<
  ProjectConfig,
  "defaultMode" | "gateRetries" | "escalation" | "reviewMinimum"
>;

// F8: only what the user did, so a new base from Reload keeps it; `null` criteria are the base's own.
export interface FormEdits {
  items: FormItem[];
  removed: Record<string, true>;
  criteria: { text: string; asked: boolean } | null;
  knobs: Partial<FormKnobs>;
}

export interface OnboardingForm {
  projectId: string;
  returnChatId: string;
  draft: OnboardingDraft;
  base: { hash: string | null; config: ProjectConfig } | null;
  edits: FormEdits;
  added: number;
  checked: boolean;
  busy: boolean;
  reloading: boolean;
  moved: boolean;
  error: { field: string | null; text: string } | null;
}

// F3, F4, N3: every proposed item starts unticked, a check with O1 C3's folder and time limit.
export function proposedItems(p: ProjectConfigProposal): FormItem[] {
  const state = (id: string): ItemState => ({
    id,
    suggested: true,
    ticked: false,
    edited: false,
  });
  const checks = (list: CheckList): CheckItem[] =>
    p[list].map((c, i) => ({
      ...state(`${list}:${String(i)}`),
      list,
      check: {
        name: c.name,
        command: c.command,
        folder: DEFAULT_FOLDER,
        timeoutMinutes: DEFAULT_TIMEOUT_MINUTES,
      },
    }));
  const globs = (list: GlobList): TextItem[] =>
    p[list].map((text, i) => ({
      ...state(`${list}:${String(i)}`),
      list,
      text,
    }));
  return [
    ...checks("test"),
    ...checks("constraint"),
    ...globs("testFiles"),
    ...globs("checkConfig"),
    ...globs("criticalPaths"),
    ...globs("copyIgnored"),
    ...(p.install === null
      ? []
      : [
          {
            ...state("install"),
            list: "install" as const,
            text: p.install,
          },
        ]),
  ];
}

export function ownItem(list: FormItem["list"], n: number): FormItem {
  const state = {
    id: `own:${String(n)}`,
    suggested: false,
    ticked: true,
    edited: false,
  };
  return list === "test" || list === "constraint"
    ? {
        ...state,
        list,
        check: {
          name: "",
          command: "",
          folder: DEFAULT_FOLDER,
          timeoutMinutes: DEFAULT_TIMEOUT_MINUTES,
        },
      }
    : { ...state, list, text: "" };
}

export function baseKey(
  list: FormItem["list"],
  value: ProjectCheck | string,
): string {
  return `${list}|${JSON.stringify(value)}`;
}

// The base's own items still on the form, and the drafted or added ones that aren't already among them (F2, F3).
export interface FormLists {
  base: Record<CheckList, ProjectCheck[]> & Record<GlobList, string[]>;
  install: string;
  items: FormItem[];
}

export function formLists(base: ProjectConfig, edits: FormEdits): FormLists {
  const checks = (list: CheckList) =>
    base[list].filter((c) => edits.removed[baseKey(list, c)] !== true);
  const globs = (list: GlobList) =>
    base[list].filter((g) => edits.removed[baseKey(list, g)] !== true);
  const kept = {
    test: checks("test"),
    constraint: checks("constraint"),
    testFiles: globs("testFiles"),
    checkConfig: globs("checkConfig"),
    criticalPaths: globs("criticalPaths"),
    copyIgnored: globs("copyIgnored"),
  };
  const install =
    edits.removed[baseKey("install", base.install)] === true
      ? ""
      : base.install;
  const present = (item: FormItem): boolean => {
    if (!item.suggested || item.edited) {
      return false;
    }
    if ("check" in item) {
      return kept[item.list].some(
        (c) => c.name === item.check.name && c.command === item.check.command,
      );
    }
    return item.list === "install"
      ? install === item.text
      : kept[item.list].includes(item.text);
  };
  return {
    base: kept,
    install,
    items: edits.items.filter((item) => !present(item)),
  };
}

const ASKED = FORM_COPY.asked;

// F5: the tick reads as on only for the exact sentence, alone or before a line break.
export function splitCriteria(criteria: string): {
  text: string;
  asked: boolean;
} {
  if (criteria === ASKED) {
    return { text: "", asked: true };
  }
  const rest = /^(?:\r\n|\n)([^]*)$/.exec(
    criteria.startsWith(ASKED) ? criteria.slice(ASKED.length) : "",
  );
  return rest === null
    ? { text: criteria, asked: false }
    : { text: rest[1] ?? "", asked: true };
}

function joinCriteria({ text, asked }: { text: string; asked: boolean }) {
  return !asked ? text : text === "" ? ASKED : `${ASKED}\n${text}`;
}

// F8: the config Accept sends, and where each included item sits in it, in the daemon's field names.
export function formConfig(
  base: ProjectConfig,
  edits: FormEdits,
): { config: ProjectConfig; at: ReadonlyMap<string, string> } {
  const lists = formLists(base, edits);
  const at = new Map<string, string>();
  const included = lists.items.filter((item) => item.ticked);
  const checks = (list: CheckList): ProjectCheck[] => {
    const out = [...lists.base[list]];
    for (const item of included) {
      if ("check" in item && item.list === list) {
        at.set(item.id, `${list}[${String(out.length)}]`);
        out.push(item.check);
      }
    }
    return out;
  };
  const globs = (list: GlobList): string[] => {
    const out = [...lists.base[list]];
    for (const item of included) {
      if ("text" in item && item.list === list) {
        at.set(item.id, `${list}[${String(out.length)}]`);
        out.push(item.text);
      }
    }
    return out;
  };
  let install = lists.install;
  for (const item of included) {
    if ("text" in item && item.list === "install") {
      at.set(item.id, "install");
      install = item.text;
    }
  }
  const config: ProjectConfig = {
    ...base,
    ...edits.knobs,
    test: checks("test"),
    constraint: checks("constraint"),
    testFiles: globs("testFiles"),
    checkConfig: globs("checkConfig"),
    criticalPaths: globs("criticalPaths"),
    copyIgnored: globs("copyIgnored"),
    install,
    criteria:
      edits.criteria === null ? base.criteria : joinCriteria(edits.criteria),
  };
  return { config, at };
}

// DF3: whether leaving would lose anything the user did on the form, measured against how it opened and today's base.
export function formTouched(form: OnboardingForm): boolean {
  const { base, edits, draft } = form;
  const opened = new Map(
    proposedItems(draft.proposal).map((i) => [i.id, JSON.stringify(value(i))]),
  );
  if (
    edits.items.some(
      (item) =>
        item.ticked || opened.get(item.id) !== JSON.stringify(value(item)),
    )
  ) {
    return true;
  }
  if (base === null) {
    return false;
  }
  const lists = formLists(base.config, edits);
  const { config } = formConfig(base.config, edits);
  return (
    config.criteria !== base.config.criteria ||
    lists.install !== base.config.install ||
    [...CHECK_LISTS, ...GLOB_LISTS].some(
      (list) => lists.base[list].length !== base.config[list].length,
    ) ||
    (Object.keys(edits.knobs) as (keyof FormKnobs)[]).some(
      (knob) => edits.knobs[knob] !== base.config[knob],
    )
  );
}

function value(item: FormItem): ProjectCheck | string {
  return "check" in item ? item.check : item.text;
}
