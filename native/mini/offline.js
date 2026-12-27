// A site may serve several games on neighboring paths. Scope both the cache
// name and request list to this installation, including when offline.
const prefix = "nova-quest|" + self.registration.scope + "|";
const cacheName = prefix + "__NOVA_VERSION__";
const files = __NOVA_FILES__.map((p) => new URL(p, self.registration.scope).href);
self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(cacheName).then((cache) => cache.addAll(files)));
});
self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys.filter((k) => k.startsWith(prefix) && k !== cacheName).map((k) => caches.delete(k))
        )
      )
      .then(() => self.clients.claim())
  );
});
self.addEventListener("fetch", (event) => {
  const request = event.request;
  if (request.method !== "GET") return;
  const url =
    request.url === self.registration.scope
      ? new URL("index.html", self.registration.scope).href
      : request.url;
  if (!files.includes(url)) return;
  event.respondWith(
    caches.open(cacheName).then((cache) => cache.match(url).then((hit) => hit || fetch(request)))
  );
});
