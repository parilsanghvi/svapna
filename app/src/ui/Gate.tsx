// The checks in the chat: the card after failed runs, and what ran on a task's divider (O9 G).
import { Fragment, useLayoutEffect, useRef } from "react";
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import type { TaskGate } from "../generated/TaskGate";
import type { GateOutput } from "../generated/GateOutput";
import { type GateFailure, type Row, isReplayed } from "../model/chat";
import {
  GATE_COPY,
  type ResultTone,
  filesCopy,
  gateCheckCopy,
  gateCheckTone,
  gateFailureCopy,
  gateFoldCopy,
  gateLayerCopy,
  gateLayerTone,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { fallbackFocus } from "./Cards";
import { Button } from "./parts/Button";
import { Fold } from "./parts/Fold";
import { Panel } from "./parts/Panel";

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
  const says = row.failure?.layer?.verdict?.reasons;
  const choice = sent?.choice ?? null;
  return (
    <Panel
      kind="needs"
      className={choice === null ? "row" : "row pending"}
      role="group"
      aria-label={title}
      data-card={row.id}
      tabIndex={-1}
    >
      <h2 className="panel-title">{title}</h2>
      <FailingCheck failure={row.failure} />
      {row.filesChanged !== null && row.filesChanged > 0 && (
        <Button
          kind="ghost"
          className="file-link"
          data-from={`change:${row.cardId}`}
          onClick={() => {
            store.openChanges(
              chatId,
              { kind: "held", taskId: row.taskId },
              null,
              { chatId, row: row.id, key: `change:${row.cardId}` },
            );
          }}
        >
          {filesCopy(row.filesChanged)}
        </Button>
      )}
      {row.plan === "unavailable" && <p>{GATE_COPY.noPlan}</p>}
      {row.failure?.output != null && <Output output={row.failure.output} />}
      {says != null && <JudgeSays reasons={[says]} />}
      <div className="actions">
        {ANSWERS.map((answer) => (
          <Button
            key={answer}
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
          </Button>
        ))}
      </div>
      {sent?.error != null && <div className="ask-error">{sent.error}</div>}
    </Panel>
  );
}

// UI-2 GC3: the failing check and how it ended.
function FailingCheck({ failure }: { failure: GateFailure | null }) {
  const text = failure === null ? null : gateFailureCopy(failure);
  return text === null ? null : (
    <div className="gate-failing">
      <Result tone="failed" text={text} />
    </div>
  );
}

// UI-2 GC4, GC5: the end of the failing check's output, opened at its last line.
function Output({ output }: { output: GateOutput }) {
  const box = useRef<HTMLPreElement>(null);
  useLayoutEffect(() => {
    if (box.current !== null) {
      box.current.scrollTop = box.current.scrollHeight;
    }
  }, []);
  return (
    <div className="gate-output">
      <div className="says-label">{GATE_COPY.output}</div>
      {output.cut === true && (
        <div className="says-label">{GATE_COPY.outputCut}</div>
      )}
      <div className="gate-box">
        <pre ref={box} tabIndex={0} aria-label={GATE_COPY.output}>
          <Escaped text={output.text} />
        </pre>
      </div>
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
    <Fold
      open={open}
      inline
      onToggle={() => {
        setOpen(!open);
      }}
      line={
        <>
          {gate.layers.map((layer, i) => (
            <Fragment key={i}>
              {i > 0 && " · "}
              <Result tone={gateLayerTone(layer)} text={gateLayerCopy(layer)} />
            </Fragment>
          ))}
          {gate.failedRuns > 0 &&
            `${gate.layers.length > 0 ? " · " : ""}${GATE_COPY.after(gate.failedRuns)}`}
        </>
      }
    >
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
    </Fold>
  );
}

// G11, E2: a judge's reasons, below every line svapna wrote.
export function GateReasons({ gate }: { gate: TaskGate }) {
  return (
    <JudgeSays
      reasons={gate.layers.flatMap((layer) => layer.verdict?.reasons ?? [])}
    />
  );
}

function JudgeSays({ reasons }: { reasons: string[] }) {
  return (
    <>
      {reasons.map((text, i) => (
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
