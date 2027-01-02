// What svapna used at each provider, and the limits the user may set there (b6 G).
import { useEffect, useId, useRef } from "react";
import type { LimitUnit } from "../../generated/LimitUnit";
import type { UsageConfig } from "../../generated/UsageConfig";
import type { UsageProvider } from "../../generated/UsageProvider";
import { PROVIDER_NAME } from "../../model/models";
import { type AppStore, useAppState } from "../../model/store";
import {
  PERIODS,
  type Period,
  UNITS,
  type UsageState,
  fieldNow,
  isListed,
  isUnsaved,
  jobsOf,
  sinceCopy,
  typedFor,
} from "../../model/usage";
import { USAGE_PAGE } from "../../model/usageCopy";
import { covered } from "../Cards";
import { announce } from "../Live";
import { TYPING, isPlainEsc } from "../memory/keep";
import { Button } from "../parts/Button";
import { FieldError, TextField, showWholeOnTab } from "../parts/Field";
import { useDetail } from "../parts/Fold";
import { ByJob, Table } from "./Table";

function LimitField({
  store,
  provider: { provider, limits, used },
  unit,
}: {
  store: AppStore;
  provider: UsageProvider;
  unit: LimitUnit;
}) {
  const typed = useAppState(store, (s) =>
    typedFor(s.usagePage, provider, unit),
  );
  const now = fieldNow(limits ?? { damaged: [] }, unit, typed);
  const { text, saved, value, isDamaged, isChanged } = now;
  const usedNow = used?.[unit];
  const isReached =
    isChanged &&
    typeof value === "number" &&
    usedNow !== undefined &&
    value <= usedNow;
  useEffect(() => {
    if (isReached) {
      announce(USAGE_PAGE.reached);
    }
  }, [isReached]);
  return (
    <TextField
      label={USAGE_PAGE.units[unit]}
      value={text}
      placeholder={isDamaged ? USAGE_PAGE.unreadable : USAGE_PAGE.noLimit}
      isNumber
      focusKey={`${provider}.${unit}`}
      below={
        usedNow === undefined ? undefined : USAGE_PAGE.used(usedNow, saved)
      }
      error={
        value === "wrong"
          ? USAGE_PAGE.wrong(unit)
          : isDamaged
            ? USAGE_PAGE.damaged(provider)
            : null
      }
      action={
        isDamaged && (
          <Button
            className="clear"
            aria-label={USAGE_PAGE.clearOf(provider, unit)}
            onClick={(e) => {
              e.currentTarget
                .closest(".field")
                ?.querySelector<HTMLElement>("textarea")
                ?.focus();
              store.usagePages.clear(provider, unit);
            }}
          >
            {USAGE_PAGE.clear}
          </Button>
        )
      }
      warning={isReached ? USAGE_PAGE.reached : undefined}
      onChange={(next) => {
        store.usagePages.type(provider, unit, next);
      }}
    />
  );
}

function Provider({
  store,
  provider: p,
  period,
  config,
}: {
  store: AppStore;
  provider: UsageProvider;
  period: Period;
  config: UsageConfig;
}) {
  const [isOpen, setOpen] = useDetail();
  const name = PROVIDER_NAME[p.provider];
  const { rows, total } = jobsOf(p.periods?.[period] ?? []);
  const lost = period === "today" ? (p.notRecorded ?? 0) : 0;
  const notes = [
    ...(total.unknownCalls > 0 ? [USAGE_PAGE.unknown(total.unknownCalls)] : []),
    ...(lost > 0 ? [USAGE_PAGE.notRecorded(lost)] : []),
  ];
  return (
    <section>
      <h2>{name}</h2>
      {p.periods === undefined ? (
        <p tabIndex={-1} data-focus={`${p.provider}.meter`}>
          {USAGE_PAGE.noRecords}
        </p>
      ) : rows.length === 0 ? (
        <p>{USAGE_PAGE.nothing}</p>
      ) : (
        <>
          <Table name={name} rows={rows} total={total} />
          <ByJob
            name={name}
            rows={rows}
            total={total}
            isOpen={isOpen}
            onToggle={() => {
              setOpen(!isOpen);
            }}
          />
        </>
      )}
      {notes.length > 0 && <p className="help">{notes.join(" \u00b7 ")}</p>}
      {p.limits !== undefined && (
        <div
          role="group"
          aria-label={USAGE_PAGE.limitOf(p.provider)}
          className="usage-limit"
        >
          <h3>{USAGE_PAGE.limit}</h3>
          {config === "ok" ? (
            <div className="usage-limits">
              {UNITS.map((unit) => (
                <div key={unit}>
                  <LimitField store={store} provider={p} unit={unit} />
                </div>
              ))}
            </div>
          ) : (
            <p tabIndex={-1} data-focus={`${p.provider}.config`}>
              {config === "unreadable" ? (
                USAGE_PAGE.fileUnreadable
              ) : (
                <>
                  <code>{USAGE_PAGE.table}</code>
                  {USAGE_PAGE.tableUnreadable}
                </>
              )}
            </p>
          )}
        </div>
      )}
    </section>
  );
}

