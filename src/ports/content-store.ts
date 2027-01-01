import { createHash } from 'node:crypto';

// Desk identifies the exact payload independently of how a store lays it out.
// The v1 wire encoding is the 64 lowercase hex digits of SHA-256(raw bytes).
export class CASKey {
  readonly #value: string;

  private constructor(value: string) {
    this.#value = value;
  }

  static fromBytes(bytes: Uint8Array): CASKey {
    return new CASKey(createHash('sha256').update(bytes).digest('hex'));
  }

  static parse(value: unknown): CASKey {
    if (typeof value !== 'string' || !/^[a-f0-9]{64}$/u.test(value)) throw new Error('Invalid CAS key.');
    return new CASKey(value);
  }

  encode(): string { return this.#value; }
  equals(other: CASKey): boolean { return this.#value === other.#value; }

  verify(bytes: Uint8Array): void {
    if (!this.equals(CASKey.fromBytes(bytes))) throw new Error('CAS content mismatch.');
  }
}

/** Project revisions are immutable. A successful put retains the bytes for replay.
 * Reads return owned bytes and reject missing or mismatched content. */
export interface ContentStore {
  put(bytes: Uint8Array): Promise<CASKey>;
  get(key: CASKey): Promise<Uint8Array>;
}
