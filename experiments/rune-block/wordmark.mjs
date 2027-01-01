// Rebuild the native path with the same pinned font and per-glyph advances
// as Desk's terminal atlas. Only the four glyph outlines enter the app.
import { createRequire } from 'node:module';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { SPACE_GROTESK_SHA256 } from '../../dist/ui/space-grotesk-desk.js';

const root = resolve(process.argv[2]);
const bytes = readFileSync(resolve(root, 'assets/fonts/space-grotesk/SpaceGrotesk.ttf'));
if (createHash('sha256').update(bytes).digest('hex') !== SPACE_GROTESK_SHA256) throw new Error('Unexpected font.');
const font = createRequire(resolve(root, 'package.json'))('opentype.js').parse(Uint8Array.from(bytes).buffer);
const height = 96;
const bounds = font.getPath('DESK', 0, 0, 48, { kerning: false }).getBoundingBox();
const scale = height * 48 / (bounds.y2 - bounds.y1);
const path = font.getPath('DESK', -bounds.x1 * scale / 48, -bounds.y1 * scale / 48, scale, { kerning: false });
const spec = { M: ['x','y'], L: ['x','y'], Q: ['x1','y1','x','y'], C: ['x1','y1','x2','y2','x','y'], Z: [] };
const outline = path.commands.map(c => c.type + spec[c.type].map(k => +c[k].toFixed(3)).join(' ')).join(' ');
writeFileSync(new URL('src/desk.path', import.meta.url), outline + '\n');
console.log(path.getBoundingBox());
