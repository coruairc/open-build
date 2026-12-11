//! Layer-2 stream transforms: turn raw HTTP chunk streams into [`SamplingEvent`](crate::events::SamplingEvent) streams.
//!
//! Each backend has its own transform because the raw chunk types differ.
//! Dispatch lives in [`actor::request_task`](crate::actor::request_task).

pub mod chat_completions;
pub mod collect;
pub mod decode;
pub mod messages;
pub mod responses;

pub use chat_completions::stream_chat_completions;
pub use collect::collect_response;
pub use decode::ResponsesStreamItem;
pub use messages::stream_messages;
pub use responses::stream_responses;
