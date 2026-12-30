//! The page of the Ultra Labs account. Everything about the server is in `ultra_drop::account`.
//! The feature `account` waits for the functions there; without it nobody is offered to sign in.
//! A failure is one word, such as `offline` or `full`; the page has the sentence for it.

/// Whether there is a server to sign in to.
pub fn ready() -> bool {
    #[cfg(all(windows, feature = "account"))]
    return ultra_drop::account::available();
    #[cfg(not(all(windows, feature = "account")))]
    false
}

#[cfg(all(windows, feature = "account"))]
mod os {
    use std::sync::atomic::{AtomicBool, Ordering};
    use ultra_drop::account::{self, Fail};

    static STOP: AtomicBool = AtomicBool::new(false);
    fn word(f: Fail) -> String {
        serde_json::to_value(f).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| "server".into())
    }
    /// Waits for the browser, at most five minutes.
    pub fn sign_in() -> Result<(), String> {
        STOP.store(false, Ordering::SeqCst);
        account::sign_in(&STOP).map(drop).map_err(word)
    }
    pub fn cancel() {
        STOP.store(true, Ordering::SeqCst);
    }
    pub fn refresh() -> Result<(), String> {
        account::refresh().map(drop).map_err(word)
    }
    pub fn rename(id: &str, name: &str) -> Result<(), String> {
        account::rename(id, name).map(drop).map_err(word)
    }
    pub fn remove(id: &str) -> Result<(), String> {
        account::remove(id).map(drop).map_err(word)
    }
    pub fn sign_out() -> Result<(), String> {
        account::sign_out().map(drop).map_err(word)
    }
}
#[cfg(not(all(windows, feature = "account")))]
mod os {
    type Res = Result<(), String>;
    pub fn sign_in() -> Res {
        Err("server".into())
    }
    pub fn cancel() {}
    pub fn refresh() -> Res {
        Ok(())
    }
    pub fn rename(_: &str, _: &str) -> Res {
        Ok(())
    }
    pub fn remove(_: &str) -> Res {
        Ok(())
    }
    pub fn sign_out() -> Res {
        Ok(())
    }
}

// These wait for the network, so they run beside the window's thread.
#[tauri::command(async)]
pub fn account_sign_in() -> Result<(), String> {
    os::sign_in()
}
#[tauri::command]
pub fn account_cancel() {
    os::cancel()
}
#[tauri::command(async)]
pub fn account_refresh() -> Result<(), String> {
    os::refresh()
}
#[tauri::command(async)]
pub fn account_rename(id: String, name: String) -> Result<(), String> {
    os::rename(&id, &name)
}
#[tauri::command(async)]
pub fn account_remove(id: String) -> Result<(), String> {
    os::remove(&id)
}
#[tauri::command(async)]
pub fn account_sign_out() -> Result<(), String> {
    os::sign_out()
}
