import { parseCli } from '../generated/cli/cli.parser.js';
import { commandArgSchemas } from '../generated/cli/cli.zod.js';
import type { CliAction, ParseResult } from '../generated/cli/cli.types.js';

export function parseDeskCli(argv: readonly string[]): ParseResult {
  const parsed = parseCli(argv);
  if (!parsed.ok || parsed.value.kind !== 'command') return parsed;
  const schema = commandArgSchemas[parsed.value.invocation.command];
  const checked = schema.safeParse(parsed.value.invocation.args);
  if (!checked.success) {
    return {
      ok: false,
      error: {
        diagnostic: { code: 'cli.invalid_type', command: parsed.value.invocation.command, field: 'args', tokenIndex: 0, expectedType: 'schema' },
        message: 'Desk CLI arguments failed schema validation.',
        usage: '',
      },
    };
  }
  const action: CliAction = parsed.value;
  return { ok: true, value: action };
}
