// The one question that turns dreams on (V2.5 D10b CS1, CS2).
import { useId, useLayoutEffect, useRef, useState } from "react";
import type { DreamSettingsResult } from "../../generated/DreamSettingsResult";
import { DREAM_COPY, say } from "../../model/dreamCopy";
import {
  PRICED_LIMIT,
  PRICED_NAME,
  isPriced,
  newProviders,
  providersNamed,
} from "../../model/dreams";
import type { Words } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Sentence } from "../memory/Bits";
import { Tick } from "../parts/Field";
import { Act, useAsked } from "./parts";

// CS1: a press so soon after the question was drawn was meant for something else.
const TOO_SOON_MS = 500;

// CS3: what a night costs, and where it stops; a limit of 0 costs nothing.
export function costWords(s: DreamSettingsResult): Words {
  if (s.nightlyTokens === 0) {
    return say("CS3.zero");
  }
  return isPriced(s)
    ? [
        ...say("CS3.cost", PRICED_NAME),
        ...(s.nightlyTokens === PRICED_LIMIT
          ? [" ", ...say("CS2.limit.standard")]
          : []),
      ]
    : say("CS3.priceUnknown", s.usualTokens);
}

function Lead({ settings }: { settings: DreamSettingsResult }) {
  const { agreed, providers } = settings;
  const added = newProviders(settings);
  if (agreed.length === 0 || added.length === 0) {
    return DREAM_COPY["CS2.lead"];
  }
  return (
    <Sentence
      words={say(
        providers.some((p) => agreed.includes(p))
          ? "CS2.otherProvider"
          : "CS2.otherProvider.instead",
        providersNamed(added),
        providersNamed(agreed),
      )}
    />
  );
}

export function Consent({
  store,
  settings,
  isPage,
}: {
  store: AppStore;
  settings: DreamSettingsResult;
  isPage: boolean;
}) {
  const { providers, nightlyTokens } = settings;
  const { busy, failed, isNew } = useAppState(store, (s) => s.dreams.consent);
  const hasOld = useAppState(store, () => store.hasOldChats());
  const [picked, setPicked] = useState<boolean | null>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const titleId = useId();
  const keepAwake = picked ?? settings.keepAwake;

  const names = JSON.stringify(providers);
  const [first] = useState(names);
  const drawnAt = useRef(0);
  useLayoutEffect(() => {
    drawnAt.current = performance.now();
  }, [names]);
  useAsked(store, { card: heading });

  const answer = (isYes: boolean) => () => {
    if (performance.now() - drawnAt.current >= TOO_SOON_MS) {
      void store.dreaming.consent(isYes, providers, keepAwake);
    }
  };
  return (
    <section
      className="panel needs dream-card"
      role="group"
      aria-labelledby={titleId}
    >
      <h2 ref={heading} id={titleId} className="panel-title" tabIndex={-1}>
        {DREAM_COPY["CS1.title"]}
      </h2>
      {(names !== first || isNew) && (
        <p className="memory-danger">{DREAM_COPY["CS2.changed"]}</p>
      )}
      <p>
        <Lead settings={settings} />
      </p>
      <ul className="dream-points">
        <li>
          <Sentence
            words={say(
              providers.length > 1 ? "CS2.sends.more" : "CS2.sends",
              providersNamed(providers),
            )}
          />
          {hasOld && ` ${DREAM_COPY["CS2.oldChats"]}`}
        </li>
        <li>{DREAM_COPY["CS2.when"]}</li>
        <li>
          {DREAM_COPY["CS2.key"]} <Sentence words={costWords(settings)} />
          {nightlyTokens > 0 &&
            !(isPriced(settings) && nightlyTokens === PRICED_LIMIT) && (
              <>
                {" "}
                <Sentence words={say("CS2.limit", nightlyTokens)} />
              </>
            )}
        </li>
        <li>{DREAM_COPY["CS2.typedOnly"]}</li>
        <li>{DREAM_COPY["CS2.windows"]}</li>
      </ul>
      <Tick
        checked={keepAwake}
        onChange={() => {
          setPicked(!keepAwake);
        }}
      >
        {DREAM_COPY["CS1.keepAwake"]}
      </Tick>
      {failed && <div className="ask-error">{DREAM_COPY["CS1.failed"]}</div>}
      <div className="actions">
        <Act
          store={store}
          kind={isPage ? "primary" : "secondary"}
          off={busy}
          onClick={answer(true)}
        >
          {DREAM_COPY["CS1.on"]}
        </Act>
        {settings.enabled === null && (
          <Act store={store} off={busy} onClick={answer(false)}>
            {DREAM_COPY["CS1.no"]}
          </Act>
        )}
      </div>
    </section>
  );
}

// Above the message box of an empty new chat.
export function ChatConsent({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const settings = useAppState(store, (s) => s.dreams.settings);
  const isAsked = useAppState(store, () => store.asksForDreams(chatId));
  return isAsked && settings !== null ? (
    <Consent store={store} settings={settings} isPage={false} />
  ) : null;
}
