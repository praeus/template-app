//! Core services for apps built from this template.
//!
//! Everything is reached through the [`Manager`] trait, which hands out three
//! sub-managers:
//!
//! * [`DBManager`]: JSON entities validated against JSON Schemas, stored in
//!   libSQL/SQLite, with paginated listing and FTS5 full-text search.
//! * [`LLMManager`]: prompt a local llama.cpp model, whole or streamed.
//! * [`TranscriptionManager`]: speech to text with sherpa-onnx + SenseVoice.
//!
//! Each trait has a local implementation today ([`LocalManager`] wires them
//! together) and is object safe, so a client implementation that talks to a
//! remote service can be dropped in later without touching callers.

pub mod db;
pub mod error;
pub mod llm;
pub mod manager;
pub mod models;
pub mod transcription;

pub use db::{
    DBManager, Entity, FieldFilter, FilterOp, ListQuery, LocalDBManager, Page, SearchHit, Sort,
    SortDirection, SortKey,
};
pub use error::{Error, Result};
pub use llm::{GenerateOptions, LLMManager, TokenStream};
pub use manager::{LocalManager, Manager, ManagerConfig};
pub use models::{ModelFile, ModelStatus};
pub use transcription::{AudioClip, Transcript, TranscriptionManager};
