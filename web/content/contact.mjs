// The contact page, [English, Slovak]. The keys are those of ../contact/choices.mjs, which decides what the service accepts.
export const c = {
  title: ["Contact", "Kontakt"], desc: ["Tell Ultra Labs about a bug, an idea or anything else in Ultra Accessories.", "Povedz Ultra Labs o chybe, nápade alebo o čomkoľvek inom v Ultra Accessories."],
  nojs: ["This form needs JavaScript. You can also write to", "Tento formulár potrebuje JavaScript. Môžeš napísať aj na"],
  back: ["Back", "Späť"], next: ["Continue", "Pokračovať"], skip: ["Skip", "Preskočiť"], send: ["Send", "Odoslať"], sending: ["Sending", "Posielam"], change: ["Change", "Zmeniť"],
  kind: { ask: ["How can we help?", "S čím ti pomôžeme?"], list: {
    bug: [["Something is broken", "Niečo nefunguje"], ["A bug, a crash, a freeze", "Chyba, pád, zamrznutie"]],
    look: [["It looks wrong", "Vyzerá to zle"], ["Colours, sizes, movement", "Farby, veľkosti, pohyb"]],
    idea: [["I have an idea", "Mám nápad"], ["A new feature or a better one", "Nová funkcia alebo lepšia"]],
    question: [["I have a question", "Mám otázku"], ["How something works", "Ako niečo funguje"]],
    privacy: [["My data", "Moje údaje"], ["Privacy, deleting, access", "Súkromie, zmazanie, prístup"]],
    other: [["Something else", "Niečo iné"], ["Anything you want to say", "Čokoľvek, čo chceš povedať"]],
  } },
  place: { ask: ["Where is it?", "Kde to je?"], list: {
    island: ["Island", "Island"], dock: ["Dock", "Dock"], bar: ["Top bar", "Horná lišta"], center: ["Control center", "Ovládacie centrum"], search: ["Search", "Hľadanie"], switcher: ["Alt + Tab", "Alt + Tab"],
    files: ["Files", "Súbory"], desktop: ["Windows, desktop", "Okná a plocha"], widgets: ["Widgets", "Widgety"], shots: ["Screenshots", "Snímky"], drop: ["uDrop", "uDrop"], viewer: ["Pictures, texts", "Obrázky a texty"],
    tidy: ["Optimization", "Optimalizácia"], modes: ["Modes", "Režimy"], vpn: ["VPN", "VPN"], discord: ["Discord", "Discord"], settings: ["Settings, setup", "Nastavenia"], site: ["This website", "Táto stránka"], other: ["Somewhere else", "Niekde inde"],
  } },
  more: { ask: ["A little more about it.", "Ešte niečo o tom."], often: ["How often does it happen?", "Ako často sa to stáva?"], oftens: { always: ["Every time", "Zakaždým"], sometimes: ["Sometimes", "Niekedy"], once: ["Just once", "Len raz"] },
    system: ["Which Windows do you have?", "Aký máš Windows?"], systems: { w11: ["Windows 11", "Windows 11"], w10: ["Windows 10", "Windows 10"], unsure: ["Not sure", "Neviem"] }, version: ["Version of the app, if you know it", "Verzia appky, ak ju vieš"], versionHint: ["Settings, About", "Nastavenia, O appke"] },
  words: { ask: ["Tell us what happened.", "Povedz nám o tom."], label: ["Your message", "Tvoja správa"], hints: {
    bug: ["What did you do, what did you expect, and what happened instead?", "Čo tomu predchádzalo, čo sa malo stať a čo sa stalo namiesto toho?"], look: ["What looks wrong, and how should it look?", "Čo vyzerá zle a ako by to malo vyzerať?"],
    idea: ["What would you like to do, and why does it bother you today?", "Čo ti dnes chýba alebo prekáža a ako by to malo fungovať?"], question: ["What would you like to know?", "Čo ťa zaujíma?"], privacy: ["What should we do with your data?", "Čo máme urobiť s tvojimi údajmi?"], other: ["Go ahead.", "Píš."] },
    few: ["Write at least a few words, please.", "Napíš, prosím, aspoň pár slov."], drop: ["Add screenshots", "Pridaj snímky"], dropHint: ["Drop them here, paste with Ctrl + V, or click. Up to 4.", "Pusti ich sem, vlož cez Ctrl + V alebo klikni. Najviac 4."], remove: ["Remove the picture", "Odobrať obrázok"],
    full: ["Four pictures are the most.", "Najviac môžu byť štyri obrázky."], bad: ["This file is not a picture we can open.", "Tento súbor nie je obrázok, ktorý vieme otvoriť."] },
  end: { ask: ["Where should we answer?", "Kam ti máme odpovedať?"], email: ["Your e-mail", "Tvoj e-mail"], hint: ["Only for an answer. You can leave it empty.", "Len na odpoveď. Môže ostať prázdny."], hintNeeded: ["We need it to answer you about your data.", "Potrebujeme ho, aby sme ti o údajoch vedeli odpovedať."], bad: ["This does not look like an e-mail address.", "Toto nevyzerá ako e-mailová adresa."],
    note: ["Your message goes to Ultra Labs by e-mail.", "Správa príde do Ultra Labs e-mailom."], privacy: ["What happens with it", "Čo sa s ňou stane"] },
  done: { ask: ["Thank you. We have it.", "Ďakujeme, máme to."], text: ["Your number is", "Tvoje číslo je"], answer: ["If we need to know more, we will write to you.", "Ak budeme potrebovať vedieť viac, napíšeme ti."], silent: ["You left no address, so we cannot answer, but we read everything.", "Bez adresy ti odpovedať nevieme, ale čítame všetko."], again: ["Send another", "Poslať ďalšiu"], home: ["Back to the desk", "Späť k stolu"], preview: ["This is a preview, nothing was sent.", "Toto je náhľad, nič sa neposlalo."] },
  errors: { too_many: ["That is a lot of messages at once. Try again in an hour.", "To je veľa správ naraz. Skús to znova o hodinu."], too_large: ["The pictures are too big together. Remove one and try again.", "Obrázky sú spolu príliš veľké. Jeden odober a skús to znova."],
    any: ["It could not be sent. Your text is still here, try again in a while, or write to", "Nepodarilo sa to odoslať. Text tu ostal, skús to o chvíľu alebo napíš na"] },
};
