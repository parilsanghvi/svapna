// The three settings of dreams, at the foot of their page (V2.5 D10b CS3).
import { useId, useRef, useState } from "react";
import type { DreamSettingsResult } from "../../generated/DreamSettingsResult";
import { DREAM_COPY, say } from "../../model/dreamCopy";
import { limitOf } from "../../model/dreamPages";
import { type AppStore, useAppState } from "../../model/store";
import { Sentence } from "../memory/Bits";
import { useOffline } from "../memory/Writes";
import { FieldError, Tick, TypedNumber } from "../parts/Field";
import { costWords } from "./Consent";
import { Act, Failed, useAsked } from "./parts";

type Place = "off" | "keepAwake" | "limit";

function useSaid(store: AppStore, place: Place): string | null {
  return useAppState(store, ({ dreams: { settingSaid } }) =>
    settingSaid?.at === place ? DREAM_COPY[settingSaid.key] : null,
  );
}

function OnOff({ store, isOn }: { store: AppStore; isOn: boolean }) {
  const said = useSaid(store, "off");
  return (
    <>
      <div className="memory-bar">
        <span>{DREAM_COPY[isOn ? "CS1.isOn" : "RU3.off"]}</span>
        {isOn ? (
          <Act
            store={store}
            onClick={() => {
              void store.dreaming.turnOff();
            }}
          >
            {DREAM_COPY["CS3.off"]}
          </Act>
        ) : (
          <Act
            store={store}
            onClick={() => {
              store.dreaming.showCard();
            }}
          >
            {DREAM_COPY["CS3.on"]}
          </Act>
        )}
      </div>
      <FieldError text={said} />
    </>
  );
}

function KeepAwake({
  store,
  keepAwake,
}: {
  store: AppStore;
  keepAwake: boolean;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const said = useSaid(store, "keepAwake");
  return (
    <div className="field tick">
      <Tick
        checked={keepAwake}
        disabled={!connected}
        {...(offline === undefined ? {} : { about: offline })}
        onChange={() => {
          void store.dreaming.setKeepAwake(!keepAwake);
        }}
      >
        {DREAM_COPY["CS3.keepAwake"]}
      </Tick>
      <FieldError text={said} />
    </div>
  );
}

function Limit({
  store,
  settings,
}: {
  store: AppStore;
  settings: DreamSettingsResult;
}) {
  const { nightlyTokens } = settings;
  const raised = useAppState(store, (s) => s.dreams.raised);
  const said = useSaid(store, "limit");
  const [typed, setTyped] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const id = useId();
  useAsked(store, { limit: input });
  const value = typed ?? nightlyTokens.toLocaleString("en-US");
  const isSame = limitOf(value) === nightlyTokens;
  const save = () => {
    if (!isSame) {
      void store.dreaming.setLimit(value).then((isSaved) => {
        if (isSaved) {
          setTyped((now) => (now === value ? null : now));
        }
      });
    }
  };
  return (
    <div className="field">
      <label className="field-label" htmlFor={id}>
        {DREAM_COPY["CS3.limit"]}
      </label>
      <div className="dream-limit">
        <TypedNumber
          ref={input}
          id={id}
          value={value}
          aria-invalid={said !== null}
          aria-describedby={
            said === null ? `${id}-help` : `${id}-error ${id}-help`
          }
          onChange={(e) => {
            setTyped(e.currentTarget.value);
          }}
          onEnter={save}
        />
        <Act store={store} off={isSame} onClick={save}>
          {DREAM_COPY["RU3.save"]}
        </Act>
      </div>
      <FieldError id={`${id}-error`} text={said} />
      <div id={`${id}-help`} className="help">
        <Sentence words={costWords(settings)} />
        {raised && ` ${DREAM_COPY["CS3.fromNextNight"]}`}
      </div>
    </div>
  );
}

export function DreamSettings({ store }: { store: AppStore }) {
  const settings = useAppState(store, (s) => s.dreams.settings);
  const fault = useAppState(store, (s) => s.dreams.settingsFault);
  const { dream = "", dreamSkeptic = "" } = settings?.models ?? {};
  return (
    <section>
      <h2>{DREAM_COPY["CS3.title"]}</h2>
      {fault !== null && (
        <Failed
          store={store}
          onAgain={() => {
            store.dreaming.readSettings();
          }}
        />
      )}
      {settings !== null && (
        <>
          <OnOff store={store} isOn={settings.enabled === true} />
          <KeepAwake store={store} keepAwake={settings.keepAwake} />
          <Limit store={store} settings={settings} />
          <p className="memory-note">
            <Sentence
              words={
                dream === dreamSkeptic
                  ? say("CS3.modelsInFile", { value: dream })
                  : say(
                      "CS3.modelsInFile.two",
                      { value: dream },
                      { value: dreamSkeptic },
                    )
              }
            />
          </p>
        </>
      )}
    </section>
  );
}
