// Count surviving fields so JSON.parse cannot silently merge duplicate keys,
// including escaped aliases. Check depth and scalar values before schema walks.
function fieldCount(value: unknown, depth = 0): number {
  if (depth > 16 || (typeof value === 'number' && !Number.isFinite(value))
    || (typeof value === 'string' && !value.isWellFormed())) throw new Error('Invalid wire value.');
  if (value === null || typeof value !== 'object') return 0;
  let count = 0;
  for (const [key, child] of Object.entries(value)) {
    if (key === '__proto__' || !key.isWellFormed()) throw new Error('Invalid wire key.');
    count += (Array.isArray(value) ? 0 : 1) + fieldCount(child, depth + 1);
  }
  return count;
}

export function parseWireJson(raw: string): unknown {
  const value: unknown = JSON.parse(raw);
  const fields = raw.replace(/"(?:[^"\\]|\\.)*"/gu, '').split(':').length - 1;
  if (fields !== fieldCount(value)) throw new Error('Duplicate wire field.');
  return value;
}
