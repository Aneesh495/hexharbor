export async function createHarborEngine(bytes) {
  let wasm;
  let highWater;
  const freeRanges = [];
  const used = new Map();
  const heap = () => new Uint8Array(wasm.memory.buffer);
  const up = (value, alignment) => Math.ceil(value / alignment) * alignment;

  function reserve(rawSize, alignment = 16) {
    const size = up(Math.max(rawSize >>> 0, 1), 16);
    if (size > 32 * 1024 * 1024) return 0;
    for (let index = 0; index < freeRanges.length; index++) {
      const block = freeRanges[index];
      const start = up(block.start, alignment);
      if (start + size > block.end) continue;
      const before = { start: block.start, end: start };
      const after = { start: start + size, end: block.end };
      freeRanges.splice(index, 1, ...[before, after].filter(item => item.start < item.end));
      used.set(start, size);
      return start;
    }
    const start = up(highWater, alignment);
    const end = start + size;
    if (end > 64 * 1024 * 1024) return 0;
    const missing = end - heap().length;
    if (missing > 0) {
      try { wasm.memory.grow(Math.ceil(missing / 65536)); }
      catch { return 0; }
    }
    if (start !== highWater) addFree(highWater, start);
    highWater = end;
    used.set(start, size);
    return start;
  }

  function addFree(start, end) {
    let index = freeRanges.findIndex(block => block.start > start);
    if (index < 0) index = freeRanges.length;
    if (index && freeRanges[index - 1].end === start) {
      start = freeRanges[index - 1].start;
      freeRanges.splice(--index, 1);
    }
    if (index < freeRanges.length && freeRanges[index].start === end) {
      end = freeRanges[index].end;
      freeRanges.splice(index, 1);
    }
    freeRanges.splice(index, 0, { start, end });
  }

  function free(pointer) {
    if (!pointer) return;
    const size = used.get(pointer);
    if (size === undefined) throw new Error('Invalid rules memory allocation.');
    used.delete(pointer);
    addFree(pointer, pointer + size);
  }

  const noThreads = () => 0;
  let errno;
  const env = {
    malloc: reserve,
    free,
    calloc(count, size) {
      const length = (count >>> 0) * (size >>> 0);
      if (length > 32 * 1024 * 1024) return 0;
      const pointer = reserve(length);
      if (pointer) heap().fill(0, pointer, pointer + length);
      return pointer;
    },
    realloc(pointer, size) {
      if (!pointer) return reserve(size);
      if (!size) { free(pointer); return 0; }
      const oldSize = used.get(pointer);
      if (oldSize === undefined) throw new Error('Invalid rules memory allocation.');
      const next = reserve(size);
      if (next) {
        heap().copyWithin(next, pointer, pointer + Math.min(oldSize, size >>> 0));
        free(pointer);
      }
      return next;
    },
    posix_memalign(outputPointer, alignment, size) {
      if (alignment < 4 || (alignment & (alignment - 1)) !== 0) return 22;
      const pointer = reserve(size, Math.max(16, alignment));
      if (!pointer) return 12;
      new DataView(wasm.memory.buffer).setUint32(outputPointer, pointer, true);
      return 0;
    },
    memcmp(left, right, length) {
      const memory = heap();
      for (let offset = 0; offset < length; offset++) if (memory[left + offset] !== memory[right + offset]) {
        return memory[left + offset] - memory[right + offset];
      }
      return 0;
    },
    strlen(pointer) {
      const memory = heap();
      let end = pointer;
      while (end < memory.length && memory[end]) end++;
      return end - pointer;
    },
    abort() { throw new Error('The rules engine stopped.'); },
    getenv: () => 0,
    strerror_r: () => 22,
    getcwd(pointer, length) {
      if (length < 2) return 0;
      heap().set([47, 0], pointer);
      return pointer;
    },
    __errno_location: () => errno ??= reserve(4),
    write(_fd, _pointer, length) { return length; },
    pthread_mutexattr_init: noThreads,
    pthread_mutexattr_settype: noThreads,
    pthread_mutex_init: noThreads,
    pthread_mutexattr_destroy: noThreads,
    pthread_mutex_destroy: noThreads,
    pthread_mutex_lock: noThreads,
    pthread_mutex_unlock: noThreads,
    pthread_cond_wait() { throw new Error('The browser engine cannot wait for threads.'); },
    pthread_cond_signal: noThreads,
    pthread_cond_destroy: noThreads,
    pthread_condattr_init: noThreads,
    pthread_condattr_setclock: noThreads,
    pthread_cond_init: noThreads,
    pthread_condattr_destroy: noThreads,
  };

  wasm = (await WebAssembly.instantiate(bytes, { env })).instance.exports;
  highWater = wasm.__heap_base.value;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  return {
    call(request) {
      const encoded = encoder.encode(JSON.stringify(request));
      const address = wasm.harbor_alloc(encoded.length);
      if (!address) throw new Error('Voyage data exceeds the browser engine limit.');
      heap().set(encoded, address);
      const length = wasm.harbor_call();
      const output = wasm.harbor_response();
      return JSON.parse(decoder.decode(heap().subarray(output, output + length)));
    },
    bytesAllocated() { return wasm.memory.buffer.byteLength; },
  };
}
