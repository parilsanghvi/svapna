// The one question that turns dreams on (V2.5 D10b CS1, CS2).
import { useId, useLayoutEffect, useRef, useState } from "react";
import type { DreamSettingsResult } from "../../generated/DreamSettingsResult";
import type { ProviderId } from "../../generated/ProviderId";
import { DREAM_COPY, type DreamKey, say } from "../../model/dreamCopy";
import { PRICED_LIMIT, newProviders, providersNamed } from "../../model/dreams";
import { type Words, wordsText } from "../../model/memoryCopy";
import {
  PROVIDER_NAME,
  START_MODEL,
  modelName,
  providerOf,
} from "../../model/models";
import { type AppStore, useAppState } from "../../model/store";
import { Card } from "../Cards";
import { Sentence } from "../memory/Bits";
import { Tick } from "../parts/Field";
import { Act, useAsked } from "./parts";

// CS1: a press so soon after the question was drawn was meant for something else.
const TOO_SOON_MS = 500;

// The models a dream can use that svapna knows a price for (Claude C8 P5).
const PRICES: Readonly<
  Record<string, { cost: DreamKey; most: DreamKey } | undefined>
> = {
  "gemini-helium": { cost: "CS3.cost", most: "CS2.limit.standard" },
  "claude-sonnet-5-6": {
    cost: "CS3.cost.sonnet",
    most: "CS2.limit.standard.sonnet",
  },
};

const pricesOf = ({ models }: DreamSettingsResult) =>
  models.dream === models.dreamSkeptic ? PRICES[models.dream] : undefined;

// CS3: what a night costs, and where it stops; a limit of 0 costs nothing.
export function costWords(s: DreamSettingsResult): Words {
  const { nightlyTokens, usualTokens, models } = s;
  if (nightlyTokens === 0) {
    return say("CS3.zero");
  }
  const prices = pricesOf(s);
  if (prices === undefined) {
    return say("CS3.priceUnknown", usualTokens);
  }
  return [
    ...say(prices.cost, modelName(models.dream)),
    ...(nightlyTokens === PRICED_LIMIT ? [" ", ...say(prices.most)] : []),
  ];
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

// What a yes agrees to; `isShort` leaves out what an earlier yes already covered.
function Points({
  store,
  settings,
  isShort = false,
}: {
  store: AppStore;
  settings: DreamSettingsResult;
  isShort?: boolean;
}) {
  const { providers, nightlyTokens, models } = settings;
  const hasOld = useAppState(store, () => store.hasOldChats());
  const isLimitSaid =
    nightlyTokens === 0 ||
    (pricesOf(settings) !== undefined && nightlyTokens === PRICED_LIMIT);
  return (
    <ul className="dream-points">
      <li>
        {DREAM_COPY["CS2.reads"]}{" "}
        <Sentence
          words={say(
            providers.length > 1 ? "CS2.sends.more" : "CS2.sends",
            providersNamed(providers),
          )}
        />
        {hasOld && ` ${DREAM_COPY["CS2.oldChats"]}`}
      </li>
      {!isShort && <li>{DREAM_COPY["CS2.when"]}</li>}
      <li>
        {DREAM_COPY["CS2.key"]} <Sentence words={costWords(settings)} />
        {!isLimitSaid && (
          <>
            {" "}
            <Sentence words={say("CS2.limit", nightlyTokens)} />
          </>
        )}
        {nightlyTokens > 0 &&
          providerOf(models.dream) === "claude" &&
          ` ${DREAM_COPY["CS2.noNight"]}`}
      </li>
      {!isShort && <li>{DREAM_COPY["CS2.typedOnly"]}</li>}
      {!isShort && <li>{DREAM_COPY["CS2.windows"]}</li>}
    </ul>
  );
}

const isProvider = (name: string | undefined): name is ProviderId =>
  name === "gemini" || name === "claude";

export function Consent({
  store,
  settings,
  isPage,
}: {
  store: AppStore;
  settings: DreamSettingsResult;
  isPage: boolean;
}) {
  const { providers, agreed } = settings;
  const { busy, failed, isNew } = useAppState(store, (s) => s.dreams.consent);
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

  const isMeant = () => performance.now() - drawnAt.current >= TOO_SOON_MS;
  const answer = (isYes: boolean) => () => {
    if (isMeant()) {
      void store.dreaming.consent(isYes, providers, keepAwake);
    }
  };
  // Claude C8 P1: config.toml names another provider while dreams are on.
  const [to] = newProviders(settings);
  const [from] = agreed;
  const isSwitch =
    settings.enabled === true && isProvider(to) && isProvider(from);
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
      <Points store={store} settings={settings} />
      <KeepAwake
        isOn={keepAwake}
        onChange={() => {
          setPicked(!keepAwake);
        }}
      />
      {failed && <div className="ask-error">{DREAM_COPY["CS1.failed"]}</div>}
      <div className="actions">
        <Act
          store={store}
          kind={isPage ? "primary" : "secondary"}
          off={busy}
          onClick={answer(true)}
        >
          {isSwitch
            ? wordsText(say("CS2.use", PROVIDER_NAME[to]))
            : DREAM_COPY["CS1.on"]}
        </Act>
        {isSwitch && (
          <Act
            store={store}
            off={busy}
            onClick={() => {
              if (isMeant()) {
                void store.picks.setJob("dreams", START_MODEL[from], true);
              }
            }}
          >
            {wordsText(say("CS2.stay", PROVIDER_NAME[from]))}
          </Act>
        )}
        {settings.enabled === null && (
          <Act store={store} off={busy} onClick={answer(false)}>
            {DREAM_COPY["CS1.no"]}
          </Act>
        )}
      </div>
    </section>
  );
}

