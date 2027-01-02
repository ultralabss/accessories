// The editor of a text: CodeMirror 6 in our words and colours. The page sees only `Code`.
import { EditorState, Compartment, StateEffect, StateField, Text, Transaction, RangeSetBuilder } from "@codemirror/state";
import { EditorView, ViewPlugin, Decoration, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars, drawSelection, dropCursor, rectangularSelection, crosshairCursor, placeholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab, undo, redo, undoDepth, redoDepth } from "@codemirror/commands";
import { StreamLanguage, syntaxTree, syntaxHighlighting, HighlightStyle, indentUnit, foldGutter, foldKeymap, foldAll, unfoldAll, bracketMatching, indentOnInput, codeFolding } from "@codemirror/language";
import { search, searchKeymap, highlightSelectionMatches, openSearchPanel, closeSearchPanel, searchPanelOpen, setSearchQuery, SearchQuery, getSearchQuery, findNext, findPrevious, replaceNext, replaceAll, selectMatches } from "@codemirror/search";
import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { tags as t, highlightCode } from "@lezer/highlight";
import { json } from "@codemirror/lang-json";
import { yaml } from "@codemirror/lang-yaml";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { xml } from "@codemirror/lang-xml";
import { html } from "@codemirror/lang-html";
import { css } from "@codemirror/lang-css";
import { javascript } from "@codemirror/lang-javascript";
import { python } from "@codemirror/lang-python";
import { rust } from "@codemirror/lang-rust";
import { sql } from "@codemirror/lang-sql";
import { java } from "@codemirror/lang-java";
import { cpp } from "@codemirror/lang-cpp";
import { php } from "@codemirror/lang-php";
import { go } from "@codemirror/lang-go";
import { toml } from "@codemirror/legacy-modes/mode/toml";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { powerShell } from "@codemirror/legacy-modes/mode/powershell";
import { diff } from "@codemirror/legacy-modes/mode/diff";
import { dockerFile } from "@codemirror/legacy-modes/mode/dockerfile";
import { lua } from "@codemirror/legacy-modes/mode/lua";
import { ruby } from "@codemirror/legacy-modes/mode/ruby";
import { swift } from "@codemirror/legacy-modes/mode/swift";
import { csharp, kotlin } from "@codemirror/legacy-modes/mode/clike";

// Languages of our own

