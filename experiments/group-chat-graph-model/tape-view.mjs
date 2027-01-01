// Presentation only. The actual kernel seek completes before this overlay starts.
export function playTapeView(from, to, duration) {
  const canvas = document.getElementById("rewind-strip");
  const graph = document.getElementById("graph-svg");
  const displacement = document.getElementById("rewind-displacement");
  const pen = canvas.getContext("2d");
  if (!pen || !graph.clientWidth) return () => {};
  const style = getComputedStyle(graph);
  const ink = style.getPropertyValue("--foreground");
  const paper = style.getPropertyValue("--background");
  const accent = style.getPropertyValue("--primary");
  const width = graph.clientWidth;
  const height = graph.clientHeight;
  const ratio = Math.min(2, window.devicePixelRatio || 1);
  canvas.width = width * ratio;
  canvas.height = height * ratio;
  pen.scale(ratio, ratio);
  canvas.hidden = false;
  const start = performance.now();
  let frame;
  function stop() {
    cancelAnimationFrame(frame);
    canvas.hidden = true;
    graph.style.removeProperty("filter");
    displacement.setAttribute("scale", "0");
  }
  function paint(now) {
    const p = Math.min(1, (now - start) / duration);
    if (p >= 1) return stop();
    const speed = Math.sin(Math.PI * p);
    const pos = (1 - Math.cos(p * Math.PI)) / 2;
    const offset = Math.round(speed * 6);
    displacement.setAttribute("scale", String(speed * (58 + 14 * Math.sin(p * 87))));
    graph.style.filter = "url(#rewind-shear) drop-shadow(" + offset +
      "px 0 var(--chart-1)) drop-shadow(-" + offset + "px 0 var(--chart-3))";
    pen.clearRect(0, 0, width, height);
    pen.fillStyle = ink;
    pen.globalAlpha = 0.16 * speed;
    for (let y = -4; y < height; y += 4) pen.fillRect(0, y + (pos * 320) % 4, width, 1);
    const scan = height * (1.1 - 1.2 * pos);
    for (let i = 0; i < 48; i++) {
      pen.globalAlpha = speed * (1 - i / 48) * 0.65;
      const x = (i * 137 + pos * width * 7) % width;
      pen.fillRect(x, scan + i, (i * 71) % width, 1);
    }

    // A moving film ruler under a fixed index. The label names endpoints only.
    const y = Math.round(height * 0.76);
    pen.globalAlpha = Math.min(1, speed * 4);
    pen.fillStyle = paper;
    pen.fillRect(0, y - 22, width, 62);
    pen.fillStyle = ink;
    for (let i = -12; i < width + 12; i++) {
      const x = i * 9 - (pos * width * 2) % 72;
      if (x > width) break;
      pen.fillRect(x, y + 19, 1, i % 8 ? 5 : 13);
    }
    pen.fillStyle = accent;
    pen.fillRect(width / 2 - 1, y + 12, 3, 26);
    pen.textAlign = "center";
    pen.font = "bold 15px monospace";
    pen.fillText("◀◀  REWIND    " + from + "  →  " + to, width / 2, y + 3, width - 12);
    frame = requestAnimationFrame(paint);
  }
  paint(start);
  return stop;
}