function KeepAwake({
  isOn,
  onChange,
}: {
  isOn: boolean;
  onChange: () => void;
}) {
  return (
    <Tick checked={isOn} onChange={onChange}>
      {DREAM_COPY["CS1.keepAwake"]}
    </Tick>
  );
}

// Claude C5 W8: a model picked for dreams that needs a yes; without one, or while dreams are off, this is the whole first question.
export function DreamPickCard({ store }: { store: AppStore }) {
  const model = useAppState(store, (s) => s.models.dreamPick);
  const settings = useAppState(store, (s) => s.dreams.settings);
  return model === null || settings === null ? null : (
    <PickQuestion key={model} store={store} model={model} was={settings} />
  );
}

function PickQuestion({
  store,
  model,
  was,
}: {
  store: AppStore;
  model: string;
  was: DreamSettingsResult;
}) {
  const { busy, failed } = useAppState(store, (s) => s.dreams.consent);
  const [picked, setPicked] = useState<boolean | null>(null);
  const keepAwake = picked ?? was.keepAwake;
  const provider = providerOf(model);
  const [from] = was.agreed;
  const isSwitch = was.enabled === true && isProvider(from);
  const settings = {
    ...was,
    providers: [provider],
    models: { dream: model, dreamSkeptic: model },
  };
  const close = () => {
    store.picks.closeDreamPick();
  };
  const answer = (isYes: boolean) => () => {
    void store.dreaming
      .consent(isYes, [provider], keepAwake, model)
      .then((isStored) => {
        if (isStored) {
          close();
        }
      });
  };
  return (
    <Card
      title={
        isSwitch
          ? wordsText(say("CS2.pick.title", PROVIDER_NAME[provider]))
          : DREAM_COPY["CS1.title"]
      }
      isRead
      onClose={close}
    >
      <p>
        {isSwitch ? (
          <Sentence
            words={say(
              "CS2.pick.lead",
              modelName(was.models.dream),
              modelName(model),
            )}
          />
        ) : (
          DREAM_COPY["CS2.lead"]
        )}
      </p>
      <Points store={store} settings={settings} isShort={isSwitch} />
      {!isSwitch && (
        <KeepAwake
          isOn={keepAwake}
          onChange={() => {
            setPicked(!keepAwake);
          }}
        />
      )}
      {failed && <div className="ask-error">{DREAM_COPY["CS1.failed"]}</div>}
      <div className="actions">
        <Act store={store} kind="primary" off={busy} onClick={answer(true)}>
          {isSwitch
            ? wordsText(say("CS2.use", PROVIDER_NAME[provider]))
            : DREAM_COPY["CS1.on"]}
        </Act>
        <Act
          store={store}
          off={busy}
          onClick={isSwitch ? close : answer(false)}
        >
          {isSwitch
            ? wordsText(say("CS2.stay", PROVIDER_NAME[from]))
            : DREAM_COPY["CS1.no"]}
        </Act>
      </div>
    </Card>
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
