//! Windows notifications (toasts) as Sokki. The installer gives Sokki's
//! Start-menu shortcut the app's id (`org.sokki.app`, `nsis/installer.nsi`
//! `SetLnkAppUserModelId`); Windows shows a toast only for an id it knows
//! that way, so a Sokki that wasn't installed (a test build) logs that the
//! toast failed instead. A click on the toast starts Sokki, and the running
//! one comes to the front (single instance).

use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

/// The app's id, as `tauri.conf.json` names it.
pub const APP_ID: &str = "org.sokki.app";

/// Shows a toast. False when Windows refused it.
pub fn notify(title: &str, body: &str) -> bool {
    match show(title, body) {
        Ok(()) => {
            log::info!("Notification shown");
            true
        }
        Err(e) => {
            log::warn!("Notification not shown: {e}");
            false
        }
    }
}

fn show(title: &str, body: &str) -> windows::core::Result<()> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(toast_xml(title, body)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
}

/// The toast's XML: a title line and a body.
fn toast_xml(title: &str, body: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    )
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Gives this process the app's id, so its toasts and taskbar button belong
/// to the installed Sokki. Once, at start.
pub fn set_app_id() {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    // SAFETY: plain call with a valid wide string.
    if let Err(e) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID)) } {
        log::warn!("Setting the app id failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::toast_xml;

    #[test]
    fn text_is_escaped() {
        assert_eq!(
            toast_xml("A & B", "<x> \"y\" 'z'"),
            "<toast><visual><binding template=\"ToastGeneric\"><text>A &amp; B</text><text>&lt;x&gt; &quot;y&quot; &apos;z&apos;</text></binding></visual></toast>"
        );
    }

    #[test]
    fn a_toast_document_loads() {
        let doc = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
        doc.LoadXml(&windows::core::HSTRING::from(toast_xml("Sokki", "Test")))
            .unwrap();
    }
}
