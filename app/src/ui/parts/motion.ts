// UI-3 IC3, IC4: one 120 ms fade, never in a hidden window or under reduced motion; it blocks no press.
export function fadeIn(el: Element | null | undefined): void {
  if (
    el === null ||
    el === undefined ||
    typeof el.animate !== "function" ||
    document.visibilityState === "hidden" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  ) {
    return;
  }
  el.animate([{ opacity: 0 }, {}], { duration: 120, easing: "ease-out" });
}
