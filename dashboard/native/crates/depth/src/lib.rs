//! Flashboard's small 3D engine. GPUI has no WebGL, so the 3D scenes (Chat's routing
//! constellation, the Usage backdrop) are drawn as thousands of waffle dots projected in
//! software and painted with GPUI quads in one pass.
//!
//! - `domain`: the pure math. Seeded randomness that matches the design's mocks, vectors,
//!   shapes (golden-spiral globes, threads), a perspective camera, depth fog, depth order,
//!   the rotation's easing, and the frame's draw list (structs of arrays, reused every frame).
//! - `application`: the port a scene implements ([`application::Scene`]).
//! - `interface`: the GPUI side. [`interface::painter::Painter`] paints a draw list;
//!   [`interface::stage`] hosts a scene in a canvas and asks for the next frame only while
//!   the scene moves (and never with reduced motion).

pub mod application;
pub mod domain;
pub mod interface;
