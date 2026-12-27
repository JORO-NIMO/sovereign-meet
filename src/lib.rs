//! Sovereign Meet transitional components. The legacy application is isolated
//! from the PostgreSQL identity boundary and is not approved for deployment.

pub mod auth;
pub mod consensus;
mod credentials;
pub mod engine;
pub mod error;
pub mod http;
#[cfg(feature = "identity")]
pub mod identity;
pub mod livekit;
pub mod media;
#[cfg(feature = "identity")]
pub mod meetings;
pub mod net;
pub mod openapi;
pub mod peer;
pub mod protocol;
pub mod recorder;
#[cfg(feature = "session-api")]
pub mod session_api;
pub mod sfu;
pub mod smtp;

pub use auth::{AuthRegistry, UserAccount};
pub use consensus::{ConsentState, RecordingType};
pub use engine::{EngineCallbacks, EngineConfig, GrafanaEngine};
pub use error::{GrafanaError, GrafanaResult};
pub use media::{AudioFrame, PresentationEvent, TrackType, VideoFrame};
pub use peer::PeerInfo;
pub use sfu::StatelessSfuRelay;
pub use smtp::{SmtpClient, SmtpConfig};

pub const VERSION: &str = "1.2.1";
