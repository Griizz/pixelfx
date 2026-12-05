//! Bakes pixelfx effects into sprite sheets on worker threads and schedules their
//! upload through an engine-supplied [`Uploader`]. Depends on no engine.
//!
//! Modules: `effect` (effect identity and bake plans), `queue` (two-lane bake queue), `budget` (adaptive upload byte cap),
//! `upload` (the `Uploader` trait and sheet pages), `stats`.

#[cfg(panic = "abort")]
compile_error!("pixelfx-baker contains effect panics with catch_unwind and needs panic = \"unwind\"");

pub mod budget;
pub mod effect;
pub mod queue;
pub mod stats;
pub mod upload;

pub use budget::{AdaptiveBudget, BudgetConfig};
pub use effect::{EffectId, Plan};
pub use queue::{Job, Lane, TwoLaneQueue};
pub use stats::Stats;
pub use upload::{
    FlushReport, LayerPixels, Page, PageLayout, Route, SetId, TextureRef, UploadError, Uploader, atlas_pages,
};
