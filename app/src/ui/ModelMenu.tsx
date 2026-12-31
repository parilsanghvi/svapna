// The chat's model beside its mode, and the menu for it and for svapna's other jobs (Claude C5 W1 to W9).
import { type ReactNode, useRef, useState } from "react";
import type { JobModels } from "../generated/JobModels";
import type { ModelJob } from "../generated/ModelJob";
import type { ProviderId } from "../generated/ProviderId";
import { JOB_NAME, MODEL_COPY } from "../model/modelCopy";
import {
  HELIUM,
  OFFERED,
  PROVIDER_NAME,
  canDo,
  checkName,
  cutMiddle,
  jobHint,
  modelName,
  providerOf,
  shortName,
} from "../model/models";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Button } from "./parts/Button";
import { Icon } from "./parts/Icon";
import { useMenu } from "./parts/Menu";

const JOBS: readonly ModelJob[] = ["autoChecks", "endCheck", "dreams"];

function Pick({
  label,
  hint,
  isOn,
  isOff,
  onPick,
}: {
  label: string;
  hint?: string | undefined;
  isOn: boolean;
  isOff: boolean;
  onPick: () => void;
}) {
  return (
    <button
      type="button"
      role="menuitemradio"
      aria-checked={isOn}
      tabIndex={-1}
      disabled={isOff}
      onClick={onPick}
    >
      {isOn && <Icon name="check" />}
      <Escaped text={label} oneLine />
      {hint !== undefined && <span className="menu-hint">{hint}</span>}
    </button>
  );
}

function Group({ head, children }: { head: string; children: ReactNode }) {
  return (
    <div className="menu-group" role="group" aria-label={head}>
      <div className="menu-head">{head}</div>
      {children}
    </div>
  );
}

const Note = ({ children }: { children: ReactNode }) => (
  <p className="menu-note">{children}</p>
);

interface ListProps {
  store: AppStore;
  chatId: string;
  isOff: boolean;
  back: () => void;
}

function useKeyHint(store: AppStore) {
  return (model: string) =>
    store.picks.needsKey(model) ? MODEL_COPY.needsKey : undefined;
}

function ThisChat({ store, chatId, isOff, back }: ListProps) {
  const now = useAppState(store, () => store.picks.modelOf(chatId));
  const start = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.startModel ?? null,
  );
  const pending = useAppState(store, (s) => s.models.pending[chatId]);
  const isRunning = useAppState(store, (s) => {
    const state = s.sidebar[chatId]?.info.state;
    return state === "running" || state === "interrupted";
  });
  const hint = useKeyHint(store);
  const others = [start, now].filter(
    (model, i, all): model is string =>
      model !== null &&
      !OFFERED.some((m) => m.id === model) &&
      all.indexOf(model) === i,
  );
  return (
    <Group head={MODEL_COPY.chat}>
      {[...OFFERED.map((m) => m.id), ...others].map((model) => (
        <Pick
          key={model}
          label={modelName(model)}
          hint={hint(model)}
          isOn={model === now}
          isOff={isOff || pending !== undefined}
          onPick={() => {
            back();
            void store.picks.setModel(chatId, model);
          }}
        />
      ))}
      {isRunning && <Note>{MODEL_COPY.next}</Note>}
    </Group>
  );
}

function AllOfSvapna({
  store,
  chatId,
  jobs,
  cameFrom,
}: {
  store: AppStore;
  chatId: string;
  jobs: JobModels;
  cameFrom: ModelJob | null;
}) {
  const model = useAppState(store, () => store.picks.modelOf(chatId));
  const pending = useAppState(store, (s) => s.models.pendingJobs);
  const isOff = useAppState(store, (s) => s.dreams.settings?.enabled === false);
  const hasDreams = useAppState(store, (s) => s.dreams.on);
  const chat = model === null ? null : providerOf(model);
  const hint = (job: ModelJob) => {
    const waits = pending[job];
    if (waits === undefined) {
      return jobHint(jobs, job, chat, isOff);
    }
    return waits.to === null
      ? `${MODEL_COPY.same}…`
      : `${checkName(job, waits.to)}…`;
  };
  return (
    <Group head={MODEL_COPY.all}>
      {JOBS.filter((job) => job !== "dreams" || hasDreams).map((job) => (
        <button
          key={job}
          type="button"
          role="menuitem"
          tabIndex={-1}
          className="opens"
          data-came-from={cameFrom === job ? "" : undefined}
          onClick={() => {
            store.picks.openMenu(chatId, job);
          }}
        >
          {JOB_NAME[job]}
          <Icon name="chevron-right" />
          <span className="menu-hint">
            <Escaped text={hint(job)} oneLine />
          </span>
        </button>
      ))}
      {hasDreams && <Note>{MODEL_COPY.dreamsRead}</Note>}
    </Group>
  );
}

