// The form over an onboarding draft: nothing is accepted until the user ticks it, and Accept sends the values shown (O9 F).
import { useEffect, useMemo, useRef, useState } from "react";
import type { ProjectCheck } from "../generated/ProjectCheck";
import {
  MAX_TIMEOUT_MINUTES,
  MIN_TIMEOUT_MINUTES,
} from "../generated/ProjectConfigConstants";
import type { CheckList, GlobList } from "../model/config";
import { criteriaChars } from "../model/config";
import { FORM_COPY, SETTINGS_COPY, shellCopy } from "../model/copy";
import {
  type CheckItem,
  type FormEdits,
  type FormItem,
  type FormLists,
  type OnboardingForm,
  type TextItem,
  type TextList,
  baseKey,
  formConfig,
  formLists,
  formTouched,
  ownItem,
  splitCriteria,
} from "../model/onboarding";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { folderOf } from "./Chrome";
import { Confirm } from "./Confirm";
import { FieldError, NumberField, TextField, useRowFocus } from "./Fields";
import { HeldConfigLine } from "./HeldConfig";
import {
  DefaultMode,
  type ErrorAt,
  EscalationField,
  RetriesField,
  ReviewField,
  errorsAt,
} from "./Settings";

type EditForm = (edit: (edits: FormEdits, next: number) => FormEdits) => void;

interface ListProps {
  lists: FormLists;
  at: ReadonlyMap<string, string>;
  errorAt: ErrorAt;
  edit: EditForm;
}

function patchItem(edits: FormEdits, item: FormItem): FormEdits {
  return {
    ...edits,
    items: edits.items.map((i) => (i.id === item.id ? item : i)),
  };
}

function dropItem(edits: FormEdits, id: string): FormEdits {
  return { ...edits, items: edits.items.filter((i) => i.id !== id) };
}

function CheckText({ check }: { check: ProjectCheck }) {
  return (
    <span className="draft-text">
      <span>
        <Escaped text={check.name} oneLine />
      </span>
      <code>
        <Escaped text={check.command} oneLine />
      </code>
      <span className="help">
        {SETTINGS_COPY.folder}{" "}
        <code>
          <Escaped text={check.folder} oneLine />
        </code>
        {" · "}
        {SETTINGS_COPY.minutes} {String(check.timeoutMinutes)}
      </span>
    </span>
  );
}

function PlainText({ text }: { text: string }) {
  return (
    <span className="draft-text">
      <code>
        <Escaped text={text} oneLine />
      </code>
    </span>
  );
}

