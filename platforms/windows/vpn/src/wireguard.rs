//! `wireguard.dll` (WireGuardNT), used only through the interface of its `wireguard.h`.
use crate::{model::*, sys::*};
use std::{ffi::c_void, mem::transmute, net::{IpAddr, SocketAddr}, path::Path};
use windows::{
    core::{s, BOOL, GUID, HRESULT, HSTRING, PCSTR, PCWSTR},
    Win32::{
        Foundation::*,
        NetworkManagement::Ndis::NET_LUID_LH,
        Networking::WinSock::*,
        System::LibraryLoader::*,
    },
};

/// Packed, as it is a quarter of the size that way; on the disk it stands as it came.
const PACKED: &[u8] = include_bytes!("../wireguard/wireguard.dll.xz");
pub fn dll() -> Res<Vec<u8>> {
    let mut d = vec![];
    lzma_rs::xz_decompress(&mut &PACKED[..], &mut d).map_err(|e| format!("wireguard.dll: {e:?}"))?;
    Ok(d)
}

#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct Interface {
    pub flags: u32,
    pub port: u16,
    pub private: [u8; 32],
    pub public: [u8; 32],
    pub peers: u32,
}
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct RawPeer {
    pub flags: u32,
    pub reserved: u32,
    pub public: [u8; 32],
    pub preshared: [u8; 32],
    pub keepalive: u16,
    pub endpoint: SOCKADDR_INET,
    pub tx: u64,
    pub rx: u64,
    /// In 100 ns since 1601.
    pub handshake: u64,
    pub allowed: u32,
}
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct Allowed {
    pub address: [u8; 16],
    pub family: u16,
    pub len: u8,
    /// 1 would remove the network; new in version 0.11, so it must not be left to chance.
    pub flags: u32,
}
// Checked against wireguard.h with the C compiler.
const _: () = assert!(size_of::<Interface>() == 80 && size_of::<RawPeer>() == 136 && size_of::<Allowed>() == 24 && std::mem::offset_of!(Allowed, flags) == 20);

pub fn sockaddr(a: SocketAddr) -> SOCKADDR_INET {
    let mut s = SOCKADDR_INET::default();
    match a {
        SocketAddr::V4(a) => s.Ipv4 = SOCKADDR_IN { sin_family: AF_INET, sin_port: a.port().to_be(), sin_addr: (*a.ip()).into(), ..Default::default() },
        SocketAddr::V6(a) => s.Ipv6 = SOCKADDR_IN6 { sin6_family: AF_INET6, sin6_port: a.port().to_be(), sin6_addr: (*a.ip()).into(), ..Default::default() },
    }
    s
}

/// Settings for the driver in one aligned block, wiped after use.
struct Block(Vec<u64>);
impl Block {
    fn push<T: Copy>(&mut self, t: T) {
        const { assert!(size_of::<T>() % 8 == 0) }
        let at = self.0.len();
        self.0.resize(at + size_of::<T>() / 8, 0);
        unsafe { self.0.as_mut_ptr().add(at).cast::<T>().write(t) }
    }
    fn bytes(&self) -> u32 {
        (self.0.len() * 8) as u32
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.0);
    }
}

pub struct Library {
    module: HMODULE,
    create: unsafe extern "system" fn(PCWSTR, PCWSTR, *const GUID) -> *mut c_void,
    close: unsafe extern "system" fn(*mut c_void),
    luid: unsafe extern "system" fn(*mut c_void, *mut NET_LUID_LH),
    state: unsafe extern "system" fn(*mut c_void, i32) -> BOOL,
    set: unsafe extern "system" fn(*mut c_void, *const c_void, u32) -> BOOL,
    get: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u32) -> BOOL,
    delete: unsafe extern "system" fn() -> BOOL,
}
fn last() -> windows::core::Error {
    windows::core::Error::from_hresult(HRESULT::from_win32(unsafe { GetLastError() }.0))
}
impl Library {
    pub fn load(folder: &Path) -> Res<Library> {
        unsafe {
            let m = step("wireguard.dll", LoadLibraryExW(&HSTRING::from(folder.join("wireguard.dll").as_os_str()), None, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32))?;
            let f = |n: PCSTR| GetProcAddress(m, n).ok_or("wireguard.dll: a function is missing".to_string());
            Ok(Library {
                module: m,
                create: transmute(f(s!("WireGuardCreateAdapter"))?),
                close: transmute(f(s!("WireGuardCloseAdapter"))?),
                luid: transmute(f(s!("WireGuardGetAdapterLUID"))?),
                state: transmute(f(s!("WireGuardSetAdapterState"))?),
                set: transmute(f(s!("WireGuardSetConfiguration"))?),
                get: transmute(f(s!("WireGuardGetConfiguration"))?),
                delete: transmute(f(s!("WireGuardDeleteDriver"))?),
            })
        }
    }
    /// Removes the driver from Windows, if no program uses it.
    pub fn delete_driver(&self) -> bool {
        unsafe { (self.delete)() }.as_bool()
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        let _ = unsafe { FreeLibrary(self.module) };
    }
}

