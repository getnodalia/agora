// SPDX-License-Identifier: MIT OR Apache-2.0
//! The operating system's notification, the same generic words on every platform: no sender, no
//! channel and no message text ever reach it. Linux talks to the notification service on D-Bus,
//! macOS sends the notification on behalf of Ágora's bundle id and Windows shows a toast under
//! Ágora's own application id, so the alert carries Ágora's name and not the shell's.

/// The id the system knows Ágora by: the bundle id on macOS, the application user model id on
/// Windows. It is the app id of the packages.
pub const APP_ID: &str = "dev.danielmiguelt.Agora";

/// Show one notification with `body`, after trying to claim the platform's identity (once). It blocks
/// while the system takes it, so it runs off the window thread.
pub fn show(body: &str) -> Result<(), String> {
    // Without a claimed identity (a binary run outside its bundle, say) the system still shows the
    // notification, under another app's name, which beats showing none.
    if let Err(e) = claim_identity() {
        tracing::warn!(error = %e, "the notification identity {APP_ID} could not be claimed");
    }
    let mut notification = notify_rust::Notification::new();
    notification.appname("Ágora").summary("Ágora").body(body);
    #[cfg(windows)]
    notification.app_id(APP_ID);
    #[cfg(all(unix, not(target_os = "macos")))]
    notification.icon(APP_ID);
    notification.show().map(|_| ()).map_err(|e| e.to_string())
}

/// macOS sends a notification on behalf of a bundle id. With none set the library looks for an
/// app called "use_default" and macOS asks the person "Where is use_default?". The library takes
/// only one call (even a failed one skips that lookup), so the first outcome is kept.
#[cfg(target_os = "macos")]
fn claim_identity() -> Result<(), String> {
    use std::sync::OnceLock;
    static CLAIMED: OnceLock<Result<(), String>> = OnceLock::new();
    CLAIMED
        .get_or_init(|| notify_rust::set_application(APP_ID).map_err(|e| e.to_string()))
        .clone()
}

/// A toast needs an application id Windows has heard of. The installed packages could carry it in a
/// shortcut, but the portable zip has none, so Ágora registers its own for the current user: a
/// name under `HKCU`, which needs no rights and leaves the machine alone.
#[cfg(windows)]
fn claim_identity() -> Result<(), String> {
    use std::sync::OnceLock;
    static CLAIMED: OnceLock<Result<(), String>> = OnceLock::new();
    CLAIMED.get_or_init(register_windows_identity).clone()
}

#[cfg(windows)]
fn register_windows_identity() -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(windows_identity_key())
        .map_err(|e| e.to_string())?;
    key.set_value("DisplayName", &"Ágora")
        .map_err(|e| e.to_string())
}

/// Where Windows keeps the display name of an application id that has no shortcut.
#[cfg(any(windows, test))]
fn windows_identity_key() -> String {
    format!(r"Software\Classes\AppUserModelId\{APP_ID}")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn claim_identity() -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn the_windows_identity_lives_under_the_current_user_with_ágoras_id() {
        let key = windows_identity_key();
        assert!(key.starts_with(r"Software\Classes\AppUserModelId\"));
        assert!(key.ends_with(APP_ID));
    }

    #[test]
    fn the_id_matches_the_packages_and_the_window() {
        assert_eq!(APP_ID, "dev.danielmiguelt.Agora");
    }

    #[cfg(windows)]
    #[test]
    fn windows_registers_its_identity_and_the_name_can_be_read_back() {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        register_windows_identity().unwrap();
        // Registering twice is the normal case: every launch does it.
        register_windows_identity().unwrap();
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(windows_identity_key())
            .unwrap();
        let name: String = key.get_value("DisplayName").unwrap();
        assert_eq!(name, "Ágora");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_claims_its_identity_once_and_keeps_the_first_answer() {
        assert_eq!(claim_identity(), claim_identity());
    }

    /// Sends a real notification. A build machine may have nobody to show it to, so this runs
    /// only when asked for: `cargo test -p agora-desktop -- --ignored notification_probe`.
    #[test]
    #[ignore = "sends a real notification"]
    fn notification_probe() {
        let outcome = show("You have a new message.");
        eprintln!("notification outcome: {outcome:?}");
        assert!(outcome.is_ok(), "{outcome:?}");
    }
}
