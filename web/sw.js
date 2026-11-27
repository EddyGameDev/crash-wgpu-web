// Offline app shell for the installable (PWA) browser port.
const CACHE = 'crash-web-v0.1.0';
const ASSETS = [
  './', './index.html', './app.js', './style.css',
  './manifest.json', './icon.svg',
  './pkg/crash_wasm.js', './pkg/crash_wasm_bg.wasm',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) => cache.addAll(ASSETS)).then(() => self.skipWaiting())
  );
});
self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});
self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return;
  event.respondWith(caches.match(event.request).then((c) => c || fetch(event.request)));
});
