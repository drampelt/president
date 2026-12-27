// The build inserts a content hash so an update swaps the JS and WASM together.
const version = 'president-BUILD_HASH';
const files = ['./', './president.js','./president_bg.wasm','./manifest.webmanifest','./icon-192.png','./icon-512.png'];
self.addEventListener('install', e => e.waitUntil(caches.open(version).then(c => c.addAll(files))));
self.addEventListener('activate', e => e.waitUntil(caches.keys().then(keys => Promise.all(
  keys.filter(k => k.startsWith('president-') && k !== version).map(k => caches.delete(k))
))));
self.addEventListener('fetch', e => {
  if (e.request.method === 'GET' && new URL(e.request.url).origin === location.origin) {
    e.respondWith(caches.open(version).then(async c => await c.match(e.request) || fetch(e.request)));
  }
});
