//! Pages of Windows settings, found by their Slovak and English name and by what people call them.
// Named one by one, so that new icons of the bar cannot clash.
use crate::{icons::*, lucide::{BLUETOOTH, ETHERNET_PORT, LAYOUT_GRID, MAP_PIN, MIC, MOON, SUN, VOLUME_2, WIFI, WIFI_OFF}};

pub struct Page {
    pub open: &'static str,
    pub icon: &'static str,
    pub sk: &'static str,
    pub en: &'static str,
    /// Other words for it, already folded.
    pub also: &'static str,
}
const fn p(open: &'static str, icon: &'static str, sk: &'static str, en: &'static str, also: &'static str) -> Page {
    Page { open, icon, sk, en, also }
}

pub const PAGES: &[Page] = &[
    p("ms-settings:", SETTINGS, "Nastavenia Windowsu", "Windows Settings", "nastavenia settings"),
    p("ms-settings:display", MONITOR, "Obrazovka", "Display", "rozlisenie resolution jas brightness monitor mierka scale"),
    p("ms-settings:display-advanced", MONITOR, "Obnovovacia frekvencia", "Refresh rate", "hz hertz advanced display"),
    p("ms-settings:display-advancedgraphics", MONITOR, "Grafika pre aplikácie", "Graphics settings", "gpu hags"),
    p("ms-settings:nightlight", MOON, "Nočné osvetlenie", "Night light", "modre svetlo blue light"),
    p("ms-settings:sound", VOLUME_2, "Zvuk", "Sound", "hlasitost volume reproduktory speakers mikrofon audio"),
    p("ms-settings:apps-volume", VOLUME_2, "Hlasitosť aplikácií", "Volume mixer", "mixer zvuk"),
    p("ms-settings:notifications", BELL, "Oznámenia", "Notifications", "notifikacie upozornenia"),
    p("ms-settings:quiethours", MOON, "Nerušiť", "Do not disturb", "focus sustredenie"),
    p("ms-settings:powersleep", BATTERY, "Napájanie a spánok", "Power & sleep", "uspatie bateria battery"),
    p("ms-settings:batterysaver", BATTERY, "Batéria", "Battery", "setric saver"),
    p("ms-settings:storagesense", DRIVE, "Úložisko", "Storage", "disk miesto space"),
    p("ms-settings:disksandvolumes", DRIVE, "Disky a zväzky", "Disks & volumes", "partition oddiel"),
    p("ms-settings:multitasking", LAYOUT_GRID, "Multitasking", "Multitasking", "snap okna windows alt tab"),
    p("ms-settings:clipboard", FILE, "Schránka", "Clipboard", "kopirovat history historia"),
    p("ms-settings:remotedesktop", MONITOR, "Vzdialená plocha", "Remote Desktop", "rdp"),
    p("ms-settings:about", MONITOR, "O počítači", "About this PC", "nazov pocitaca specs parametre verzia system info"),
    p("ms-settings:bluetooth", BLUETOOTH, "Bluetooth a zariadenia", "Bluetooth & devices", "sparovat pair sluchadla headphones"),
    p("ms-settings:printers", PRINTER, "Tlačiarne a skenery", "Printers & scanners", "tlac print"),
    p("ms-settings:mousetouchpad", MOUSE, "Myš", "Mouse", "kurzor pointer citlivost"),
    p("ms-settings:devices-touchpad", MOUSE, "Touchpad", "Touchpad", "gesta gestures"),
    p("ms-settings:typing", KEYBOARD, "Písanie", "Typing", "klavesnica keyboard autocorrect"),
    p("ms-settings:usb", DRIVE, "USB", "USB", ""),
    p("ms-settings:autoplay", DRIVE, "Automatické prehrávanie", "AutoPlay", ""),
    p("ms-settings:camera", MONITOR, "Kamery", "Cameras", "webkamera webcam"),
    p("ms-settings:network-status", WIFI, "Sieť a internet", "Network & internet", "pripojenie ip adresa"),
    p("ms-settings:network-wifi", WIFI, "Wi-Fi", "Wi-Fi", "wifi heslo password"),
    p("ms-settings:network-ethernet", ETHERNET_PORT, "Ethernet", "Ethernet", "kabel cable lan ip dns"),
    p("ms-settings:network-vpn", SHIELD, "VPN", "VPN", ""),
    p("ms-settings:network-mobilehotspot", WIFI, "Mobilný hotspot", "Mobile hotspot", "zdielat internet"),
    p("ms-settings:network-airplanemode", WIFI_OFF, "Režim v lietadle", "Airplane mode", ""),
    p("ms-settings:network-proxy", GLOBE, "Proxy", "Proxy", ""),
    p("ms-settings:personalization", MONITOR, "Prispôsobenie", "Personalization", "vzhlad tema"),
    p("ms-settings:personalization-background", MONITOR, "Pozadie plochy", "Desktop background", "tapeta wallpaper"),
    p("ms-settings:colors", SUN, "Farby", "Colors", "tmavy svetly rezim dark light mode accent"),
    p("ms-settings:themes", MONITOR, "Motívy", "Themes", "temy ikony na ploche desktop icons"),
    p("ms-settings:lockscreen", LOCK, "Zamknutá obrazovka", "Lock screen", ""),
    p("ms-settings:taskbar", LAYOUT_GRID, "Panel úloh", "Taskbar", "lista"),
    p("ms-settings:fonts", LANGUAGES, "Písma", "Fonts", "fonty"),
    p("ms-settings:appsfeatures", LAYOUT_GRID, "Nainštalované aplikácie", "Installed apps", "odinstalovat uninstall programy add remove programs"),
    p("ms-settings:defaultapps", LAYOUT_GRID, "Predvolené aplikácie", "Default apps", "prehliadac browser otvarat v"),
    p("ms-settings:startupapps", LAYOUT_GRID, "Aplikácie po spustení", "Startup apps", "autostart spustat pri starte"),
    p("ms-settings:optionalfeatures", LAYOUT_GRID, "Voliteľné súčasti", "Optional features", "windows features"),
    p("ms-settings:yourinfo", USER, "Môj účet", "Your info", "konto account profil"),
    p("ms-settings:signinoptions", LOCK, "Možnosti prihlásenia", "Sign-in options", "heslo password pin hello odtlacok fingerprint"),
    p("ms-settings:emailandaccounts", USER, "E-mail a kontá", "Email & accounts", ""),
    p("ms-settings:otherusers", USER, "Iní používatelia", "Other users", "rodina family"),
    p("ms-settings:dateandtime", CLOCK, "Dátum a čas", "Date & time", "hodiny casove pasmo timezone clock"),
    p("ms-settings:regionlanguage", LANGUAGES, "Jazyk a oblasť", "Language & region", "slovencina klavesnica keyboard layout rozlozenie"),
    p("ms-settings:gaming-gamemode", MONITOR, "Herný režim", "Game Mode", "hry gaming"),
    p("ms-settings:gaming-gamebar", MONITOR, "Game Bar", "Game Bar", "xbox hry"),
    p("ms-settings:easeofaccess", USER, "Zjednodušenie ovládania", "Accessibility", "pristupnost"),
    p("ms-settings:easeofaccess-mousepointer", MOUSE, "Kurzor myši", "Mouse pointer", "velkost farba ukazovatel"),
    p("ms-settings:easeofaccess-visualeffects", MONITOR, "Vizuálne efekty", "Visual effects", "animacie animations priehladnost transparency"),
    p("ms-settings:easeofaccess-keyboard", KEYBOARD, "Klávesnica", "Keyboard", "sticky keys lepkave klavesy"),
    p("ms-settings:privacy", SHIELD, "Súkromie a zabezpečenie", "Privacy & security", ""),
    p("ms-settings:privacy-location", MAP_PIN, "Poloha", "Location", "gps"),
    p("ms-settings:privacy-microphone", MIC, "Prístup k mikrofónu", "Microphone access", "povolenie permission"),
    p("ms-settings:privacy-webcam", SHIELD, "Prístup ku kamere", "Camera access", "povolenie permission webkamera"),
    p("windowsdefender:", SHIELD, "Zabezpečenie Windows", "Windows Security", "antivirus defender firewall"),
    p("ms-settings:windowsupdate", REFRESH, "Windows Update", "Windows Update", "aktualizacie updates"),
    p("ms-settings:recovery", RESTART, "Obnovenie", "Recovery", "reset tovarenske nastavenia bios uefi"),
    p("ms-settings:activation", SHIELD, "Aktivácia", "Activation", "licencia kluc license key"),
    p("ms-settings:troubleshoot", SETTINGS, "Riešenie problémov", "Troubleshoot", "chyba oprava"),
    p("ms-settings:developers", TERMINAL, "Pre vývojárov", "For developers", "developer mode"),
    p("control", SETTINGS, "Ovládací panel", "Control Panel", ""),
    p("sysdm.cpl", SETTINGS, "Vlastnosti systému", "System Properties", "premenne prostredia environment variables path"),
    p("ncpa.cpl", ETHERNET_PORT, "Sieťové adaptéry", "Network adapters", "network connections pripojenia"),
    p("shell:RecycleBinFolder", TRASH, "Kôš", "Recycle Bin", "trash zmazane subory deleted"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn other_words_are_folded() {
        for p in super::PAGES {
            assert_eq!(crate::find::fold(p.also), p.also);
        }
    }
}
