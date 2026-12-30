//! Sound and the microphone stay on the device the user chose when another one is connected.
//!
//! Windows switches to a new device by itself, but does not say who switched. So a change shortly
//! after a device came, went or returned is taken for Windows' own, and is undone once; any other
//! change is the user's new choice. `IPolicyConfig` is undocumented, see `bar/src/output.rs`.
#![allow(non_snake_case)]
use std::{
    collections::BTreeSet,
    sync::mpsc::{channel, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{Foundation::PROPERTYKEY, Media::Audio::*, System::Com::*},
};

/// Windows needs a moment to switch, Bluetooth above all.
const RECENT: Duration = Duration::from_secs(6);
/// Several messages come for one device.
const SETTLE: Duration = Duration::from_millis(600);

const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn GetMixFormat(&self) -> HRESULT;
    unsafe fn GetDeviceFormat(&self) -> HRESULT;
    unsafe fn ResetDeviceFormat(&self) -> HRESULT;
    unsafe fn SetDeviceFormat(&self) -> HRESULT;
    unsafe fn GetProcessingPeriod(&self) -> HRESULT;
    unsafe fn SetProcessingPeriod(&self) -> HRESULT;
    unsafe fn GetShareMode(&self) -> HRESULT;
    unsafe fn SetShareMode(&self) -> HRESULT;
    unsafe fn GetPropertyValue(&self) -> HRESULT;
    unsafe fn SetPropertyValue(&self) -> HRESULT;
    unsafe fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

/// Devices in use, and the chosen one for ordinary sound and for calls.
#[derive(Clone, Default, PartialEq, Debug)]
struct Seen {
    active: BTreeSet<String>,
    chosen: [Option<String>; 2],
}

#[derive(Default)]
struct Side {
    seen: Seen,
    want: [Option<String>; 2],
    /// Came lately, for each role until it was used once.
    came: Vec<(String, usize, Instant)>,
    /// The chosen device went away.
    left: Option<Instant>,
    /// Until then every change is the user's, made in our control center.
    trust: Option<Instant>,
}

impl Side {
    fn new(seen: Seen) -> Side {
        Side { want: seen.chosen.clone(), seen, ..Default::default() }
    }
    /// What to switch back, as role and device.
    fn step(&mut self, seen: Seen, now: Instant) -> Vec<(usize, String)> {
        self.came.retain(|c| now - c.2 < RECENT);
        for id in seen.active.difference(&self.seen.active) {
            self.came.extend([(id.clone(), 0, now), (id.clone(), 1, now)]);
        }
        if self.want.iter().flatten().any(|w| self.seen.active.contains(w) && !seen.active.contains(w)) {
            self.left = Some(now);
        }
        if self.trust.is_some_and(|t| now < t) {
            self.came.clear();
            self.left = None;
        }
        let mut back = vec![];
        for role in 0..2 {
            let (want, is) = (self.want[role].clone(), seen.chosen[role].clone());
            let Some(want) = want else {
                self.want[role] = is;
                continue;
            };
            let Some(is) = is.filter(|i| *i != want) else { continue };
            // Of two that came together, either explains the change.
            let came = self.came.iter().position(|c| c.1 == role && (c.0 == is || c.0 == want));
            if seen.active.contains(&want) {
                match came {
                    Some(_) => {
                        self.came.retain(|c| c.1 != role || c.0 != is && c.0 != want);
                        back.push((role, want));
                    }
                    None => self.want[role] = Some(is),
                }
            } else if self.seen.chosen[role].as_ref() != Some(&is) && came.is_none() && self.left.is_none_or(|t| now - t > RECENT) {
                // Chosen by hand while the favourite is away.
                self.want[role] = Some(is);
            }
        }
        self.seen = seen;
        back
    }
}

unsafe fn text(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}
fn look(en: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Seen> {
    unsafe {
        let all = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let active = (0..all.GetCount()?).filter_map(|i| all.Item(i).and_then(|d| d.GetId()).ok()).map(|p| text(p)).collect();
        let chosen = [eMultimedia, eCommunications].map(|r| en.GetDefaultAudioEndpoint(flow, r).and_then(|d| d.GetId()).ok().map(|p| text(p)));
        Ok(Seen { active, chosen })
    }
}
fn choose(role: usize, id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        let roles: &[ERole] = if role == 0 { &[eConsole, eMultimedia] } else { &[eCommunications] };
        for r in roles {
            p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), *r).ok()?;
        }
        Ok(())
    }
}

pub enum Cmd {
    /// Keep the output, keep the microphone.
    Keep(bool, bool),
    ToggleMic,
    /// The user is about to choose a device in our control center.
    Chosen,
    Changed,
}

