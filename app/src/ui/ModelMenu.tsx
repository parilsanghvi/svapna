// The chat's model beside its mode, and the menu for it, its thinking level and svapna's other jobs (Claude C5 W1 to W9, B5 TL4, TL5).
import { useRef, useState } from "react";
import type { JobModels } from "../generated/JobModels";
import type { ModelJob } from "../generated/ModelJob";
import type { ProviderId } from "../generated/ProviderId";
import { JOB_NAME, MODEL_COPY } from "../model/modelCopy";
import type { MenuPage } from "../model/modelPicks";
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
import { THINKING_COPY, levelName } from "../model/thinking";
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

function ThisChat({
  store,
  chatId,
  isOff,
  back,
  cameFrom,
}: ListProps & { cameFrom: MenuPage | null }) {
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
  const level = useAppState(
    store,
    (s) =>
      s.models.pendingLevels[chatId] ??
      store.picks.thinkingAt(chatId)?.level ??
      null,
  );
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
      {level !== null && (
        <MenuOpens
          label={THINKING_COPY.title}
          hint={levelName(level)}
          isFrom={cameFrom === "thinking"}
          onOpen={() => {
            store.picks.openMenu(chatId, "thinking");
          }}
        />
      )}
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
  cameFrom: MenuPage | null;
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

function ThinkingList({ store, chatId, isOff, back }: ListProps) {
  const model = useAppState(store, () => store.picks.modelOf(chatId));
  const levels = useAppState(
    store,
    () => store.picks.thinkingAt(chatId)?.of ?? null,
  );
  const now = useAppState(
    store,
    () => store.picks.thinkingAt(chatId)?.level ?? null,
  );
  const isWaiting = useAppState(
    store,
    (s) => s.models.pendingLevels[chatId] !== undefined,
  );
  const isRunning = useAppState(store, (s) => {
    const state = s.sidebar[chatId]?.info.state;
    return state === "running" || state === "interrupted";
  });
  return (
    <MenuGroup
      head={THINKING_COPY.title}
      backLabel={MODEL_COPY.back}
      onBack={() => {
        store.picks.openMenu(chatId);
      }}
    >
      {levels?.levels.map((level) => (
        <MenuPick
          key={`${model ?? ""} ${level}`}
          label={levelName(level)}
          hint={level === levels.defaultLevel ? THINKING_COPY.usual : undefined}
          isOn={level === now}
          isOff={isOff || isWaiting}
          onPick={() => {
            back();
            void store.picks.setLevel(chatId, level);
          }}
        />
      ))}
      <MenuNote>{THINKING_COPY.note}</MenuNote>
      {isRunning && <MenuNote>{THINKING_COPY.next}</MenuNote>}
    </MenuGroup>
  );
}

function ModelMenu({
  store,
  chatId,
  page,
  opener,
}: {
  store: AppStore;
  chatId: string;
  page: MenuPage | null;
  opener: () => HTMLElement | null;
}) {
  const jobs = useAppState(store, (s) => s.models.jobs);
  const isOff = useAppState(
    store,
    (s) => s.connection !== "connected" || s.leaving[chatId] === true,
  );
  const hasLevels = useAppState(
    store,
    () => store.picks.thinkingAt(chatId) !== null,
  );
  const [cameFrom, setCameFrom] = useState<MenuPage | null>(null);
  if (page !== null && page !== cameFrom) {
    setCameFrom(page);
  }
  return (
    <GroupedMenu
      label={MODEL_COPY.menu}
      className="model-menu"
      page={page ?? ""}
      opener={opener}
      onClose={() => {
        store.picks.closeMenu();
      }}
      giveFocus={() => {
        store.focusMessageBox();
      }}
      onUp={
        page === null
          ? null
          : () => {
              store.picks.openMenu(chatId);
            }
      }
    >
      {(back) => {
        const list = { store, chatId, isOff, back };
        if (page === "thinking" && hasLevels) {
          return <ThinkingList {...list} />;
        }
        return page === null || page === "thinking" || jobs === null ? (
          <>
            <ThisChat {...list} cameFrom={cameFrom} />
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
          <JobList {...list} jobs={jobs} job={page} />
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
  const page = useAppState(store, (s) => s.models.menu?.page ?? null);
  const pendingLevel = useAppState(
    store,
    (s) => s.models.pendingLevels[chatId],
  );
  const level = useAppState(store, () => {
    const at = store.picks.thinkingAt(chatId);
    return at === null ? null : at.level;
  });
  const isUsual = useAppState(
    store,
    () => store.picks.thinkingAt(chatId)?.isUsual ?? true,
  );
  const button = useRef<HTMLButtonElement>(null);
  if (!isKnown) {
    return null;
  }
  const shown = pending ?? model;
  const label = shown === null ? MODEL_COPY.choose : shortName(shown);
  const short = cutMiddle(label);
  const isPending = pending !== undefined || pendingLevel !== undefined;
  const thinks = pendingLevel ?? level;
  const tip =
    thinks === null || shown === null
      ? label
      : THINKING_COPY.tip(label, levelName(thinks));
  return (
    <div className="model-anchor">
      <Button
        ref={button}
        className={isPending ? "mode model pending" : "mode model"}
        title={tip === short ? undefined : tip}
        aria-busy={isPending}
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
        <span className="model-name">
          <Escaped text={short} oneLine />
        </span>
        {thinks !== null && (pendingLevel !== undefined || !isUsual) && (
          <span className="model-level">, {levelName(thinks)}</span>
        )}
        {isPending && "…"}
      </Button>
      {isOpen && (
        <ModelMenu
          store={store}
          chatId={chatId}
          page={page}
          opener={() => button.current}
        />
      )}
    </div>
  );
}
