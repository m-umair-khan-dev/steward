// How smooth the site is (P6-T20): scrolls each page like a person (wheel
// steps) and reports frame times, idle work and where the time went.
// Run against a preview: npm run build && npm run preview, then
//   SITE=http://127.0.0.1:4321/steward/ npm run perf
// Numbers from a machine without a GPU are high; compare runs on one machine.
import { chromium } from "@playwright/test";
const label = process.argv[2] || "run";
const site = process.env.SITE || "http://127.0.0.1:4321/";
const b = await chromium.launch({ args: ["--enable-gpu-rasterization", "--ignore-gpu-blocklist"] });
const out = {};
for (const path of ["", "download/"]) {
  const p = await b.newPage({ viewport: { width: 1366, height: 768 } });
  const cdp = await p.context().newCDPSession(p);
  await cdp.send("Performance.enable");
  await p.goto(site + path, { waitUntil: "networkidle" });
  await p.waitForTimeout(1500);
  const metrics = async () => Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((m) => [m.name, m.value]));
  // Idle: 3 s at the top, nothing touched.
  let a = await metrics(); await p.waitForTimeout(3000); let z = await metrics();
  const idle = { taskMs: Math.round((z.TaskDuration - a.TaskDuration) * 1000), styleMs: Math.round((z.RecalcStyleDuration - a.RecalcStyleDuration) * 1000), layoutMs: Math.round((z.LayoutDuration - a.LayoutDuration) * 1000), styles: z.RecalcStyleCount - a.RecalcStyleCount };
  // Scroll: frame times recorded in the page while the wheel moves down the whole page.
  await p.evaluate(() => { window.__f = []; let last = performance.now(); const tick = (t) => { window.__f.push(t - last); last = t; window.__raf = requestAnimationFrame(tick); }; window.__raf = requestAnimationFrame(tick); });
  await cdp.send("Tracing.start", { categories: "devtools.timeline,disabled-by-default-devtools.timeline", transferMode: "ReturnAsStream" });
  a = await metrics();
  const height = await p.evaluate(() => document.documentElement.scrollHeight);
  await p.mouse.move(683, 400);
  for (let y = 0; y < height; y += 120) { await p.mouse.wheel(0, 120); await p.waitForTimeout(16); }
  await p.waitForTimeout(500);
  z = await metrics();
  const frames = await p.evaluate(() => { cancelAnimationFrame(window.__raf); return window.__f.slice(2); });
  const done = new Promise((r) => cdp.once("Tracing.tracingComplete", r));
  await cdp.send("Tracing.end"); const { stream } = await done;
  let raw = ""; for (;;) { const c = await cdp.send("IO.read", { handle: stream }); raw += c.data; if (c.eof) break; }
  const events = JSON.parse(raw).traceEvents ?? JSON.parse(raw);
  const by = {}; for (const e of events) if (e.ph === "X" && e.dur) by[e.name] = (by[e.name] ?? 0) + e.dur / 1000;
  const top = Object.entries(by).filter(([n]) => /Paint|Raster|Layer|Composite|UpdateLayoutTree|Layout|FunctionCall|EventDispatch|ParseHTML|Decode|PrePaint|HitTest|Animation|ScrollUpdate/i.test(n)).sort((x, y) => y[1] - x[1]).slice(0, 9).map(([n, v]) => `${n} ${Math.round(v)}ms`);
  frames.sort((x, y) => x - y);
  const pct = (q) => Math.round(frames[Math.floor(frames.length * q)]);
  out[path || "home"] = { idle3s: idle, scroll: { frames: frames.length, p50: pct(0.5), p95: pct(0.95), max: Math.round(frames.at(-1)), over33ms: frames.filter((f) => f > 33).length,
    taskMs: Math.round((z.TaskDuration - a.TaskDuration) * 1000), styleMs: Math.round((z.RecalcStyleDuration - a.RecalcStyleDuration) * 1000), layoutMs: Math.round((z.LayoutDuration - a.LayoutDuration) * 1000), scriptMs: Math.round((z.ScriptDuration - a.ScriptDuration) * 1000) }, top };
  await p.close();
}
console.log(label, JSON.stringify(out, null, 1));
await b.close();
