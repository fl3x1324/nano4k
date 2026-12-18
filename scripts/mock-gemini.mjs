#!/usr/bin/env node
// Free local stand-in for the Gemini API, for clicking through the UI.
//   node scripts/mock-gemini.mjs            # listens on :8787
//   NANO4K_API_BASE=http://127.0.0.1:8787 GEMINI_API_KEY=mock-key-000000000000 pnpm tauri dev
// Speaks the Interactions API. Prompts containing "block" → safety failure,
// "fail" → HTTP 503, "slow" → in_progress + polling.
import http from "node:http";
import zlib from "node:zlib";

const PORT = Number(process.env.PORT ?? 8787);
const DELAY_MS = Number(process.env.MOCK_DELAY_MS ?? 2500);
const EDGE = { "512": 512, "1K": 1024, "2K": 2048, "4K": 4096, "8K": 8192 };
const pending = new Map();

function dims(size, ratio) {
  const edge = EDGE[size] ?? 1024;
  const [a, b] = (ratio ?? "1:1").split(":").map(Number);
  const r = a > 0 && b > 0 ? a / b : 1;
  const round = (v) => Math.max(16, Math.round(v / 16) * 16);
  return [round(Math.sqrt(edge * edge * r)), round(Math.sqrt((edge * edge) / r))];
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(zlib.crc32(td) >>> 0);
  return Buffer.concat([len, td, crc]);
}

function gradientPng(w, h, seed) {
  const raw = Buffer.alloc((w * 3 + 1) * h);
  const s = (seed % 360) / 360;
  for (let y = 0; y < h; y++) {
    const row = y * (w * 3 + 1);
    raw[row] = 0;
    for (let x = 0; x < w; x++) {
      const u = x / w, v = y / h;
      const i = row + 1 + x * 3;
      raw[i] = 40 + 215 * Math.abs(Math.sin(3.1 * (u + s)));
      raw[i + 1] = 30 + 160 * v * Math.abs(Math.cos(2.3 * (u * v + s)));
      raw[i + 2] = 90 + 140 * (1 - v) * Math.abs(Math.sin(4 * (v + s)));
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = 2; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw, { level: 3 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const send = (res, status, body) => {
  res.writeHead(status, { "content-type": "application/json" });
  res.end(JSON.stringify(body));
};

http
  .createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      const url = new URL(req.url, "http://x");
      console.log(req.method, url.pathname);
      if (!req.headers["x-goog-api-key"]) {
        return send(res, 400, { error: { code: 400, message: "API key not valid. Please pass a valid API key.", status: "INVALID_ARGUMENT" } });
      }
      if (req.method === "GET" && url.pathname === "/v1beta/models") {
        return send(res, 200, {
          models: ["gemini-3-pro-image", "gemini-nano-banana-3", "gemini-3.1-flash-image", "gemini-2.5-flash"].map((id) => ({
            name: `models/${id}`,
            supportedGenerationMethods: ["generateContent"],
          })),
        });
      }
      const poll = /^\/v1beta\/interactions\/([^/]+)$/.exec(url.pathname);
      if (req.method === "GET" && poll) {
        const done = pending.get(poll[1]);
        if (!done) return send(res, 404, { error: { code: 404, message: "mock: unknown interaction", status: "NOT_FOUND" } });
        if (Date.now() < done.readyAt) return send(res, 200, { id: poll[1], object: "interaction", status: "in_progress" });
        pending.delete(poll[1]);
        return send(res, 200, done.body);
      }
      if (req.method === "POST" && url.pathname === "/v1beta/interactions") {
        const json = JSON.parse(body || "{}");
        const prompt = (json.input ?? []).find((p) => p.type === "text")?.text ?? "";
        const fmt = json.response_format ?? {};
        const finish = (respond) => {
          if (/fail/i.test(prompt)) return send(res, 503, { error: { code: 503, message: "The model is overloaded (mock)", status: "UNAVAILABLE" } });
          if (/block/i.test(prompt)) {
            return respond({ id: "mock-blocked", object: "interaction", status: "failed", steps: [],
              errors: [{ code: "image_safety", message: "The generated image was blocked by safety filters (mock)." }] });
          }
          const [w, h] = dims(fmt.image_size, fmt.aspect_ratio);
          const t = Date.now();
          const png = gradientPng(w, h, prompt.length * 37 + t);
          console.log(`  -> ${w}x${h} (${(png.length / 1e6).toFixed(1)} MB) in ${Date.now() - t}ms`);
          respond({
            id: `mock-${t}`,
            object: "interaction",
            model: json.model,
            status: "completed",
            steps: [
              { type: "thought", summary: [{ type: "text", text: "thinking…" }] },
              { type: "model_output", content: [
                { type: "text", text: `Mock render for: ${prompt.slice(0, 60)}` },
                { type: "image", mime_type: "image/png", data: png.toString("base64") },
              ] },
            ],
            usage: { total_output_tokens: 2000, total_tokens: 2100 },
          });
        };
        // Prompts with "slow" return in_progress and make the client poll.
        if (/slow/i.test(prompt)) {
          const id = `mock-slow-${Date.now()}`;
          finish((b) => pending.set(id, { readyAt: Date.now() + 3 * DELAY_MS, body: b }));
          return send(res, 200, { id, object: "interaction", status: "in_progress" });
        }
        setTimeout(() => finish((b) => send(res, 200, b)), DELAY_MS);
        return;
      }
      send(res, 404, { error: { code: 404, message: `mock: no route ${url.pathname}`, status: "NOT_FOUND" } });
    });
  })
  .listen(PORT, "127.0.0.1", () => console.log(`mock Gemini on http://127.0.0.1:${PORT}`));
