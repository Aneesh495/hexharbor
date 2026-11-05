import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';

export class EngineFault extends Error {}

export class Engine {
  #child;
  #queue = [];
  #current;
  #closing = false;

  constructor(path) {
    this.path = path;
  }

  call(request) {
    if (this.#closing || this.#queue.length >= 128) {
      return Promise.reject(new EngineFault('The rules service is busy.'));
    }
    return new Promise((resolve, reject) => {
      this.#queue.push({ request, resolve, reject });
      this.#pump();
    });
  }

  #pump() {
    if (this.#current || !this.#queue.length || this.#closing) return;
    if (!this.#child) this.#start();
    const job = this.#queue.shift();
    this.#current = job;
    job.timeout = setTimeout(() => this.#fail(this.#child, 'The rules service timed out.'), 4_000);
    this.#child.stdin.write(JSON.stringify(job.request) + '\n');
  }

  #start() {
    const child = spawn(this.path, ['worker'], { stdio: ['pipe', 'pipe', 'inherit'] });
    this.#child = child;
    const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
    lines.on('line', line => {
      if (child !== this.#child || !this.#current) return;
      try {
        const response = JSON.parse(line);
        if (response.ok === true) this.#finish(null, response.value);
        else if (response.ok === false && typeof response.error === 'string') this.#finish(new Error(response.error));
        else this.#fail(child, 'Invalid response from the rules service.');
      } catch {
        this.#fail(child, 'Malformed response from the rules service.');
      }
    });
    child.stdin.on('error', () => this.#fail(child, 'The rules service stopped.'));
    child.on('error', () => this.#fail(child, 'Could not launch the rules service.'));
    child.on('exit', () => this.#fail(child, 'The rules service stopped.'));
  }

  #finish(error, value) {
    const job = this.#current;
    this.#current = undefined;
    if (job) {
      clearTimeout(job.timeout);
      if (error) job.reject(error);
      else job.resolve(value);
    }
    this.#pump();
  }

  #fail(child, message) {
    if (child !== this.#child) return;
    this.#child = undefined;
    child?.kill();
    this.#finish(new EngineFault(message));
  }

  close() {
    this.#closing = true;
    for (const job of this.#queue.splice(0)) job.reject(new EngineFault('The rules service is shutting down.'));
    this.#fail(this.#child, 'The rules service is shutting down.');
  }
}
