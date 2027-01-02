"use strict";
/* The call from Discord under its switch on the page Čo island ukazuje. The island does the work and writes how it goes into
   discord.txt. Discord tells about a call only to an app that its owner made, so the user makes one here, once. */
Object.assign(TEXT, {
  call: ["Hovor z Discordu", "Discord call"],
  callNote: ["Kto je s tebou v hovore a kto práve hovorí. Raz to treba prepojiť s Discordom.", "Who is in the call with you and who is speaking. It has to be connected to Discord once."],
  dc_noapp: ["Ešte nie je prepojený", "Not connected yet"],
  dc_closed: ["Discord nie je spustený", "Discord is not running"],
  dc_ask: ["Čaká na tvoje povolenie", "Needs your permission"],
  dc_waiting: ["Potvrď to v Discorde", "Confirm it in Discord"],
  dc_ok: ["Prepojený", "Connected"],
  dc_denied: ["Povolenie bolo zamietnuté", "Declined in Discord"],
  dc_error: ["Prepojenie sa nepodarilo", "Could not connect"],
  dc_later: ["Dokončíš to po nastavení", "You finish it after the setup"],
  dc_off: ["Island je vypnutý", "The island is off"],
  dc_wait: ["Zisťujem stav", "Checking"],
  dc_link: ["Prepojiť", "Connect"],
  dc_unlink: ["Odpojiť", "Disconnect"],
  dc_setup: ["Nastaviť", "Set up"],
  dc_why: ["Discord ukáže hovor len appke, ktorú si vytvoríš. Je to zadarmo a stačí to raz.", "Discord shows a call only to an app you make yourself. It is free and you do it once."],
  dc_1: ["Otvor stránku Discordu, klikni na New Application a zvoľ ľubovoľný názov.", "Open Discord's page, click New Application and choose any name."],
  dc_2: ["V časti OAuth2 zapni Public Client.", "Under OAuth2 turn on Public Client."],
  dc_3: ["Tam pri Redirects pridaj túto adresu a všetko ulož:", "There, under Redirects, add this address and save:"],
  dc_4: ["V časti General Information skopíruj Application ID a vlož ho sem:", "Under General Information copy the Application ID and paste it here:"],
  dc_site: ["Otvoriť stránku Discordu", "Open Discord's page"],
  dc_number: ["Application ID", "Application ID"],
  dc_bad: ["Application ID má 17 až 20 číslic.", "An Application ID has 17 to 20 digits."],
});
{
  const SITE = "https://discord.com/developers/applications", REDIRECT = "http://127.0.0.1/callback";
  /** What the island says; null until the program has answered, empty while the island says nothing. */
  let at = null, steps = false;
  // The first setup has a step for it, the settings a page.
  const here = () => typeof STEPS === "undefined" ? page === "island_shows" : step().id === "discord";
  const shownNow = () => here() && val("call") === "1";
  async function ask() {
    const now = await backend.call("discord_state").catch(() => "");
    if (now === at) return;
    at = now;
    if (shownNow()) render();
  }
  setInterval(() => document.visibilityState === "visible" && state && shownNow() && ask(), 1000);

  async function link(on) {
    await change("discord_link", { on });
    setTimeout(ask, 300);
  }
  async function number(e) {
    const field = e.currentTarget, n = field.value.replace(/\s/g, "");
    if (n && !/^\d{17,20}$/.test(n)) return toast(tr("dc_bad"));
    field.value = n;
    if (n === val("discord_app")) return;
    at = null;
    if (n) steps = false;
    await set("discord_app", n);
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(REDIRECT);
      toast(tr("copied"));
    } catch (e) {
      toast(String(e));
    }
  }

  globalThis.discordRows = () => {
    if (val("call") !== "1") return [];
    if (at === null) ask();
    const known = ["closed", "ask", "waiting", "ok", "denied", "error"];
    const now = !val("discord_app") ? "noapp" : state.setup ? "later" : !state.running ? "off" : known.includes(at) ? at : "wait";
    const button = (text, f, ...more) => el("button", { class: "btn", "data-id": "dc-" + text, onclick: f, ...more[0] }, tr(text));
    const rows = [el("div", { class: "row sub", "data-id": "discord" }, el("div", { class: "l", role: "status" }, tr("dc_" + now)),
      ["ask", "denied", "error"].includes(now) ? button("dc_link", () => link(true)) : now === "ok" ? button("dc_unlink", () => link(false)) : null,
      button(steps ? "hide" : "dc_setup", () => { steps = !steps; render(); }, { "aria-expanded": String(steps) }))];
    if (steps) rows.push(el("div", { class: "row report steps leaf", "data-id": "discord_steps" }, el("p", {}, tr("dc_why")), el("ol", {},
      el("li", {}, tr("dc_1"), button("dc_site", () => change("system_open", { link: SITE }))),
      el("li", {}, tr("dc_2")),
      el("li", {}, tr("dc_3"), el("span", {}, el("code", {}, REDIRECT), button("copy", copy))),
      el("li", {}, tr("dc_4"), el("input", { type: "text", inputmode: "numeric", maxlength: 24, spellcheck: "false", value: val("discord_app"), "aria-label": tr("dc_number"), onchange: number })))));
    return rows;
  };
}
