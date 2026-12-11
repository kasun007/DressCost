//! Sending a file with the system's Share menu (WhatsApp, Mail, AirDrop…).

use std::path::Path;
use tauri::WebviewWindow;

/// What to do with an exported file once it is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    /// Open the Share menu (WhatsApp, Mail, AirDrop…).
    Send,
    /// Show it in Finder.
    Save,
    /// Open it in its app, e.g. Preview, to print it.
    Open,
    /// Send it straight with AirDrop.
    Airdrop,
}

/// Where on the window the Share menu points from, in CSS pixels from the
/// top-left of the page (the button that was clicked).
#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct Anchor {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Show the macOS Share menu for `file`, next to `anchor`.
#[cfg(target_os = "macos")]
pub fn show(window: &WebviewWindow, file: &Path, anchor: Anchor) -> Result<(), String> {
    use objc2::rc::Retained;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSSharingServicePicker, NSView};
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL};
    use std::cell::RefCell;

    thread_local! {
        // Keeps the open picker alive until the next one replaces it.
        static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> = const { RefCell::new(None) };
    }

    // The window's content view, passed as an address so it can cross threads.
    let view = window.ns_view().map_err(|e| e.to_string())? as usize;
    let path = file.to_string_lossy().into_owned();

    window
        .run_on_main_thread(move || {
            let Some(mtm) = MainThreadMarker::new() else { return };
            // SAFETY: Tauri's `ns_view` is the window's live NSView, used on the main thread.
            let view: &NSView = unsafe { &*(view as *const NSView) };

            let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
            let items = NSArray::from_retained_slice(&[Retained::into_super(Retained::into_super(url))]);
            // SAFETY: a file URL is one of the item types the picker accepts.
            let picker = unsafe { NSSharingServicePicker::initWithItems(mtm.alloc(), &items) };

            // Web pages measure from the top; AppKit views usually from the bottom.
            let bounds = view.bounds();
            let y = if view.isFlipped() { anchor.y } else { bounds.size.height - anchor.y - anchor.height };
            let rect = NSRect::new(NSPoint::new(anchor.x, y), NSSize::new(anchor.width, anchor.height));

            picker.showRelativeToRect_ofView_preferredEdge(rect, view, NSRectEdge::MinY);
            PICKER.with(|slot| *slot.borrow_mut() = Some(picker));
        })
        .map_err(|e| e.to_string())
}

/// Send `file` with AirDrop: macOS opens its AirDrop window to pick a
/// nearby Mac, iPhone or iPad.
#[cfg(target_os = "macos")]
pub fn airdrop(window: &WebviewWindow, file: &Path) -> Result<(), String> {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSSharingService, NSSharingServiceNameSendViaAirDrop};
    use objc2_foundation::{NSArray, NSString, NSURL};

    let path = file.to_string_lossy().into_owned();
    let (sender, receiver) = std::sync::mpsc::channel();

    window
        .run_on_main_thread(move || {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
            let items = NSArray::from_retained_slice(&[Retained::into_super(Retained::into_super(url))]);
            // SAFETY: the AirDrop service name is a constant provided by AppKit.
            let service = unsafe { NSSharingService::sharingServiceNamed(NSSharingServiceNameSendViaAirDrop) };
            let sent = match service {
                // SAFETY: a file URL is one of the item types AirDrop accepts.
                Some(service) if unsafe { service.canPerformWithItems(Some(&items)) } => {
                    unsafe { service.performWithItems(&items) };
                    Ok(())
                }
                _ => Err("AirDrop isn't available. Turn on Wi-Fi and Bluetooth, then try again.".to_string()),
            };
            let _ = sender.send(sent);
        })
        .map_err(|e| e.to_string())?;

    receiver.recv().map_err(|e| e.to_string())?
}

/// Other systems have no AirDrop; show the file in the file manager instead.
#[cfg(not(target_os = "macos"))]
pub fn airdrop(_window: &WebviewWindow, file: &Path) -> Result<(), String> {
    reveal(file)
}

/// Other systems have no Share menu here; show the file in the file manager instead.
#[cfg(not(target_os = "macos"))]
pub fn show(_window: &WebviewWindow, file: &Path, _anchor: Anchor) -> Result<(), String> {
    reveal(file)
}

/// Open the file in its default app (Preview for a PDF), e.g. to print it.
pub fn open(file: &Path) -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]).arg(file);
        c
    } else {
        std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" })
    };
    if !cfg!(target_os = "windows") {
        command.arg(file);
    }
    command.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Show the file in Finder (or the file manager).
pub fn reveal(file: &Path) -> Result<(), String> {
    let mut command = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(file);
        c
    } else if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("explorer");
        c.arg(format!("/select,{}", file.display()));
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(file.parent().unwrap_or(file));
        c
    };
    command.spawn().map(|_| ()).map_err(|e| e.to_string())
}
