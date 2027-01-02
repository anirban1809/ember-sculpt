//! The Ember Model engine.
//!
//! Everything that is not "drawing pixels" or "showing buttons" lives here:
//! the model, the tools, undo, the camera and the file format. The Mac app and
//! the web app both call this same code, so they always behave the same way.

// The lint tool prefers shorter forms here. The longer ones are easier to read.
#![allow(clippy::needless_range_loop, clippy::manual_is_multiple_of)]

pub mod app;
pub mod camera;
pub mod commands;
pub mod document;
pub mod edit;
pub mod exchange;
pub mod files;
pub mod gizmo;
pub mod grid;
pub mod interface;
pub mod mesh;
pub mod render;
pub mod scene_colors;
pub mod sculpt;
pub mod shapes;
pub mod state;
pub mod unwrap;
pub mod vector;
pub mod voxel;
