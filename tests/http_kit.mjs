import { Duplex } from 'node:stream';

class Loopback extends Duplex {
  constructor() {
    super();
    this.remoteAddress = '127.0.0.1';
    this.wire = [];
  }
  _read() {}
  _write(chunk, _encoding, callback) {
    this.wire.push(Buffer.from(chunk));
    callback();
  }
  setTimeout() { return this; }
  setNoDelay() { return this; }
  setKeepAlive() { return this; }
  destroySoon() { this.end(); }
}

function unchunk(body) {
  const chunks = [];
  while (body.length) {
    const boundary = body.indexOf('\r\n');
    const size = Number.parseInt(body.subarray(0, boundary).toString(), 16);
    if (!Number.isFinite(size)) throw new Error('Invalid HTTP chunk boundary.');
    if (!size) return Buffer.concat(chunks);
    chunks.push(body.subarray(boundary + 2, boundary + 2 + size));
    body = body.subarray(boundary + 4 + size);
  }
  throw new Error('Incomplete HTTP chunked response.');
}

// The ordinary Node HTTP connection parser receives every request byte.
export async function httpRequest(server, method, path, { token, body } = {}) {
  const payload = body === undefined ? '' : typeof body === 'string' ? body : JSON.stringify(body);
  const header = [
    method + ' ' + path + ' HTTP/1.1',
    'Host: hex-harbor.local', 'Connection: close',
    ...(token ? ['Authorization: Bearer ' + token] : []),
    ...(body === undefined ? [] : ['Content-Type: application/json', 'Content-Length: ' + Buffer.byteLength(payload)]),
  ].join('\r\n');
  const socket = new Loopback();
  const response = new Promise((resolve, reject) => {
    const timer = setTimeout(() => { socket.destroy(); reject(new Error('HTTP fixture timed out.')); }, 8_000);
    socket.on('error', error => { clearTimeout(timer); reject(error); });
    socket.once('finish', () => { clearTimeout(timer); resolve(Buffer.concat(socket.wire)); });
  });
  server.emit('connection', socket);
  socket.push(Buffer.from(header + '\r\n\r\n' + payload));
  const wire = await response;
  const end = wire.indexOf('\r\n\r\n');
  const [statusLine, ...metadata] = wire.subarray(0, end).toString().split('\r\n');
  const status = Number(statusLine.split(' ')[1]);
  const headers = Object.fromEntries(metadata.map(line => {
    const index = line.indexOf(':');
    return [line.slice(0, index).toLowerCase(), line.slice(index + 1).trim()];
  }));
  const bytes = headers['transfer-encoding'] === 'chunked' ? unchunk(wire.subarray(end + 4)) : wire.subarray(end + 4);
  return { status, headers, bytes, json: () => JSON.parse(bytes.toString()) };
}
