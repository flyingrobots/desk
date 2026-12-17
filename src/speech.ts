export interface Speech {
  readonly engines: readonly string[];
  readonly canInstallKokoro: boolean;
  speak(source: string, text: string, engine: string, signal: AbortSignal, level: (amplitude: number | null) => void): Promise<void>;
  setup(): Promise<Speech>;
}
