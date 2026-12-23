// The inline confirmation a destructive action asks once (P2.6 T4, O9 R4).
import { useEffect, useLayoutEffect, useRef } from "react";

export function Confirm({
  label,
  text,
  confirm,
  cancel,
  disabled,
  onConfirm,
  onClose,
}: {
  label: string;
  text: string;
  confirm: string;
  cancel: string;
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
  // T4: Esc closes the confirmation before anything else but a menu open over it (UI-1 LY5), so it never stops the answer.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key !== "Escape" ||
        e.isComposing ||
        document.querySelector('[role="menu"]') !== null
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
    <div className="task-confirm" role="alertdialog" aria-label={label}>
      <p>{text}</p>
      <div className="actions">
        <button
          type="button"
          className="danger"
          disabled={disabled}
          onClick={onConfirm}
        >
          {confirm}
        </button>
        <button
          ref={cancelButton}
          type="button"
          className="ghost"
          onClick={onClose}
        >
          {cancel}
        </button>
      </div>
    </div>
  );
}
