import type { RoomRecord } from './room-ledger.js';
import type { CASKey } from './ports/content-store.js';

export type Revision = { name: string; revision: number };
export type Collaboration = Revision & (
  | { action: 'fork'; target: string }
  | { action: 'edit'; source: string }
  | { action: 'comment'; line: number; text: string }
);
export type Change = Collaboration | { action: 'create'; name: string; source: string }
  | { action: 'activity'; name: string; detail: string; room?: RoomRecord };
export interface ProjectFile extends Revision {
  path: string;
  creator: string;
  owner: string;
  attachment?: { patch: string; node: string; commit: string; parent: string | null; parentNode: string | null };
  author: string;
  source: string;
  tick: number;
  parent?: Revision;
  comments: { line: number; text: string; author: string }[];
}
export interface Tick {
  commitId: string;
  stateRootBefore: string;
  stateRootAfter: string;
  worldlineTickAfter: string;
  posture: string;
}
export interface ProjectState {
  name: string;
  files: ProjectFile[];
  history: ProjectFile[];
  ticks: Tick[];
  activity: { actor: string; text: string; room?: RoomRecord }[];
}
export interface ProjectPort {
  read(): Promise<ProjectState>;
  readAttachment(path: string, revision: number): Promise<string>;
  contribute(change: Collaboration): Promise<ProjectState>;
  inspect?(revision: Revision): ProjectTrace;
}

/** Read-only projection. No source text or backend locators cross this boundary. */
export interface ProjectTrace {
  readonly current: {
    readonly presentation: 'bijou' | 'native';
    readonly receipt: string;
    readonly file: Pick<ProjectFile, 'path' | 'revision' | 'author' | 'owner' | 'tick' | 'attachment'>;
    readonly content: CASKey;
    readonly bytes: number;
    readonly tick: Tick;
    readonly parent?: string;
    readonly child?: string;
  };
  step(direction: 'parent' | 'child' | 'flip'): void;
  close(): void;
}
