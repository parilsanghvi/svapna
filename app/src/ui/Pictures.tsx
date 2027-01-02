// Pictures in the message box and in the chat (b8 WI).
import { useEffect, useId, useRef, useState } from "react";
import { type SentPicture } from "../model/chat";
import { PICTURE_COPY } from "../model/copy";
import type { Draft, DraftPicture } from "../model/draft";
import { addressOf } from "../model/pictures";
import { type AppStore, useAppState } from "../model/store";
import { reasonOf } from "../relay/types";
import { Card } from "./Cards";
import { Button } from "./parts/Button";
import { Icon } from "./parts/Icon";

const MOST_HIGH = 160;

const nameOf = ({ number, width, height }: SentPicture): string =>
  `${PICTURE_COPY.name(number)}, ${PICTURE_COPY.size(width, height)}`;

function BoxPicture({
  of,
  onTakeOut,
}: {
  of: DraftPicture;
  onTakeOut: () => void;
}) {
  const [address, setAddress] = useState<string | null>(null);
  const { bytes, picture } = of;
  useEffect(() => {
    if (bytes === null) {
      return undefined;
    }
    const made = addressOf(bytes);
    setAddress(made);
    return () => {
      URL.revokeObjectURL(made);
    };
  }, [bytes]);
  const name = picture === null ? PICTURE_COPY.reading : nameOf(picture);
  return (
    <li
      className={of.isReady ? "box-picture" : "box-picture reading"}
      tabIndex={0}
      aria-label={of.isReady ? name : PICTURE_COPY.reading}
      aria-busy={!of.isReady}
      onKeyDown={(e) => {
        if (e.key === "Backspace" || e.key === "Delete") {
          e.preventDefault();
          onTakeOut();
        }
      }}
    >
      {address !== null && <img src={address} alt="" />}
      {picture !== null && (
        <span className="picture-number" aria-hidden="true">
          {picture.number}
        </span>
      )}
      <Button
        className="picture-out"
        aria-label={PICTURE_COPY.takeOut(picture?.number ?? null)}
        title={PICTURE_COPY.takeOut(picture?.number ?? null)}
        onClick={onTakeOut}
      >
        <Icon name="x" />
      </Button>
    </li>
  );
}

