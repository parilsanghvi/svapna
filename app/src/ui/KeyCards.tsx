// The key of one provider, and the list of both (Claude C5 K1 to K4).
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { ProviderId } from "../generated/ProviderId";
import { KEYS_COPY, WAY_COPY } from "../model/modelCopy";
import type { KeyCard as KeyCardState } from "../model/modelPicks";
import { PROVIDERS, PROVIDER_FULL, jobsOn, modelName } from "../model/models";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Card } from "./Cards";
import { useOffline } from "./memory/Writes";
import { Button } from "./parts/Button";
import { Choice } from "./parts/Field";

const WHICH = PROVIDERS.map((value) => ({
  value,
  label: KEYS_COPY.choice[value],
}));

const ERROR_COPY = {
  wrongProvider: KEYS_COPY.looksClaude,
  notAClaudeKey: KEYS_COPY.notClaude,
  notAnApiKey: KEYS_COPY.notApi,
  notStored: KEYS_COPY.notStored,
};

// An admin key or a login token is no API key of either provider, which svapna says itself.
const CLAUDE_KEY = /^sk-ant-(?!admin|oat)/;

const isWrongCard = (provider: ProviderId, key: string): boolean =>
  provider === "gemini" && CLAUDE_KEY.test(key.trim());

function thenCopy(card: KeyCardState, isAgreed: boolean): string | null {
  const { pick, provider } = card;
  if (pick === null) {
    return null;
  }
  if (pick.kind === "chat") {
    return KEYS_COPY.thenChat(modelName(pick.model));
  }
  return pick.job === "dreams" && isAgreed
    ? KEYS_COPY.thenDreams(provider)
    : KEYS_COPY.thenJob(pick.job, provider);
}

function introCopy(card: KeyCardState): string {
  if (card.isOpen || card.hasSavedClaude) {
    return KEYS_COPY.kept;
  }
  return card.isReplacing ? KEYS_COPY.replaces : KEYS_COPY.needs(card.provider);
}

function KeyLink({
  store,
  provider,
}: {
  store: AppStore;
  provider: ProviderId;
}) {
  const url = KEYS_COPY.url[provider];
  const open = () => {
    store.openUrl(url);
  };
  return (
    <a
      className="md-link"
      role="link"
      tabIndex={0}
      title={url}
      onClick={(e) => {
        e.preventDefault();
        open();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          open();
        }
      }}
    >
      {KEYS_COPY.get(provider)}
    </a>
  );
}

// S8, N3: an uncontrolled password field, emptied at once as it goes to set_key; a Claude key in the Gemini card stays until its own button is pressed.
function KeyForm({ store, card }: { store: AppStore; card: KeyCardState }) {
  const input = useRef<HTMLInputElement>(null);
  const ids = useId();
  const [isEmpty, setEmpty] = useState(false);
  const offline = useOffline(store);
  const isOnline = useAppState(store, (s) => s.connection === "connected");
  const hasClaude = useAppState(store, () =>
    store.picks.keys().includes("claude"),
  );
  const isAgreed = useAppState(
    store,
    (s) =>
      s.dreams.settings?.enabled === true &&
      s.dreams.settings.agreed.includes(card.provider),
  );
  const isClaudes = card.error === "wrongProvider";
  const save = (as?: ProviderId) => {
    const el = input.current;
    if (el === null || el.value.trim() === "") {
      setEmpty(true);
      el?.focus();
      return;
    }
    if (!isOnline || card.isBusy) {
      return;
    }
    setEmpty(false);
    if (as === undefined && isWrongCard(card.provider, el.value)) {
      store.picks.keyIsClaudes();
      return;
    }
    const key = el.value;
    el.value = "";
    void store.picks.save(key, as).then((isStored) => {
      if (!isStored) {
        el.focus();
      }
    });
  };
  const then = thenCopy(card, isAgreed);
  const error = isEmpty
    ? KEYS_COPY.empty
    : card.error === null
      ? null
      : ERROR_COPY[card.error];
  // In a small window the field and its error come into view, and the title scrolls away instead; there the whole card scrolls.
  useEffect(() => {
    const form = input.current?.form;
    for (const box of [form, form?.closest("dialog")]) {
      if (box != null) {
        box.scrollTop = box.scrollHeight;
      }
    }
  }, [error]);
  return (
    <>
      <form
        id={`${ids}-form`}
        className="memory-dialog-body"
        onSubmit={(e) => {
          e.preventDefault();
          if (!isClaudes) {
            save();
          }
        }}
      >
        {card.isOpen && (
          <>
            <p>{KEYS_COPY.which}</p>
            <Choice
              className="stacked"
              label={KEYS_COPY.which}
              hideLabel
              options={WHICH}
              value={card.provider}
              onPick={(provider) => {
                store.picks.chooseProvider(provider);
              }}
            />
          </>
        )}
        {card.hasSavedClaude && <p>{KEYS_COPY.savedClaude}</p>}
        <p>
          {introCopy(card)} <KeyLink store={store} provider={card.provider} />
        </p>
        {then !== null && !isClaudes && (
          <p>
            <Escaped text={then} oneLine />
          </p>
        )}
        <label className="field-label" htmlFor={`${ids}-key`}>
          {KEYS_COPY.title(card.provider)}
        </label>
        <input
          ref={input}
          id={`${ids}-key`}
          className="key-input"
          type="password"
          autoComplete="off"
          spellCheck={false}
          aria-invalid={error !== null}
          aria-describedby={error === null ? undefined : `${ids}-error`}
          onInput={() => {
            setEmpty(false);
            store.picks.keyEdited();
          }}
        />
        {error !== null && (
          <div id={`${ids}-error`} className="field-error" role="alert">
            {error}
          </div>
        )}
      </form>
      <div className="memory-dialog-foot">
        <div className="actions">
          {isClaudes ? (
            <Button
              kind="primary"
              disabled={!isOnline}
              aria-disabled={card.isBusy || undefined}
              aria-describedby={offline}
              onClick={() => {
                save("claude");
              }}
            >
              {hasClaude ? KEYS_COPY.replaceClaude : KEYS_COPY.saveClaude}
            </Button>
          ) : (
            <Button
              submit
              form={`${ids}-form`}
              kind="primary"
              disabled={!isOnline}
              aria-disabled={card.isBusy || undefined}
              aria-describedby={offline}
            >
              {KEYS_COPY.save}
            </Button>
          )}
          <Button
            onClick={() => {
              store.picks.closeCard();
            }}
          >
            {KEYS_COPY.notNow}
          </Button>
        </div>
      </div>
    </>
  );
}

