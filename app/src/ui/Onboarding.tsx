// The setup card above a fresh chat's composer, the onboarding chat's own bar and its draft's row (O9 C, B).
import { useState } from "react";
import type { Row } from "../model/chat";
import { FORM_COPY, ONBOARDING_COPY, proposalCopy } from "../model/copy";
import type { OnboardingDraft } from "../model/onboarding";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { folderOf } from "./Chrome";
import { Confirm } from "./Confirm";
import { FieldError } from "./parts/Field";

// UI-1 DF4: opening a draft asks first when that would drop another one's edits.
function useReview(store: AppStore, chatId: string) {
  const [asking, setAsking] = useState<OnboardingDraft | null>(null);
  return {
    asking: asking !== null,
    review: (draft: OnboardingDraft) => {
      if (store.dropsEdits(draft)) {
        setAsking(draft);
      } else {
        store.openDraft(chatId, draft);
      }
    },
    confirm: asking !== null && (
      <Confirm
        label={FORM_COPY.loseClose}
        text={FORM_COPY.loseText}
        confirm={FORM_COPY.loseClose}
        cancel={FORM_COPY.keepEditing}
        disabled={false}
        onConfirm={() => {
          store.openDraft(chatId, asking);
        }}
        onClose={() => {
          setAsking(null);
        }}
      />
    ),
  };
}

export function SetupCard({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const card = useAppState(store, () => store.setupCard(chatId));
  const info = useAppState(store, (s) => s.sidebar[chatId]?.info);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const call = useAppState(store, () =>
    store.onboardingCall(info?.projectId ?? ""),
  );
  const { asking, review, confirm } = useReview(store, chatId);
  if (card === null || info === undefined) {
    return null;
  }
  const { projectId, folder } = info;
  return (
    <div className="setup-card" role="group" aria-label={ONBOARDING_COPY.title}>
      <h2 className="card-title">{ONBOARDING_COPY.title}</h2>
      {card !== "looking" && (
        <p>
          {card === "draft" ? ONBOARDING_COPY.drafted : ONBOARDING_COPY.line}
        </p>
      )}
      <div className="actions">
        {card === "setUp" && (
          <button
            type="button"
            className="primary"
            disabled={!connected || call.busy}
            onClick={() => {
              void store.startOnboarding(projectId, folder);
            }}
          >
            {ONBOARDING_COPY.setUp}
          </button>
        )}
        {card === "draft" && (
          <button
            type="button"
            className="primary"
            disabled={asking}
            onClick={() => {
              const draft = store.waitingDraft(projectId);
              if (draft !== null) {
                review(draft);
              }
            }}
          >
            {ONBOARDING_COPY.review}
          </button>
        )}
        <button
          type="button"
          className="ghost"
          disabled={!connected || call.busy}
          onClick={() => {
            void store.skipOnboarding(projectId);
          }}
        >
          {ONBOARDING_COPY.skip}
        </button>
      </div>
      {card === "draft" && confirm}
      <FieldError text={call.error} />
    </div>
  );
}

// B2: in place of the composer and the mode indicator.
export function OnboardingBar({
  store,
  chatId,
  projectId,
  active,
}: {
  store: AppStore;
  chatId: string;
  projectId: string;
  active: boolean;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const project = useAppState(store, () => folderOf(store, projectId));
  return (
    <div className="onboarding-bar">
      <span className="help">
        {ONBOARDING_COPY.noMessagesBefore}
        <code>
          <Escaped text={project} />
        </code>
        {ONBOARDING_COPY.noMessagesAfter}
      </span>
      {active && (
        <button
          type="button"
          className="stop"
          disabled={!connected}
          onClick={() => {
            void store.cancel(chatId);
          }}
        >
          Stop
        </button>
      )}
    </div>
  );
}

export function ProposalRow({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: Extract<Row, { kind: "proposal" }>;
}) {
  const { asking, review, confirm } = useReview(store, chatId);
  return (
    <div className="row proposal">
      <p>{proposalCopy(row.proposal)}</p>
      <button
        type="button"
        disabled={asking}
        onClick={() => {
          review({ chatId, seq: row.seq, proposal: row.proposal });
        }}
      >
        {ONBOARDING_COPY.review}
      </button>
      {confirm}
    </div>
  );
}
