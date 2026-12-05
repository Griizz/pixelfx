//! Bakes pixelfx effects into sprite sheets on worker threads and schedules their
//! upload through an engine-supplied [`Uploader`]. Depends on no engine.
//!
//! Modules: `effect` (effect identity, bake plans and errors), `look` (looks rounded to their steps, cache keys),
//! `cache` (entries, pins, LRU eviction), `queue` (two-lane bake queue), `budget` (adaptive upload byte cap),
//! `upload` (the `Uploader` trait and sheet pages), `baker` (worker threads and the per-game-frame tick), `stats`.

#[cfg(panic = "abort")]
compile_error!("pixelfx-baker contains effect panics with catch_unwind and needs panic = \"unwind\"");

pub mod baker;
pub mod budget;
pub mod cache;
pub mod effect;
pub mod look;
pub mod queue;
pub mod stats;
pub mod upload;

pub use baker::{Baker, BakerConfig, TickReport};
pub use budget::{AdaptiveBudget, BudgetConfig};
pub use cache::{Cache, Entry, State};
pub use effect::{BakeError, EffectId, Plan, plan, start};
pub use look::{CacheKey, EffectLook, LookValue, RampLevels, Shape, step, take_warnings};
pub use queue::{Job, Lane, TwoLaneQueue};
pub use stats::Stats;
pub use upload::{
    FlushReport, LayerPixels, Page, PageLayout, Route, SetId, TextureRef, UploadError, Uploader, atlas_pages,
};