#[implement(IMMNotificationClient)]
struct Listen(Sender<Cmd>);
impl IMMNotificationClient_Impl for Listen_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Cmd::Changed);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Changed);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Changed);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// On a thread of its own, as the sound service can take its time.
pub fn start() -> Sender<Cmd> {
    let (tx, rx) = channel();
    let me = tx.clone();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        const FLOWS: [EDataFlow; 2] = [eRender, eCapture];
        // Nothing is asked for and nothing listened to until it is switched on.
        let mut en: Option<(IMMDeviceEnumerator, IMMNotificationClient)> = None;
        let mut sides: [Option<Side>; 2] = [None, None];
        let mut due: Option<Instant> = None;
        loop {
            let cmd = match due {
                Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match cmd {
                Ok(Cmd::Changed) => due = Some(due.unwrap_or(Instant::now() + SETTLE)),
                Ok(Cmd::Chosen) => sides.iter_mut().flatten().for_each(|s| s.trust = Some(Instant::now() + Duration::from_secs(3))),
                Ok(Cmd::ToggleMic) => {
                    if crate::micmute::toggle().is_none() {
                        crate::log("microphone: there is none");
                    }
                }
                Ok(Cmd::Keep(out, mic)) => {
                    if en.is_none() && (out || mic) {
                        let listen: IMMNotificationClient = Listen(me.clone()).into();
                        let r: Result<IMMDeviceEnumerator> = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
                        match r.and_then(|e| unsafe { e.RegisterEndpointNotificationCallback(&listen) }.map(|_| e)) {
                            Ok(e) => en = Some((e, listen)),
                            Err(e) => crate::log(&format!("sound: {e}")),
                        }
                    }
                    if let (Some((e, l)), false) = (&en, out || mic) {
                        let _ = unsafe { e.UnregisterEndpointNotificationCallback(l) };
                        en = None;
                    }
                    for (i, on) in [out, mic].into_iter().enumerate() {
                        match (&en, on) {
                            (Some((e, _)), true) if sides[i].is_none() => sides[i] = look(e, FLOWS[i]).ok().map(Side::new),
                            (Some(_), true) => {}
                            _ => sides[i] = None,
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    due = None;
                    let Some((e, _)) = &en else { continue };
                    for (i, side) in sides.iter_mut().enumerate() {
                        let Some(side) = side else { continue };
                        let Ok(seen) = look(e, FLOWS[i]) else { continue };
                        for (role, id) in side.step(seen, Instant::now()) {
                            match choose(role, &id) {
                                Ok(()) => crate::log(if i == 0 { "sound stays on the chosen device" } else { "the chosen microphone stays" }),
                                Err(e) => crate::log(&format!("sound: {e}")),
                            }
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(active: &[&str], a: &str, b: &str) -> Seen {
        Seen { active: active.iter().map(|s| s.to_string()).collect(), chosen: [Some(a.into()), Some(b.into())] }
    }
    fn back(role: usize, id: &str) -> (usize, String) {
        (role, id.into())
    }

    #[test]
    fn undoes_only_what_windows_did() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let mut s = Side::new(seen(&["speakers", "monitor"], "speakers", "speakers"));
        // Headphones are connected and Windows switches to them, for calls a little later.
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "buds", "speakers"), at(10)), [back(0, "speakers")]);
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "speakers", "buds"), at(12)), [back(1, "speakers")]);
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "speakers", "speakers"), at(13)), []);
        // The user wants them after all, right away.
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "buds", "buds"), at(14)), []);
        assert_eq!(s.want, [Some("buds".to_string()), Some("buds".to_string())]);
        // They go away and come back.
        assert_eq!(s.step(seen(&["speakers", "monitor"], "monitor", "monitor"), at(100)), []);
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "monitor", "monitor"), at(200)), [back(0, "buds"), back(1, "buds")]);
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "buds", "buds"), at(201)), []);
        // Another device chosen by hand while they are away.
        assert_eq!(s.step(seen(&["speakers", "monitor"], "monitor", "monitor"), at(300)), []);
        assert_eq!(s.step(seen(&["speakers", "monitor"], "speakers", "speakers"), at(400)), []);
        assert_eq!(s.step(seen(&["speakers", "monitor", "buds"], "buds", "buds"), at(500)), [back(0, "speakers"), back(1, "speakers")]);
    }

    #[test]
    fn our_own_menu_counts_at_once() {
        let t = Instant::now();
        let mut s = Side::new(seen(&["a"], "a", "a"));
        assert_eq!(s.step(seen(&["a", "b"], "a", "a"), t), []);
        s.trust = Some(t + Duration::from_secs(3));
        assert_eq!(s.step(seen(&["a", "b"], "b", "b"), t + Duration::from_secs(1)), []);
        assert_eq!(s.want[0].as_deref(), Some("b"));
    }

    #[test]
    fn a_plain_choice_stays() {
        let t = Instant::now();
        let mut s = Side::new(seen(&["a", "b"], "a", "a"));
        assert_eq!(s.step(seen(&["a", "b"], "b", "a"), t), []);
        assert_eq!(s.want, [Some("b".to_string()), Some("a".to_string())]);
        // A computer without sound gets its first device.
        let mut s = Side::new(Seen::default());
        assert_eq!(s.step(seen(&["a"], "a", "a"), t), []);
        assert_eq!(s.want[0].as_deref(), Some("a"));
    }

    /// Without sound devices, as in Wine, it must only end quietly.
    #[test]
    fn starts_and_ends() {
        let tx = start();
        for c in [Cmd::Keep(true, true), Cmd::Changed, Cmd::Keep(false, true), Cmd::Keep(false, false), Cmd::ToggleMic] {
            tx.send(c).unwrap();
        }
        std::thread::sleep(SETTLE * 2);
        assert!(tx.send(Cmd::Changed).is_ok());
    }
}
