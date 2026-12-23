// A line that opens what is under it (UI-3 SP1); the screen keeps whether it is open.
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { fadeIn } from "./motion";

export function Fold({
  line,
  open,
  inline = false,
  onToggle,
  between,
  children,
}: {
  line: ReactNode;
  open: boolean;
  inline?: boolean;
  onToggle: () => void;
  between?: ReactNode;
  children?: ReactNode;
}) {
  const content = useRef<HTMLDivElement>(null);
  const was = useRef(open);
  useLayoutEffect(() => {
    if (open && !was.current) {
      fadeIn(content.current);
    }
    was.current = open;
  }, [open]);
  return (
    <>
      <Button
        kind="ghost"
        className={inline ? "fold inline" : "fold"}
        aria-expanded={open}
        onClick={onToggle}
      >
        <Icon name={open ? "chevron-down" : "chevron-right"} /> {line}
      </Button>
      {between}
      {open && children !== undefined && <div ref={content}>{children}</div>}
    </>
  );
}
