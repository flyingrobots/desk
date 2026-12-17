const mode = process.argv[2];
const received = [];
if (mode === 'stdin') {
  for await (const chunk of process.stdin) received.push(chunk);
} else {
  received.push(Buffer.from(process.argv[3]));
}
process.stderr.write(Buffer.concat(received).toString('base64') + '\n');
// Include Unicode across writes and an invalid UTF-8 byte to test raw capture.
const out = Buffer.from('fixture reply 🙂\n');
process.stdout.write(out.subarray(0, 16));
process.stdout.write(out.subarray(16));
process.stdout.write(Buffer.from([255]));
