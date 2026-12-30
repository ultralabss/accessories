//! What Windows' File Explorer remembers about single folders. Only `Bags\<number>\Shell` moves aside: the list of
//! folders (`BagMRU`) and everything else in a bag, such as places of desktop icons, stay where they are.
use super::*;

const BAGS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags";
const KEPT: &str = r"Software\Ultra Accessories\Optimize\FolderViews";
const READY: &str = "Ready";

fn numbers(path: &str) -> Res<Vec<String>> {
    match CURRENT_USER.open(path).and_then(|k| Ok(k.keys()?.collect::<Vec<_>>())) {
        Ok(k) => Ok(k.into_iter().filter(|n| n.bytes().all(|b| b.is_ascii_digit())).collect()),
        Err(e) if missing(&e) => Ok(vec![]),
        Err(e) => Err(text(e)),
    }
}
fn remove(path: &str) -> Res<()> {
    match CURRENT_USER.remove_tree(path) {
        Err(e) if !missing(&e) => Err(text(e)),
        _ => Ok(()),
    }
}
fn copy(from: &str, to: &str) -> Res<()> {
    let source = CURRENT_USER.open(from).map_err(text)?;
    let target = CURRENT_USER.create(to).map_err(text)?;
    unsafe { RegCopyTreeW(HKEY(source.as_raw()), None, HKEY(target.as_raw())) }.ok().map_err(text)
}

pub fn aside() -> bool {
    CURRENT_USER.open(KEPT).and_then(|k| k.get_u32(READY)).is_ok()
}
pub fn set_aside(ours: bool) -> Res<()> {
    if ours == aside() {
        return Ok(());
    }
    if ours {
        // What is here without the mark comes from a try that did not finish, and nothing was removed then.
        remove(KEPT)?;
        let kept = CURRENT_USER.create(KEPT).map_err(text)?;
        let bags: Vec<_> = numbers(BAGS)?.into_iter().filter(|n| CURRENT_USER.open(format!(r"{BAGS}\{n}\Shell")).is_ok()).collect();
        for n in &bags {
            copy(&format!(r"{BAGS}\{n}\Shell"), &format!(r"{KEPT}\{n}"))?;
        }
        kept.set_u32(READY, 1).map_err(text)?;
        bags.iter().try_for_each(|n| remove(&format!(r"{BAGS}\{n}\Shell")))
    } else {
        for n in numbers(KEPT)? {
            let bag = format!(r"{BAGS}\{n}\Shell");
            remove(&bag)?;
            copy(&format!(r"{KEPT}\{n}"), &bag)?;
        }
        remove(KEPT)
    }
}

#[cfg(test)]
pub fn look() -> Vec<String> {
    numbers(BAGS).unwrap().into_iter().map(|n| {
        let k = CURRENT_USER.open(format!(r"{BAGS}\{n}\Shell\Sub")).and_then(|k| k.get_u32("Mode"));
        format!("{n} {k:?} {:?}", CURRENT_USER.open(format!(r"{BAGS}\{n}\Desktop")).is_ok())
    }).collect()
}
#[cfg(test)]
pub fn sample() {
    CURRENT_USER.create(format!(r"{BAGS}\1\Shell\Sub")).unwrap().set_u32("Mode", 4).unwrap();
    CURRENT_USER.create(format!(r"{BAGS}\1\Desktop")).unwrap();
    CURRENT_USER.create(format!(r"{BAGS}\27\Shell\Sub")).unwrap().set_u32("Mode", 1).unwrap();
}
