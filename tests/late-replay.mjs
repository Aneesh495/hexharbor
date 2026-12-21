import assert from 'node:assert/strict';

// Drive the real UI with a deterministic reply order; no game-engine sleeps.
export async function checkLateReplay(browser, url) {
  const context = await browser.newContext();
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  let allowReplay;
  const replayGate = new Promise(resolve => { allowReplay = resolve; });
  const players = ['Captain', 'Mira'].map((name, tile) =>
    ({ name, tile, cargo_count: 0, score: 0, progress: 0, deliveries: 0 }));
  const tiles = players.map((_, id) =>
    ({ id, q: id, r: 0, terrain: 'sea', dock: null, marker: null, surveyed_by: null, lit_by: null }));
  const game = {
    mode: 'freight', tiles, players, markets: [], turn: 1, round: 1, active: 0,
    points: 4, revision: 0, seat: 0, cargo: [0, 0, 0], offers: [], trade_history: [],
    legal: [{ type: 'anchor' }], events: [], winners: null,
  };
  const room = (code, view, replayLength) => ({
    code, visibility: 'private', local: true, viewer: { seat: 0, host: true },
    controls: [{ kind: 'human' }, { kind: 'bot' }], deadline: null,
    clock: 0, commitment: 'test', replayLength, game: view,
  });
  const old = room('OLDROOM2', { ...game, winners: [0], revision: 7 }, 7);
  const next = room('NEWROOM2', game, null);
  let creates = 0;
  let delayReplay = false;
  await page.addInitScript(() => {
    const fetchLive = window.fetch.bind(window);
    window.fetch = async (input, options) => {
      const response = await fetchLive(input, options);
      if (String(input).includes('/replay?')) {
        const read = response.json.bind(response);
        response.json = async () => {
          const value = await read();
          setTimeout(() => { document.documentElement.dataset.replayRead = 'true'; }, 0);
          return value;
        };
      }
      return response;
    };
  });
  await page.route(target => target.pathname === '/api/rooms' || target.pathname.startsWith('/api/rooms/'), async route => {
    const requestURL = new URL(route.request().url());
    const path = requestURL.pathname;
    if (path === '/api/rooms' && route.request().method() === 'POST') {
      return route.fulfill({ json: {
        room: creates++ === 0 ? old : next, credentials: [{ seat: 0, token: 'local-fixture' }],
      } });
    }
    if (path === '/api/rooms/OLDROOM2/replay') {
      if (delayReplay) await replayGate;
      return route.fulfill({ json: { ...game, seat: null, revision: Number(requestURL.searchParams.get('at')) } });
    }
    return route.fulfill({ json: path.endsWith('OLDROOM2') ? old : next });
  });
  try {
    await page.goto(url);
    await page.getByRole('button', { name: 'Watch replay' }).click();
    const slider = page.getByRole('slider', { name: 'Replay frame' });
    await slider.waitFor();
    assert.equal(await slider.evaluate(el => el === document.activeElement), true, 'opening replay focuses the frame slider');
    await page.keyboard.press('ArrowRight');
    await page.getByText('Frame 1 of 7', { exact: true }).waitFor();
    assert.equal(await slider.evaluate(el => el === document.activeElement), true, 'loading the next frame keeps keyboard focus');
    await page.keyboard.press('ArrowRight');
    await page.getByText('Frame 2 of 7', { exact: true }).waitFor();
    await page.getByRole('button', { name: 'Exit replay' }).click();
    await page.locator('html[data-replay-read="true"]').evaluate(el => delete el.dataset.replayRead);
    delayReplay = true;
    await Promise.all([
      page.waitForRequest(request => new URL(request.url()).pathname === '/api/rooms/OLDROOM2/replay'),
      page.getByRole('button', { name: 'Watch replay' }).click(),
    ]);
    await page.getByRole('button', { name: 'New voyage' }).click();
    await page.getByRole('button', { name: 'Set sail' }).click();
    await page.getByRole('heading', { name: 'Your turn' }).waitFor();
    allowReplay();
    await page.locator('html[data-replay-read="true"]').waitFor();
    assert.equal(await page.locator('#helm-heading').textContent(), 'Your turn');
  } finally {
    allowReplay();
    await context.close();
  }
}
