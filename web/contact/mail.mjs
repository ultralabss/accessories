// Checks a message from the contact page and writes the e-mail. Nothing here talks to the network.
import { randomInt } from "node:crypto";
import { KINDS, PLACES, OFTEN, SYSTEMS, LIMITS } from "./choices.mjs";

const esc = s => s.replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const one = (s, n) => typeof s === "string" ? s.replace(/[\p{Cc}\p{Cf}\u2028\u2029]+/gu, " ").trim().slice(0, n) : "";
const many = s => typeof s === "string" ? s.replace(/\r\n?/g, "\n").replace(/[^\P{C}\n\t]/gu, "").trim() : "";
const SIGNS = [
  ["jpg", "image/jpeg", b => b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff],
  ["png", "image/png", b => b.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))],
  ["webp", "image/webp", b => b.toString("latin1", 0, 4) === "RIFF" && b.toString("latin1", 8, 12) === "WEBP"],
];
const LETTERS = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
export const ticket = () => "UA-" + Array.from({ length: 5 }, () => LETTERS[randomInt(LETTERS.length)]).join("");

/** The message in safe values, or the name of what is wrong with it. */
export function read(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return { error: "bad_request" };
  const has = (o, k) => typeof k === "string" && Object.hasOwn(o, k);
  if (!has(KINDS, raw.kind)) return { error: "kind" };
  if (raw.place && !has(PLACES, raw.place)) return { error: "place" };
  if (raw.often && !has(OFTEN, raw.often)) return { error: "often" };
  if (raw.system && !has(SYSTEMS, raw.system)) return { error: "system" };
  const text = many(raw.text), email = one(raw.email, 255);
  if (text.length < LIMITS.textMin || text.length > LIMITS.text) return { error: "text" };
  // One plain address and nothing else, because it becomes the address of the answer.
  if (email && (email.length > 254 || !/^[A-Za-z0-9._%+'-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+$/.test(email))) return { error: "email" };
  const list = raw.pictures ?? [];
  if (!Array.isArray(list) || list.length > LIMITS.pictures) return { error: "pictures" };
  const pictures = [];
  for (const p of list) {
    if (typeof p !== "string" || p.length > LIMITS.picture * 4 / 3 + 4 || !/^[A-Za-z0-9+/]+={0,2}$/.test(p)) return { error: "pictures" };
    const data = Buffer.from(p, "base64"), sign = SIGNS.find(s => s[2](data)); // what it is, not what it says it is
    if (!sign || data.length > LIMITS.picture) return { error: "pictures" };
    pictures.push({ data, ext: sign[0], type: sign[1] });
  }
  return { ok: { kind: raw.kind, place: raw.place || "", often: raw.often || "", system: raw.system || "", version: one(raw.version, 40), text, email, lang: raw.lang === "sk" ? "sk" : "en", pictures } };
}

export function write(m, id, { from, to }, now = new Date()) {
  const kind = KINDS[m.kind], place = PLACES[m.place], first = one(m.text.split("\n")[0], 400), head = first.length > 60 ? first.slice(0, 59).trimEnd() + "…" : first;
  const rows = [["Where", place], ["How often", OFTEN[m.often]], ["Windows", SYSTEMS[m.system]], ["App version", m.version], ["Language", m.lang === "sk" ? "Slovak" : "English"],
    ["Sent", now.toLocaleString("en-GB", { timeZone: "Europe/Bratislava", dateStyle: "medium", timeStyle: "short" })], ["Answer to", m.email || "no address left"]].filter(r => r[1]);
  const files = m.pictures.map((p, i) => ({ filename: `${id}-${i + 1}.${p.ext}`, content: p.data, contentType: p.type, cid: `p${i + 1}.${id.toLowerCase()}@accessories`, contentDisposition: "inline" }));
  const font = "font-family:-apple-system,'Segoe UI',Inter,Arial,sans-serif";
  return {
    from: { name: "Ultra Accessories", address: from }, to, ...(m.email ? { replyTo: m.email } : {}),
    subject: `[${id}] ${kind.name}${place ? " · " + place : ""}: ${head}`,
    headers: { "X-Ultra-Ticket": id, "X-Ultra-Kind": m.kind, ...(m.place ? { "X-Ultra-Place": m.place } : {}), "Auto-Submitted": "auto-generated" },
    text: [`${kind.name}${place ? " · " + place : ""}   ${id}`, "", m.text, "", ...rows.map(([a, b]) => `${a}: ${b}`), ...(files.length ? [`Pictures: ${files.length}`] : [])].join("\n"),
    html: `<!DOCTYPE html><html><body style="margin:0;padding:24px 12px;background:#eceaf4;${font};color:#1a1430">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr><td align="center"><table role="presentation" width="640" cellpadding="0" cellspacing="0" style="max-width:640px;width:100%;background:#ffffff;border-radius:20px">
<tr><td style="padding:26px 30px 0"><span style="display:inline-block;padding:6px 13px;border-radius:99px;background:${kind.color};color:#ffffff;font-size:14px;font-weight:600">${kind.name}</span>${place ? ` <span style="display:inline-block;padding:6px 13px;border-radius:99px;background:#eceaf4;font-size:14px;font-weight:600">${esc(place)}</span>` : ""}<span style="float:right;padding-top:6px;color:#57506e;font-size:14px">${id}</span></td></tr>
<tr><td style="padding:22px 30px 26px;font-size:17px;line-height:1.55;white-space:pre-wrap;word-break:break-word">${esc(m.text)}</td></tr>
${files.map((f, i) => `<tr><td style="padding:0 30px 16px"><img src="cid:${f.cid}" alt="Picture ${i + 1}" width="580" style="display:block;width:100%;max-width:580px;height:auto;border-radius:12px;border:1px solid #dcd7ea"></td></tr>`).join("\n")}
<tr><td style="padding:6px 30px 26px"><table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="font-size:15px">${rows.map(([a, b]) => `<tr><td width="130" style="padding:9px 0;border-top:1px solid #e6e2f0;color:#57506e">${a}</td><td style="padding:9px 0;border-top:1px solid #e6e2f0;word-break:break-word">${esc(b)}</td></tr>`).join("")}</table></td></tr>
</table></td></tr></table></body></html>`,
    attachments: files,
  };
}
