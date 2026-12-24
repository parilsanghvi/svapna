// The form that adds, edits and restores a memory, and the bar every form ends in (M5 FM, DR5, LO2, LO6).
import { Fragment, useId, useLayoutEffect, useRef, useState } from "react";
import {
  MEMORY_MAX_BODY_BYTES,
  MEMORY_MAX_OPEN_WHEN_CHARS,
  MEMORY_MAX_REF_BRANCH_CHARS,
  MEMORY_MAX_REF_PATH_CHARS,
  MEMORY_MAX_REF_SYMBOL_CHARS,
  MEMORY_MAX_SUMMARY_CHARS,
  MEMORY_MAX_TITLE_CHARS,
} from "../../generated/MemoryConstants";
import {
  KIND_LABEL,
  LIST_COPY,
  NODE_COPY,
  timeCopy,
} from "../../model/memoryCopy";
import {
  type Draft,
  REF_LIMIT,
  ROOT,
  type Field,
  type RefValue,
  byteCount,
  charCount,
  editRef,
  edited,
  isKept,
  missing,
  noticeWords,
  picksFor,
  pickKind,
  pickWhere,
  problemsAt,
  refHelpAt,
  removeRef,
  saveState,
  storedFields,
  whereScope,
} from "../../model/memoryDrafts";
import {
  FORM_COPY,
  KINDS,
  KIND_HELP,
  LINK_COPY,
  NEEDS_COPY,
  RESTORE_COPY,
  SAVE_REFUSED,
  WRITE_COPY,
  countCopy,
  kindLabel,
} from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Button } from "../parts/Button";
import { useRowFocus } from "../parts/Entry";
import { Choice, FieldError, TextField, Tick } from "../parts/Field";
import { Icon } from "../parts/Icon";
import { Notice } from "../parts/Notice";
import { type Go, Sentence, StandIn, Title } from "./Bits";
import { Picker } from "./Picker";
import { ProblemBox, placeError } from "./Problem";
import {
  UNDER_ID,
  headingText,
  refersTo,
  useOffline,
  useWriteOff,
} from "./Writes";

export interface FormProps {
  store: AppStore;
  d: Draft;
  locked: boolean;
  go: Go;
}

const change = (store: AppStore, edit: (d: Draft) => Draft): void => {
  store.memory.edits.change(edit);
};

// FM7, FM9: the line at the top of the form, with its two ways out when the text differs.
export function FormNotice({ store, d }: { store: AppStore; d: Draft }) {
  const words = noticeWords(d);
  if (words === null) {
    return null;
  }
  const { edits } = store.memory;
  return (
    <div className="memory-form-notice" tabIndex={-1} data-notice="">
      <Notice
        kind="needs"
        actions={
          d.pending === null ? undefined : (
            <span className="memory-bar">
              <Button
                onClick={() => {
                  edits.keep();
                }}
              >
                {FORM_COPY.keep}
              </Button>
              <Button
                onClick={() => {
                  edits.reload();
                }}
              >
                {FORM_COPY.reload}
              </Button>
            </span>
          )
        }
      >
        {words}
      </Notice>
    </div>
  );
}

// FM-19.
export function StoredNow({
  d,
  field,
  children,
}: {
  d: Draft;
  field: Field;
  children: React.ReactNode;
}) {
  return storedFields(d).has(field) ? (
    <div className="field-saved">
      {FORM_COPY.savedNow}
      {children}
    </div>
  ) : null;
}

function storedText(
  d: Draft,
  field: "title" | "summary" | "openWhen" | "body",
) {
  const text = d.pending?.values[field];
  return text === undefined || !storedFields(d).has(field) ? null : (
    <>
      {FORM_COPY.savedNow}
      {text === "" ? (
        NODE_COPY.noText
      ) : (
        <Escaped text={text} oneLine={field !== "body"} />
      )}
    </>
  );
}

