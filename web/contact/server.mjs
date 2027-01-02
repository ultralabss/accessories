// The one thing the website needs a server for: turns a message from the contact page into an e-mail to us. Keeps nothing.
import { createServer } from "node:http";
import { createHash, randomBytes } from "node:crypto";
import { createTransport } from "nodemailer";
import { read, ticket, write } from "./mail.mjs";

const BODY = 14_500_000, PER_PERSON = 5, PER_HOUR = 60, HOUR = 3_600_000;

export function makeServer({ send, to, from, origin, log = console.log }) {
  // Who wrote how often, by a hash with a salt that lives only as long as the process.
  const salt = randomBytes(16), seen = new Map();
  let busy = 0;
  const count = (key, max, now) => {
    const a = (seen.get(key) ?? []).filter(t => now - t < HOUR);
    if (a.length >= max) return false;
    a.push(now); seen.set(key, a); return true;
  };
  const sweep = setInterval(() => { const now = Date.now(); for (const [k, a] of seen) if (now - a.at(-1) > HOUR) seen.delete(k); }, HOUR / 6);
  sweep.unref();

  const body = req => new Promise((ok, no) => {
    const parts = []; let n = 0;
    req.on("data", d => { n += d.length; if (n > BODY) { no(Object.assign(new Error("too_large"), { code: 413 })); req.pause(); } else parts.push(d); });
    req.on("end", () => ok(Buffer.concat(parts))); req.on("error", no); req.on("aborted", () => no(new Error("aborted")));
  });

  const server = createServer(async (req, res) => {
    const say = (code, o) => { if (res.headersSent) return; res.writeHead(code, { "Content-Type": "application/json", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff", ...(code === 413 ? { Connection: "close" } : {}) }); res.end(JSON.stringify(o)); };
    if (req.url === "/healthz") { res.writeHead(200, { "Content-Type": "text/plain" }); return res.end("ok\n"); }
    if (req.url !== "/api/contact") return say(404, { error: "not_found" });
    if (req.method !== "POST") return say(405, { error: "method" });
    if (req.headers.origin !== origin || !/^application\/json\b/i.test(req.headers["content-type"] ?? "")) return say(403, { error: "origin" });
    if (+req.headers["content-length"] > BODY) return say(413, { error: "too_large" });
    if (busy >= 4) return say(503, { error: "busy" });
    busy++;
    try {
      const who = "p" + createHash("sha256").update(salt).update(String(req.headers["x-real-ip"] ?? req.socket.remoteAddress)).digest("base64url"), now = Date.now();
      if (!count(who + "t", PER_PERSON * 6, now)) return say(429, { error: "too_many" });
      let raw; try { raw = JSON.parse((await body(req)).toString("utf8")); } catch (e) { return say(e.code === 413 ? 413 : 400, { error: e.code === 413 ? "too_large" : "bad_request" }); }
      const id = ticket();
      // The field nobody sees was filled in: a robot. It is told that all went well.
      if (raw?.website) return say(200, { ticket: id });
      const { ok, error } = read(raw);
      if (error) return say(422, { error });
      if (!count(who, PER_PERSON, now) || !count("all", PER_HOUR, now)) return say(429, { error: "too_many" });
      await send(write(ok, id, { from, to }));
      log(`${new Date().toISOString()} sent ${id} ${ok.kind}`);
      say(200, { ticket: id });
    } catch (e) {
      log(`${new Date().toISOString()} not sent: ${e.code ?? e.name}`); // never the message or an address
      say(502, { error: "mail" });
    } finally { busy--; }
  });
  server.requestTimeout = 60_000; server.headersTimeout = 10_000;
  return server;
}

if (process.argv[1] === import.meta.filename) {
  const E = process.env, missing = ["SMTP_HOST", "SMTP_USER", "SMTP_PASS", "MAIL_FROM"].filter(k => !E[k]);
  if (missing.length) { console.error("missing: " + missing.join(", ")); process.exit(1); }
  const port = +(E.SMTP_PORT || 587);
  const mail = createTransport({ host: E.SMTP_HOST, port, secure: port === 465, requireTLS: port !== 465, auth: { user: E.SMTP_USER, pass: E.SMTP_PASS }, connectionTimeout: 10_000, greetingTimeout: 10_000, socketTimeout: 30_000, disableFileAccess: true, disableUrlAccess: true });
  const server = makeServer({ send: m => mail.sendMail(m), to: E.MAIL_TO || "hello@ultra-labs.eu", from: E.MAIL_FROM, origin: E.ORIGIN || "https://accessories.ultralabs.app" });
  server.listen(3519, () => console.log("contact on 3519"));
  for (const s of ["SIGTERM", "SIGINT"]) process.on(s, () => server.close(() => process.exit(0)));
}
