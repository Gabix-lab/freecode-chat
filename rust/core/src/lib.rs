//! Freecode Chat - a platformfüggetlen logika (parserek, csoportosítás,
//! gyorsítótár, beállítások, markdown). Az Android app és a gépi indító is
//! ezt használja.

pub mod api;
pub mod cache;
pub mod chat_row_builder;
pub mod choice;
pub mod events;
pub mod json;
pub mod live_stream;
pub mod markdown;
pub mod models;
pub mod prefs;
pub mod relative_time;
pub mod session_groups;
pub mod session_parser;
