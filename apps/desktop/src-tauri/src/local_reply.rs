// SAPI objects stay on the WebView's COM-initialized Windows UI thread.
#[cfg(windows)]
pub fn speak(text: &str) -> Result<(), String> {
    use std::cell::RefCell;
    use windows::{
        core::PCWSTR,
        Win32::{
            Media::Speech::{ISpVoice, SpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK},
            System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        },
    };
    thread_local! {
        static VOICE: RefCell<Option<ISpVoice>> = const { RefCell::new(None) };
    }
    VOICE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() && text.is_empty() {
            return Ok(());
        }
        // Always treat model output as plain text, including angle brackets.
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let flags = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0) as u32;
        unsafe {
            if slot.is_none() {
                *slot = Some(CoCreateInstance(&SpVoice, None, CLSCTX_INPROC_SERVER)
                    .map_err(|_| "No Windows voice available")?);
            }
            if let Some(voice) = slot.as_ref() {
                voice.Speak(PCWSTR(wide.as_ptr()), flags, None)
                    .map_err(|_| "Windows could not speak this reply")?;
            }
        }
        Ok(())
    })
}
