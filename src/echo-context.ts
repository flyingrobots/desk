import { readFileSync } from 'node:fs';

export const ECHO_CONTEXT_BUDGET_BYTES = 2048;

const DEFAULT_ECHO_SKILL_PATH = new URL('../skills/desk-echo/SKILL.md', import.meta.url);

const REQUIRED_BOUNDARY_PATTERNS: readonly RegExp[] = [
  /\bEcho\b/u,
  /\bAmbyte\b/u,
  /receipts|ticks/iu,
  /lawpack/iu,
  /determinis/iu,
  /footprint|budget/iu,
  /host/iu,
];

let cachedEchoContext: string | undefined;

function stripFrontmatter(raw: string): string {
  if (!raw.startsWith('---')) return raw;
  const endMatch = /\r?\n---(?:\r?\n|$)/u.exec(raw.slice(3));
  if (endMatch === null) {
    throw new Error('Malformed Echo context template: unclosed frontmatter.');
  }
  return raw.slice(3 + endMatch.index + endMatch[0].length);
}

/**
 * Loads, strips frontmatter from, and validates the Echo runtime context template.
 */
export function loadEchoContext(templatePath: URL | string = DEFAULT_ECHO_SKILL_PATH): string {
  let raw: string;
  try {
    raw = readFileSync(templatePath, 'utf8');
  } catch (error) {
    const detail = error instanceof Error ? error.message : 'unreadable file';
    throw new Error(`Echo context template unavailable: ${detail}`);
  }

  const body = stripFrontmatter(raw).replace(/\s+/gu, ' ').trim();
  if (body === '') {
    throw new Error('Malformed Echo context template: empty content.');
  }

  const byteLength = Buffer.byteLength(body, 'utf8');
  if (byteLength > ECHO_CONTEXT_BUDGET_BYTES) {
    throw new Error(`Echo context template exceeds ${ECHO_CONTEXT_BUDGET_BYTES}-byte budget (${byteLength} bytes).`);
  }

  for (const pattern of REQUIRED_BOUNDARY_PATTERNS) {
    if (!pattern.test(body)) {
      throw new Error(`Malformed Echo context template: missing required Echo boundary guidance (${pattern.source}).`);
    }
  }

  return body;
}

/**
 * Returns the validated Echo runtime context, loading and caching it on first use.
 */
export function getEchoContext(): string {
  cachedEchoContext ??= loadEchoContext();
  return cachedEchoContext;
}
