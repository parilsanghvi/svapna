// A line that opens what is under it (UI-3 SP1); the screen keeps whether it is open.
import {
  type ReactNode,
  createContext,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { fadeIn } from "./motion";

// B2 FC2: find reads a row with every detail open.
export const AllOpen = createContext(false);

export function useDetail(
  first: () => boolean = () => false,
): [boolean, (open: boolean) => void] {
  const isAllOpen = useContext(AllOpen);
  const [open, setOpen] = useState(first);
  return [isAllOpen || open, setOpen];
}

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
