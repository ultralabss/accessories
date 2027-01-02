// The light half of the page and the common words, [English, Slovak].
export const t = {
  title: ["Ultra Accessories: a new desktop for Windows", "Ultra Accessories: nová plocha pre Windows"],
  desc: ["An island, a glass dock, search, files and widgets for Windows in one small program. Free and open source, by Ultra Labs.", "Island, sklenený dock, hľadanie, súbory a widgety pre Windows v jednom malom programe. Zadarmo a s otvoreným kódom, od Ultra Labs."],
  skip: ["Skip to all features", "Prejsť na všetky funkcie"], menu: ["Sections", "Sekcie"], close: ["Close", "Zavrieť"], other: ["Slovensky", "English"],
  code: ["See the code", "Pozri kód"], all: ["All features", "Všetky funkcie"], scroll: ["Scroll", "Posuň"], next: ["Coming next", "Príde ako ďalšie"],
  honest: ["A prototype. No public download yet.", "Prototyp. Verejné stiahnutie ešte nie je."],
  contact: ["Contact", "Kontakt"], idea: ["Submit your idea", "Pošli nám nápad"], mail: ["Write to us", "Napíš nám"], platform: ["Platform", "Systém"],
  dl: ["Download App", "Stiahnuť appku"],
  pause: ["Pause the movement", "Zastaviť pohyb"], play: ["Play the movement", "Spustiť pohyb"],

  listTitle: ["Everything, honestly labelled.", "Všetko, s poctivým označením."],
  listText: ["Most of this was built within one week and is still being tried on real PCs. So each line says how far it is.", "Väčšina z toho vznikla za týždeň a na skutočných počítačoch sa ešte skúša. Pri každom riadku preto vidíš, ako je ďaleko."],
  find: ["Find a feature", "Nájdi funkciu"], every: ["All", "Všetko"], none: ["Nothing like that yet. Maybe it is an idea for us?", "Také tu ešte nie je. Možno je to nápad pre nás?"], suggest: ["Suggest it on GitHub", "Navrhni to na GitHube"],

  ideasTitle: ["Little ideas we could not leave out.", "Malé nápady, ktoré sme nevedeli vynechať."],
  ideasText: ["Nobody asks for these in a shop. You notice them on the third day.", "V obchode sa na ne nikto nepýta. Všimneš si ich na tretí deň."],
  planTitle: ["What comes after this.", "Čo bude potom."],
  planText: ["No dates, because we would only be guessing.", "Bez dátumov, lebo by sme len hádali."],
  madeTitle: ["One file. No ads. Open code.", "Jeden súbor. Bez reklám. Otvorený kód."],
  made: [
    [["Written in Rust", "Napísané v Ruste"], ["The island, the dock and the search draw themselves on the graphics card, without a browser inside.", "Island, dock a hľadanie sa kreslia samé na grafickej karte, bez prehliadača vnútri."]],
    [["Free, and it stays so", "Zadarmo a tak to ostane"], ["No price, no ads, no account needed. The code is under GPL-3.0, so you can read it, change it and share it.", "Bez ceny, bez reklám, bez nutného účtu. Kód je pod GPL-3.0, takže ho môžeš čítať, meniť aj šíriť."]],
    [["Still a prototype", "Stále prototyp"], ["For Windows 11 and Windows 10 from build 19041. It is not signed yet, and there is no public installer.", "Pre Windows 11 a Windows 10 od zostavy 19041. Ešte nie je podpísaný a verejný inštalátor zatiaľ nie je."]],
  ],
  nova: ["This is Nova. She peeks in from the edge of the settings now and then.", "Toto je Nova. Občas nakukne spoza okraja nastavení."],
  by: ["Made by Ultra Labs", "Vyrobili Ultra Labs"], privacy: ["Privacy", "Súkromie"], terms: ["Terms", "Podmienky"], report: ["Report a problem", "Nahlásiť problém"],
  marks: ["Windows, Discord, WireGuard, Steam, Valorant and other names belong to their owners. Ultra Accessories is not made or endorsed by them. Songs, people and files in the pictures are made up.", "Windows, Discord, WireGuard, Steam, Valorant a ďalšie názvy patria svojim vlastníkom. Ultra Accessories nevyrobili ani neschválili oni. Piesne, ľudia a súbory na obrázkoch sú vymyslené."],
  lost: ["This page flew aside.", "Táto stránka odletela do strany."], home: ["Back to the desk", "Späť k stolu"],
};
export const ideas = [
  ["alt", ["Hold Alt", "Podrž Alt"], ["The island splits into zones. You do not aim, you only move.", "Island sa rozdelí na zóny. Nemieriš, len pohneš myšou."]],
  ["later", ["Restart, but later", "Reštart, ale neskôr"], ["A countdown in the island, and five more minutes with one click.", "Odpočet v islande a ďalších päť minút jedným klikom."]],
  ["corner", ["Hot corners", "Rohy obrazovky"], ["Throw the mouse into a corner and the windows fly aside.", "Hodíš myš do rohu a okná odletia do strán."]],
  ["iban", ["Say it short", "Povedz to krátko"], ["Type four letters, get the whole text.", "Napíšeš štyri písmená a máš celý text."]],
  ["hold", ["Who is holding it?", "Kto to drží?"], ["Instead of an error you get a name, and a button.", "Namiesto chyby dostaneš meno a tlačidlo."]],
  ["map", ["The disk as a map", "Disk ako mapa"], ["The biggest tile is where your space went.", "Najväčšia dlaždica je tam, kde zmizlo miesto."]],
  ["type", ["Nobody interrupts you", "Nikto ti neskočí do reči"], ["A window pops up, and your sentence still goes on.", "Vyskočí okno a tvoja veta ide ďalej."]],
  ["back", ["Everything in its place", "Všetko na svojom mieste"], ["The monitor slept. The windows remember where they stood.", "Monitor spal. Okná si pamätajú, kde stáli."]],
];

