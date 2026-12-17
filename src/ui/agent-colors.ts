export function agentColor(id: string | undefined): 'accent' | 'success' | undefined {
  if (id === 'codex') return 'accent';
  if (id === 'agy') return 'success';
  return undefined;
}
