import test from "node:test";
import assert from "node:assert/strict";
import { createServer as tcp } from "node:net";
import { createTransport } from "nodemailer";
import { makeServer } from "./server.mjs";
import { read, write } from "./mail.mjs";

const PNG = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const good = { kind: "bug", place: "island", often: "always", system: "w11", text: "The island flickers when music starts.", email: "jan@example.com", lang: "sk", pictures: [PNG] };
const O = "https://accessories.ultralabs.app";
async function up(o = {}) {
  const sent = [], server = makeServer({ send: async m => { sent.push(m); }, to: "us@example.com", from: "web@example.com", origin: O, log() {}, ...o });
  await new Promise(r => server.listen(0, "127.0.0.1", r));
  const url = `http://127.0.0.1:${server.address().port}`;
  const post = (b, h = {}) => fetch(url + "/api/contact", { method: "POST", headers: { "Content-Type": "application/json", Origin: O, ...h }, body: typeof b === "string" ? b : JSON.stringify(b) });
  return { sent, post, url, close: () => { server.closeAllConnections(); server.close(); } };
}

test("a good message becomes one formatted e-mail to us", async t => {
  const s = await up(); t.after(s.close);
  const r = await s.post(good), { ticket } = await r.json();
  assert.equal(r.status, 200); assert.match(ticket, /^UA-[A-Z2-9]{5}$/);
  const m = s.sent[0];
  assert.equal(m.to, "us@example.com"); assert.equal(m.replyTo, "jan@example.com");
  assert.equal(m.subject, `[${ticket}] Bug · Island: The island flickers when music starts.`);
  assert.equal(m.attachments[0].contentType, "image/png"); assert.ok(m.html.includes("cid:" + m.attachments[0].cid));
});
test("markup and line breaks cannot leave their place", () => {
  const { ok } = read({ ...good, text: "<img src=x onerror=alert(1)>\r\nBcc: a@b.cc", version: "1\r\nBcc: a@b.cc" }), m = write(ok, "UA-AAAAA", { from: "a@b.cc", to: "c@d.ee" });
  assert.ok(!m.html.includes("<img src=x")); assert.ok(!/[\r\n]/.test(m.subject)); assert.ok(!ok.version.includes("\n"));
});
test("wrong values are refused by name", () => {
  for (const [k, v] of [["kind", "__proto__"], ["kind", "x"], ["place", "constructor"], ["often", "x"], ["system", 1], ["text", "short"], ["text", "x".repeat(5001)], ["email", "a@b.cc, d@e.ff"], ["email", "Jan <a@b.cc>"], ["email", "a@b"], ["pictures", Array(5).fill(PNG)], ["pictures", [Buffer.from("<svg onload=x>").toString("base64")]], ["pictures", "x"]]) assert.equal(read({ ...good, [k]: v }).error, k, k + " " + String(v).slice(0, 20));
  assert.equal(read([]).error, "bad_request"); assert.ok(read({ kind: "idea", text: "Make it purple please" }).ok);
});
test("other sites, other types and other addresses are refused", async t => {
  const s = await up(); t.after(s.close);
  assert.equal((await s.post(good, { Origin: "https://evil.example" })).status, 403);
  assert.equal((await s.post(good, { "Content-Type": "text/plain" })).status, 403);
  assert.equal((await s.post("{")).status, 400); assert.equal((await fetch(s.url + "/api/contact")).status, 405);
  assert.equal((await fetch(s.url + "/x")).status, 404); assert.equal(await (await fetch(s.url + "/healthz")).text(), "ok\n");
  assert.equal((await s.post("x".repeat(14_600_000)).catch(() => ({ status: 413 }))).status, 413); assert.equal(s.sent.length, 0);
});
test("a robot hears yes, and nothing is sent", async t => {
  const s = await up(); t.after(s.close);
  assert.equal((await s.post({ ...good, website: "http://x" })).status, 200); assert.equal(s.sent.length, 0);
});
test("five an hour from one person, others still get through", async t => {
  const s = await up(); t.after(s.close);
  for (let i = 0; i < 5; i++) assert.equal((await s.post(good, { "X-Real-IP": "1.1.1.1" })).status, 200);
  assert.equal((await s.post(good, { "X-Real-IP": "1.1.1.1" })).status, 429); assert.equal((await s.post(good, { "X-Real-IP": "2.2.2.2" })).status, 200);
});
test("a broken mail server is told honestly and nothing private is logged", async t => {
  const lines = [], s = await up({ send: async () => { throw Object.assign(new Error("no jan@example.com"), { code: "EAUTH" }); }, log: l => lines.push(l) }); t.after(s.close);
  assert.equal((await s.post(good)).status, 502); assert.ok(lines[0].includes("EAUTH")); assert.ok(!lines.join().includes("jan@"));
});
test("the e-mail goes over SMTP as it should", async t => {
  let got = "", to = "";
  const sink = tcp(c => { let data = false; c.on("error", () => {}); c.write("220 x\r\n"); c.on("data", d => { const l = d.toString(); if (data) { got += l; if (got.endsWith("\r\n.\r\n")) { data = false; c.write("250 ok\r\n"); } return; } if (/^RCPT/.test(l)) to += l; if (/^DATA/.test(l)) { data = true; c.write("354 go\r\n"); } else if (/^QUIT/.test(l)) c.end("221 bye\r\n"); else c.write("250 ok\r\n"); }); });
  await new Promise(r => sink.listen(0, "127.0.0.1", r));
  const mail = createTransport({ host: "127.0.0.1", port: sink.address().port, secure: false, ignoreTLS: true }), s = await up({ send: m => mail.sendMail(m) });
  t.after(() => { s.close(); sink.close(); });
  assert.equal((await s.post({ ...good, text: "Ľavý roh ostrova bliká, keď hrá hudba." })).status, 200);
  assert.equal(to.trim(), "RCPT TO:<us@example.com>"); assert.match(got, /^Reply-To: jan@example\.com\r$/m); assert.match(got, /Content-Type: image\/png/);
});
