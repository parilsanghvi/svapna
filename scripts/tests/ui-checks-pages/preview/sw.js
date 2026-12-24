self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  if (e.request.url.endsWith("probe.txt")) {
    e.respondWith(new Response("from the worker"));
  }
});
