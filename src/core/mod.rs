//! Pure Rust core layer — zero Tauri/WebView dependencies.

pub use git2::{BranchType, DiffDelta, DiffOptions, Oid, Repository, Sort, Status, StatusOptions};
pub use lettre::message::header::ContentType;
pub use lettre::transport::smtp::authentication::Credentials;
pub use lettre::{Message, SmtpTransport, Transport};
pub use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
pub use std::os::windows::process::CommandExt;
pub use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io::{self, Read, Write},
    net::TcpStream,
    path::Path,
    process::Command,
    sync::Mutex,
    time::Duration,
};

#[cfg(target_os = "windows")]
pub const CREATE_NO_WINDOW: u32 = 0x08000000;

pub mod ai;
pub mod branches;
pub mod commit;
pub mod diff_engine;
pub mod editor;
pub mod format;
pub mod git_util;
pub mod github;
pub mod graph;
pub mod http;
pub mod merge;
pub mod models;
pub mod query;
pub mod repo;
pub mod search;
pub mod secrets;
pub mod settings;
pub mod sync;
pub mod system;
#[cfg(test)]
mod tests;
pub mod ui_state;
pub mod update;

pub use ai::*;
pub use branches::*;
pub use commit::*;
pub use editor::*;
pub use git_util::*;
pub use github::*;
pub use http::*;
pub use merge::*;
pub use models::*;
pub use repo::*;
pub use search::*;
pub use secrets::*;
pub use settings::*;
pub use sync::*;
pub use system::*;
pub use ui_state::*;
pub use update::*;
