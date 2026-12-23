// The line a chat with no task yet shows while memory is held or not working (M5 SN4, SN6, SN7).
import { chatNotice } from "../../model/memory";
import { SIGN_COPY } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Button } from "../parts/Button";
import { Notice } from "../parts/Notice";

export function MemoryChatNotice({ store }: { store: AppStore }) {
  const kind = useAppState(store, (s) => chatNotice(s.memory.status));
  if (kind === null) {
    return null;
  }
  return (
    <Notice
      kind="needs"
      className="memory-notice"
      actions={
        <Button
          onClick={() => {
            store.openMemory({ kind: "user" });
          }}
        >
          {SIGN_COPY.open}
        </Button>
      }
    >
      {kind === "held" ? SIGN_COPY.chatHeld : SIGN_COPY.chatUnavailable}
    </Notice>
  );
}
