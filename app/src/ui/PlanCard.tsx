// The agent's plan, with Accept at its end (b7 CD).
import { useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { ChatMode } from "../generated/ChatMode";
import { type PlanCardRow, isReplayed } from "../model/chat";
import { MODE_COPY, MODE_LABEL, PLAN_COPY } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { fallbackFocus } from "./Cards";
import { MarkdownText } from "./Markdown";
import { Button } from "./parts/Button";
import { Fold, useDetail } from "./parts/Fold";
import { Icon } from "./parts/Icon";
import { Menu } from "./parts/Menu";
import { Panel } from "./parts/Panel";

const AFTER: ChatMode[] = ["ask", "acceptEdits", "auto"];

interface CardProps {
  store: AppStore;
  chatId: string;
  row: PlanCardRow;
}

export function PlanCard(props: CardProps) {
  const { store, chatId, row } = props;
  const replayed = useAppState(store, (s) => isReplayed(s.views[chatId]));
  if (row.status !== "waiting") {
    return <FoldedPlan store={store} row={row} />;
  }
  return replayed ? <WaitingPlan {...props} /> : null;
}

function FoldedPlan({ store, row }: { store: AppStore; row: PlanCardRow }) {
  const [open, setOpen] = useDetail();
  return (
    <div className="row quiet" data-row={row.id} tabIndex={-1}>
      <Fold
        inline
        open={open}
        onToggle={() => {
          setOpen(!open);
        }}
        line={row.status === "accepted" ? PLAN_COPY.accepted : PLAN_COPY.over}
      >
        <div className="plan-text">
          <MarkdownText text={row.text} done onLink={store.openUrl} />
        </div>
      </Fold>
    </div>
  );
}

function WaitingPlan({ store, chatId, row }: CardProps) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const running = useAppState(store, (s) => {
    const state = s.sidebar[chatId]?.info.state;
    return state === "running" || state === "interrupted";
  });
  const sent = useAppState(store, (s) => s.planAnswers[row.planId]);
  const mode = useAppState(store, (s) => s.planModes[row.planId]) ?? row.before;
  const isOff = !connected || running || sent?.isSent === true;
  return (
    <Panel
      kind="needs"
      className={sent?.isSent === true ? "row pending" : "row"}
      role="group"
      aria-label={PLAN_COPY.title}
      data-card={row.id}
      tabIndex={-1}
    >
      <h2 className="panel-title" data-card-start="" tabIndex={-1}>
        {PLAN_COPY.title}
      </h2>
      <div className="plan-text">
        <MarkdownText text={row.text} done onLink={store.openUrl} />
      </div>
      <div className="actions">
        <Button
          kind="primary"
          disabled={isOff}
          onClick={() => {
            void store
              .acceptPlan(chatId, row.planId, mode)
              .then((isAccepted) => {
                if (
                  isAccepted &&
                  store.getSnapshot().openChatId === chatId &&
                  store.getSnapshot().mainView.kind === "chat"
                ) {
                  fallbackFocus()?.focus();
                }
              });
          }}
        >
          {PLAN_COPY.accept}
        </Button>
        <ModeAfter
          store={store}
          chatId={chatId}
          planId={row.planId}
          mode={mode}
          isOff={isOff}
        />
      </div>
      {sent?.error != null && <div className="ask-error">{sent.error}</div>}
      <p className="quiet">{PLAN_COPY.change}</p>
    </Panel>
  );
}

function ModeAfter({
  store,
  chatId,
  planId,
  mode,
  isOff,
}: {
  store: AppStore;
  chatId: string;
  planId: string;
  mode: ChatMode;
  isOff: boolean;
}) {
  const offered = useAppState(store, () => store.autoOffered());
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <div className="plan-anchor">
      <Button
        ref={button}
        disabled={isOff}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        {PLAN_COPY.then} {MODE_LABEL[mode]} <Icon name="chevron-down" />
      </Button>
      {/* A row is moved by a transform, which would hold a fixed menu. */}
      {open &&
        createPortal(
          <Menu
            label={PLAN_COPY.menu}
            className="mode-menu plan-menu"
            opener={() => button.current}
            onClose={() => {
              setOpen(false);
            }}
            items={AFTER.filter((m) => m !== "auto" || offered).map((m) => ({
              id: m,
              label: (
                <>
                  <strong>{MODE_LABEL[m]}:</strong> {MODE_COPY[m]}
                </>
              ),
              checked: m === mode,
              onChoose: () => {
                store.choosePlanMode(chatId, planId, m);
              },
            }))}
          />,
          document.body,
        )}
    </div>
  );
}