const CHARS = {
  title: MEMORY_MAX_TITLE_CHARS,
  summary: MEMORY_MAX_SUMMARY_CHARS,
  openWhen: MEMORY_MAX_OPEN_WHEN_CHARS,
};

// FM1, LN4: the three short texts a memory and a new heading both have.
export function ShortTexts({ store, d, locked, go }: FormProps) {
  return (["title", "summary", "openWhen"] as const).map((field) => {
    const n = charCount(d.now[field]);
    return (
      <TextField
        key={field}
        label={FORM_COPY[field]}
        value={d.now[field]}
        error={placeError(d, field, go)}
        count={countCopy(n, CHARS[field], "characters")}
        over={n > CHARS[field]}
        above={field === "openWhen" ? FORM_COPY.openWhenHelp : undefined}
        saved={storedText(d, field)}
        locked={locked}
        focusKey={`memory-${field}`}
        onChange={(text) => {
          change(store, (now) => edited(now, { [field]: text }));
        }}
      />
    );
  });
}

function BodyText({ store, d, locked, go }: FormProps) {
  const n = byteCount(d.now.body);
  const { body } = d.errors;
  return (
    <TextField
      label={FORM_COPY.text}
      oneLine={false}
      value={d.now.body}
      error={
        body === undefined ? (
          placeError(d, "body", go)
        ) : (
          <Sentence words={body} />
        )
      }
      count={countCopy(n, MEMORY_MAX_BODY_BYTES, "bytes")}
      over={n > MEMORY_MAX_BODY_BYTES}
      saved={storedText(d, "body")}
      locked={locked}
      focusKey="memory-body"
      onChange={(text) => {
        change(store, (now) => edited(now, { body: text }));
      }}
    />
  );
}

