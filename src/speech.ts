export interface Speech {
  readonly engines: readonly string[];
  readonly available: boolean;
  speak(source: string, text: string, engine: string, signal: AbortSignal): Promise<void>;
  setup(): Promise<Speech>;
}