/** Names, values and sections; `#` and `;` begin a note. */
const ini = {
  name: "ini",
  startState: () => ({ value: false }),
  token(s, m) {
    if (s.sol()) { m.value = false; s.eatSpace(); if (/[#;!]/.test(s.peek() ?? "")) { s.skipToEnd(); return "comment"; } if (s.peek() === "[") { s.skipToEnd(); return "heading"; } }
    if (!m.value) { if (s.eat(/[=:]/)) { m.value = true; return "operator"; } s.next(); s.eatWhile(/[^=:]/); return s.peek() ? "propertyName" : "string"; }
    if (s.eatSpace()) return null;
    if (s.match(/^(true|false|yes|no|on|off)\b/i)) return "bool";
    if (s.match(/^-?\d[\d.]*(?=\s|$)/)) return "number";
    if (s.match(/^\s*[;#]\s.*$/)) return "comment";
    s.next(); s.eatWhile(/\S/); return "string";
  },
  languageData: { commentTokens: { line: "#" } },
};
/** Times, levels, numbers and texts in quotes. */
const LOUD = /^(error|err|fatal|critical|panic|severe|failed|failure|chyba)\b/i, WARN = /^(warning|warn|varovanie)\b/i, INFO = /^(info|notice|information|ok|success)\b/i, QUIET = /^(debug|trace|verbose)\b/i;
const log = {
  name: "log",
  token(s) {
    if (s.eatSpace()) return null;
    if (s.match(/^\[?\d{4}[-/.]\d\d[-/.]\d\d([T ]\d\d:\d\d(:\d\d([.,]\d+)?)?(Z|[+-]\d\d:?\d\d)?)?\]?/) || s.match(/^\[?\d\d:\d\d:\d\d([.,]\d+)?\]?/)) return "comment";
    if (s.match(LOUD)) return "invalid"; if (s.match(WARN)) return "typeName"; if (s.match(INFO)) return "labelName"; if (s.match(QUIET)) return "comment";
    if (s.match(/^"([^"\\]|\\.)*"/) || s.match(/^'[^'\s][^']*'/)) return "string";
    if (s.match(/^https?:\/\/[^\s"'<>]+/)) return "url";
    if (s.match(/^(0x[\da-f]+|\d+(\.\d+)*)(?![\w-])/i)) return "number";
    if (s.match(/^[\wÀ-ž.-]+(?==)/)) return "propertyName";
    s.next(); s.eatWhile(/[\wÀ-ž-]/); return null;
  },
};
const jsonc = () => javascript();
const LANGS = {
  json, jsonc, jsonl: json, yaml, markdown: () => markdown({ base: markdownLanguage, codeLanguages: n => ({ js: javascript, javascript, ts: javascript, typescript: javascript, json, rust, rs: rust, python, py: python, html, css, yaml, yml: yaml, sql, java, cpp, c: cpp, php, go, xml, sh: () => stream(shell), bash: () => stream(shell), toml: () => stream(toml) })[n]?.()?.language ?? null }),
  xml, html, css, js: () => javascript({ jsx: true }), jsx: () => javascript({ jsx: true }), ts: () => javascript({ typescript: true }), tsx: () => javascript({ typescript: true, jsx: true }),
  python, rust, sql, java, cpp, php, go, toml: () => stream(toml), shell: () => stream(shell), powershell: () => stream(powerShell), diff: () => stream(diff), docker: () => stream(dockerFile), lua: () => stream(lua), ruby: () => stream(ruby), swift: () => stream(swift), csharp: () => stream(csharp), kotlin: () => stream(kotlin),
  ini: () => stream(ini), log: () => stream(log), text: () => [], csv: () => [],
};
const streams = new Map();
const stream = m => { if (!streams.has(m)) streams.set(m, StreamLanguage.define(m)); return { language: streams.get(m), extension: streams.get(m) }; };
const language = l => { const x = (LANGS[l] ?? LANGS.text)(); return x.extension && x.language && !x.support ? x.extension : x; };

// Colours are classes, their values are in text.css.
const colours = HighlightStyle.define([
  { tag: [t.propertyName, t.definition(t.propertyName), t.attributeName], class: "c-key" },
  { tag: [t.string, t.special(t.string), t.attributeValue, t.regexp, t.inserted], class: "c-text" },
  { tag: [t.number, t.unit, t.color], class: "c-number" },
  { tag: [t.bool, t.null, t.atom, t.self, t.constant(t.name)], class: "c-atom" },
  { tag: [t.keyword, t.modifier, t.operatorKeyword, t.controlKeyword, t.moduleKeyword, t.definitionKeyword], class: "c-word" },
  { tag: [t.function(t.variableName), t.function(t.propertyName), t.function(t.definition(t.variableName)), t.labelName, t.macroName], class: "c-call" },
  { tag: [t.typeName, t.className, t.tagName, t.namespace], class: "c-type" },
  { tag: t.comment, class: "c-note" }, { tag: [t.meta, t.documentMeta, t.processingInstruction, t.contentSeparator], class: "c-sign" },
  { tag: [t.punctuation, t.bracket, t.separator, t.operator], class: "c-sign" },
  { tag: [t.heading, t.heading1, t.heading2, t.heading3, t.heading4], class: "c-head" },
  { tag: t.strong, class: "c-strong" }, { tag: t.emphasis, class: "c-slant" }, { tag: t.strikethrough, class: "c-gone" }, { tag: [t.link, t.url], class: "c-link" }, { tag: t.monospace, class: "c-code" }, { tag: t.quote, class: "c-note" },
  { tag: [t.invalid, t.deleted], class: "c-bad" },
]);

// Where a text is wrong

const setWrong = StateEffect.define();
const wrongField = StateField.define({
  create: () => Decoration.none,
  update(d, tr) {
    d = d.map(tr.changes);
    for (const e of tr.effects) if (e.is(setWrong)) d = e.value;
    return d;
  },
  provide: f => EditorView.decorations.from(f),
});
/** Lines of a log that report a fault have a tint. */
const loud = ViewPlugin.fromClass(class {
  constructor(v) { this.decorations = this.make(v); }
  update(u) { if (u.docChanged || u.viewportChanged) this.decorations = this.make(u.view); }
  make(v) {
    const b = new RangeSetBuilder();
    for (const { from, to } of v.visibleRanges) for (let at = from; at <= to;) {
      const l = v.state.doc.lineAt(at), m = /\b(ERROR|FATAL|CRITICAL|PANIC|WARN(?:ING)?)\b/.exec(l.text.slice(0, 200));
      if (m) b.add(l.from, l.from, Decoration.line({ class: m[1].startsWith("WARN") ? "line-warn" : "line-bad" }));
      at = l.to + 1;
    }
    return b.finish();
  }
}, { decorations: p => p.decorations });

/** Code inside Markdown has letters of one width. */
const fenced = ViewPlugin.fromClass(class {
  constructor(v) { this.decorations = this.make(v); }
  update(u) { if (u.docChanged || u.viewportChanged || syntaxTree(u.state) !== syntaxTree(u.startState)) this.decorations = this.make(u.view); }
  make(v) {
    const b = new RangeSetBuilder(), doc = v.state.doc;
    let last = -1;
    for (const { from, to } of v.visibleRanges) syntaxTree(v.state).iterate({ from, to, enter(n) {
      if (!["FencedCode", "CodeBlock", "Table"].includes(n.name)) return;
      for (let l = doc.lineAt(Math.max(n.from, from)); ; l = doc.line(l.number + 1)) { if (l.from > last) { b.add(l.from, l.from, Decoration.line({ class: "code-line" })); last = l.from; } if (l.to >= Math.min(n.to, to) || l.number === doc.lines) break; }
      return false;
    } });
    return b.finish();
  }
}, { decorations: p => p.decorations });

/** The smallest change that makes `now` out of `doc`, so that the cursor and the place on the page stay. */
function difference(doc, now) {
  const was = doc.toString();
  let a = 0, end = Math.min(was.length, now.length);
  while (a < end && was.charCodeAt(a) === now.charCodeAt(a)) a++;
  let b = 0;
  while (b < end - a && was.charCodeAt(was.length - 1 - b) === now.charCodeAt(now.length - 1 - b)) b++;
  return a === was.length && a === now.length ? null : { from: a, to: was.length - b, insert: now.slice(a, now.length - b) };
}

/** `o.tr` gives our words, `o.icon` an icon, `o.changed`, `o.moved` hear of changes. */
function make(parent, o) {
  const lang = new Compartment(), wrap = new Compartment(), look = new Compartment(), fixed = new Compartment(), unit = new Compartment();
  const el = (n, p = {}, ...k) => { const e = document.createElement(n); for (const [a, v] of Object.entries(p)) a.startsWith("on") ? e.addEventListener(a.slice(2), v) : v != null && v !== false && e.setAttribute(a, v === true ? "" : v); if (n === "button") e.type = "button"; e.append(...k.filter(Boolean)); return e; };

  function panel(view) {
    const q = getSearchQuery(view.state);
    const find = el("input", { "main-field": "true", placeholder: o.tr("find"), "aria-label": o.tr("find"), spellcheck: "false" }), by = el("input", { placeholder: o.tr("replaceBy"), "aria-label": o.tr("replaceBy"), spellcheck: "false" });
    find.value = q.search; by.value = q.replace;
    const on = { caseSensitive: q.caseSensitive, wholeWord: q.wholeWord, regexp: q.regexp }, count = el("small", { role: "status" });
    const commit = () => { const n = new SearchQuery({ search: find.value, replace: by.value, ...on, literal: !on.regexp }); if (!n.eq(getSearchQuery(view.state))) view.dispatch({ effects: setSearchQuery.of(n) }); find.toggleAttribute("data-bad", !!find.value && !n.valid); tell(); };
    let wait;
    /** Which one of how many, at most of the first thousand. */
    function tell() {
      clearTimeout(wait);
      wait = setTimeout(() => {
        const s = getSearchQuery(view.state);
        if (!s.search || !s.valid) { count.textContent = ""; return; }
        let n = 0, at = 0; const sel = view.state.selection.main;
        for (const c = s.getCursor(view.state); n < 1000;) { const r = c.next(); if (r.done) break; n++; if (r.value.from === sel.from && r.value.to === sel.to) at = n; }
        count.textContent = !n ? o.tr("noneFound") : n >= 1000 ? "1000+" : at ? `${at} / ${n}` : String(n);
      }, 90);
    }
    const flag = (k, text, name) => { const b = el("button", { class: "flag", title: o.tr(name), "aria-label": o.tr(name), "aria-pressed": String(on[k]), onclick: () => { on[k] = !on[k]; b.setAttribute("aria-pressed", String(on[k])); commit(); } }, text); return b; };
    const act = (f, i, name) => el("button", { class: "round", title: o.tr(name), "aria-label": o.tr(name), onclick: () => { commit(); f(view); tell(); } }, o.icon(i));
    const word = (f, name) => el("button", { class: "gbtn", onclick: () => { commit(); f(view); tell(); } }, o.tr(name));
    const field = (i, ...k) => el("label", { class: "seek" }, ...k.slice(0, 1), i, ...k.slice(1));
    const dom = el("div", { class: "finder", onkeydown: e => {
      if (e.key === "Enter") { e.preventDefault(); commit(); if (e.target === by) replaceNext(view); else (e.shiftKey ? findPrevious : findNext)(view); tell(); }
      else if (e.key === "F3") { e.preventDefault(); (e.shiftKey ? findPrevious : findNext)(view); tell(); }
      else if (e.key === "Escape") { e.preventDefault(); closeSearchPanel(view); view.focus(); }
    } },
      el("div", {}, field(find, o.icon("search"), count), flag("caseSensitive", "Aa", "case"), flag("wholeWord", "ab", "wholeWord"), flag("regexp", ".*", "regexp"), act(findPrevious, "up", "findBefore"), act(findNext, "down", "findNext"), act(v => { closeSearchPanel(v); v.focus(); }, "cross", "close")),
      view.state.readOnly ? null : el("div", {}, field(by, o.icon("rename")), word(replaceNext, "replace"), word(replaceAll, "replaceAll"), word(selectMatches, "selectAll")));
    for (const i of [find, by]) i.addEventListener("input", commit);
    return { dom, top: true, mount() { find.select(); tell(); }, update(u) { if (u.docChanged || u.selectionSet) tell(); for (const tr of u.transactions) for (const e of tr.effects) if (e.is(setSearchQuery) && e.value.search !== find.value && document.activeElement !== find) { find.value = e.value.search; tell(); } } };
  }

  /** What differs between a text to read and code. */
  const dress = x => x.prose ? [EditorView.contentAttributes.of({ class: "prose", spellcheck: "true" })] : [lineNumbers(), foldGutter({ markerDOM: open => { const s = o.icon("down"); s.classList.toggle("shut", !open); return s; } }), highlightActiveLineGutter(), bracketMatching(), closeBrackets(), indentOnInput()];
  const speak = x => [language(x.lang), x.lang === "log" ? loud : x.lang === "markdown" ? fenced : []];
  const parts = x => [
    wrongField, highlightSpecialChars(), history(), codeFolding({ placeholderText: "…" }), drawSelection(), dropCursor(), EditorState.allowMultipleSelections.of(true), rectangularSelection(), crosshairCursor(), highlightActiveLine(), highlightSelectionMatches({ minSelectionLength: 2 }),
    syntaxHighlighting(colours), search({ top: true, createPanel: panel }),
    look.of(dress(x)), lang.of(speak(x)), wrap.of(x.wrap ? EditorView.lineWrapping : []), fixed.of(EditorState.readOnly.of(!!x.fixed)), unit.of(indentUnit.of(x.step || "  ")),
    EditorState.phrases.of(o.phrases), placeholder(o.tr("write")),
    keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, indentWithTab]),
    EditorView.updateListener.of(u => { if (u.docChanged) o.changed(u.transactions.some(tr => tr.annotation(Transaction.userEvent))); if (u.docChanged || u.selectionSet) o.moved(); }),
  ];
  const view = new EditorView({ parent, state: EditorState.create({ doc: "" }) });
  const change = x => view.dispatch(x);
  return {
    view,
    /** A text of its own, with its own way back. */
    state: (text, x) => { const doc = Text.of(text.split("\n")); return EditorState.create({ doc, extensions: parts(x), selection: { anchor: Math.min(x.at || 0, doc.length) } }); },
    show(state, place) { view.setState(state); if (place) change({ effects: place }); else requestAnimationFrame(() => view.dispatch({ effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: "center" }) })); },
    place: () => view.scrollSnapshot(),
    dress(x) { change({ effects: [look.reconfigure(dress(x)), lang.reconfigure(speak(x)), wrap.reconfigure(x.wrap ? EditorView.lineWrapping : []), fixed.reconfigure(EditorState.readOnly.of(!!x.fixed))] }); },
    text: s => (s ?? view.state).doc.toString(),
    /** Whether two texts are the same, without writing them out. */
    same: (a, b) => a === b || a.length === b.length && a.eq(b),
    replace(text) { const d = difference(view.state.doc, text); if (d) change({ changes: d, userEvent: "input.format", scrollIntoView: false }); return !!d; },
    /** From the disk: not an act of the user, so it is no step back. */
    renew(text) { const d = difference(view.state.doc, text); if (d) change({ changes: d, annotations: Transaction.addToHistory.of(false) }); },
    append(text) {
      const s = view.scrollDOM, low = s.scrollHeight - s.scrollTop - s.clientHeight < 40;
      change({ changes: { from: view.state.doc.length, insert: text }, annotations: Transaction.addToHistory.of(false), effects: low ? EditorView.scrollIntoView(view.state.doc.length + text.length, { y: "end" }) : [] });
    },
    toEnd() { change({ selection: { anchor: view.state.doc.length }, effects: EditorView.scrollIntoView(view.state.doc.length, { y: "end" }) }); },
    /** To a place counted from 1. */
    go(line, col = 1) { const l = view.state.doc.line(Math.max(1, Math.min(line, view.state.doc.lines))); change({ selection: { anchor: Math.min(l.to, l.from + col - 1) }, effects: EditorView.scrollIntoView(l.from, { y: "center" }) }); view.focus(); },
    wrong(w) {
      let d = Decoration.none;
      if (w) {
        const l = view.state.doc.line(Math.max(1, Math.min(w.line, view.state.doc.lines))), from = Math.min(l.to, l.from + w.col - 1), to = Math.min(l.to, from + (/^[\p{L}\d_]+/u.exec(l.text.slice(from - l.from))?.[0].length || 1));
        d = Decoration.set([Decoration.line({ class: "line-bad" }).range(l.from), ...(to > from ? [Decoration.mark({ class: "wrong-here" }).range(from, to)] : [])]);
      }
      change({ effects: setWrong.of(d) });
    },
    find() { openSearchPanel(view); }, isFinding: () => searchPanelOpen(view.state), endFind: () => closeSearchPanel(view),
    undo: () => undo(view), redo: () => redo(view), canUndo: () => undoDepth(view.state) > 0, canRedo: () => redoDepth(view.state) > 0,
    foldAll: () => foldAll(view), unfoldAll: () => unfoldAll(view),
    insert(text) { change(view.state.replaceSelection(text)); }, selected: () => view.state.selection.ranges.map(r => view.state.sliceDoc(r.from, r.to)).join("\n"), selectAll() { change({ selection: { anchor: 0, head: view.state.doc.length } }); view.focus(); },
    where() { const s = view.state, m = s.selection.main, l = s.doc.lineAt(m.head); return { line: l.number, col: m.head - l.from + 1, lines: s.doc.lines, length: s.doc.length, chosen: s.selection.ranges.reduce((n, r) => n + r.to - r.from, 0), at: m.head }; },
    topLine: () => view.state.doc.lineAt(view.lineBlockAtHeight(view.scrollDOM.scrollTop).from).number,
    toTop(line) { const l = view.state.doc.line(Math.max(1, Math.min(line, view.state.doc.lines))); view.scrollDOM.scrollTop = view.lineBlockAt(l.from).top; },
    focus: () => view.focus(), measure: () => view.requestMeasure(),
  };
}
/** Colours a piece of code in Markdown, as far as its language is known. */
const ALSO = { javascript: "js", typescript: "ts", py: "python", rs: "rust", yml: "yaml", md: "markdown", bash: "shell", sh: "shell", zsh: "shell", ps1: "powershell", powershell: "powershell", c: "cpp", "c++": "cpp", cs: "csharp", "c#": "csharp", kt: "kotlin", rb: "ruby", dockerfile: "docker", golang: "go" };
function paint(e, name) {
  const l = language(ALSO[name] ?? name), parser = (l.language ?? l).parser, code = e.textContent;
  if (!parser || code.length > 2e5) return;
  const out = document.createDocumentFragment();
  highlightCode(code, parser.parse(code), colours, (text, c) => { if (!c) return out.append(text); const s = document.createElement("span"); s.className = c; s.textContent = text; out.append(s); }, () => out.append("\n"));
  e.replaceChildren(out);
}
window.Code = { make, paint, langs: Object.keys(LANGS) };
