export const TOOL_NAME = /^[a-z][a-z0-9-]{0,31}$/u;
export const RELEASE_HASH = /^[a-f0-9]{64}$/u;
export const BYTE_HEX = /^(?:[a-fA-F0-9]{2}){0,16384}$/u;

export type ToolRequest =
  | { readonly kind: 'create'; readonly name: string; readonly goal: string }
  | { readonly kind: 'use'; readonly goal: string };

export function toolRequest(prompt: string): ToolRequest | undefined {
  const create = /^\/tool create ([a-z][a-z0-9-]{0,31})\s+(\S[\s\S]*)$/u.exec(prompt);
  if (create?.[1] !== undefined && create[2] !== undefined) {
    return { kind: 'create', name: create[1], goal: create[2] };
  }
  const use = /^\/tool use\s+(\S[\s\S]*)$/u.exec(prompt);
  return use?.[1] === undefined ? undefined : { kind: 'use', goal: use[1] };
}

export function isToolCommand(prompt: string): boolean {
  return /^\/tools?(?:\s|$)/u.test(prompt);
}

export const TOOL_HELP = '/tools lists retained tools. Use @agent /tool create <name> <goal> or @agent /tool use <request>.';

export function object(value: unknown): Record<string, unknown> | undefined {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : undefined;
}

/** Keep the agent-authored expression in the fixed pure byte-predicate scaffold. */
export function authorSource(expression: string): string {
  const predicate = expression.trim();
  const tokens = predicate.match(/isUtf8|bytes|true|false|&&|\|\||==|!=|!|\(|\)| /gu);
  if (predicate.length === 0 || predicate.length > 512 || tokens?.join('') !== predicate) {
    throw new Error('Ambyte predicate must use the advertised byte-test expression syntax.');
  }
  return `package jedit.text.replace_range@1;
use lawpack jedit.text@1 digest "sha256:f385072314ea57af5b66cad9eb4119b51e456df2050ea0c9a6302c7693212dc1" as text;
fn predicate(bytes: Bytes<max=1048576>) -> Bool {
  return if (${predicate}) then true else false;
}
type Input = { bytes: Bytes<max=1048576>, };
type Output = { valid: Bool, };
intent replaceRange(input: Input) returns Output
 profile text.replaceRange basis none budget <= text.replaceRangeBudget {
 let valid = predicate(input.bytes);
 return { valid };
}
`;
}
