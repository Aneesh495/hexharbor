import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdir, mkdtemp, rm } from 'node:fs/promises';
import { resolve } from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { chromium } from 'playwright';
import { checkLateReplay } from './late-replay.mjs';

await mkdir('.agent-local', { recursive: true });
const data = await mkdtemp(resolve('.agent-local/browser-'));
const captures = resolve(process.env.HARBOR_CAPTURES ?? '.agent-local/browser-captures');
await mkdir(captures, { recursive: true });
const processServer = spawn(process.execPath, ['server/index.mjs'], {
  env: { ...process.env, HOST: '127.0.0.1', PORT: '0', HARBOR_DATA: data },
  stdio: ['ignore', 'pipe', 'inherit'],
});
let browser;
try {
  const url = await new Promise((resolve, reject) => {
    processServer.stderr?.on('data', bytes => process.stderr.write(bytes));
    processServer.on('error', reject);
    processServer.on('exit', status => reject(new Error('Room process exited: ' + status)));
    processServer.stdout.on('data', bytes => {
      const address = /http:\/\/127\.0\.0\.1:\d+/.exec(String(bytes));
      if (address) resolve(address[0]);
    });
  });
  browser = await chromium.launch({ executablePath: process.env.HARBOR_CHROME });
  const desktop = await browser.newPage({ viewport: { width: 1440, height: 1010 } });
  const errors = [];
  desktop.on('pageerror', error => errors.push(error.message));
  await desktop.goto(url);
  await desktop.getByRole('heading', { name: 'Your turn' }).waitFor();
  await desktop.getByRole('button', { name: 'Load cargo' }).click();
  await desktop.getByText('3 / 4 action points').waitFor();
  await desktop.getByRole('button', { name: 'How to play' }).click();
  await desktop.getByRole('dialog', { name: 'How to play' }).waitFor();
  await desktop.keyboard.press('Escape');
  assert.equal(await desktop.getByRole('dialog', { name: 'How to play' }).count(), 0);
  const chart = desktop.getByRole('group', { name: /Interactive harbor map/ });
  assert.equal(await chart.getByRole('button').count(), 37);
  for (const key of ['ArrowLeft', 'ArrowRight', 'ArrowDown', 'ArrowUp']) {
    const cell = chart.locator('[tabindex="0"]');
    const before = await cell.getAttribute('data-tile');
    await cell.focus();
    await cell.press(key);
    if (await chart.locator('[tabindex="0"]').getAttribute('data-tile') !== before) break;
  }
  assert.equal(await desktop.evaluate(() => document.activeElement?.classList.contains('hex-target')), true);
  // Edge arrows belong to the focused board even when no adjacent tile exists.
  // The default browser action would otherwise scroll the page.
  const edge = await chart.evaluate(group => {
    const cells = [...group.querySelectorAll('button[data-tile]')];
    const coords = cells.map(cell => {
      const match = /\((-?\d+), (-?\d+)\)$/.exec(cell.getAttribute('aria-label'));
      return {cell, q:Number(match[1]), r:Number(match[2])};
    });
    const left = coords.find(tile => !coords.some(other => other.q === tile.q - 1 && other.r === tile.r));
    left.cell.focus();
    const event = new KeyboardEvent('keydown', {key:'ArrowLeft', bubbles:true, cancelable:true});
    left.cell.dispatchEvent(event);
    return {prevented:event.defaultPrevented, sameFocus:document.activeElement === left.cell};
  });
  assert.deepEqual(edge, {prevented:true, sameFocus:true}, 'edge arrows must not scroll the harbor page');
  await desktop.screenshot({ path: resolve(captures, 'freight-desktop.png'), fullPage: true });
  await desktop.reload();
  await desktop.getByText('3 / 4 action points').waitFor();
  await desktop.getByRole('button', { name: 'New voyage' }).click();
  await desktop.getByRole('button', { name: /Soundings/ }).click();
  const setup = desktop.getByRole('dialog', { name: 'New voyage' });
  const setupCount = setup.getByRole('combobox', { name: 'Captains', exact: true });
  await setupCount.selectOption('3');
  await setup.getByRole('textbox', { name: 'Captain 3', exact: true }).fill('Navigator Jun');
  await setup.getByRole('combobox', { name: 'Control for captain 3' }).selectOption('human');
  await setupCount.selectOption('2');
  assert.equal(await setup.getByRole('textbox', { name: 'Captain 3', exact: true }).count(), 0);
  await setupCount.selectOption('3');
  assert.equal(await setup.getByRole('textbox', { name: 'Captain 3', exact: true }).inputValue(), 'Navigator Jun');
  assert.equal(await setup.getByRole('combobox', { name: 'Control for captain 3' }).inputValue(), 'human');
  await setupCount.selectOption('2');
  await desktop.getByRole('combobox', { name: 'Control for captain 2' }).selectOption('human');
  await desktop.getByRole('button', { name: 'Set sail' }).click();
  await desktop.getByRole('heading', { name: 'Soundings', exact: true }).waitFor();
  await desktop.getByRole('button', { name: 'End turn' }).click();
  await desktop.getByRole('dialog', { name: 'Pass the helm' }).waitFor();
  assert.equal(await desktop.locator('.cargo').count(), 0);
  await desktop.getByRole('button', { name: 'I’m ready' }).click();
  await desktop.getByRole('heading', { name: 'Your turn' }).waitFor();

  const mobile = await browser.newPage({ viewport: { width: 390, height: 844 }, isMobile: true, deviceScaleFactor: 2 });
  mobile.on('pageerror', error => errors.push(error.message));
  await mobile.goto(url);
  await mobile.getByRole('heading', { name: 'Your turn' }).waitFor();
  assert.equal(await mobile.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
  await mobile.getByRole('button', { name: 'Zoom in' }).click();
  await mobile.getByRole('button', { name: 'Zoom out' }).click();
  await mobile.screenshot({ path: resolve(captures, 'freight-mobile.png'), fullPage: true });
  await checkLateReplay(browser, url);
  assert.deepEqual(errors, []);
  console.log('Browser checks passed at 1440 and 390 pixels.');
} finally {
  await browser?.close();
  processServer.kill('SIGTERM');
  for (let attempt = 0; attempt < 20 && processServer.exitCode === null; attempt++) await setTimeout(50);
  await rm(data, { recursive: true, force: true });
}
