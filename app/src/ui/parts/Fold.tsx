// A line that opens what is under it (UI-3 SP1); the screen keeps whether it is open.
import type { ReactNode } from "react";
import { Button } from "./Button";

export function Fold({
  line,
  open,
  inline = false,
  onToggle,
  children,
}: {
  line: ReactNode;
  open: boolean;
  inline?: boolean;
  onToggle: () => void;
  children?: ReactNode;
}) {
  return (
    <>
      <Button
        kind="ghost"
        className={inline ? "fold inline" : "fold"}
        aria-expanded={open}
        onClick={onToggle}
      >
        <span className="caret" aria-hidden="true">
          {open ? "▾" : "▸"}
        </span>{" "}
        {line}
      </Button>
      {open && children}
    </>
  );
}
