// An unhosted local preview works without an origin or a service worker.
if (location.protocol !== "file:" && window.isSecureContext && "serviceWorker" in navigator) {
  navigator.serviceWorker.register("./sw.js", { scope: "./" }).catch(() => {
    console.warn("Offline cache unavailable");
  });
}
