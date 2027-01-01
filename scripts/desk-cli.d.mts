import type { runDesk } from '../src/desk-terminal.js';

export function deskMain(args: string[], directory: string, open: typeof runDesk): Promise<number>;

export function deskWindowMain(directory: string, open: typeof runDesk): Promise<number>;
