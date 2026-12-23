// The checks in the chat: the card after failed runs, and what ran on a task's divider (O9 G).
import { Fragment } from "react";
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import type { TaskGate } from "../generated/TaskGate";
import { type Row, isReplayed } from "../model/chat";
import {
  GATE_COPY,
  type ResultTone,
  gateCheckCopy,
  gateCheckTone,
  gateFoldCopy,
  gateLayerCopy,
  gateLayerTone,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { fallbackFocus } from "./Cards";

const ANSWERS: GateCardAnswer[] = ["tryAgain", "markDone", "keepWorking"];

export function GateCard({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: Extract<Row, { kind: "gateCard" }>;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const replayed = useAppState(store, (s) => isReplayed(s.views[chatId]));
  const sent = useAppState(store, (s) => s.gateAnswers[row.cardId]);
  if (row.status !== "waiting") {
    return <div className="row quiet">{gateFoldCopy(row.status)}</div>;
  }
  if (!replayed) {
    return null;
  }
  const title = GATE_COPY.title(row.failedRuns);
  const choice = sent?.choice ?? null;
  return (
    <div
      className={choice === null ? "row gate-card" : "row gate-card pending"}
      role="group"
      aria-label={title}
      data-card={row.id}
      tabIndex={-1}
    >
      <h2 className="card-title">{title}</h2>
      {row.plan === "unavailable" && <p>{GATE_COPY.noPlan}</p>}
      <div className="actions">
        {ANSWERS.map((answer) => (
          <button
            key={answer}
            type="button"
            disabled={!connected || choice !== null}
            onClick={() => {
              void store
                .answerGate(chatId, row.cardId, answer)
                .then((answered) => {
                  if (
                    answered &&
                    answer === "keepWorking" &&
                    store.getSnapshot().openChatId === chatId
                  ) {
                    fallbackFocus()?.focus();
                  }
                });
            }}
          >
            {GATE_COPY[answer]}
          </button>
        ))}
      </div>
      {sent?.error != null && <div className="ask-error">{sent.error}</div>}
    </div>
  );
}

function Result({ tone, text }: { tone: ResultTone; text: string }) {
  return (
    <span className={`result ${tone}`}>
      <Escaped text={text} oneLine />
    </span>
  );
}

// G10, G11: one item per layer, opening to each check and what the checks changed; the divider and the review card draw the judge's reasons.
export function GateStrip({
  gate,
  open,
  setOpen,
}: {
  gate: TaskGate | null;
  open: boolean;
  setOpen: (open: boolean) => void;
}) {
  if (gate === null) {
    return <Result tone="open" text={GATE_COPY.unknown} />;
  }
  const checks = gate.layers.flatMap((layer) => layer.checks);
  return (
    <>
      <button
        type="button"
        className="tool-line gate-strip"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        <span className="caret">{open ? "▾" : "▸"}</span>{" "}
        {gate.layers.map((layer, i) => (
          <Fragment key={i}>
            {i > 0 && " · "}
            <Result tone={gateLayerTone(layer)} text={gateLayerCopy(layer)} />
          </Fragment>
        ))}
        {gate.failedRuns > 0 &&
          `${gate.layers.length > 0 ? " · " : ""}${GATE_COPY.after(gate.failedRuns)}`}
      </button>
      {open && (
        <div className="gate-detail">
          {checks.length > 0 && (
            <ul>
              {checks.map((check, i) => (
                <li key={i}>
                  <Result
                    tone={gateCheckTone(check)}
                    text={`${check.name} · ${gateCheckCopy(check)}`}
                  />
                </li>
              ))}
            </ul>
          )}
          {gate.changedByChecks.length > 0 && (
            <>
              <div>{GATE_COPY.changed}</div>
              <ul>
                {gate.changedByChecks.map(({ path }) => (
                  <li key={path}>
                    <code>
                      <Escaped text={path} oneLine />
                    </code>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
    </>
  );
}

// G11, E2: a judge's reasons, below every line svapna wrote.
export function GateReasons({ gate }: { gate: TaskGate }) {
  return (
    <>
      {gate.layers
        .flatMap((layer) => layer.verdict?.reasons ?? [])
        .map((text, i) => (
          <div key={i} className="gate-detail">
            <div className="says-label">{GATE_COPY.judgeSays}</div>
            <div className="gate-reasons">
              <Escaped text={text} />
            </div>
          </div>
        ))}
    </>
  );
}
