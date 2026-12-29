// UI-3 IC3, IC4: opacity and position only, never in a hidden window or under reduced motion; it blocks no press.
function enter(
  el: Element | null | undefined,
  from: Keyframe,
  duration: number,
): void {
  if (
    el === null ||
    el === undefined ||
    typeof el.animate !== "function" ||
    document.visibilityState === "hidden" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  ) {
    return;
  }
  el.animate([from, {}], { duration, easing: "ease-out" });
}

export function fadeIn(el: Element | null | undefined): void {
  enter(el, { opacity: 0 }, 120);
}

export function slideIn(el: Element | null | undefined): void {
  enter(el, { transform: "translateX(-100%)" }, 200);
}
