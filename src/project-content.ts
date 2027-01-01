import { CASKey, type ContentStore } from './ports/content-store.js';
import { object } from './pure-tool-protocol.js';

// Matches the existing std.files text bound. The CAS itself handles binary data.
const maxFileBytes = 64_000;

/** Prepare a deterministic event for Echo without touching storage. */
export function prepareAttachments(rows: readonly unknown[]) {
  const writes = new Map<string, Uint8Array>();
  const attachments = [];
  for (const value of rows) {
    const row = object(value);
    if (!row || 'content' in row) throw new Error('Invalid attachment result.');
    if (row['op'] === 'read') continue;
    const { text, ...metadata } = row;
    if (typeof text !== 'string' || !text.isWellFormed()) throw new Error('Invalid attachment text.');
    const bytes = Buffer.from(text, 'utf8');
    if (bytes.length > maxFileBytes) throw new Error('Oversized attachment.');
    const key = CASKey.fromBytes(bytes).encode();
    writes.set(key, bytes);
    attachments.push({ ...metadata, content: { version: 1, key, length: bytes.length } });
  }
  return {
    attachments,
    async retain(store: ContentStore): Promise<void> {
      for (const [encoded, bytes] of writes) {
        const key = CASKey.parse(encoded);
        if (!key.equals(await store.put(bytes))) throw new Error('CAS receipt mismatch.');
      }
    },
  };
}

/** Called only after replay verifies the original event and its Echo tick. */
export async function restoreAttachments(rows: readonly unknown[], store: ContentStore): Promise<unknown[]> {
  const result = [];
  for (const value of rows) {
    const row = object(value);
    if (!row) throw new Error('Invalid stored attachment.');
    if (!('content' in row)) {
      // Preserve the original event and hash of historical inline revisions.
      if (typeof row['text'] !== 'string') throw new Error('Missing attachment text.');
      result.push(row);
      continue;
    }
    const { content, ...metadata } = row;
    const ref = object(content);
    const length = ref?.['length'];
    if ('text' in row || ref?.['version'] !== 1 || typeof length !== 'number' ||
        !Number.isSafeInteger(length) || length < 0 || length > maxFileBytes) {
      throw new Error('Invalid attachment reference.');
    }
    const key = CASKey.parse(ref['key']);
    const bytes = await store.get(key);
    if (bytes.byteLength !== length) throw new Error('CAS length mismatch.');
    key.verify(bytes);
    const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
    result.push({ ...metadata, text });
  }
  return result;
}
