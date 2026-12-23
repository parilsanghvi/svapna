// A line that opens what is under it (UI-3 SP1); the screen keeps whether it is open.
import type { ReactNode } from "react";
import { Button } from "./Button";

export function Fold({
  line,
  open,
  onToggle,
  children,
}: {
  line: ReactNode;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  return (
    <>
      <Button
        kind="ghost"
        className="fold"
        aria-expanded={open}
        onClick={onToggle}
      >
        <span aria-hidden="true">{open ? "▾" : "▸"}</span> {line}
      </Button>
      {open && children}
    </>
  );
}
