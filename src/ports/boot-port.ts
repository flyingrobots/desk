import type { RecordSnapshot } from '../blocks/record-list.js';
import type { Agents } from '../agents.js';
import type { DeskEngine } from '../desk-engine.js';
import type { AmbientPort } from '../node-ambient.js';
import type { ReadHistory } from '../parley-history.js';
import type { Speech } from '../speech.js';
import type { OpenEditor } from '../ui/project-editor.js';
import type { ReadPaste } from '../ui/terminal-keys.js';
import type { BrailleMesh } from '../ui/torus-knot.js';

export interface DeskSession {
  readonly dictation?: import('../dictation.js').Dictation;
  readonly typing?: import('../typing.js').TypingPort;
  readonly engine: DeskEngine;
  readonly readHistory?: ReadHistory;
  readonly agents?: Agents;
  readonly flybys?: readonly BrailleMesh[];
  readonly speech?: Speech;
  readonly bunnySeed?: number;
  readonly readChat?: () => Promise<RecordSnapshot>;
  readonly readPaste?: ReadPaste;
  readonly ambient?: AmbientPort;
  readonly openJim?: OpenEditor;
}

export interface BootPort {
  boot(): Promise<DeskSession>;
}
