// Set-up steps the page is still waiting for; one that never answers on purpose isn't counted.
let waiting = 0;

export function soon(ms: number, step: () => unknown): void {
  waiting++;
  window.setTimeout(() => {
    void Promise.resolve()
      .then(step)
      .finally(() => {
        waiting--;
      });
  }, ms);
}

// UI-4 BC2: ready once no step is waiting and two frames were drawn since.
export function tellWhenReady(): void {
  let quiet = 0;
  const frame = () => {
    quiet = waiting === 0 ? quiet + 1 : 0;
    if (quiet > 2) {
      document.documentElement.dataset.ready = "yes";
    } else {
      requestAnimationFrame(frame);
    }
  };
  requestAnimationFrame(frame);
}