// The download page. Windows is the only system there is; Mac and Linux are only planned, and the words say so.
export const get = {
  title: ["Download Ultra Accessories", "Stiahnuť Ultra Accessories"],
  desc: ["Ultra Accessories is a prototype for Windows. There is no public installer yet. Mac and Linux are planned.", "Ultra Accessories je prototyp pre Windows. Verejný inštalátor zatiaľ nie je. Mac a Linux sú v pláne."],
  lead: ["Pick your system. We say plainly how far each one is.", "Vyber si systém. Pri každom povieme na rovinu, ako je ďaleko."],
  os: {
    win: { name: ["Windows", "Windows"], state: "test", status: ["Prototype", "Prototyp"],
      h: ["Ultra Accessories for Windows", "Ultra Accessories pre Windows"],
      p: ["For Windows 11 and Windows 10 from build 19041. It is being tried on real PCs, it is not signed yet and there is no public installer. So there is nothing to download today.", "Pre Windows 11 a Windows 10 od zostavy 19041. Skúša sa na skutočných počítačoch, ešte nie je podpísaný a verejný inštalátor zatiaľ nie je. Dnes sa preto ešte nedá nič stiahnuť."],
      off: ["Download for Windows: not yet", "Stiahnuť pre Windows: zatiaľ nie"],
      cta: ["Read the code on GitHub", "Pozri si kód na GitHube"] },
    mac: { name: ["Mac", "Mac"], state: "plan", status: ["Planned", "V pláne"],
      h: ["Ultra Accessories for Mac", "Ultra Accessories pre Mac"],
      p: ["The same ideas on a Mac are on our list, but we have not started. Tell us what you would want first.", "Tie isté nápady na Macu máme v pláne, ale ešte sme nezačali. Napíš nám, čo by si chcel ako prvé."],
      cta: ["Submit your idea", "Pošli nám nápad"] },
    linux: { name: ["Linux", "Linux"], state: "plan", status: ["Planned", "V pláne"],
      h: ["Ultra Accessories for Linux", "Ultra Accessories pre Linux"],
      p: ["Linux is on our list too, and we have not started either. Tell us which desktop you use.", "Linux máme v pláne tiež a ani ten sme nezačali. Napíš nám, ktoré prostredie používaš."],
      cta: ["Submit your idea", "Pošli nám nápad"] },
  },
  facts: [
    [["Free", "Zadarmo"], ["No price, no ads, no account needed.", "Bez ceny, bez reklám, bez nutného účtu."]],
    [["Open code", "Otvorený kód"], ["GPL-3.0, so you can read it, change it and share it.", "GPL-3.0, takže ho môžeš čítať, meniť aj šíriť."]],
    [["Not signed yet", "Zatiaľ nepodpísaný"], ["It is a prototype, and we will say here when that changes.", "Je to prototyp a tu napíšeme, keď sa to zmení."]],
  ],
};
