//! Native window helpers for the popup window (browser downloads while Falcon is in the tray)
//! and for the tray menu's theme. Windows only; elsewhere they do nothing.

/// Sizes the Falcon window so its content area is `width` x `height` logical pixels, using the
/// DPI of the monitor it lands on. `center_on_cursor` centers it on the monitor under the mouse
/// (where the browser is); otherwise the window keeps its place and only grows or shrinks, staying
/// on screen. `offscreen` parks it out of sight (used while the popup measures itself).
#[flutter_rust_bridge::frb(sync)]
pub fn popup_place(width: f64, height: f64, center_on_cursor: bool, offscreen: bool) -> bool {
    imp::place(width, height, center_on_cursor, offscreen)
}

/// The work area (screen minus taskbar) of the monitor under the mouse, in logical pixels, less room
/// for the window's title bar: the most a popup may take.
#[flutter_rust_bridge::frb(sync)]
pub fn popup_work_area() -> Vec<f64> {
    imp::work_area()
}

/// Brings the Falcon window to the front and gives it the keyboard.
#[flutter_rust_bridge::frb(sync)]
pub fn bring_to_front() -> bool {
    imp::front()
}

/// The theme of native menus (the tray menu): 0 follows Windows, 1 dark, 2 light.
#[flutter_rust_bridge::frb(sync)]
pub fn set_menu_theme(mode: i32) -> bool {
    imp::menu_theme(mode)
}

/// For tests: [visible 0/1, x, y, width, height] of the Falcon window in physical pixels.
#[flutter_rust_bridge::frb(sync)]
pub fn window_info() -> Vec<i32> {
    imp::info()
}

use crate::winutil as imp;
