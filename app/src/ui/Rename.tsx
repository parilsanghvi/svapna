// A chat's name field in its sidebar row (pol6 RN).
import {
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
} from "react";
import { SIDEBAR_COPY } from "../model/copy";
import { type AppStore, type ChatRename, useAppState } from "../model/store";
import { NameBox } from "./parts/Field";

// RN2c: these would hide the field or move on in the middle of a name.
const LEFT_OUT = new Set(["n", "j", "b"]);

const placeOf = (chatId: string, inside: string) =>
  document.querySelector<HTMLElement>(
    `.chat-item[data-chat="${CSS.escape(chatId)}"] ${inside}`,
  );

// RN1: a field that is open already keeps its text and gets the focus.
export function beginRename(store: AppStore, chatId: string): void {
  if (store.canRename(chatId)) {
    store.startRename(chatId);
    queueMicrotask(() => {
      placeOf(chatId, ".name-box")?.focus();
    });
  }
}

function NameField({
  store,
  chatId,
  rename,
  placeholder,
}: {
  store: AppStore;
  chatId: string;
  rename: ChatRename;
  placeholder: string;
}) {
  const input = useRef<HTMLInputElement>(null);
  const hasPressedOutside = useRef(false);
  const errorId = useId();
  useLayoutEffect(() => {
    const el = input.current;
    el?.focus();
    el?.select();
    store.renameShown(chatId, true);
    return () => {
      store.renameShown(chatId, false);
      if (document.activeElement === el) {
        queueMicrotask(() => {
          placeOf(chatId, ".chat-row")?.focus();
        });
      }
    };
  }, [store, chatId]);
  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      hasPressedOutside.current = e.target !== input.current;
    };
    window.addEventListener("mousedown", onDown, { capture: true });
    return () => {
      window.removeEventListener("mousedown", onDown, { capture: true });
    };
  }, []);
  const hasFailed = rename.phase === "failed";
  return (
    <div className="chat-rename">
      <NameBox
        ref={input}
        value={rename.text}
        placeholder={placeholder}
        readOnly={rename.phase === "saving"}
        aria-label={SIDEBAR_COPY.nameOf}
        aria-invalid={hasFailed || undefined}
        aria-describedby={hasFailed ? errorId : undefined}
        onChange={(e) => {
          store.editRename(chatId, e.target.value);
        }}
        onFocus={() => {
          hasPressedOutside.current = false;
        }}
        onBlur={(e) => {
          if (!document.hasFocus()) {
            return;
          }
          if (e.relatedTarget !== null || hasPressedOutside.current) {
            void store.saveRename(chatId, false);
            return;
          }
          // RN2: the list was sorted again under the field, which is no leaving.
          queueMicrotask(() => {
            if (document.activeElement === document.body) {
              input.current?.focus();
            }
          });
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) {
            return;
          }
          if (e.key === "Enter" || e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            if (e.repeat) {
              return;
            }
            if (e.key === "Enter") {
              void store.saveRename(chatId, true);
            } else {
              store.cancelRename(chatId);
            }
          } else if (
            e.ctrlKey &&
            !e.altKey &&
            LEFT_OUT.has(e.key.toLowerCase())
          ) {
            e.preventDefault();
            e.stopPropagation();
          }
        }}
      />
      {hasFailed && (
        <div id={errorId} role="alert" className="rename-error">
          {SIDEBAR_COPY.renameFailed}
        </div>
      )}
    </div>
  );
}

// The row, or the field in its place while the chat is renamed.
export function RowOrName({
  store,
  chatId,
  placeholder,
  children,
}: {
  store: AppStore;
  chatId: string;
  placeholder: string;
  children: ReactNode;
}) {
  const rename = useAppState(store, (s) => s.renames[chatId]);
  return rename === undefined ? (
    children
  ) : (
    <NameField
      store={store}
      chatId={chatId}
      rename={rename}
      placeholder={placeholder}
    />
  );
}
