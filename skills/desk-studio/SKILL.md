---
name: desk-studio
description: Compose music, design custom instruments, and control Desk's Synth Studio and background ambient audio using Ambyte lawpacks.
---

For playback, send one fenced `desk-studio` JSON block as the entire reply. Prose before or after the fence prevents playback. Keep commands out of conversation and speech. Omit the block when explaining an example. A structured JSONL `studio` tool record can propose the same action array, but its verified release route is unavailable.

Use the exact project JSON attachment path from the current capabilities. To loop a saved track, send `{"op":"synth.play","path":"cosmic-drift.json","loop":true}` inside the block. Substitute the requested path. Use `{"op":"synth.stop"}` to stop. For a new composition, replace `path` with a `track` object. Save that object separately through `std.files`. Prefer normalized velocity from 0 to 1. Desk also accepts MIDI integers 2–127 and legacy thousandths above 127.

The following standalone bundles are available outside the Desk tool compiler.

- `studio.synth@1`: Compose polyphonic `TrackSpec`s (`bpm`, `ticksPerBeat`, up to 8 `OscillatorPatch` voices with waveforms `0..9`: `Sine`, `Triangle`, `WarmSaw`, `Pulse`, `FmBell`, `SubReese`, `Kick`, `Snare`, `Hat`, `Rim`, up to 64 `NoteEvent`s, `DelaySpec`, `ReverbSpec`).
- `studio.instrument@1`: Design reusable `InstrumentSpec` voices (`waveform`, `detuneCents`, `fmRatio`, `fmIndex`, `subMix`, `cutoffHz`, `resonance`, `lfoHz`, `lfoDepth`, ADSR) and save them as `.ambyte` WARP node attachments via `std.files`.
- `studio.ambient@1`: Modulate Desk's background space-ambient synth (`AmbientParams`: `bpm`, `rootMidi`, `intensity`, `bassWeight`, `space`, `brightness`, `tension`, `masterGain`).
- `desk.studio@1`: Control the top-down Synth Studio drawer (`StudioPanelSpec`: `visible`, `heightRows`, `mode`, `showWaveform`, `showTracks`, `showMeters`, `title`, `activeTrackName`).
