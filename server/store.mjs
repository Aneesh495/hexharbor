import { constants } from 'node:fs';
import { mkdir, open, readFile, readdir, rename, stat, unlink } from 'node:fs/promises';
import { join } from 'node:path';

export const MAX_ROOMS = 64;
const MAX_RECORD = 3_000_000;
const CODE = /^[A-Z2-9]{8}$/;

export class Store {
  constructor(directory) {
    this.directory = directory;
    this.rooms = new Map();
  }

  async load() {
    await mkdir(this.directory, { recursive: true, mode: 0o700 });
    const entries = await readdir(this.directory, { withFileTypes: true });
    const available = entries.filter(entry => entry.isFile() && CODE.test(entry.name.slice(0, -5)) && entry.name.endsWith('.json'));
    if (available.length > MAX_ROOMS) throw new Error('The saved room count exceeds the configured limit.');
    for (const { name } of available) {
      const path = join(this.directory, name);
      if ((await stat(path)).size > MAX_RECORD) throw new Error('A saved room exceeds the record limit.');
      const record = JSON.parse(await readFile(path, 'utf8'));
      if (record.format !== 1 || record.code !== name.slice(0, -5) || record.state?.revision !== record.journal?.length
          || !Array.isArray(record.controls) || record.controls.length !== record.state.players.length
          || !Array.isArray(record.requests) || record.requests.length > 192 || record.journal.length > 2400) {
        throw new Error('An unsupported or inconsistent room record was found.');
      }
      this.rooms.set(record.code, record);
    }
    for (const { name } of entries) {
      if (name.endsWith('.tmp') && CODE.test(name.slice(0, -4))) await unlink(join(this.directory, name));
    }
  }

  async commit(record) {
    const bytes = JSON.stringify(record);
    if (Buffer.byteLength(bytes) > MAX_RECORD) throw new Error('Room record exceeds the storage limit.');
    const temporary = join(this.directory, record.code + '.tmp');
    const target = join(this.directory, record.code + '.json');
    const handle = await open(temporary, constants.O_WRONLY | constants.O_CREAT | constants.O_TRUNC | constants.O_NOFOLLOW, 0o600);
    try {
      await handle.writeFile(bytes);
      await handle.sync();
    } finally {
      await handle.close();
    }
    await rename(temporary, target);
    const directory = await open(this.directory, 'r');
    try {
      await directory.sync();
    } finally {
      await directory.close();
      this.rooms.set(record.code, record);
    }
  }
}
