//! pixelfx Studio: the headless core (effect model, controls, preview runner, omp RPC client).

pub mod rpc;
pub mod catalog;
pub mod chat;
pub mod edit;
pub mod effects_list;
pub mod editor;
pub mod fitbox;
pub mod controls;
pub mod create;
pub mod describe;
pub mod helpers;
pub mod history;
pub mod host_bridge;
pub mod host_tools;
pub mod jsonspan;
pub mod knobs;
pub mod layout_file;
pub mod model;
pub mod playback;
pub mod preview;
pub mod project;
pub mod projects;
pub mod protocol;
pub mod rewrite;
pub mod scan;
pub mod script;
pub mod session;
pub mod sessions;
pub mod state;
pub mod store;
pub mod supervisor;
#[cfg(test)]
mod testutil;
pub mod textdiff;
pub mod turn;
pub mod users_tree;
pub mod view;
pub mod watch;

#[cfg(feature = "gui")]
pub mod ui;