function SaveBar({
  store,
  onBlocked,
}: {
  store: AppStore;
  onBlocked: () => void;
}) {
  const page = useAppState(store, (s) => s.usagePage);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const unsaved = isUnsaved(page);
  const canSave = connected && unsaved && !page.isSaving;
  const save = () => {
    void store.usagePages.save().then((passed) => {
      if (!passed) {
        onBlocked();
      }
    });
  };
  const latest = useRef({ canSave, save });
  latest.current = { canSave, save };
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
        !covered()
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
        <FieldError text={page.saveError} />
        <div className="actions">
          <Button kind="primary" disabled={!canSave} onClick={save}>
            {USAGE_PAGE.save}
          </Button>
          <span className="help" role="status">
            {unsaved
              ? USAGE_PAGE.unsaved
              : page.isSaved
                ? USAGE_PAGE.saved
                : ""}
          </span>
          <Button
            kind="ghost"
            className="at-end"
            disabled={!unsaved || page.isSaving}
            onClick={() => {
              store.usagePages.discard();
            }}
          >
            {USAGE_PAGE.discard}
          </Button>
        </div>
      </div>
    </footer>
  );
}

function Body({
  store,
  page: { result, error },
  period,
}: {
  store: AppStore;
  page: UsageState;
  period: Period;
}) {
  if (result === null) {
    return <FieldError text={error} />;
  }
  const since = sinceCopy(result, period);
  const listed = result.providers.filter(isListed);
  const isUnreadable = result.providers.some((p) => p.periods === undefined);
  const hasLimits = listed.some((p) => p.limits !== undefined);
  return (
    <>
      {since !== null && <p className="help">{since}</p>}
      <FieldError text={error} />
      {listed.map((p) => (
        <Provider
          key={p.provider}
          store={store}
          provider={p}
          period={period}
          config={result.config}
        />
      ))}
      {listed.length === 0 && (
        <p>{isUnreadable ? USAGE_PAGE.noRecords : USAGE_PAGE.nothingYet}</p>
      )}
      {hasLimits && <p className="help">{USAGE_PAGE.rules}</p>}
      <p className="help">{USAGE_PAGE.onlyHere}</p>
    </>
  );
}

// R3: the field that ran out, or the words that stand in its place.
function toFocus(page: HTMLElement | null, s: UsageState): HTMLElement | null {
  const { focus, result } = s;
  const p = result?.providers.find((one) => one.provider === focus?.provider);
  if (focus === null || p === undefined) {
    return null;
  }
  const at =
    result?.config !== "ok"
      ? "config"
      : p.periods === undefined && (p.limits?.damaged.length ?? 0) === 0
        ? "meter"
        : focus.unit;
  return (
    page?.querySelector<HTMLElement>(
      `[data-focus="${focus.provider}.${at}"]`,
    ) ?? null
  );
}

export function UsagePage({ store }: { store: AppStore }) {
  const page = useAppState(store, (s) => s.usagePage);
  const period = useAppState(store, (s) => s.usagePage.period);
  const el = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const titleId = useId();
  const went = useRef<{ n: number; to: HTMLElement } | null>(null);
  const { focus, result, isFresh } = page;
  const isRead = result !== null;
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    const now = store.getSnapshot().usagePage;
    const at = toFocus(el.current, now);
    const before = went.current;
    const active = document.activeElement;
    if (
      at === null ||
      now.focus === null ||
      (before?.n === now.focus.n &&
        active !== before.to &&
        active !== document.body)
    ) {
      return;
    }
    went.current = { n: now.focus.n, to: at };
    at.focus({ preventScroll: true });
    at.scrollIntoView({ block: "center" });
  }, [store, focus?.n, isRead, isFresh]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        isPlainEsc(e) &&
        !covered() &&
        document.activeElement?.matches(TYPING) !== true
      ) {
        store.leaveUsage();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);
  const hasFields =
    result?.config === "ok" &&
    result.providers.some((p) => isListed(p) && p.limits !== undefined);
  return (
    <section
      ref={el}
      className="settings memory usage-page"
      aria-labelledby={titleId}
    >
      <div className="page-top">
        <div className="page-strip">
          <div className="settings-head-inner">
            <Button
              kind="ghost"
              className="back flush"
              onClick={() => {
                store.leaveUsage();
              }}
            >
              {USAGE_PAGE.back}
            </Button>
          </div>
        </div>
      </div>
      <div className="settings-scroll" onKeyUp={showWholeOnTab}>
        <header className="settings-head">
          <div className="settings-head-inner">
            <div className="memory-title">
              <h1 id={titleId} ref={heading} tabIndex={-1}>
                {USAGE_PAGE.title}
              </h1>
            </div>
          </div>
        </header>
        <div className="settings-body">
          <div className="settings-inner">
            <div
              className="memory-switch usage-periods"
              role="group"
              aria-label={USAGE_PAGE.period}
            >
              {PERIODS.map((one) => (
                <Button
                  key={one}
                  kind="ghost"
                  aria-pressed={one === period}
                  onClick={() => {
                    store.usagePages.pick(one);
                  }}
                >
                  {USAGE_PAGE.periods[one]}
                </Button>
              ))}
            </div>
            <Body store={store} page={page} period={period} />
          </div>
        </div>
      </div>
      {hasFields && (
        <SaveBar
          store={store}
          onBlocked={() => {
            el.current
              ?.querySelector<HTMLElement>('textarea[aria-invalid="true"]')
              ?.focus();
          }}
        />
      )}
    </section>
  );
}
