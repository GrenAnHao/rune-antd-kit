//! Opt-in probe for the real OS clipboard behind `RuneNativeHost`.
//!
//! It overwrites the system clipboard text, so it is ignored in normal sweeps. Run explicitly:
//! `cargo test -p antd-primitives --features native-host --test clipboard_native_probe -- --ignored --nocapture`
//!
//! The probe originally also checked Rune's deferred `Tx::copy` route from a windowed app; that
//! write never reached the OS clipboard, so the native host copies synchronously instead.
#![cfg(feature = "native-host")]

use std::time::{Duration, Instant};

use antd_primitives::host::ClipboardProvider;
use antd_primitives::host::native::RuneNativeHost;

const SYNC_TEXT: &str = "antd-rune-clipboard-probe:sync write";

fn os_clipboard_text() -> Option<String> {
    ["text/plain;charset=utf-8", "text/plain"].iter().find_map(|mime| {
        rune::clipboard::clipboard_read_format(mime)
            .and_then(|bytes| String::from_utf8(bytes).ok())
    })
}

fn wait_for(expected: &str) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let text = os_clipboard_text();
        if text.as_deref() == Some(expected) || Instant::now() > deadline {
            return text;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "overwrites the real OS clipboard (opt-in probe)"]
fn native_host_writes_and_reads_the_os_clipboard() {
    let host = RuneNativeHost::<()>::new();
    assert!(host.write_clipboard_text(SYNC_TEXT), "synchronous native write succeeds");
    assert_eq!(wait_for(SYNC_TEXT).as_deref(), Some(SYNC_TEXT), "write reaches the OS clipboard");
    assert_eq!(host.read_clipboard_text().as_deref(), Some(SYNC_TEXT), "synchronous native read");
    assert!(host.write_clipboard_text(""), "empty text is a valid clipboard write");
    assert_eq!(host.read_clipboard_text(), None, "an empty clipboard reads back as None");
}
