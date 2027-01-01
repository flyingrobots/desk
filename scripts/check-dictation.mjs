// Exercise the installed listener without opening Desk, storing audio or printing speech.
import { execFileSync, spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const child = spawn('rust/listen/target/release/desk-listen', ['target/dictation/parakeet'],
  { cwd: root, stdio: ['pipe', 'pipe', 'ignore'] });
let deadline;
let peak = 0;
let frames = 0;
let done = false;

function end(message, success = false) {
  if (done) return;
  done = true;
  clearTimeout(deadline);
  child.kill();
  console.log(message);
  process.exitCode = success ? 0 : 1;
}

function countdown() {
  for (const word of ['Three', 'Two', 'One', 'Speak']) {
    console.log(word);
    execFileSync('/usr/bin/say', ['-r', '95', word], { timeout: 4000 });
  }
  child.stdin.write('t');
  deadline = setTimeout(() => end('No stop confirmation. Check microphone permission for this terminal.'), 4900);
}

console.log('Loading Parakeet for a five-second check. Speak after the countdown.');
child.on('error', () => end('Build desk-listen before checking dictation.'));
child.stdin.on('error', () => end('The local listener stopped.'));
child.on('close', () => end('The local listener exited.'));
deadline = setTimeout(() => end('Model loading timed out.'), 20000);
createInterface({ input: child.stdout }).on('line', line => {
  if (done) return;
  try {
    const event = JSON.parse(line);
    if (event.ready) {
      clearTimeout(deadline);
      countdown();
    } else if (event.phase === 'listening') {
      frames++;
      peak = Math.max(peak, event.level);
    } else if (event.phase === 'transcribing') {
      clearTimeout(deadline);
      deadline = setTimeout(() => end('Local recognition timed out.'), 15000);
      console.log('Mic closed. Checking speech locally.');
    } else {
      const recognized = event.recognized === true;
      end('Meter updates ' + frames + ', peak ' + peak.toFixed(3) + '. ' +
        (recognized ? 'Speech recognized.' : 'No speech recognized. Check the model and microphone.'), recognized);
    }
  } catch {
    end('Could not complete the countdown or read the listener response.');
  }
});
child.stdin.write('?');