/// The network adapter; it disappears with its routes when this is dropped or the process ends in any way.
pub struct Adapter {
    lib: Library,
    handle: *mut c_void,
}
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Traffic {
    pub sent: u64,
    pub received: u64,
    /// The last handshake with any server, 100 ns since 1601; 0: none.
    pub handshake: u64,
}
impl Adapter {
    pub fn create(lib: Library, id: &str) -> Res<Adapter> {
        // The same VPN is the same network for Windows every time.
        let guid = GUID::from_u128(u128::from_str_radix(id, 16).map_err(|_| "id")?);
        let name = wide(ADAPTER);
        let handle = unsafe { (lib.create)(pcw(&name), pcw(&name), &guid) };
        if handle.is_null() {
            return Err(format!("adapter: {}", text(last())));
        }
        Ok(Adapter { lib, handle })
    }
    pub fn luid(&self) -> NET_LUID_LH {
        let mut l = NET_LUID_LH::default();
        unsafe { (self.lib.luid)(self.handle, &mut l) };
        l
    }
    pub fn up(&self) -> Res<()> {
        step("adapter up", unsafe { (self.lib.state)(self.handle, 1) }.as_bool().then_some(()).ok_or_else(last))
    }
    fn send(&self, b: Block) -> Res<()> {
        step("settings", unsafe { (self.lib.set)(self.handle, b.0.as_ptr().cast(), b.bytes()) }.as_bool().then_some(()).ok_or_else(last))
    }
    /// `ends`: the address found for every server. A server without a keepalive gets one for now,
    /// otherwise nothing would be sent and it would never be known whether it answers.
    pub fn configure(&self, p: &Profile, ends: &[SocketAddr]) -> Res<()> {
        self.send(block(p, ends)?)
    }
    pub fn keepalive(&self, p: &Profile) -> Res<()> {
        let mut b = Block(vec![]);
        b.push(Interface { flags: 0, port: 0, private: [0; 32], public: [0; 32], peers: p.peers.len() as u32 });
        for peer in &p.peers {
            b.push(RawPeer { flags: HAS_KEY | HAS_KEEPALIVE | UPDATE, reserved: 0, public: Key::parse(&peer.key).ok_or("key")?.0, preshared: [0; 32], keepalive: peer.keepalive, endpoint: SOCKADDR_INET::default(), tx: 0, rx: 0, handshake: 0, allowed: 0 });
        }
        self.send(b)
    }
    pub fn traffic(&self) -> Option<Traffic> {
        // Room for many more networks than a form takes; it grows if needed.
        let mut b = Block(vec![0; 1024]);
        for _ in 0..4 {
            let mut n = b.bytes();
            if unsafe { (self.lib.get)(self.handle, b.0.as_mut_ptr().cast(), &mut n) }.as_bool() {
                return read(&b, n as usize);
            }
            if unsafe { GetLastError() } != ERROR_MORE_DATA {
                return None;
            }
            b = Block(vec![0; n as usize / 8 + 64]);
        }
        None
    }
}
impl Drop for Adapter {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.lib.state)(self.handle, 0);
            (self.lib.close)(self.handle)
        }
    }
}

