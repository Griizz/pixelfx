//! The stance acts start from (port of `poses.js`). A pose only says what differs from standing easy
//! (STAND in rig), in screen terms, px from the feet, y negative up. See the comments in poses.js for what
//! every property means.

use super::rig::Pose;
use std::sync::LazyLock;

/// `READY = { crouch: 3, fx: 11, fy: -21, bx: 9, by: -21, ffx: 7, fbx: -7 }`
pub static READY: LazyLock<Pose> = LazyLock::new(|| crate::pose! { crouch: 3, fx: 11, fy: -21, bx: 9, by: -21, ffx: 7, fbx: -7 });
