// Which parts of a learning were on screen, each told by its end (V2.5 D10b NT3).
import {
  type ReactNode,
  createContext,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
} from "react";
import type { DreamVisit } from "../../model/dreams";
import type { AppStore } from "../../model/store";

type Watch = (el: Element, part: string) => () => void;

const Watching = createContext<Watch>(() => () => undefined);

// A window that can't tell what is on screen never says that a part was.
function observerOf(
  onSeen: (el: Element) => void,
): IntersectionObserver | null {
  try {
    return new IntersectionObserver((entries) => {
      if (document.visibilityState === "visible") {
        for (const { isIntersecting, target } of entries) {
          if (isIntersecting) {
            onSeen(target);
          }
        }
      }
    });
  } catch {
    return null;
  }
}

export function SeenParts({
  store,
  visit,
  children,
}: {
  store: AppStore;
  visit: DreamVisit;
  children: ReactNode;
}) {
  const { key } = visit;
  const observer = useRef<IntersectionObserver | null>(null);
  const parts = useRef(new Map<Element, string>());
  const watch = useMemo<Watch>(
    () => (el, part) => {
      observer.current ??= observerOf((target) => {
        const seen = parts.current.get(target);
        if (seen !== undefined) {
          store.dreaming.sawPart(key, seen);
        }
      });
      parts.current.set(el, part);
      observer.current?.observe(el);
      return () => {
        parts.current.delete(el);
        observer.current?.unobserve(el);
      };
    },
    [store, key],
  );
  useLayoutEffect(() => {
    // What was on screen while the window was hidden is asked about again.
    const onShown = () => {
      if (document.visibilityState === "visible") {
        for (const el of parts.current.keys()) {
          observer.current?.unobserve(el);
          observer.current?.observe(el);
        }
      }
    };
    document.addEventListener("visibilitychange", onShown);
    return () => {
      document.removeEventListener("visibilitychange", onShown);
      observer.current?.disconnect();
      observer.current = null;
    };
  }, []);
  return <Watching value={watch}>{children}</Watching>;
}

// Stands at the end of a part; another part under the same place is another mark.
export function EndMark({ part }: { part: string }) {
  return <End key={part} part={part} />;
}

function End({ part }: { part: string }) {
  const watch = useContext(Watching);
  const el = useRef<HTMLSpanElement>(null);
  useLayoutEffect(
    () => (el.current === null ? undefined : watch(el.current, part)),
    [watch, part],
  );
  return <span ref={el} className="dream-end" aria-hidden="true" />;
}
