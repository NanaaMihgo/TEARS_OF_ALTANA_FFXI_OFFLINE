//! `ui`: chat log, menus, hotbar, nameplates — authored from scratch
//! (Phase 4). The exploration HUD now paints a small RGBA panel from a
//! caller-supplied font; broader retained UI layout remains unfinished.

pub mod art;
pub mod countdown;
pub mod emblem;
pub mod enemy;
pub mod field;
pub mod font;
pub mod game;
pub mod hud;
pub mod items;
pub mod journal_view;
pub mod layout;
pub mod modern;
pub mod pet;
pub mod placement;
pub mod skin;
pub mod subtitle;
pub mod title;
pub mod tracker;

/// A node in the retained UI tree. Coordinates are logical (pre-DPI).
#[derive(Debug, Default)]
pub struct UiNode {
    pub rect: [f32; 4], // x, y, w, h
    pub children: Vec<UiNode>,
}

/// Root of one frame's UI; the ui crate owns layout/paint later, the
/// renderer just consumes this tree.
#[derive(Debug, Default)]
pub struct UiRoot {
    pub root: UiNode,
}
