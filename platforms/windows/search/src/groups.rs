//! Sorts programs into groups for the Windows look, by words in their names and ids.
use crate::programs::Program;

/// Slovak, English, and words: with a space around them they have to be whole.
const GROUPS: [(&str, &str, &str); 9] = [
    ("Hry", "Games", "steam,epicgames,epic games,riot,valorant,league of legends,minecraft,roblox,battle.net,battlenet,ubisoft,uplay, ea ,gog,xbox,rockstar,solitaire,game,fortnite,counter-strike,rungameid"),
    ("Vývoj", "Development", "visual studio,vscode,git,docker,python,node.js,powershell,terminal,command prompt,prikazovy riadok,android studio,intellij,jetbrains,rider,pycharm,webstorm,postman,cursor,idle,wsl,ubuntu,unity,unreal,figma,rust,cmake,putty,winscp,filezilla"),
    ("Hudba a video", "Music and video", "spotify,vlc,media,prehravac,itunes,apple music,youtube,netflix,movies,filmy,audacity,obs studio,clipchamp,kodi,deezer,tidal,twitch,medal,soundcloud,audio,video,capcut,davinci,premiere,disney,hbo, max ,plex,foobar,winamp"),
    ("Internet a komunikácia", "Internet and chat", "chrome,firefox,edge,opera,brave,vivaldi,browser,prehliadac,discord,whatsapp,telegram,messenger,signal,viber,skype,teams,zoom,slack,outlook,thunderbird,mail,posta,phone link,prepojenie s telefonom,instagram,facebook,tiktok,remote desktop,vzdialena plocha,anydesk,teamviewer,torrent"),
    ("Tvorba", "Creativity", "photoshop,illustrator,lightroom,indesign,after effects,acrobat distiller,gimp,inkscape,krita,blender,paint,skicar,malovanie,photo,fotografie,fotky,canva,affinity,coreldraw,autocad,sketchup,fusion,camera,kamera,snip,vystrizky,vystrihova,cinema 4d,higgsfield"),
    ("Práca a dokumenty", "Work and documents", "word,excel,powerpoint,onenote,access,publisher,libreoffice,openoffice,office,microsoft 365,onedrive,dropbox,google drive,notion,obsidian,evernote,todo,to do,acrobat,pdf,notepad,poznamkovy blok,sticky,poznamky,calendar,kalendar,wordpad,prieskumnik,file explorer,claude,chatgpt,copilot"),
    ("Správy a informácie", "News and information", "news,spravy,weather,pocasie,maps,mapy,get help,ziskat pomoc,tips,tipy,feedback,centrum pripomienok,clock,hodiny,people,ludia"),
    ("Zjednodušenie prístupu", "Accessibility", "narrator,moderator,magnif,lupa,zvacsovac,on-screen keyboard,klavesnica na obrazovke,voice access,hlasovy pristup,live captions,zive titulky,speech recognition,rozpoznavanie reci,accessibility"),
    ("Nástroje", "Tools", "settings,nastavenia,control panel,ovladaci panel,task manager,spravca uloh,registry,registrov,calculator,kalkulacka,store,obchod,7-zip,winrar,razer,logitech,corsair,nvidia,geforce,amd,intel,afterburner,cpu-z,gpu-z,hwinfo,ultra accessories,powertoys,windows security,zabezpecenie,disk,cleanup,cistenie,defrag,backup,zaloh,event viewer,services,sluzby,system,monitor,recorder,zaznamnik,run,character map,quick assist,rychla pomoc,odbc,iscsi,msconfig,vpn,wireguard,driver,armoury,asus,msi"),
];
pub const OTHER: usize = GROUPS.len();

pub fn name(n: usize) -> (&'static str, &'static str) {
    GROUPS.get(n).map_or(("Ostatné", "Other"), |g| (g.0, g.1))
}

pub fn of(p: &Program) -> usize {
    let hay = format!(" {} {} ", p.folded, p.id.to_lowercase().replace('\\', " "));
    // The name says more than the folder it lies in.
    let own = format!(" {} ", p.folded);
    let find = |hay: &str| GROUPS.iter().position(|g| g.2.split(',').any(|w| if w.starts_with(' ') || w.len() > 4 { hay.contains(w) } else { hay.split([' ', '.', '_', '!', '-']).any(|h| h == w) }));
    find(&own).or_else(|| find(&hay)).unwrap_or(OTHER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_find_their_group() {
        for (n, id, g) in [
            ("Discord", "com.squirrel.Discord.Discord", "Internet and chat"),
            ("VALORANT", "Riot Games.lnk", "Games"),
            ("Counter-Strike 2", "steam://rungameid/730", "Games"),
            ("Visual Studio Code", "Microsoft.VisualStudioCode", "Development"),
            ("Poznámkový blok", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Work and documents"),
            ("Kalkulačka", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Tools"),
            ("Spotify", "Spotify.exe", "Music and video"),
            ("Teardrop", "teardrop.exe", "Other"),
            ("Lupa", "Microsoft.Windows.Magnifier", "Accessibility"),
            ("Digital Wellness", "x.y", "Other"),
        ] {
            let p = Program { name: n.into(), folded: crate::find::fold(n), exe: String::new(), id: id.into() };
            assert_eq!(name(of(&p)).1, g, "{n}");
        }
    }

    #[test]
    fn words_are_folded() {
        for w in GROUPS.iter().flat_map(|g| g.2.split(',')) {
            {
                assert_eq!(crate::find::fold(w).trim(), w.trim());
            }
        }
    }
}