// F3: a drafted item shows verbatim with its own tick and opens to edit; one the user added is always open.
function ItemRow({
  item,
  text,
  invalid,
  onTick,
  onRemove,
  children,
}: {
  item: FormItem;
  text: React.ReactNode;
  invalid: boolean;
  onTick: () => void;
  onRemove: () => void;
  children: React.ReactNode;
}) {
  const [editing, setEditing] = useState(false);
  if (!item.suggested) {
    return (
      <div className="check-row draft-own">
        {children}
        <div className="row-buttons">
          <button
            type="button"
            className="ghost"
            data-focus={`remove-${item.id}`}
            onClick={onRemove}
          >
            {FORM_COPY.remove}
          </button>
        </div>
      </div>
    );
  }
  const open = editing || invalid;
  return (
    <div className="draft-item">
      <div className="draft-line">
        <label>
          <input type="checkbox" checked={item.ticked} onChange={onTick} />
          {text}
        </label>
        <span className="help">{FORM_COPY.suggested}</span>
        <button
          type="button"
          className="ghost"
          data-focus="edit"
          aria-expanded={open}
          onClick={() => {
            setEditing(!open);
          }}
        >
          {FORM_COPY.edit}
        </button>
      </div>
      {open && (
        <div
          className="draft-fields"
          onChange={() => {
            setEditing(true);
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
}

function BaseRow({
  text,
  error,
  onRemove,
}: {
  text: React.ReactNode;
  error: string | null;
  onRemove: () => void;
}) {
  return (
    <div className="draft-item">
      <div className="draft-line">
        {text}
        <button type="button" className="ghost" onClick={onRemove}>
          {FORM_COPY.remove}
        </button>
      </div>
      <FieldError text={error} />
    </div>
  );
}

function CheckFields({
  item,
  at,
  errorAt,
  onEdit,
}: {
  item: CheckItem;
  at: string | undefined;
  errorAt: ErrorAt;
  onEdit: (check: ProjectCheck) => void;
}) {
  const { check } = item;
  const error = (attribute: string) =>
    at === undefined ? null : errorAt(`${at}.${attribute}`);
  return (
    <>
      <TextField
        label={SETTINGS_COPY.name}
        value={check.name}
        error={error("name")}
        focusKey={`first-${item.id}`}
        onChange={(name) => {
          onEdit({ ...check, name });
        }}
      />
      <TextField
        label={SETTINGS_COPY.command}
        value={check.command}
        error={error("command")}
        onChange={(command) => {
          onEdit({ ...check, command });
        }}
      />
      <TextField
        label={SETTINGS_COPY.folder}
        value={check.folder}
        error={error("folder")}
        onChange={(folder) => {
          onEdit({ ...check, folder });
        }}
      />
      <NumberField
        label={SETTINGS_COPY.minutes}
        value={check.timeoutMinutes}
        min={MIN_TIMEOUT_MINUTES}
        max={MAX_TIMEOUT_MINUTES}
        error={error("timeoutMinutes")}
        onChange={(timeoutMinutes) => {
          onEdit({ ...check, timeoutMinutes });
        }}
      />
    </>
  );
}

const CHECK_ATTRIBUTES = ["name", "command", "folder", "timeoutMinutes"];

function AddOwn({
  list,
  edit,
  focus,
}: {
  list: FormItem["list"];
  edit: EditForm;
  focus: (...keys: string[]) => void;
}) {
  return (
    <button
      type="button"
      data-focus="add"
      onClick={() => {
        edit((edits, next) => {
          const item = ownItem(list, next);
          focus(`first-${item.id}`);
          return { ...edits, items: [...edits.items, item] };
        });
      }}
    >
      {FORM_COPY.own}
    </button>
  );
}

function removeBase(
  edits: FormEdits,
  list: FormItem["list"],
  value: ProjectCheck | string,
): FormEdits {
  return {
    ...edits,
    removed: { ...edits.removed, [baseKey(list, value)]: true },
  };
}

function DraftChecks({
  list,
  title,
  lists,
  at,
  errorAt,
  edit,
}: ListProps & { list: CheckList; title: string }) {
  const [ref, focus] = useRowFocus();
  const items = lists.items.filter(
    (item): item is CheckItem => item.list === list,
  );
  return (
    <div className="field" ref={ref} role="group" aria-label={title}>
      <h3>{title}</h3>
      {lists.base[list].map((check, i) => (
        <BaseRow
          key={`base:${String(i)}`}
          text={<CheckText check={check} />}
          error={
            CHECK_ATTRIBUTES.map((a) =>
              errorAt(`${list}[${String(i)}].${a}`),
            ).find((e) => e !== null) ?? null
          }
          onRemove={() => {
            focus("add");
            edit((edits) => removeBase(edits, list, check));
          }}
        />
      ))}
      {items.map((item) => {
        const where = at.get(item.id);
        return (
          <ItemRow
            key={item.id}
            item={item}
            text={<CheckText check={item.check} />}
            invalid={
              where !== undefined &&
              CHECK_ATTRIBUTES.some((a) => errorAt(`${where}.${a}`) !== null)
            }
            onTick={() => {
              edit((edits) =>
                patchItem(edits, { ...item, ticked: !item.ticked }),
              );
            }}
            onRemove={() => {
              focus("add");
              edit((edits) => dropItem(edits, item.id));
            }}
          >
            <CheckFields
              item={item}
              at={where}
              errorAt={errorAt}
              onEdit={(check) => {
                edit((edits) =>
                  patchItem(edits, { ...item, check, edited: true }),
                );
              }}
            />
          </ItemRow>
        );
      })}
      <FieldError text={errorAt(list)} />
      <AddOwn list={list} edit={edit} focus={focus} />
    </div>
  );
}

// UI-1 DF1: ticks a list's suggestions, or unticks them once all are ticked, and nothing else.
function TickAll({ items, edit }: { items: TextItem[]; edit: EditForm }) {
  const suggested = items.filter((item) => item.suggested);
  if (suggested.length < 2) {
    return null;
  }
  const all = suggested.every((item) => item.ticked);
  const ids = new Set(suggested.map((item) => item.id));
  return (
    <button
      type="button"
      className="ghost"
      onClick={() => {
        edit((edits) => ({
          ...edits,
          items: edits.items.map((item) =>
            ids.has(item.id) ? { ...item, ticked: !all } : item,
          ),
        }));
      }}
    >
      {all ? FORM_COPY.untickAll : FORM_COPY.tickAll}
    </button>
  );
}

const TICK_ALL: TextList[] = ["testFiles", "checkConfig", "criticalPaths"];

// The install command is one value, so the form adds the user's own only where none was drafted.
function DraftTexts({
  list,
  title,
  help,
  lists,
  at,
  errorAt,
  edit,
}: ListProps & { list: TextList; title: string; help?: string | undefined }) {
  const [ref, focus] = useRowFocus();
  const items = lists.items.filter(
    (item): item is TextItem => item.list === list,
  );
  const base =
    list !== "install"
      ? lists.base[list]
      : lists.install === ""
        ? []
        : [lists.install];
  return (
    <div className="field" ref={ref} role="group" aria-label={title}>
      <div className="field-head">
        <h3>{title}</h3>
        {TICK_ALL.includes(list) && <TickAll items={items} edit={edit} />}
      </div>
      {help !== undefined && <p className="help">{help}</p>}
      {base.map((text, i) => (
        <BaseRow
          key={`base:${String(i)}`}
          text={<PlainText text={text} />}
          error={list === "install" ? null : errorAt(`${list}[${String(i)}]`)}
          onRemove={() => {
            focus("add", "edit");
            edit((edits) => removeBase(edits, list, text));
          }}
        />
      ))}
      {items.map((item) => {
        const where = at.get(item.id);
        const error = where === undefined ? null : errorAt(where);
        return (
          <ItemRow
            key={item.id}
            item={item}
            text={<PlainText text={item.text} />}
            invalid={error !== null}
            onTick={() => {
              edit((edits) =>
                patchItem(edits, { ...item, ticked: !item.ticked }),
              );
            }}
            onRemove={() => {
              focus("add");
              edit((edits) => dropItem(edits, item.id));
            }}
          >
            <TextField
              label={title}
              hideLabel
              value={item.text}
              error={error}
              focusKey={`first-${item.id}`}
              onChange={(text) => {
                edit((edits) =>
                  patchItem(edits, { ...item, text, edited: true }),
                );
              }}
            />
          </ItemRow>
        );
      })}
      {list !== "install" && <FieldError text={errorAt(list)} />}
      {(list !== "install" || items.length + base.length === 0) && (
        <AddOwn list={list} edit={edit} focus={focus} />
      )}
    </div>
  );
}

function DraftFields({
  store,
  form,
  base,
}: {
  store: AppStore;
  form: OnboardingForm;
  base: NonNullable<OnboardingForm["base"]>;
}) {
  const shell = useAppState(store, (s) => s.shell);
  const [more, setMore] = useState(false);
  const { projectId, edits, checked, error } = form;
  const { lists, config, at } = useMemo(
    () => ({
      lists: formLists(base.config, edits),
      ...formConfig(base.config, edits),
    }),
    [base, edits],
  );
  const errorAt = useMemo(
    () => errorsAt(config, checked, error),
    [config, checked, error],
  );
  const edit: EditForm = (f) => {
    store.editDraftForm(f);
  };
  const setKnob = (knobs: FormEdits["knobs"]) => {
    setMore(true);
    edit((e) => ({ ...e, knobs: { ...e.knobs, ...knobs } }));
  };
  const criteria = edits.criteria ?? splitCriteria(base.config.criteria);
  const moreOpen =
    more ||
    ["defaultMode", "gateRetries", "escalation", "reviewMinimum"].some(
      (field) => errorAt(field) !== null,
    );
  const props: ListProps = { lists, at, errorAt, edit };
  const globs = (list: GlobList, title: string, help?: string) => (
    <DraftTexts {...props} list={list} title={title} help={help} />
  );
  return (
    <>
      <section>
        <h2>{SETTINGS_COPY.checks}</h2>
        <p className="help">{shellCopy(shell)}</p>
        <p className="help">{FORM_COPY.runsCode}</p>
        <DraftChecks {...props} list="test" title={SETTINGS_COPY.tests} />
        <DraftChecks
          {...props}
          list="constraint"
          title={SETTINGS_COPY.constraints}
        />
        <TextField
          label={SETTINGS_COPY.criteria}
          oneLine={false}
          value={criteria.text}
          error={errorAt("criteria")}
          onChange={(text) => {
            edit((e) => ({ ...e, criteria: { ...criteria, text } }));
          }}
        />
        <p className="help count">
          {SETTINGS_COPY.criteriaCount(criteriaChars(config.criteria))}
        </p>
        <label className="tick">
          <input
            type="checkbox"
            checked={criteria.asked}
            onChange={() => {
              edit((e) => ({
                ...e,
                criteria: { ...criteria, asked: !criteria.asked },
              }));
            }}
          />
          {FORM_COPY.asked}
        </label>
        {config.criteria.trim() === "" && (
          <p className="help">{FORM_COPY.noCriteria}</p>
        )}
        {globs("testFiles", SETTINGS_COPY.testFiles)}
        {globs("checkConfig", SETTINGS_COPY.checkConfig)}
        <p className="help">{SETTINGS_COPY.surfaceHelp}</p>
        {config.testFiles.length === 0 && config.checkConfig.length === 0 && (
          <p className="help">{SETTINGS_COPY.surfaceEmpty}</p>
        )}
      </section>
      <section>
        <h2>{SETTINGS_COPY.review}</h2>
        {globs(
          "criticalPaths",
          SETTINGS_COPY.criticalPaths,
          SETTINGS_COPY.criticalHelp,
        )}
      </section>
      <section>
        <h2>{SETTINGS_COPY.newChats}</h2>
        <DraftTexts {...props} list="install" title={SETTINGS_COPY.install} />
        {config.install.trim() !== "" && (
          <p className="help">{SETTINGS_COPY.installHelp}</p>
        )}
        {globs(
          "copyIgnored",
          SETTINGS_COPY.copyIgnored,
          SETTINGS_COPY.copyIgnoredHelp,
        )}
      </section>
      <section>
        <button
          type="button"
          className="ghost draft-more-toggle"
          aria-expanded={moreOpen}
          onClick={() => {
            setMore(!moreOpen);
          }}
        >
          <span aria-hidden="true">{moreOpen ? "▾" : "▸"}</span>{" "}
          {FORM_COPY.more}
        </button>
        {moreOpen && (
          <div className="draft-more">
            <DefaultMode
              store={store}
              projectId={projectId}
              value={config.defaultMode}
              inFile={base.config.defaultMode === "auto"}
              error={errorAt("defaultMode")}
            />
            <RetriesField
              value={config.gateRetries}
              error={errorAt("gateRetries")}
              onChange={(gateRetries) => {
                setKnob({ gateRetries });
              }}
            />
            <EscalationField
              value={config.escalation}
              error={errorAt("escalation")}
              onPick={(escalation) => {
                setKnob({ escalation });
              }}
            />
            <ReviewField
              value={config.reviewMinimum}
              error={errorAt("reviewMinimum")}
              onPick={(reviewMinimum) => {
                setKnob({ reviewMinimum });
              }}
            />
          </div>
        )}
      </section>
    </>
  );
}

function AcceptBar({
  store,
  form,
  onBlocked,
}: {
  store: AppStore;
  form: OnboardingForm;
  onBlocked: () => void;
}) {
  const status = useAppState(
    store,
    (s) => s.projectConfigs[form.projectId]?.status,
  );
  const call = useAppState(store, () => store.onboardingCall(form.projectId));
  const connected = useAppState(store, (s) => s.connection === "connected");
  const { base, busy, moved, reloading, error } = form;
  const ok = status?.state === "ok";
  const stale =
    ok && !busy && base !== null && (moved || status.hash !== base.hash);
  const skip = ok && !status.exists;
  const [leaving, setLeaving] = useState(false);
  return (
    <footer className="save-bar">
      <div className="save-bar-inner">
        {stale && (
          <div className="help">
            {FORM_COPY.moved}{" "}
            <button
              type="button"
              disabled={!connected || reloading}
              onClick={() => {
                store.reloadDraftForm();
              }}
            >
              {SETTINGS_COPY.reload}
            </button>
          </div>
        )}
        {error?.field === null && <FieldError text={error.text} />}
        <FieldError text={call.error} />
        {leaving && (
          <Confirm
            label={skip ? FORM_COPY.skip : FORM_COPY.close}
            text={FORM_COPY.loseText}
            confirm={skip ? FORM_COPY.loseSkip : FORM_COPY.loseClose}
            cancel={FORM_COPY.keepEditing}
            disabled={skip && (!connected || busy || call.busy)}
            onConfirm={() => {
              setLeaving(false);
              void store.leaveDraftForm(skip);
            }}
            onClose={() => {
              setLeaving(false);
            }}
          />
        )}
        <div className="actions">
          <button
            type="button"
            className="primary"
            disabled={!connected || !ok || base === null || busy || call.busy}
            onClick={() => {
              void store.acceptDraft().then((passed) => {
                if (!passed) {
                  onBlocked();
                }
              });
            }}
          >
            {FORM_COPY.accept}
          </button>
          <button
            type="button"
            className="ghost"
            disabled={leaving || busy || (skip && (!connected || call.busy))}
            onClick={() => {
              if (formTouched(form)) {
                setLeaving(true);
              } else {
                void store.leaveDraftForm(skip);
              }
            }}
          >
            {skip ? FORM_COPY.skip : FORM_COPY.close}
          </button>
        </div>
      </div>
    </footer>
  );
}

export function DraftForm({
  store,
  form,
}: {
  store: AppStore;
  form: OnboardingForm;
}) {
  const { projectId, base } = form;
  const name = useAppState(store, () => folderOf(store, projectId));
  const loadError = useAppState(
    store,
    () => store.configForm(projectId).loadError,
  );
  const heading = useRef<HTMLHeadingElement>(null);
  const page = useRef<HTMLElement>(null);
  useEffect(() => {
    heading.current?.focus();
  }, []);
  return (
    <section className="settings" ref={page}>
      <header className="settings-head">
        <div className="settings-head-inner">
          <h1 ref={heading} tabIndex={-1}>
            {FORM_COPY.title}
            <Escaped text={name} />
          </h1>
        </div>
      </header>
      <div className="settings-body">
        <div className="settings-inner">
          <HeldConfigLine store={store} projectId={projectId} place="pane" />
          <FieldError text={loadError} />
          {base !== null && (
            <DraftFields store={store} form={form} base={base} />
          )}
        </div>
      </div>
      <AcceptBar
        store={store}
        form={form}
        onBlocked={() => {
          page.current
            ?.querySelector<HTMLElement>('[aria-invalid="true"]')
            ?.focus();
        }}
      />
    </section>
  );
}