function JobList({
  store,
  chatId,
  isOff,
  back,
  jobs,
  job,
}: ListProps & { jobs: JobModels; job: ModelJob }) {
  const model = useAppState(store, () => store.picks.modelOf(chatId));
  const isWaiting = useAppState(
    store,
    (s) => s.models.pendingJobs[job] !== undefined,
  );
  const hint = useKeyHint(store);
  const { picked, offered, onGemini, onClaude } = jobs[job];
  const chat = model === null ? null : providerOf(model);
  const isDreams = job === "dreams";
  const canClaude = canDo(jobs, job, "claude");
  const follows = chat === "claude" ? onClaude : onGemini;
  const models = [HELIUM, ...offered.filter((m) => providerOf(m) === "claude")];
  const byHand =
    picked === null ||
    models.includes(picked) ||
    (isDreams && !canDo(jobs, job, providerOf(picked)))
      ? []
      : [picked];
  const label = (id: string, provider: ProviderId) =>
    isDreams ? modelName(id) : PROVIDER_NAME[provider];
  const detail = (id: string) =>
    hint(id) ?? (isDreams ? undefined : checkName(job, id));
  const choose = (to: string | null) => () => {
    back();
    void store.picks.setJob(job, to);
  };
  return (
    <div className="menu-group" role="group" aria-label={JOB_NAME[job]}>
      <button
        type="button"
        role="menuitem"
        tabIndex={-1}
        className="menu-back"
        aria-label={MODEL_COPY.back}
        onClick={() => {
          store.picks.openMenu(chatId);
        }}
      >
        <Icon name="chevron-left" />
        {JOB_NAME[job]}
      </button>
      {!isDreams && (
        <Pick
          label={MODEL_COPY.same}
          hint={
            chat === null || (chat === "claude" && !canClaude)
              ? undefined
              : detail(follows)
          }
          isOn={picked === null}
          isOff={isOff || isWaiting}
          onPick={choose(null)}
        />
      )}
      {models.map((id) => (
        <Pick
          key={id}
          label={label(id, providerOf(id))}
          hint={detail(id)}
          isOn={picked === id}
          isOff={isOff || isWaiting}
          onPick={choose(id)}
        />
      ))}
      {byHand.map((id) => (
        <Pick key={id} label={id} isOn isOff onPick={back} />
      ))}
      {!canClaude && <Note>{MODEL_COPY.notYet}</Note>}
      {isDreams && <Note>{MODEL_COPY.dreamsRead}</Note>}
    </div>
  );
}

function ModelMenu({
  store,
  chatId,
  job,
  opener,
}: {
  store: AppStore;
  chatId: string;
  job: ModelJob | null;
  opener: () => HTMLElement | null;
}) {
  const jobs = useAppState(store, (s) => s.models.jobs);
  const isOff = useAppState(
    store,
    (s) => s.connection !== "connected" || s.leaving[chatId] === true,
  );
  const [cameFrom, setCameFrom] = useState<ModelJob | null>(null);
  if (job !== null && job !== cameFrom) {
    setCameFrom(job);
  }
  const { menu, back, onBlur } = useMenu({
    opener,
    onClose: () => {
      store.picks.closeMenu();
    },
    page: job ?? "",
    onUp:
      job === null
        ? null
        : () => {
            store.picks.openMenu(chatId);
          },
  });
  const list = { store, chatId, isOff, back };
  return (
    <div
      ref={menu}
      className="menu model-menu"
      role="menu"
      aria-label={MODEL_COPY.menu}
      tabIndex={-1}
      onBlur={onBlur}
    >
      {job === null || jobs === null ? (
        <>
          <ThisChat {...list} />
          {jobs !== null && (
            <AllOfSvapna
              store={store}
              chatId={chatId}
              jobs={jobs}
              cameFrom={cameFrom}
            />
          )}
        </>
      ) : (
        <JobList {...list} jobs={jobs} job={job} />
      )}
    </div>
  );
}

export function ModelButton({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const model = useAppState(store, () => store.picks.modelOf(chatId));
  const pending = useAppState(store, (s) => s.models.pending[chatId]);
  const isKnown = useAppState(store, (s) => s.models.jobs !== null);
  const isOpen = useAppState(store, (s) => s.models.menu?.chatId === chatId);
  const job = useAppState(store, (s) => s.models.menu?.job ?? null);
  const button = useRef<HTMLButtonElement>(null);
  if (!isKnown) {
    return null;
  }
  const shown = pending ?? model;
  const label = shown === null ? MODEL_COPY.choose : shortName(shown);
  const short = cutMiddle(label);
  return (
    <div className="model-anchor">
      <Button
        ref={button}
        className={pending === undefined ? "mode model" : "mode model pending"}
        title={short === label ? undefined : label}
        aria-busy={pending !== undefined}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        onClick={() => {
          if (isOpen) {
            store.picks.closeMenu();
          } else {
            store.picks.openMenu(chatId);
          }
        }}
      >
        <Escaped text={short} oneLine />
        {pending !== undefined && "…"}
      </Button>
      {isOpen && (
        <ModelMenu
          store={store}
          chatId={chatId}
          job={job}
          opener={() => button.current}
        />
      )}
    </div>
  );
}
