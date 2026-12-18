---
name: desk-studio
description: Compose music, design custom instruments, and control Desk's Synth Studio and background ambient audio using Ambyte lawpacks.
---

Use the pinned Ambyte audio and studio lawpacks so every composition, instrument, and studio change is deterministic and recorded through Echo:

- `ambyte.synth@1`: Compose polyphonic `TrackSpec`s (`bpm`, `ticksPerBeat`, up to 8 `OscillatorPatch` voices with waveforms `0..9`: `Sine`, `Triangle`, `WarmSaw`, `Pulse`, `FmBell`, `SubReese`, `Kick`, `Snare`, `Hat`, `Rim`, up to 64 `NoteEvent`s, `DelaySpec`, `ReverbSpec`).
- `ambyte.instrument@1`: Design reusable `InstrumentSpec` voices (`waveform`, `detuneCents`, `fmRatio`, `fmIndex`, `subMix`, `cutoffHz`, `resonance`, `lfoHz`, `lfoDepth`, ADSR) and save them as `.ambyte` WARP node attachments via `std.files`.
- `desk.ambient@1`: Modulate Desk's background space-ambient synth (`AmbientParams`: `bpm`, `rootMidi`, `intensity`, `bassWeight`, `space`, `brightness`, `tension`, `masterGain`).
- `desk.studio@1`: Control the top-down Synth Studio drawer (`StudioPanelSpec`: `visible`, `heightRows`, `mode`, `showWaveform`, `showTracks`, `showMeters`, `title`, `activeTrackName`).