const HAS_KEY: u32 = 1;
const HAS_PRESHARED: u32 = 2;
const HAS_KEEPALIVE: u32 = 4;
const HAS_ENDPOINT: u32 = 8;
const REPLACE: u32 = 32;
const UPDATE: u32 = 128;

fn block(p: &Profile, ends: &[SocketAddr]) -> Res<Block> {
    let nets: usize = p.peers.iter().map(|p| p.allowed.len()).sum();
    let mut b = Block(Vec::with_capacity(10 + p.peers.len() * 17 + nets * 3));
    // Private key, replace all servers.
    b.push(Interface { flags: 2 | 8, port: 0, private: p.key.0, public: [0; 32], peers: p.peers.len() as u32 });
    for (peer, end) in p.peers.iter().zip(ends) {
        let shared = peer.preshared.as_ref();
        b.push(RawPeer {
            flags: HAS_KEY | HAS_KEEPALIVE | HAS_ENDPOINT | REPLACE | if shared.is_some() { HAS_PRESHARED } else { 0 },
            reserved: 0,
            public: Key::parse(&peer.key).ok_or("key")?.0,
            preshared: shared.map_or([0; 32], |k| k.0),
            keepalive: if peer.keepalive == 0 { 5 } else { peer.keepalive },
            endpoint: sockaddr(*end),
            tx: 0,
            rx: 0,
            handshake: 0,
            allowed: peer.allowed.len() as u32,
        });
        for n in &peer.allowed {
            let mut address = [0; 16];
            let family = match n.ip {
                IpAddr::V4(a) => {
                    address[..4].copy_from_slice(&a.octets());
                    AF_INET
                }
                IpAddr::V6(a) => {
                    address = a.octets();
                    AF_INET6
                }
            };
            b.push(Allowed { address, family: family.0, len: n.len, flags: 0 });
        }
    }
    Ok(b)
}
fn read(b: &Block, len: usize) -> Option<Traffic> {
    let len = len.min(b.0.len() * 8);
    let at = |o: usize| unsafe { b.0.as_ptr().cast::<u8>().add(o) };
    let mut o = size_of::<Interface>();
    if len < o {
        return None;
    }
    let mut t = Traffic::default();
    for _ in 0..unsafe { (*at(0).cast::<Interface>()).peers } {
        if o + size_of::<RawPeer>() > len {
            return None;
        }
        let p = unsafe { at(o).cast::<RawPeer>().read() };
        t = Traffic { sent: t.sent + p.tx, received: t.received + p.rx, handshake: t.handshake.max(p.handshake) };
        o += size_of::<RawPeer>() + p.allowed as usize * size_of::<Allowed>();
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks() {
        let d = dll().unwrap();
        assert_eq!((d.len(), &d[..2]), (1352800, &b"MZ"[..]));
        if let Ok(f) = std::env::var("WIREGUARD_DLL") {
            assert!(d == std::fs::read(f).unwrap());
        }
    }

    #[test]
    fn settings() {
        let d = Draft { name: "a".into(), address: "10.0.0.2".into(), server_key: Key([7; 32]).text(), endpoint: "1.2.3.4".into(), ..Draft::fresh() };
        let p = d.check(None).unwrap();
        let mut b = block(&p, &["1.2.3.4:51820".parse().unwrap()]).unwrap();
        assert_eq!(b.bytes(), 80 + 136 + 2 * 24);
        let raw = unsafe { std::slice::from_raw_parts(b.0.as_ptr().cast::<u8>(), b.bytes() as usize) };
        assert_eq!((&raw[6..38], raw[72]), (&p.key.0[..], 1));
        assert_eq!((&raw[88..120], &raw[152..154]), (&[7u8; 32][..], &[25u8, 0][..]));
        // AF_INET, port and address in network order.
        assert_eq!(&raw[156..164], [2, 0, 0xca, 0x6c, 1, 2, 3, 4]);
        unsafe {
            let q = b.0.as_mut_ptr().add(10).cast::<RawPeer>();
            ((*q).tx, (*q).rx, (*q).handshake) = (5, 6, 7);
        }
        assert_eq!(read(&b, b.bytes() as usize), Some(Traffic { sent: 5, received: 6, handshake: 7 }));
        assert_eq!(read(&b, 100), None);
    }
}
