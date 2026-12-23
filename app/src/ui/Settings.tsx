// A project's settings page: its checks, review, new chats and rules, edited as a draft and saved whole (O9 S).
import { useEffect, useId, useMemo, useRef } from "react";
import { AUTO_NOTICE_VERSION } from "../generated/AutoConstants";
import type { ChatMode } from "../generated/ChatMode";
import type { Escalation } from "../generated/Escalation";
import type { ProjectCheck } from "../generated/ProjectCheck";
import type { ProjectConfig } from "../generated/ProjectConfig";
import {
  DEFAULT_FOLDER,
  DEFAULT_TIMEOUT_MINUTES,
  MAX_GATE_RETRIES,
  MAX_TIMEOUT_MINUTES,
  MIN_TIMEOUT_MINUTES,
} from "../generated/ProjectConfigConstants";
import type { ReviewLevel } from "../generated/ReviewLevel";
import {
  type CheckList,
  type GlobList,
  configProblems,
  criteriaChars,
} from "../model/config";
import {
  ESCALATION_LABEL,
  MODE_LABEL,
  ONBOARDING_COPY,
  REVIEW_LABEL,
  RULES_LIST_COPY,
  SETTINGS_COPY,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { folderOf, projectPathOf } from "./Chrome";
import {
  Choice,
  FieldError,
  NumberField,
  TextField,
  useRowFocus,
} from "./Fields";
import { HeldConfig } from "./HeldConfig";
import { RulesSection } from "./RulesList";
import { CopyButton } from "./Workspace";

export type ErrorAt = (field: string) => string | null;
type Edit = (patch: Partial<ProjectConfig>) => void;

// S8: a line at a field from the window's own checks, or the daemon's `invalidConfig`; missing values wait for a Save press.
export function errorsAt(
  config: ProjectConfig | null,
  checked: boolean,
  error: { field: string | null; text: string } | null,
): ErrorAt {
  const problems = config === null ? null : configProblems(config);
  return (field) => {
    const problem = problems?.get(field);
    if (problem !== undefined && (!problem.missing || checked)) {
      return problem.text;
    }
    return error?.field === field ? error.text : null;
  };
}

function options<T extends string>(
  labels: Record<T, string>,
): { value: T; label: string }[] {
  return (Object.entries(labels) as [T, string][]).map(([value, label]) => ({
    value,
    label,
  }));
}

function moved<T>(list: T[], from: number, to: number): T[] {
  const next = [...list];
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

function Checks({
  list,
  title,
  checks,
  errorAt,
  edit,
}: {
  list: CheckList;
  title: string;
  checks: ProjectCheck[];
  errorAt: ErrorAt;
  edit: Edit;
}) {
  const [ref, focusRow] = useRowFocus();
  const put = (next: ProjectCheck[]) => {
    edit({ [list]: next });
  };
  return (
    <div className="field" ref={ref} role="group" aria-label={title}>
      <h3>{title}</h3>
      {checks.map((check, i) => {
        const at = `${list}[${String(i)}]`;
        const patch = (p: Partial<ProjectCheck>) => {
          put(checks.map((c, j) => (j === i ? { ...c, ...p } : c)));
        };
        const move = (to: number, key: string) => {
          focusRow(
            `${key}-${String(to)}`,
            `up-${String(to)}`,
            `down-${String(to)}`,
          );
          put(moved(checks, i, to));
        };
        return (
          <div key={i} className="check-row">
            <TextField
              label={SETTINGS_COPY.name}
              value={check.name}
              error={errorAt(`${at}.name`)}
              focusKey={`name-${String(i)}`}
              onChange={(name) => {
                patch({ name });
              }}
            />
            <TextField
              label={SETTINGS_COPY.command}
              value={check.command}
              error={errorAt(`${at}.command`)}
              onChange={(command) => {
                patch({ command });
              }}
            />
            <TextField
              label={SETTINGS_COPY.folder}
              value={check.folder}
              error={errorAt(`${at}.folder`)}
              onChange={(folder) => {
                patch({ folder });
              }}
            />
            <NumberField
              label={SETTINGS_COPY.minutes}
              value={check.timeoutMinutes}
              min={MIN_TIMEOUT_MINUTES}
              max={MAX_TIMEOUT_MINUTES}
              error={errorAt(`${at}.timeoutMinutes`)}
              onChange={(timeoutMinutes) => {
                patch({ timeoutMinutes });
              }}
            />
            <div className="row-buttons">
              <button
                type="button"
                className="ghost"
                data-focus={`up-${String(i)}`}
                disabled={i === 0}
                onClick={() => {
                  move(i - 1, "up");
                }}
              >
                {SETTINGS_COPY.up}
              </button>
              <button
                type="button"
                className="ghost"
                data-focus={`down-${String(i)}`}
                disabled={i === checks.length - 1}
                onClick={() => {
                  move(i + 1, "down");
                }}
              >
                {SETTINGS_COPY.down}
              </button>
              <button
                type="button"
                className="ghost"
                data-focus={`remove-${String(i)}`}
                onClick={() => {
                  focusRow(
                    `remove-${String(i)}`,
                    `remove-${String(i - 1)}`,
                    "add",
                  );
                  put(checks.filter((_, j) => j !== i));
                }}
              >
                {SETTINGS_COPY.remove}
              </button>
            </div>
          </div>
        );
      })}
      <FieldError text={errorAt(list)} />
      <button
        type="button"
        data-focus="add"
        onClick={() => {
          focusRow(`name-${String(checks.length)}`);
          put([
            ...checks,
            {
              name: "",
              command: "",
              folder: DEFAULT_FOLDER,
              timeoutMinutes: DEFAULT_TIMEOUT_MINUTES,
            },
          ]);
        }}
      >
        {SETTINGS_COPY.add}
      </button>
    </div>
  );
}

function Globs({
  list,
  title,
  help,
  globs,
  errorAt,
  edit,
}: {
  list: GlobList;
  title: string;
  help?: string;
  globs: string[];
  errorAt: ErrorAt;
  edit: Edit;
}) {
  const [ref, focusRow] = useRowFocus();
  const put = (next: string[]) => {
    edit({ [list]: next });
  };
  return (
    <div className="field" ref={ref} role="group" aria-label={title}>
      <h3>{title}</h3>
      {help !== undefined && <p className="help">{help}</p>}
      {globs.map((glob, i) => (
        <div key={i} className="glob-row">
          <TextField
            label={title}
            hideLabel
            value={glob}
            error={errorAt(`${list}[${String(i)}]`)}
            focusKey={`glob-${String(i)}`}
            onChange={(value) => {
              put(globs.map((g, j) => (j === i ? value : g)));
            }}
          />
          <button
            type="button"
            className="ghost"
            data-focus={`remove-${String(i)}`}
            onClick={() => {
              focusRow(`remove-${String(i)}`, `remove-${String(i - 1)}`, "add");
              put(globs.filter((_, j) => j !== i));
            }}
          >
            {SETTINGS_COPY.remove}
          </button>
        </div>
      ))}
      <FieldError text={errorAt(list)} />
      <button
        type="button"
        data-focus="add"
        onClick={() => {
          focusRow(`glob-${String(globs.length)}`);
          put([...globs, ""]);
        }}
      >
        {SETTINGS_COPY.add}
      </button>
    </div>
  );
}

// S5, S6, N6: Auto shows when it can be picked, or while the file or the draft holds it.
export function DefaultMode({
  store,
  projectId,
  value,
  inFile,
  error,
}: {
  store: AppStore;
  projectId: string;
  value: ChatMode;
  inFile: boolean;
  error: string | null;
}) {
  const off = useAppState(store, (s) => s.autoAvailability === "off");
  const accepted = useAppState(
    store,
    (s) => s.noticeAcks[projectId] === AUTO_NOTICE_VERSION,
  );
  const auto = value === "auto";
  const choices: { value: ChatMode; label: string; disabled?: boolean }[] = [
    { value: "ask", label: MODE_LABEL.ask },
    { value: "acceptEdits", label: MODE_LABEL.acceptEdits },
  ];
  if (!off || auto || inFile) {
    choices.push({ value: "auto", label: MODE_LABEL.auto, disabled: off });
  }
  return (
    <>
      <Choice
        label={SETTINGS_COPY.defaultMode}
        options={choices}
        value={value}
        error={error}
        onPick={(mode) => {
          store.pickDefaultMode(projectId, mode);
        }}
      />
      {auto && off && <p className="help">{SETTINGS_COPY.autoOff}</p>}
      {auto && !off && !accepted && (
        <p className="help">
          {SETTINGS_COPY.autoNotice}{" "}
          <button
            type="button"
            onClick={() => {
              store.openProjectNotice(projectId, false);
            }}
          >
            {SETTINGS_COPY.readNotice}
          </button>
        </p>
      )}
    </>
  );
}

export function RetriesField({
  value,
  error,
  onChange,
}: {
  value: number;
  error: string | null;
  onChange: (value: number) => void;
}) {
  return (
    <>
      <NumberField
        label={SETTINGS_COPY.gateRetries}
        value={value}
        min={0}
        max={MAX_GATE_RETRIES}
        error={error}
        onChange={onChange}
      />
      <p className="help">{SETTINGS_COPY.retriesHelp}</p>
    </>
  );
}

export function EscalationField({
  value,
  error,
  onPick,
}: {
  value: Escalation;
  error: string | null;
  onPick: (value: Escalation) => void;
}) {
  return (
    <Choice
      label={SETTINGS_COPY.escalation}
      options={options(ESCALATION_LABEL)}
      value={value}
      error={error}
      onPick={onPick}
    />
  );
}

export function ReviewField({
  value,
  error,
  onPick,
}: {
  value: ReviewLevel;
  error: string | null;
  onPick: (value: ReviewLevel) => void;
}) {
  return (
    <>
      <Choice
        label={SETTINGS_COPY.reviewMinimum}
        options={options(REVIEW_LABEL)}
        value={value}
        error={error}
        onPick={onPick}
      />
      <p className="help">{SETTINGS_COPY.reviewHelp}</p>
    </>
  );
}

// S13: another run over the same project; its new chat opens.
function RunAgain({
  store,
  projectId,
  folder,
}: {
  store: AppStore;
  projectId: string;
  folder: string;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const call = useAppState(store, () => store.onboardingCall(projectId));
  return (
    <div className="field">
      <button
        type="button"
        disabled={!connected || call.busy}
        onClick={() => {
          void store.startOnboarding(projectId, folder);
        }}
      >
        {ONBOARDING_COPY.again}
      </button>
      <FieldError text={call.error} />
      <p className="help">{ONBOARDING_COPY.againHelp}</p>
    </div>
  );
}

function ConfigFields({
  store,
  projectId,
  config,
  errorAt,
}: {
  store: AppStore;
  projectId: string;
  config: ProjectConfig;
  errorAt: ErrorAt;
}) {
  const edit: Edit = (patch) => {
    store.editConfig(projectId, (c) => ({ ...c, ...patch }));
  };
  const autoInFile = useAppState(
    store,
    (s) =>
      (s.configDrafts[projectId]?.base ?? s.projectConfigs[projectId]?.config)
        ?.defaultMode === "auto",
  );
  return (
    <>
      <section>
        <h2 data-section="checks" tabIndex={-1}>
          {SETTINGS_COPY.checks}
        </h2>
        <Checks
          list="test"
          title={SETTINGS_COPY.tests}
          checks={config.test}
          errorAt={errorAt}
          edit={edit}
        />
        <Checks
          list="constraint"
          title={SETTINGS_COPY.constraints}
          checks={config.constraint}
          errorAt={errorAt}
          edit={edit}
        />
        <RetriesField
          value={config.gateRetries}
          error={errorAt("gateRetries")}
          onChange={(gateRetries) => {
            edit({ gateRetries });
          }}
        />
        <EscalationField
          value={config.escalation}
          error={errorAt("escalation")}
          onPick={(escalation) => {
            edit({ escalation });
          }}
        />
        <TextField
          label={SETTINGS_COPY.criteria}
          oneLine={false}
          value={config.criteria}
          error={errorAt("criteria")}
          onChange={(criteria) => {
            edit({ criteria });
          }}
        />
        <p className="help count">
          {SETTINGS_COPY.criteriaCount(criteriaChars(config.criteria))}
        </p>
        <p className="help">{SETTINGS_COPY.criteriaHelp}</p>
        <Globs
          list="testFiles"
          title={SETTINGS_COPY.testFiles}
          globs={config.testFiles}
          errorAt={errorAt}
          edit={edit}
        />
        <Globs
          list="checkConfig"
          title={SETTINGS_COPY.checkConfig}
          globs={config.checkConfig}
          errorAt={errorAt}
          edit={edit}
        />
        <p className="help">{SETTINGS_COPY.surfaceHelp}</p>
        {config.testFiles.length === 0 && config.checkConfig.length === 0 && (
          <p className="help">{SETTINGS_COPY.surfaceEmpty}</p>
        )}
      </section>
      <section>
        <h2 data-section="review" tabIndex={-1}>
          {SETTINGS_COPY.review}
        </h2>
        <Globs
          list="criticalPaths"
          title={SETTINGS_COPY.criticalPaths}
          help={SETTINGS_COPY.criticalHelp}
          globs={config.criticalPaths}
          errorAt={errorAt}
          edit={edit}
        />
        <ReviewField
          value={config.reviewMinimum}
          error={errorAt("reviewMinimum")}
          onPick={(reviewMinimum) => {
            edit({ reviewMinimum });
          }}
        />
      </section>
      <section>
        <h2 data-section="newChats" tabIndex={-1}>
          {SETTINGS_COPY.newChats}
        </h2>
        <DefaultMode
          store={store}
          projectId={projectId}
          value={config.defaultMode}
          inFile={autoInFile}
          error={errorAt("defaultMode")}
        />
        <TextField
          label={SETTINGS_COPY.install}
          value={config.install}
          error={errorAt("install")}
          onChange={(install) => {
            edit({ install });
          }}
        />
        <p className="help">{SETTINGS_COPY.installHelp}</p>
        <Globs
          list="copyIgnored"
          title={SETTINGS_COPY.copyIgnored}
          help={SETTINGS_COPY.copyIgnoredHelp}
          globs={config.copyIgnored}
          errorAt={errorAt}
          edit={edit}
        />
      </section>
    </>
  );
}

function SaveBar({
  store,
  projectId,
  onBlocked,
}: {
  store: AppStore;
  projectId: string;
  onBlocked: () => void;
}) {
  const draft = useAppState(store, (s) => s.configDrafts[projectId]);
  const status = useAppState(store, (s) => s.projectConfigs[projectId]?.status);
  const form = useAppState(store, () => store.configForm(projectId));
  const connected = useAppState(store, (s) => s.connection === "connected");
  const ok = status?.state === "ok";
  const stale =
    draft !== undefined &&
    !form.saving &&
    ok &&
    (form.moved || status.hash !== draft.baseHash);
  const canSave = connected && draft !== undefined && ok && !form.saving;
  const save = () => {
    void store.saveConfig(projectId).then((passed) => {
      if (!passed) {
        onBlocked();
      }
    });
  };
  const latest = useRef({ canSave, save });
  latest.current = { canSave, save };
  // UI-1 SP4: Ctrl+S does what Save does.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key.toLowerCase() === "s" &&
        e.ctrlKey &&
        !e.altKey &&
        !e.shiftKey &&
        !e.metaKey &&
        !e.repeat &&
        !e.isComposing &&
        latest.current.canSave &&
        document.querySelector("dialog[open]") === null
      ) {
        latest.current.save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, []);
  return (
    <footer className="save-bar">
      <div className="save-bar-inner">
        {stale && (
          <div className="help">
            {SETTINGS_COPY.moved}{" "}
            <button
              type="button"
              disabled={!connected || form.reloading}
              onClick={() => {
                store.reloadConfig(projectId);
              }}
            >
              {SETTINGS_COPY.reload}
            </button>
          </div>
        )}
        {form.error?.field === null && <FieldError text={form.error.text} />}
        <div className="actions">
          <button
            type="button"
            className="primary"
            disabled={!canSave}
            onClick={save}
          >
            {SETTINGS_COPY.save}
          </button>
          <button
            type="button"
            className="ghost"
            disabled={draft === undefined || form.saving}
            onClick={() => {
              store.discardConfig(projectId);
            }}
          >
            {SETTINGS_COPY.discard}
          </button>
          <span className="help" role="status">
            {draft !== undefined
              ? SETTINGS_COPY.unsaved
              : form.saved
                ? SETTINGS_COPY.saved
                : ""}
          </span>
        </div>
      </div>
    </footer>
  );
}

// A field that takes typed text keeps Esc to itself (UI-1 SP2).
const TYPING = 'textarea, input:not([type="checkbox"], [type="radio"])';

// UI-1 SP5: a press brings a section's heading into view and focuses it.
function SectionLinks({
  sections,
  labelledBy,
  page,
}: {
  sections: { id: string; label: string }[];
  labelledBy: string;
  page: React.RefObject<HTMLElement | null>;
}) {
  return (
    <nav className="section-links" aria-labelledby={labelledBy}>
      {sections.map(({ id, label }) => (
        <button
          key={id}
          type="button"
          role="link"
          className="link"
          onClick={() => {
            const heading = page.current?.querySelector<HTMLElement>(
              `[data-section="${id}"]`,
            );
            heading?.focus({ preventScroll: true });
            heading?.scrollIntoView({ block: "start" });
          }}
        >
          {label}
        </button>
      ))}
    </nav>
  );
}

export function SettingsPage({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const name = useAppState(store, () => folderOf(store, projectId));
  const path = useAppState(store, () => projectPathOf(store, projectId));
  const entry = useAppState(store, (s) => s.projectConfigs[projectId]);
  const draft = useAppState(store, (s) => s.configDrafts[projectId]);
  const form = useAppState(store, () => store.configForm(projectId));
  const heading = useRef<HTMLHeadingElement>(null);
  const page = useRef<HTMLElement>(null);
  useEffect(() => {
    heading.current?.focus();
  }, []);
  const titleId = useId();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key === "Escape" &&
        !e.repeat &&
        !e.isComposing &&
        !e.ctrlKey &&
        !e.altKey &&
        !e.shiftKey &&
        !e.metaKey &&
        document.querySelector("dialog[open]") === null &&
        document.activeElement?.matches(TYPING) !== true
      ) {
        store.leaveSettings();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);
  const status = entry?.status;
  const readable = status?.state !== "unreadable";
  const config = readable ? (draft?.config ?? entry?.config ?? null) : null;
  const errorAt = useMemo(
    () => errorsAt(config, form.checked, form.error),
    [config, form.checked, form.error],
  );
  return (
    <section className="settings" ref={page}>
      <header className="settings-head">
        <div className="settings-head-inner">
          <button
            type="button"
            className="ghost back"
            onClick={() => {
              store.leaveSettings();
            }}
          >
            {SETTINGS_COPY.back}
          </button>
          <h1 id={titleId} ref={heading} tabIndex={-1}>
            {SETTINGS_COPY.title}
            <Escaped text={name} />
          </h1>
          {path !== null && (
            <div className="mono">
              <Escaped text={path} />
            </div>
          )}
          <SectionLinks
            labelledBy={titleId}
            page={page}
            sections={[
              ...(config === null
                ? []
                : [
                    { id: "checks", label: SETTINGS_COPY.checks },
                    { id: "review", label: SETTINGS_COPY.review },
                    { id: "newChats", label: SETTINGS_COPY.newChats },
                  ]),
              { id: "rules", label: RULES_LIST_COPY.title },
            ]}
          />
        </div>
      </header>
      <div className="settings-body">
        <div className="settings-inner">
          <HeldConfig store={store} projectId={projectId} />
          {!readable && draft !== undefined && (
            <p className="help">{SETTINGS_COPY.unsaved}</p>
          )}
          <FieldError text={form.loadError} />
          {config !== null && (
            <ConfigFields
              store={store}
              projectId={projectId}
              config={config}
              errorAt={errorAt}
            />
          )}
          <RulesSection store={store} projectId={projectId} />
          {path !== null && (
            <RunAgain store={store} projectId={projectId} folder={path} />
          )}
          {status !== undefined && (
            <div className="settings-file help">
              <div>
                {SETTINGS_COPY.file}
                <code>
                  <Escaped text={status.file} />
                </code>
                <CopyButton text={status.file} />
              </div>
              {status.unknownKeys.length > 0 && (
                <div>
                  {SETTINGS_COPY.unknownKeys}
                  <code>
                    <Escaped text={status.unknownKeys.join(", ")} />
                  </code>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
      {config !== null && (
        <SaveBar
          store={store}
          projectId={projectId}
          onBlocked={() => {
            page.current
              ?.querySelector<HTMLElement>('[aria-invalid="true"]')
              ?.focus();
          }}
        />
      )}
    </section>
  );
}
