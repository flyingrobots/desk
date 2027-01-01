import { createInterface } from 'node:readline';
import { inspectLineage } from '../../dist/node-project.js';
import { frame, sampleProject } from './sample.mjs';

const sample = sampleProject();
const trace = inspectLineage(sample, sample.files[0]);
function publish() { process.stdout.write(JSON.stringify(frame(trace.current)) + '\n'); }
try {
  publish();
  for await (const command of createInterface({ input: process.stdin })) {
    switch (command) {
      case 'inspect.parent': trace.step('parent'); break;
      case 'inspect.child': trace.step('child'); break;
      case 'inspect.flip': trace.step('flip'); break;
      default: throw new Error('Unknown inspector command.');
    }
    publish();
  }
} finally { trace.close(); }
