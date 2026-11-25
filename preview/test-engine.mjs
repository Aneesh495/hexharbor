import assert from 'node:assert/strict';
import { createInterface } from 'node:readline';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { readFile } from 'node:fs/promises';
import { createHarborEngine } from './wasm-runtime.mjs';

const wasm = await createHarborEngine(await readFile(new URL('./target/engine.wasm', import.meta.url)));
const worker = spawn(fileURLToPath(new URL('../target/release/hex-harbor', import.meta.url)), ['worker']);
const lines = createInterface({ input: worker.stdout })[Symbol.asyncIterator]();
async function verify(request) {
  worker.stdin.write(JSON.stringify(request) + '\n');
  const actual = wasm.call(request);
  const expected = JSON.parse((await lines.next()).value);
  assert.deepEqual(actual, expected);
  assert.equal(actual.ok, true, actual.error);
  return actual.value;
}
let actions = 0;
try {
  for (const [index, mode] of ['freight', 'soundings', 'lanterns', 'regatta'].entries()) {
    const genesis = await verify({ op: 'new', mode, seed: 2305 + index, fog_key: [4837, 129], names: ['A', 'B', 'C', 'D', 'E', 'F'] });
    let state = genesis;
    const journal = [];
    while (!state.winners && journal.length < 600) {
      const seat = state.active;
      if (journal.length % 20 === 0) await verify({ op: 'observe', state, seat: null });
      const action = (await verify({ op: 'bot', state, seat, model: null, radio: false, propose: false })) ?? { type: 'anchor' };
      state = await verify({ op: 'apply', state, seat, action });
      journal.push({ seat, action });
    }
    assert(state.winners?.length, mode + ' did not finish.');
    await verify({ op: 'replay', genesis, journal, at: 0 });
    await verify({ op: 'replay', genesis, journal, at: journal.length });
    actions += journal.length;
    console.log(mode + ' finished at revision ' + state.revision);
  }
  assert(wasm.bytesAllocated() < 8 * 1024 * 1024);
  console.log('Browser and native engines matched across ' + actions + ' accepted orders.');
} finally {
  worker.stdin.end();
}