// FM2, DR5: the parent, from the picker.
function Under({ store, d, locked }: FormProps) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const { under } = d.now;
  const known = d.fresh.names.get(under ?? "");
  const error = d.errors.under ?? (d.underGone ? [FORM_COPY.parentGone] : null);
  return (
    <div className="field">
      <span id={`${id}-label`} className="field-label">
        {FORM_COPY.under}
      </span>
      <Button
        id={UNDER_ID}
        className="memory-under-pick"
        aria-haspopup="dialog"
        aria-labelledby={`${id}-label ${UNDER_ID}`}
        aria-describedby={error === null ? undefined : `${id}-error`}
        data-problem={error === null ? undefined : ""}
        disabled={locked}
        onClick={() => {
          setOpen(true);
        }}
      >
        {under === null ? (
          <StandIn>{LINK_COPY.pick}</StandIn>
        ) : known === undefined || under === ROOT ? (
          <StandIn>{NODE_COPY.topLevel}</StandIn>
        ) : (
          <Title text={known.title} />
        )}
        <Icon name="chevron-down" />
      </Button>
      <FieldError
        id={`${id}-error`}
        text={error === null ? null : <Sentence words={error} />}
      />
      {open && (
        <Picker
          picks={picksFor(d, "under")}
          marked={false}
          onPick={(to) => {
            change(store, (now) => edited(now, { under: to }));
          }}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </div>
  );
}

// FM2, FM3, LO6: where a new memory goes and what kind it is; for any other, both as text.
function Placed(props: FormProps) {
  const { store, d, locked } = props;
  const { form } = d.page;
  if (form !== "add") {
    const user = d.scope.kind === "user";
    return (
      <>
        <p className="memory-note memory-placed">
          {KIND_LABEL[d.now.kind]}
          {"\u00a0· "}
          {user ? FORM_COPY.allProjects : FORM_COPY.thisProject}
        </p>
        {d.fresh.restore?.deleted === true && <Under {...props} />}
      </>
    );
  }
  return (
    <>
      {d.scope.kind === "user" ? (
        <div className="field">
          <span className="field-label">{FORM_COPY.where}</span>
          <div>{FORM_COPY.allProjects}</div>
        </div>
      ) : (
        <Choice
          label={FORM_COPY.where}
          options={[
            { value: "project", label: FORM_COPY.thisProject },
            { value: "user", label: FORM_COPY.allProjects },
          ]}
          value={d.now.where}
          locked={locked}
          onPick={(where) => {
            change(store, (now) => pickWhere(now, where));
          }}
        />
      )}
      <Under {...props} />
      <Choice
        label={FORM_COPY.kind}
        className="stacked"
        options={KINDS.map((kind) => ({
          value: kind,
          label: (
            <span>
              {kindLabel(kind)}{" "}
              <span className="memory-note">{KIND_HELP[kind]}</span>
            </span>
          ),
        }))}
        value={d.now.kind}
        locked={locked}
        onPick={(kind) => {
          change(store, (now) => pickKind(now, kind));
        }}
      />
    </>
  );
}

const REF_FIELDS = {
  path: { label: NODE_COPY.file, limit: MEMORY_MAX_REF_PATH_CHARS },
  symbol: { label: NODE_COPY.name, limit: MEMORY_MAX_REF_SYMBOL_CHARS },
  branch: { label: NODE_COPY.branch, limit: MEMORY_MAX_REF_BRANCH_CHARS },
  commit: { label: NODE_COPY.commit, limit: null },
};

// FM4, PB3: one reference; its branch and commit are typed only when svapna couldn't read them.
function RefForm({
  store,
  d,
  locked,
  go,
  at,
  value,
  help,
  onRemove,
}: FormProps & {
  at: number;
  value: RefValue;
  help: boolean;
  onRemove: () => void;
}) {
  const place = `ref:${String(at)}`;
  const error = (field: string) => placeError(d, `${place}:${field}`, go);
  const text = (field: keyof typeof REF_FIELDS) => {
    const { label, limit } = REF_FIELDS[field];
    const n = charCount(value[field]);
    return (
      <TextField
        label={label}
        value={value[field]}
        error={error(field)}
        {...(limit === null || n <= limit
          ? {}
          : { count: countCopy(n, limit, "characters"), over: true })}
        locked={locked}
        focusKey={`ref-${field}:${String(value.key)}`}
        onChange={(next) => {
          change(store, (now) => editRef(now, at, { [field]: next }));
        }}
      />
    );
  };
  const drawn = value.typed ? null : (error("branch") ?? error("commit"));
  const refused = Object.keys(REF_FIELDS).some(
    (f) => problemsAt(d, `${place}:${f}`).length > 0,
  );
  return (
    <div
      className="memory-ref-form"
      role="group"
      aria-label={FORM_COPY.codeRefs}
    >
      {text("path")}
      {text("symbol")}
      {value.typed && (
        <>
          {text("branch")}
          {text("commit")}
        </>
      )}
      {help && <div className="help">{FORM_COPY.refHelp}</div>}
      <div className="memory-ref-end">
        {!value.typed && (
          <span className="memory-note">
            {value.branch !== "" && (
              <>
                {NODE_COPY.branch}:{" "}
                <code className="memory-path">
                  <Escaped text={value.branch} oneLine />
                </code>
                {"\u00a0· "}
              </>
            )}
            {NODE_COPY.commit}:{" "}
            <code className="memory-path">
              <Escaped text={value.commit.slice(0, 7)} oneLine />
            </code>
          </span>
        )}
        <Button
          kind="ghost"
          className="at-end flush-end"
          data-focus={`ref-remove:${String(value.key)}`}
          disabled={locked}
          onClick={onRemove}
        >
          {refused ? SAVE_REFUSED.removeRef : FORM_COPY.remove}
        </Button>
      </div>
      {drawn !== null && (
        <div tabIndex={-1} data-problem="">
          <FieldError text={drawn} />
        </div>
      )}
    </div>
  );
}

function RefFields(props: FormProps) {
  const { store, d, locked, go } = props;
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const [asking, setAsking] = useState(false);
  const [list, focus] = useRowFocus();
  const id = useId();
  const { refs } = d.now;
  const full = refs.length >= REF_LIMIT;
  const helpAt = refHelpAt(d);
  const error = placeError(d, "refs", go);
  const count = useRef(refs.length);
  const last = refs[refs.length - 1];
  useLayoutEffect(() => {
    if (refs.length > count.current && last !== undefined) {
      list.current
        ?.querySelector<HTMLElement>(
          `[data-focus="ref-path:${String(last.key)}"]`,
        )
        ?.focus();
    }
    count.current = refs.length;
  }, [refs.length, last, list]);
  return (
    <div
      ref={list}
      className="field memory-refs"
      role="group"
      aria-labelledby={`${id}-label`}
    >
      <span id={`${id}-label`} className="field-label">
        {FORM_COPY.codeRefs}
      </span>
      {helpAt === "top" && (
        <div className="help above">{FORM_COPY.refHelp}</div>
      )}
      {refs.map((value, at) => (
        <RefForm
          key={value.key}
          {...props}
          at={at}
          value={value}
          help={helpAt === at}
          onRemove={() => {
            const next = refs[at + 1] ?? refs[at - 1];
            focus(
              ...(next === undefined ? [] : [`ref-remove:${String(next.key)}`]),
              "ref-add",
            );
            change(store, (now) => removeRef(now, at));
          }}
        />
      ))}
      {error !== null && (
        <div tabIndex={-1} data-problem="">
          <FieldError text={error} />
        </div>
      )}
      <Button
        data-focus="ref-add"
        disabled={locked || !connected}
        aria-disabled={asking || full}
        aria-describedby={refersTo(
          offline,
          full ? `${id}-full` : d.head !== null && `${id}-head`,
        )}
        onClick={() => {
          if (!asking && !full) {
            setAsking(true);
            void store.memory.edits.addReference().finally(() => {
              setAsking(false);
            });
          }
        }}
      >
        {FORM_COPY.addRef}
      </Button>
      {full && (
        <div id={`${id}-full`} className="help">
          {FORM_COPY.refLimit}
        </div>
      )}
      <FieldError
        id={`${id}-head`}
        text={d.head === null ? null : <Sentence words={d.head} />}
      />
      <StoredNow d={d} field="refs">
        <StoredRefs refs={d.pending?.values.refs ?? []} />
      </StoredNow>
    </div>
  );
}

function StoredRefs({ refs }: { refs: readonly RefValue[] }) {
  return refs.length === 0
    ? NODE_COPY.none
    : refs.map((r, i) => (
        <div key={i}>
          <code className="memory-path">
            <Escaped
              text={[r.path, r.symbol, r.branch, r.commit.slice(0, 7)]
                .filter((part) => part !== "")
                .join(" · ")}
              oneLine
            />
          </code>
        </div>
      ));
}

// DR-11 to DR-13: which version it is, and what doesn't come back with it.
function RestoreTop({ d }: { d: Draft }) {
  const { restore } = d.fresh;
  if (restore === null) {
    return null;
  }
  return (
    <div className="memory-restore">
      <p>
        {restore.at === null ? (
          RESTORE_COPY.onlyThis
        ) : (
          <Sentence words={RESTORE_COPY.from(timeCopy(restore.at))} />
        )}
      </p>
      {!restore.deleted && <p>{RESTORE_COPY.linksBack}</p>}
      {restore.dropped.length > 0 && (
        <>
          <p>{RESTORE_COPY.dropped}</p>
          <ul className="memory-plain memory-dots">
            {restore.dropped.map((l, i) => (
              <li key={i}>
                {l.title == null ? (
                  <StandIn>{RESTORE_COPY.noTitle}</StandIn>
                ) : (
                  <Title text={l.title} />
                )}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

export function TextForm(props: FormProps) {
  const { store, d, locked } = props;
  const about = useId();
  const refs = d.scope.kind === "project";
  const hidden = refs && whereScope(d).kind === "user";
  return (
    <>
      <RestoreTop d={d} />
      <FormNotice store={store} d={d} />
      <ProblemBox {...props} />
      <ShortTexts {...props} />
      <BodyText {...props} />
      <Placed {...props} />
      {hidden
        ? d.now.refs.length > 0 && (
            <div className="field">
              <span className="field-label">{FORM_COPY.codeRefs}</span>
              <div className="help">{FORM_COPY.refsHidden}</div>
            </div>
          )
        : refs && <RefFields {...props} />}
      <div className="field">
        <Tick
          checked={d.now.pinned}
          disabled={locked}
          about={about}
          onChange={() => {
            change(store, (now) => edited(now, { pinned: !now.now.pinned }));
          }}
        >
          {FORM_COPY.pinned}
        </Tick>
        <div id={about} className="help">
          {FORM_COPY.pinnedHelp}
        </div>
        <StoredNow d={d} field="pinned">
          {d.pending?.values.pinned === true
            ? LIST_COPY.pinned
            : FORM_COPY.notPinned}
        </StoredNow>
      </div>
    </>
  );
}

// FM5, FM-22: the needed boxes that are blank, each a way to its box.
function Needs({
  fields,
  button,
}: {
  fields: ReturnType<typeof missing>;
  button: string;
}) {
  return (
    <p className="help">
      {NEEDS_COPY.starts(button)}
      {fields.map((field, at) => (
        <Fragment key={field}>
          {NEEDS_COPY.before(at, fields.length)}
          <Button
            kind="link"
            className="memory-link"
            onClick={() => {
              const box = document.querySelector<HTMLElement>(
                `.memory-form [data-focus="memory-${field}"]`,
              );
              box?.focus({ preventScroll: true });
              box?.scrollIntoView({ block: "center" });
            }}
          >
            {NEEDS_COPY[field]}
          </Button>
        </Fragment>
      ))}
      .
    </p>
  );
}

// LO2, FM8: Save keeps the focus of its own press, on or off.
export function FormBar({ store, d }: { store: AppStore; d: Draft }) {
  const saving = useAppState(store, (s) => s.memory.saving === d.key);
  const { off, about } = useWriteOff(store);
  const offline = useOffline(store);
  const id = useId();
  const state = saveState(d, !off);
  const restore = d.page.form === "restore";
  const beside = [state.lost, state.replaces].filter((t) => t !== null);
  const why = state.words !== null || beside.length > 0;
  const unplaced = d.fresh.restore?.deleted === true && d.now.under === null;
  const needs = missing(d);
  const label = restore ? WRITE_COPY.restore : FORM_COPY.save;
  const reasons = refersTo(
    offline,
    offline === undefined && !why && about,
    (why || needs.length > 0) && id,
    unplaced && UNDER_ID,
  );
  return (
    <div className="save-bar" role="group" aria-label={headingText(d)}>
      <div className="save-bar-inner">
        <div className="actions">
          <Button
            kind="primary"
            aria-disabled={saving || !state.on}
            aria-describedby={saving ? undefined : reasons}
            onClick={() => {
              void store.memory.edits.save();
            }}
          >
            {saving ? FORM_COPY.saving : label}
          </Button>
          {(why || needs.length > 0) && !saving && (
            <div id={id} className="memory-why">
              {state.words !== null && (
                <p className={d.words === null ? "help" : "memory-danger"}>
                  <Sentence words={state.words} />
                </p>
              )}
              {beside.map((text) => (
                <p key={text} className="help">
                  {text}
                </p>
              ))}
              {needs.length > 0 && <Needs fields={needs} button={label} />}
            </div>
          )}
          <Button
            kind="ghost"
            className="at-end flush-end"
            disabled={saving || (!restore && !isKept(d, null))}
            onClick={() => {
              store.memory.edits.discard();
            }}
          >
            {FORM_COPY.discard}
          </Button>
        </div>
      </div>
    </div>
  );
}
