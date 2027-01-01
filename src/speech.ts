export type PauseSpeech = () => (() => void) | undefined;
export interface Speech {
  readonly engines: readonly string[];
  readonly canInstallKokoro: boolean;
  speak(source: string, text: string, engine: string, signal: AbortSignal, level: (amplitude: number | null, progress?: number) => void, caption: (text: string, pause?: PauseSpeech) => void, voice?: string): Promise<void>;
  warm?(engine: string, signal: AbortSignal, voice?: string): Promise<void>;
  setup(): Promise<Speech>;
}
