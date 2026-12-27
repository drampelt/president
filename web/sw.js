// Keep the previous offline copy until every file in the new one is ready.
const build = 'BUILD_HASH';
const version = 'president-' + build;
const assets = [
  './president.js?v=GAME_HASH', './president_bg.wasm?v=GAME_HASH',
  './manifest.webmanifest', './icon-192.png', './icon-512.png'
];
self.addEventListener('install', event => event.waitUntil((async () => {
  const cache = await caches.open(version);
  await cache.addAll([new Request('./', {cache: 'reload'}), ...assets]);
  await self.skipWaiting();
})()));

self.addEventListener('activate', event => event.waitUntil((async () => {
  await self.clients.claim();
  const keys = await caches.keys();
  await Promise.all(keys.filter(k => k.startsWith('president-') && k !== version)
    .map(k => caches.delete(k)));
  for (const client of await self.clients.matchAll()) {
    client.postMessage({type: 'president-update', build});
  }
})()));

async function launch(request) {
  // Revalidate the small entry point even with a warm browser HTTP cache.
  try {
    const response = await fetch(request, {cache: 'no-store', signal: AbortSignal.timeout(5000)});
    if (response.ok) return response;
  } catch { /* Offline or a stalled network. */ }
  const cache = await caches.open(version);
  return await cache.match('./') || Response.error();
}

self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET' || !request.url.startsWith(self.registration.scope)) return;
  if (request.mode === 'navigate') {
    event.respondWith(launch(request));
  } else {
    event.respondWith(caches.open(version).then(async cache =>
      await cache.match(request) || fetch(request)));
  }
});
