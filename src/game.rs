pub mod block;
pub mod camera;
pub mod player;
pub mod raycast;
pub mod scene;
pub mod texture_loader;

pub use block::{Block, NUM_BLOCKS};
pub use camera::Camera;
pub use player::Player;
pub use raycast::raycast;
pub use scene::Scene;
pub use texture_loader::TextureLoader;

pub const INTERACTION_DIST: f64 = 5.0;
