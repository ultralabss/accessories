// The page on sample files, in Chromium: cargo build --example shape && node tests/page.js [part of a name]
const assert = require("node:assert/strict");
const { start } = require("./open.js");
const D = "C:\\Users\\sample\\Documents\\";
const calls = (p, n) => p.evaluate(n => backend.log.filter(l => l[0] === n).map(l => l[1]), n);
const text = p => p.evaluate(() => ed.text());
const disk = (p, n) => p.evaluate(n => backend.files[n].text, D + n);
const names = p => p.evaluate(() => tabs.map(titleOf));
const till = (p, f, a) => p.waitForFunction(f, a, { timeout: 5000 });
const onTop = (p, n) => till(p, n => T && titleOf(T) === n && shown, n);

const tests = {
  "several files open in tabs, one only once": [["open=nastavenia.json,poznámky.txt"], async p => {
    await onTop(p, "poznámky.txt"); assert.deepEqual(await names(p), ["nastavenia.json", "poznámky.txt"]);
    await p.evaluate(d => openFiles([d + "NASTAVENIA.json", d + "server.yaml"]), D); await onTop(p, "server.yaml"); assert.equal((await names(p)).length, 3);
    await p.keyboard.press("Control+1"); await onTop(p, "nastavenia.json"); await p.keyboard.press("Control+Tab"); await onTop(p, "poznámky.txt"); await p.keyboard.press("Control+Shift+Tab"); await onTop(p, "nastavenia.json");
    await p.keyboard.press("Control+w"); await till(p, () => tabs.length === 2); await p.keyboard.press("Control+Shift+T"); await onTop(p, "nastavenia.json");
    await p.locator("#nav .row", { hasText: "main.rs" }).click(); await onTop(p, "main.rs");
  }],
  "a tab is dragged to another place": [["open=nastavenia.json,poznámky.txt,server.yaml"], async p => {
    await p.waitForTimeout(400); const b = await p.locator(".tab").nth(0).boundingBox(); await p.mouse.move(b.x + 60, b.y + 10); await p.mouse.down(); await p.mouse.move(b.x + 60 + b.width * 2.2, b.y + 10, { steps: 8 }); await p.mouse.up();
    assert.deepEqual(await names(p), ["poznámky.txt", "server.yaml", "nastavenia.json"]); assert.deepEqual(await p.locator(".tab .name").allTextContents(), await names(p));
  }],
  "each kind is shown in its own way": [[""], async p => {
    for (const [n, v, sel] of [["README.md", "page", ".paper h1"], ["ľudia.csv", "table", ".trow"], ["data.min.json", "tree", ".leaf"], ["nastavenia.json", "text", ".cm-line .c-key"], ["server.log", "text", ".cm-line.line-bad .c-bad"], ["main.rs", "text", ".cm-line .c-word"], ["server.yaml", "text", ".cm-line .c-key"]]) {
      await p.evaluate(x => openFiles([x]), D + n); await onTop(p, n); assert.equal(await p.evaluate(() => document.documentElement.dataset.view), v, n); await p.locator(sel).first().waitFor({ timeout: 3000 });
    }
    assert.equal(await p.evaluate(() => window.BAD), undefined);
  }],
  "typing, saving, and the way back to unchanged": [["open=poznámky.txt"], async p => {
    await p.keyboard.type("Ahoj "); await till(p, () => T.dirty); assert.equal(await p.locator("#title[data-dirty]").count(), 1); assert.ok(await p.evaluate(() => document.title.startsWith("•")));
    await p.keyboard.press("Control+z"); await till(p, () => !T.dirty); await p.keyboard.type("Ahoj "); await p.keyboard.press("Control+s"); await till(p, () => !T.dirty);
    assert.ok((await disk(p, "poznámky.txt")).startsWith("Ahoj Zoznam")); const s = (await calls(p, "save"))[0]; assert.deepEqual([s.enc, s.eol], ["utf8", "crlf"]);
  }],
  "a new text asks for a name and gets its kind": [[""], async p => {
    await p.keyboard.type("# Môj zoznam: 1/2"); await till(p, () => T.dirty); assert.deepEqual(await names(p), ["Môj zoznam: 1/2"]);
    await p.evaluate(d => backend.choose([d + "nový.md"]), D); await p.keyboard.press("Control+s"); await onTop(p, "nový.md"); assert.equal((await calls(p, "choose")).at(-1).save, "Môj zoznam 1 2.txt"); assert.equal(await p.evaluate(() => T.lang), "markdown"); assert.equal(await p.evaluate(() => T.view), "text");
  }],
  "closing asks for what is not saved": [["open=nastavenia.json,poznámky.txt"], async p => {
    await p.keyboard.type("x"); await p.keyboard.press("Control+w"); await p.locator(".ask").waitFor(); await p.keyboard.press("Escape"); await p.waitForTimeout(250); assert.equal((await names(p)).length, 2);
    await p.keyboard.press("Control+w"); await p.locator(".veil:not([inert]) .red").click(); await onTop(p, "nastavenia.json"); assert.equal((await names(p)).length, 1); assert.ok(!(await disk(p, "poznámky.txt")).startsWith("x"));
    await p.waitForTimeout(700); assert.ok((await p.evaluate(() => backend.session())).tabs.every(t => !t.draft));
  }],
  "unsaved text is put aside at once and when the tab changes": [["open=nastavenia.json,poznámky.txt"], async p => {
    await p.keyboard.type("abc"); await p.keyboard.press("Control+1"); await onTop(p, "nastavenia.json"); await p.waitForTimeout(200);
    const { drafts, s } = await p.evaluate(() => ({ drafts: backend.drafts, s: backend.session() })), t = s.tabs[1]; assert.ok(t.draft && drafts[t.draft].startsWith("abcZoznam"));
    await p.keyboard.press("Control+2"); await onTop(p, "poznámky.txt"); assert.ok(await p.evaluate(() => T.dirty)); await p.keyboard.press("Control+z"); await till(p, () => !T.dirty);
    await p.evaluate(() => backend.say("closing")); await till(p, () => backend.log.some(l => l[0] === "done")); assert.equal((await p.evaluate(() => backend.session())).tabs[1].draft, "");
  }],
  "comes back as it was left": [["", { session: { tabs: [{ path: D + "nastavenia.json", draft: "", lang: "", view: "tree", at: 0, enc: "utf8", eol: "crlf", stamp: 1 }, { path: "", draft: "d1", lang: "", view: "text", at: 3, enc: "utf8", eol: "crlf", stamp: 0 }, { path: D + "poznámky.txt", draft: "d2", lang: "", view: "text", at: 0, enc: "utf8", eol: "crlf", stamp: 5 }], active: 1 }, drafts: { d1: "Nápad\nna leto", d2: "moje zmeny" } }], async p => {
    await onTop(p, "Nápad"); assert.deepEqual(await names(p), ["nastavenia.json", "Nápad", "poznámky.txt"]); assert.equal(await text(p), "Nápad\nna leto"); assert.equal(await p.locator(".tab[data-dirty]").count(), 2);
    // The file was changed after this text was put aside.
    await p.keyboard.press("Control+3"); await onTop(p, "poznámky.txt"); assert.equal(await text(p), "moje zmeny"); await p.locator("#note.on", { hasText: "zmenila iná" }).waitFor(); await p.keyboard.press("Control+s"); await p.locator(".ask", { hasText: "medzitým" }).waitFor(); await p.locator(".veil:not([inert]) .main").click(); await till(p, () => !T.dirty); assert.equal(await disk(p, "poznámky.txt"), "moje zmeny");
    await p.keyboard.press("Control+1"); await onTop(p, "nastavenia.json"); assert.equal(await p.locator(".tree").count(), 1);
  }],
  "started with a file, only that one and unsaved texts": [["open=main.rs", { session: { tabs: [{ path: D + "server.yaml", draft: "" }, { path: "", draft: "d1" }], active: 0 }, drafts: { d1: "rozpísané" } }], async p => { await onTop(p, "main.rs"); assert.deepEqual(await names(p), ["rozpísané", "main.rs"]); }],
  "formats and can take it back": [["open=server.yaml"], async p => {
    const was = await text(p); await p.locator("#tidy").click(); await till(p, () => T.dirty); assert.ok((await text(p)).includes("\n  web:\n    image: nginx\n    ports:\n    - 80\n")); await p.locator("#toast.on button").click(); await till(p, () => !T.dirty); assert.equal(await text(p), was);
    await p.evaluate(d => openFiles([d + "data.min.json"]), D); await onTop(p, "data.min.json"); await p.locator("#tidy").click(); await till(p, () => ed.text().includes('\n  "items": [\n'));
  }],
  "says where a text is wrong and leads there": [["open=zle.json"], async p => {
    await p.locator("#foot .wrong", { hasText: "Riadok 3: chýba čiarka" }).waitFor(); assert.equal(await p.locator(".wrong-here").count(), 1); await p.locator("#foot .wrong").click(); assert.deepEqual(await p.evaluate(() => [ed.where().line, ed.where().col]), [3, 3]);
    await p.locator("#views [data-mode=tree]").click(); await p.locator(".nothing").waitFor(); await p.locator(".nothing .gbtn").click(); await till(p, () => T.view === "text"); await p.evaluate(() => ed.go(2, 9)); await p.keyboard.press("End"); await p.keyboard.type(","); await till(p, () => !T.wrong); assert.equal(await p.locator("#foot .wrong").count(), 0);
  }],
  "a tree opens, closes, copies and leads to the text": [["open=nastavenia.json"], async p => {
    await p.locator("#views [data-mode=tree]").click(); const okno = p.locator(".leaf", { hasText: "okno" }); await okno.waitFor(); const row = p.locator(".leaf", { hasText: "výška" }); assert.ok(await row.isVisible());
    await okno.click(); await p.waitForTimeout(450); assert.ok(!await row.isVisible()); await okno.click(); await p.waitForTimeout(450); await row.click({ button: "right" }); await p.locator(".menu button", { hasText: "umiestnenie" }).click(); assert.equal(await p.evaluate(() => navigator.clipboard.readText()), "okno[\"výška\"]");
    await row.dblclick(); await till(p, () => T.view === "text" && ed.where().line === 9);
  }],
  "a table is sorted and drawn only where it is seen": [["open=ľudia.csv"], async p => {
    assert.ok(await p.locator(".trow").count() < 60); await p.locator(".heads button", { hasText: "Suma" }).click(); await p.locator(".heads button", { hasText: "Suma" }).click(); assert.equal(await p.locator(".trow").first().locator("span").nth(0).textContent(), "Anna");
    await p.locator(".table").evaluate(e => { e.scrollTop = 1e6; }); await p.waitForTimeout(150); assert.ok(await p.locator(".trow small", { hasText: /./ }).count() < 60); await p.locator(".heads button", { hasText: "Suma" }).click(); await p.locator(".table").evaluate(e => { e.scrollTop = 0; }); await p.waitForTimeout(150); await p.locator(".trow span", { hasText: "Peter" }).dblclick(); await till(p, () => T.view === "text" && ed.where().line === 3);
  }],
  "Markdown: links, contents, both sides together": [["open=README.md"], async p => {
    await p.locator(".paper a", { hasText: "webe" }).click(); assert.equal((await calls(p, "follow"))[0].url, "https://ultralabs.example"); await p.locator("#nav .head", { hasText: "Detaily" }).click(); await p.waitForTimeout(700); assert.ok(await p.evaluate(() => shown.box.scrollTop) > 200);
    await p.locator("#views [data-mode=both]").click(); await till(p, () => document.documentElement.dataset.view === "both"); await p.locator("#edit").hover(); await p.mouse.wheel(0, 900); await p.waitForTimeout(300); assert.ok(await p.evaluate(() => shown.box.scrollTop) > 200); await p.evaluate(() => { ed.go(1); }); await p.keyboard.press("End"); await p.keyboard.type(" dva"); await p.locator(".paper h1", { hasText: "Ultra Text dva" }).waitFor();
    await p.locator(".paper a", { hasText: "poznámkach" }).click(); await onTop(p, "poznámky.txt");
  }],
  "a log grows, other files follow the disk": [["open=server.log"], async p => {
    await p.evaluate(() => ed.toEnd()); await p.evaluate(n => { const f = backend.files[n]; backend.put(n, f.text + "2026-12-31 02:12:00 ERROR nové\n"); }, D + "server.log"); await till(p, () => ed.text().includes("nové")); assert.equal((await calls(p, "added")).length, 1); assert.ok(!await p.evaluate(() => T.dirty));
    await p.evaluate(d => openFiles([d + "poznámky.txt"]), D); await onTop(p, "poznámky.txt"); await p.evaluate(n => backend.put(n, "iný obsah"), D + "poznámky.txt"); await till(p, () => ed.text() === "iný obsah"); await p.keyboard.type("m"); await p.evaluate(n => backend.put(n, "a zas iný"), D + "poznámky.txt"); await p.locator("#note.on").waitFor(); assert.equal(await text(p), "miný obsah"); await p.locator("#note .gbtn").first().click(); await till(p, () => ed.text() === "a zas iný" && !T.dirty);
    await p.evaluate(n => { delete backend.files[n]; }, D + "poznámky.txt"); await p.locator("#note.on", { hasText: "nie je" }).waitFor(); await p.keyboard.press("Control+s"); await till(p, () => backend.log.some(l => l[0] === "save")); assert.equal(await disk(p, "poznámky.txt"), "a zas iný");
  }],
  "encodings and line ends": [["open=starý.txt"], async p => {
    assert.equal(await p.locator("#foot [data-id=enc]").textContent(), "Windows-1250"); await p.evaluate(() => ed.toEnd()); await p.keyboard.type(" 日本"); await p.keyboard.press("Control+s"); await p.locator(".ask", { hasText: "UTF-8" }).waitFor(); await p.keyboard.press("Enter"); await till(p, () => !T.dirty && T.enc === "utf8");
    await p.locator("#foot [data-id=eol]").click(); await p.locator(".menu button", { hasText: "Linux" }).click(); await till(p, () => T.dirty); await p.keyboard.press("Control+s"); await till(p, () => !T.dirty); assert.equal((await calls(p, "save")).at(-1).eol, "lf");
  }],
  "find and replace": [["open=nastavenia.json"], async p => {
    await p.keyboard.press("Control+f"); await p.keyboard.type("kláves"); await p.locator(".finder small", { hasText: "2" }).waitFor(); await p.keyboard.press("Enter"); await p.locator(".finder small", { hasText: "1 / 2" }).waitFor(); await p.locator(".finder input").nth(1).fill("key"); await p.locator(".finder .gbtn", { hasText: "Všetky" }).click(); assert.equal((await text(p)).match(/"key"/g).length, 2); await p.keyboard.press("Escape"); assert.equal(await p.locator(".finder").count(), 0);
  }],
  "what cannot be opened": [["open=obrázok.bin,poznámky.txt"], async p => {
    await onTop(p, "poznámky.txt"); assert.deepEqual(await names(p), ["poznámky.txt"]); await p.evaluate(d => openFiles([d + "nieje.txt"]), D); await p.locator("#toast.on", { hasText: "už neexistuje" }).waitFor(); assert.deepEqual(await names(p), ["poznámky.txt"]);
  }],
  "a part of a long file cannot be changed": [["open=velky.txt", { more: { "velky.txt": { text: "a\nb\n", part: true } } }], async p => { await p.locator("#note.on", { hasText: "veľký" }).waitFor(); await p.keyboard.type("x"); assert.equal(await text(p), "a\nb\n"); await p.keyboard.press("Control+s"); assert.equal((await calls(p, "save")).length, 0); }],
  "sidebar, size of letters, wrapping": [["open=main.rs"], async p => {
    await p.keyboard.press("Control+b"); await p.waitForTimeout(450); assert.ok(await p.evaluate(() => $("side").getBoundingClientRect().right <= 0 && $("sides").getBoundingClientRect().left > $("lights").getBoundingClientRect().right)); await p.keyboard.press("Control+="); await p.locator("#foot", { hasText: "110 %" }).waitFor(); await p.keyboard.press("Alt+z"); assert.equal(await p.locator(".cm-lineWrapping").count(), 1);
    await p.waitForTimeout(600); const s = await p.evaluate(() => backend.session()); assert.deepEqual([s.side_on, s.zoom, s.wrap.rust], [false, 110, true]);
  }],
  "a long text stays quick": [["open=dlhy.json", { more: { "dlhy.json": JSON.stringify(Array.from({ length: 60000 }, (_, i) => ({ id: i, t: "x" })), null, 2) } }], async p => {
    const ms = await p.evaluate(async () => { // Without the way to the program and back, which here goes through the test.
      const got = await backend.call("tree", { text: ed.text(), lang: "json" }), call = backend.call; backend.call = async (n, a) => n === "tree" ? got : call(n, a); const t = performance.now(); await setView("tree"); const a = performance.now(); await setView("text"); ed.toEnd(); await new Promise(requestAnimationFrame); return [a - t, performance.now() - a].map(Math.round); }); console.log("   tree, text ms:", ms.join(", ")); assert.ok(ms[0] < 1500 && ms[1] < 1500);
  }],
};
(async () => {
  const s = await start(), all = Object.entries(tests).filter(([n]) => n.includes(process.argv[2] ?? "")); let bad = 0;
  const one = async ([n, [args, f]]) => { let p; try { p = await s.page(...args); await f(p); assert.deepEqual(p.errors, []); console.log("ok  ", n); } catch (e) { bad++; console.log("FAIL", n, "\n", e.stack?.split("\n").slice(0, 7).join("\n"), p?.errors.join("\n") ?? ""); } finally { await p?.context().close(); } };
  // Four at a time; each has a window of its own.
  await Promise.all([0, 1, 2, 3].map(async () => { for (let t; (t = all.shift());) await one(t); }));
  await s.end(); console.log(bad ? bad + " failed" : "all fine"); process.exit(bad ? 1 : 0);
})();