// WI1: one row above the text; what takes focus after a picture went is the next one, or the text.
export function BoxPictures({
  store,
  chatId,
  draft,
  toText,
}: {
  store: AppStore;
  chatId: string;
  draft: Draft;
  toText: () => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  const pictures = draft.getPictures();
  if (pictures.length === 0) {
    return null;
  }
  return (
    <ul ref={list} className="box-pictures" aria-label={PICTURE_COPY.inBox}>
      {pictures.map((of, i) => (
        <BoxPicture
          key={of.key}
          of={of}
          onTakeOut={() => {
            const items = list.current?.children;
            const next = items?.[i + 1] ?? items?.[i - 1];
            store.takePictureOut(chatId, of.key);
            if (next instanceof HTMLElement) {
              next.focus();
            } else {
              toText();
            }
          }}
        />
      ))}
    </ul>
  );
}

// Its address while it is on screen; the error when it can't be shown.
function useShown(
  store: AppStore,
  chatId: string,
  pictureId: string,
): { address: string | null; isUnreadable: boolean } {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const [address, setAddress] = useState<string | null>(null);
  const [isUnreadable, setIsUnreadable] = useState(false);
  const hasIt = address !== null;
  const wants = connected || hasIt;
  useEffect(
    () =>
      wants
        ? store.showPicture(chatId, pictureId, (made, error) => {
            setAddress(made);
            setIsUnreadable(reasonOf(error) === "pictureUnreadable");
          })
        : undefined,
    [store, chatId, pictureId, wants],
  );
  return { address, isUnreadable };
}

function LargePicture({
  store,
  chatId,
  picture,
  address,
  onClose,
}: {
  store: AppStore;
  chatId: string;
  picture: SentPicture;
  address: string;
  onClose: () => void;
}) {
  const canUse = useAppState(store, () => store.pictureChat() === chatId);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const [phase, setPhase] = useState<"look" | "ask" | "busy">("look");
  const [error, setError] = useState<string | null>(null);
  const closer = useRef<HTMLButtonElement>(null);
  const keeper = useRef<HTMLButtonElement>(null);
  const asks = phase !== "look";
  const askId = useId();
  useEffect(() => {
    (asks ? keeper : closer).current?.focus();
  }, [asks]);
  const remove = async () => {
    setPhase("busy");
    const wrong = await store.deletePicture(chatId, picture.id);
    if (wrong === null) {
      onClose();
    } else {
      setError(wrong);
      setPhase("look");
    }
  };
  return (
    <Card
      title={PICTURE_COPY.name(picture.number)}
      initialFocus={closer}
      onClose={() => {
        if (asks) {
          setPhase("look");
        } else {
          onClose();
        }
      }}
    >
      <div className="large-picture">
        <img src={address} alt={nameOf(picture)} />
      </div>
      {error !== null && <p className="composer-error">{error}</p>}
      {asks && <p id={askId}>{PICTURE_COPY.deleteAsk}</p>}
      <div className="actions">
        {asks ? (
          <>
            <Button
              kind="danger"
              aria-describedby={askId}
              disabled={!connected || phase === "busy"}
              onClick={() => {
                void remove();
              }}
            >
              {PICTURE_COPY.delete}
            </Button>
            <Button
              ref={keeper}
              onClick={() => {
                setPhase("look");
              }}
            >
              {PICTURE_COPY.keep}
            </Button>
          </>
        ) : (
          <>
            <Button ref={closer} onClick={onClose}>
              {PICTURE_COPY.close}
            </Button>
            {canUse && (
              <Button
                onClick={() => {
                  onClose();
                  // The closing card gives the focus back first.
                  window.setTimeout(() => {
                    store.usePictureAgain(chatId, picture.id);
                  });
                }}
              >
                {PICTURE_COPY.useAgain}
              </Button>
            )}
            <Button
              disabled={!connected}
              onClick={() => {
                setPhase("ask");
              }}
            >
              {PICTURE_COPY.delete}
            </Button>
          </>
        )}
      </div>
    </Card>
  );
}

function SentOne({
  store,
  chatId,
  picture,
}: {
  store: AppStore;
  chatId: string;
  picture: SentPicture;
}) {
  const { address, isUnreadable } = useShown(store, chatId, picture.id);
  const [isLarge, setIsLarge] = useState(false);
  const { width, height } = picture;
  const high = Math.min(height, MOST_HIGH);
  if (isUnreadable) {
    return (
      <p className="picture-gone">{PICTURE_COPY.unreadable(picture.number)}</p>
    );
  }
  return (
    <>
      <Button
        kind="ghost"
        className="sent-picture"
        aria-label={nameOf(picture)}
        aria-haspopup="dialog"
        style={{
          width: `${String(Math.round((width * high) / height))}px`,
          aspectRatio: `${String(width)} / ${String(height)}`,
        }}
        disabled={address === null}
        onClick={() => {
          setIsLarge(true);
        }}
      >
        {address !== null && <img src={address} alt="" />}
      </Button>
      {isLarge && address !== null && (
        <LargePicture
          store={store}
          chatId={chatId}
          picture={picture}
          address={address}
          onClose={() => {
            setIsLarge(false);
          }}
        />
      )}
    </>
  );
}

function DeletedOne({
  store,
  chatId,
  picture,
}: {
  store: AppStore;
  chatId: string;
  picture: SentPicture;
}) {
  const isHeld = useAppState(
    store,
    (s) => s.views[chatId]?.picturesHeld[picture.id] === true,
  );
  return (
    <p className="picture-gone">
      {PICTURE_COPY.deleted(picture.number)}
      {isHeld && (
        <span className="picture-held">{`. ${PICTURE_COPY.stillHeld}`}</span>
      )}
    </p>
  );
}

// WI2: above the message's text.
export function SentPictures({
  store,
  chatId,
  pictures,
}: {
  store: AppStore;
  chatId: string;
  pictures: readonly SentPicture[];
}) {
  return (
    <div className="sent-pictures">
      {pictures.map((picture) =>
        picture.isDeleted === true ? (
          <DeletedOne
            key={picture.id}
            store={store}
            chatId={chatId}
            picture={picture}
          />
        ) : (
          <SentOne
            key={picture.id}
            store={store}
            chatId={chatId}
            picture={picture}
          />
        ),
      )}
    </div>
  );
}
