//! Windows Hello: face, finger or the PIN of Windows. Windows asks and only tells us the answer.
use windows::{
    core::*,
    Security::Credentials::UI::*,
    Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop},
};
use windows_future::{AsyncStatus, IAsyncOperation};

/// Set up for this account and usable now. Waits for Windows, so not on the thread of a window.
pub fn ready() -> bool {
    let ask = || -> Result<UserConsentVerifierAvailability> { UserConsentVerifier::CheckAvailabilityAsync()?.join() };
    // Busy: another program is asking right now.
    ask().is_ok_and(|a| a == UserConsentVerifierAvailability::Available || a == UserConsentVerifierAvailability::DeviceBusy)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Yes,
    /// Stopped by the user, or the wrong face too often.
    No,
    /// It does not work at all right now.
    Broken,
}
/// A question on the screen.
pub struct Question(IAsyncOperation<UserConsentVerificationResult>);
impl Question {
    pub fn ask(h: HWND, why: &str) -> Result<Question> {
        let v = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        Ok(Question(unsafe { v.RequestVerificationForWindowAsync(h, &HSTRING::from(why)) }?))
    }
    pub fn answer(&self) -> Option<Answer> {
        use UserConsentVerificationResult as R;
        match self.0.Status() {
            Ok(AsyncStatus::Started) => None,
            Ok(AsyncStatus::Completed) => Some(match self.0.GetResults() {
                Ok(R::Verified) => Answer::Yes,
                Ok(R::Canceled | R::RetriesExhausted | R::DeviceBusy) => Answer::No,
                r => {
                    crate::log(&format!("Windows Hello: {r:?}"));
                    Answer::Broken
                }
            }),
            s => {
                crate::log(&format!("Windows Hello: {s:?}"));
                Some(Answer::Broken)
            }
        }
    }
}
impl Drop for Question {
    fn drop(&mut self) {
        // Its window goes away with the panel.
        let _ = self.0.Cancel();
    }
}
