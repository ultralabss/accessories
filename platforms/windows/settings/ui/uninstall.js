"use strict";
// Leaving, at the end of the page About. Loaded after update.js. What it does is in src/uninstall.rs.
let askUninstall;
{
  Object.assign(TEXT, {
    unName: ["Odinštalovať Ultra Accessories", "Uninstall Ultra Accessories"],
    unDo: ["Odinštalovať", "Uninstall"],
    unCancel: ["Zrušiť", "Cancel"],
    unNote: ["Všetko sa zavrie a Windows bude vyzerať a fungovať ako pred nami. Zmizne aj tento program.", "Everything closes and Windows looks and works as it did before us. This program goes too."],
    unUndo: ["Vrátiť aj zmeny z optimalizácie", "Also undo the optimization"],
    unUndoNote: ["Windows si na to môže vypýtať povolenie správcu. Appky, ktoré si odstránil, sa samy nevrátia.", "Windows may ask for administrator rights. Apps that were removed do not come back by themselves."],
    unAll: ["Vymazať aj moje nastavenia a dáta", "Also delete my settings and data"],
    unAllNote: ["Nastavenia, história schránky, textové skratky, pripomienky aj neuložené texty. Nedá sa to vrátiť. Bez toho tu ostanú pre prípad, že sa vrátiš.", "Settings, clipboard history, text shortcuts, reminders and unsaved texts. This cannot be undone. Otherwise they stay here in case you come back."],
    unWorking: ["Odinštalováva sa", "Uninstalling"],
  });

  let open = false, going = 0, changed = 0, undo = true, all = false;

  askUninstall = () => {
    open = true;
    if (page !== "about") go("about"); else render();
    setTimeout(() => document.querySelector('[data-id="unDo"]')?.scrollIntoView({ block: "end", behavior: "smooth" }), 350);
    backend.call("uninstall_changed").then(n => { changed = n; if (open && page === "about") render(); }, () => {});
  };
  async function leave() {
    going = Date.now();
    render();
    await change("uninstall", { undo: undo && changed > 0, all });
    // This window is closed by it. Where it was stopped, it says why and the button comes back.
    setTimeout(() => { going = 0; if (page === "about") render(); }, 30000);
  }

  const before = PAGES.about.body;
  PAGES.about.finds = [...PAGES.about.finds, "unName"];
  PAGES.about.body = () => {
    const rest = before(), nova = rest.pop();
    const b = (id, text, f, cls = "btn") => el("button", { class: cls, "data-id": id, onclick: f }, tr(text));
    return [...rest,
      card(row("unName", tr("unName"), tr("unNote"), going ? gem() : open ? null : b("unOpen", "unDo", askUninstall)),
        ...(open && !going ? under(
          changed ? row("unUndo", tr("unUndo"), tr("unUndoNote"), toggle(tr("unUndo"), undo, on => { undo = on; render(); })) : null,
          row("unAll", tr("unAll"), tr("unAllNote"), toggle(tr("unAll"), all, on => { all = on; render(); }))) : []),
        open && !going ? el("div", { class: "row", "data-id": "unEnd" }, el("span", { class: "l" }), b("unCancel", "unCancel", () => { open = all = false; render(); }), b("unDo", "unDo", leave, "btn warn")) : null),
      nova];
  };
}
