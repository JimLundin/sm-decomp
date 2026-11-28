//! The application's parts: the X11 connection, the window, the keyboard as the pad and the
//! picture as the window's pixels. The `super-metroid` binary plays a new game with them, and
//! the `smoke` binary drives it under Xvfb.

pub mod pad;
pub mod present;
pub mod window;
pub mod x11;
