// The chat's model beside its mode, and the menu for it and for svapna's other jobs (Claude C5 W1 to W9).
import { useRef, useState } from "react";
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
import {
  GroupedMenu,
  MenuGroup,
  MenuNote,
  MenuOpens,
  MenuPick,
} from "./parts/Menu";

const JOBS: readonly ModelJob[] = ["autoChecks", "endCheck", "dreams"];

const Name = ({ text }: { text: string }) => <Escaped text={text} oneLine />;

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
    <MenuGroup head={MODEL_COPY.chat}>
      {[...OFFERED.map((m) => m.id), ...others].map((model) => (
        <MenuPick
          key={model}
          label={<Name text={modelName(model)} />}
          hint={hint(model)}
          isOn={model === now}
          isOff={isOff || pending !== undefined}
          onPick={() => {
            back();
            void store.picks.setModel(chatId, model);
          }}
        />
      ))}
      {isRunning && <MenuNote>{MODEL_COPY.next}</MenuNote>}
    </MenuGroup>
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
  const isOff = useAppState(store, () => store.areDreamsOff());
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
    <MenuGroup head={MODEL_COPY.all}>
      {JOBS.filter((job) => job !== "dreams" || hasDreams).map((job) => (
        <MenuOpens
          key={job}
          label={JOB_NAME[job]}
          hint={<Name text={hint(job)} />}
          isFrom={cameFrom === job}
          onOpen={() => {
            store.picks.openMenu(chatId, job);
          }}
        />
      ))}
      {hasDreams && <MenuNote>{MODEL_COPY.dreamsRead}</MenuNote>}
    </MenuGroup>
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
    <MenuGroup
      head={JOB_NAME[job]}
      backLabel={MODEL_COPY.back}
      onBack={() => {
        store.picks.openMenu(chatId);
      }}
    >
      {!isDreams && (
        <MenuPick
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
        <MenuPick
          key={id}
          label={<Name text={label(id, providerOf(id))} />}
          hint={detail(id)}
          isOn={picked === id}
          isOff={isOff || isWaiting}
          onPick={choose(id)}
        />
      ))}
      {byHand.map((id) => (
        <MenuPick
          key={id}
          label={<Name text={id} />}
          isOn
          isOff
          onPick={back}
        />
      ))}
      {!canClaude && <MenuNote>{MODEL_COPY.notYet}</MenuNote>}
      {isDreams && <MenuNote>{MODEL_COPY.dreamsRead}</MenuNote>}
    </MenuGroup>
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
  return (
    <GroupedMenu
      label={MODEL_COPY.menu}
      className="model-menu"
      page={job ?? ""}
      opener={opener}
      onClose={() => {
        store.picks.closeMenu();
      }}
      giveFocus={() => {
        store.focusMessageBox();
      }}
      onUp={
        job === null
          ? null
          : () => {
              store.picks.openMenu(chatId);
            }
      }
    >
      {(back) => {
        const list = { store, chatId, isOff, back };
        return job === null || jobs === null ? (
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
        );
      }}
    </GroupedMenu>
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