export function KeyCard({ store }: { store: AppStore }) {
  const card = useAppState(store, () => store.picks.card());
  if (card === null) {
    return null;
  }
  return (
    <Card
      title={card.isOpen ? KEYS_COPY.titleAny : KEYS_COPY.title(card.provider)}
      onClose={() => {
        store.picks.closeCard();
      }}
    >
      {card.step === "saved" ? (
        <>
          <p>{WAY_COPY.saved}</p>
          <div className="actions">
            <Button
              kind="primary"
              autoFocus
              onClick={() => {
                void store.picks.goOn();
              }}
            >
              {WAY_COPY.continue}
            </Button>
          </div>
        </>
      ) : (
        <KeyForm store={store} card={card} />
      )}
    </Card>
  );
}

function RemoveAsk({
  store,
  provider,
}: {
  store: AppStore;
  provider: ProviderId;
}) {
  const text = useId();
  const offline = useOffline(store);
  const isOnline = useAppState(store, (s) => s.connection === "connected");
  const isBusy = useAppState(store, (s) => s.models.keyList?.isBusy === true);
  const hasFailed = useAppState(
    store,
    (s) => s.models.keyList?.hasFailed === true,
  );
  const jobs = useAppState(store, (s) => s.models.jobs);
  const isOff = useAppState(store, (s) => s.dreams.settings?.enabled !== true);
  const also = jobs === null ? [] : jobsOn(jobs, provider, isOff);
  return (
    <div className="key-ask" role="alertdialog" aria-describedby={text}>
      <p id={text}>
        {KEYS_COPY.ask(provider)}
        {also.length > 0 && ` ${KEYS_COPY.askJobs(provider, also)}`}
      </p>
      {hasFailed && <div className="ask-error">{KEYS_COPY.notRemoved}</div>}
      <div className="actions">
        <Button
          kind="danger"
          disabled={!isOnline}
          aria-disabled={isBusy || undefined}
          aria-describedby={offline}
          onClick={() => {
            void store.picks.removeKey(provider);
          }}
        >
          {KEYS_COPY.yes}
        </Button>
        <Button
          autoFocus
          onClick={() => {
            store.picks.askRemove(null);
          }}
        >
          {KEYS_COPY.no}
        </Button>
      </div>
    </div>
  );
}

function KeyRow({
  store,
  provider,
  isAsked,
}: {
  store: AppStore;
  provider: ProviderId;
  isAsked: boolean;
}) {
  const name = useId();
  const has = useAppState(store, () => store.picks.keys().includes(provider));
  const add = () => {
    store.picks.addKey(provider, has);
  };
  // The question took the focus with it; the row's last button takes it back.
  const row = useRef<HTMLDivElement>(null);
  const wasAsked = useRef(isAsked);
  useLayoutEffect(() => {
    if (wasAsked.current && !isAsked) {
      [...(row.current?.querySelectorAll("button") ?? [])].at(-1)?.focus();
    }
    wasAsked.current = isAsked;
  }, [isAsked]);
  return (
    <div ref={row} className="key-row" role="group" aria-labelledby={name}>
      <div>
        <p id={name}>{PROVIDER_FULL[provider]}</p>
        <p className="quiet">{has ? KEYS_COPY.stored : KEYS_COPY.none}</p>
      </div>
      {isAsked ? (
        <RemoveAsk store={store} provider={provider} />
      ) : (
        <div className="actions">
          {has ? (
            <>
              <Button onClick={add}>{KEYS_COPY.replace}</Button>
              <Button
                onClick={() => {
                  store.picks.askRemove(provider);
                }}
              >
                {KEYS_COPY.remove}
              </Button>
            </>
          ) : (
            <Button onClick={add}>{KEYS_COPY.add}</Button>
          )}
        </div>
      )}
    </div>
  );
}

export function ApiKeysCard({ store }: { store: AppStore }) {
  const isOpen = useAppState(store, (s) => s.models.keyList !== null);
  const asks = useAppState(store, (s) => s.models.keyList?.asks ?? null);
  if (!isOpen) {
    return null;
  }
  return (
    <Card
      title={KEYS_COPY.list}
      onClose={() => {
        if (asks === null) {
          store.picks.closeKeys();
        } else {
          store.picks.askRemove(null);
        }
      }}
    >
      <div className="memory-dialog-body">
        {PROVIDERS.map((provider) => (
          <KeyRow
            key={provider}
            store={store}
            provider={provider}
            isAsked={asks === provider}
          />
        ))}
      </div>
      <div className="memory-dialog-foot">
        <div className="actions">
          <Button
            onClick={() => {
              store.picks.closeKeys();
            }}
          >
            {KEYS_COPY.close}
          </Button>
        </div>
      </div>
    </Card>
  );
}
