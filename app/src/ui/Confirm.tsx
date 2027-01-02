// The inline confirmation a destructive action asks once (P2.6 T4, O9 R4).
import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { Button } from "./parts/Button";
import { Panel } from "./parts/Panel";

export function Confirm({
  label,
  text,
  confirm,
  cancel,
  first,
  disabled,
  onConfirm,
  onClose,
}: {
  label: string;
  text: ReactNode;
  confirm: string;
  cancel: string;
  // A way on that loses nothing, before the one that does.
  first?: { text: string; onClick: () => void };
  disabled: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const cancelButton = useRef<HTMLButtonElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  // U3: focus moves into the confirmation and back to where it was once the opener is enabled again.
  useLayoutEffect(() => {
    const opener =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    cancelButton.current?.focus();
    return () => {
      queueMicrotask(() => {
        if (opener?.isConnected === true) {
          opener.focus();
        }
      });
    };
  }, []);
  // `first` can go while it has the focus.
  const hasFirst = first !== undefined;
  useLayoutEffect(() => {
    if (!hasFirst && document.activeElement === document.body) {
      cancelButton.current?.focus();
    }
  }, [hasFirst]);
  // T4: Esc closes the confirmation before anything else but a menu open over it (UI-1 LY5), so it never stops the answer.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key !== "Escape" ||
        e.isComposing ||
        document.querySelector('[role="menu"], .sidebar.over') !== null
      ) {
        return;
      }
      e.stopImmediatePropagation();
      close.current();
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, []);
  return (
    <Panel
      kind="needs"
      className="confirm"
      role="alertdialog"
      aria-label={label}
    >
      <p>{text}</p>
      <div className="actions">
        {first !== undefined && (
          <Button kind="primary" onClick={first.onClick}>
            {first.text}
          </Button>
        )}
        <Button kind="danger" disabled={disabled} onClick={onConfirm}>
          {confirm}
        </Button>
        <Button ref={cancelButton} kind="ghost" onClick={onClose}>
          {cancel}
        </Button>
      </div>
    </Panel>
  );
}
