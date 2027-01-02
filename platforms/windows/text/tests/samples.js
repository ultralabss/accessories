// Sample files for tests/page.js and tests/shots.js
exports.files = {
  "nastavenia.json": '{\n  "názov": "Ultra Accessories",\n  "verzia": 53,\n  "zapnuté": true,\n  "farba": null,\n  "nástroje": ["island", "dock", "hľadanie"],\n  "okno": {\n    "šírka": 1080,\n    "výška": 720,\n    "priehľadnosť": 0.62\n  },\n  "skratky": [\n    { "kláves": "Win", "robí": "hľadanie" },\n    { "kláves": "Ctrl+S", "robí": "uložiť" }\n  ]\n}\n',
  "data.min.json": JSON.stringify({ items: Array.from({ length: 40 }, (_, i) => ({ id: i, name: "Položka " + i, ok: i % 2 === 0 })) }),
  "zle.json": '{\n  "a": 1\n  "b": 2\n}\n',
  "server.yaml": "# Domáci server\nservices:\n    web:\n        image: nginx\n        ports:\n        -   80\n        -   443\n    db:\n        image: postgres\n        env:\n            USER: ultra\n",
  "poznámky.txt": "Zoznam na víkend\n\nNakúpiť chlieb, mlieko a kávu. Potom zavolať mame a dohodnúť sa na obede, ideálne niekde vonku, ak bude pekne.\n\nOpraviť poličku v chodbe.\n",
  "README.md": "# Ultra Text\n\nMalý editor, ktorý ukáže každý text tak, ako má vyzerať. Viac na [webe](https://ultralabs.example) alebo v [poznámkach](poznámky.txt).\n\n## Čo vie\n\n- [x] otvoriť viac súborov v **kartách**\n- [x] naformátovať `JSON` aj `YAML`\n- [ ] uvariť kávu\n\n> Neuložený text sa nestratí ani po reštarte.\n\n## Ukážka\n\n```rust\nfn main() {\n    let n = 42; // odpoveď\n    println!(\"Ahoj {n}\");\n}\n```\n\n| Typ | Zobrazenie |\n|---|---|\n| JSON | štruktúra |\n| CSV | tabuľka |\n\n### Detaily\n\n" + "Text odseku, ktorý je dosť dlhý na to, aby sa stránka dala posúvať.\n\n".repeat(20) + "<script>window.BAD = 1</script>\n",
  "ľudia.csv": "Meno;Mesto;Suma\nJana;Košice;120,50\nPeter;Žilina;80\nAnna;Bratislava;1 300\n" + Array.from({ length: 5000 }, (_, i) => `Človek ${i};Nitra;${(i * 37) % 1000}`).join("\n") + "\n",
  "server.log": "2026-12-31 02:10:04.120 INFO  Server počúva na porte 8080\n2026-12-31 02:10:09.482 DEBUG user=42 path=\"/api/items\" 200 12ms\n2026-12-31 02:11:30.005 WARN  Pomalá odpoveď z https://api.example.com 1840ms\n2026-12-31 02:11:31.771 ERROR Spojenie zlyhalo: timeout after 5000ms\n2026-12-31 02:11:36.002 INFO  Nový pokus 1/3\n",
  "obrázok.bin": { text: "", no: "binary" },
  "starý.txt": { text: "Žltý kôň", enc: "windows-1250" },
  "main.rs": "use std::fs;\n\n/// Prečíta súbor.\nfn read(path: &str) -> Option<String> {\n    fs::read_to_string(path).ok()\n}\n",
};
