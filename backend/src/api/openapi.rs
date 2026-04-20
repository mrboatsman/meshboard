//! OpenAPI specification for the bot-facing `/api/v1/*` surface.
//!
//! The internal UI routes intentionally stay out of the spec — they change
//! shape with the dashboard and are not a bot contract. Serving this keeps
//! external integrations honest about what they depend on.

use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::api::types::{
    ChannelsEnvelope, MessagesEnvelope, NodesEnvelope, SendEnvelope,
};
use crate::api::v1::{SendRequest, SendResponse};
use crate::models::{ChannelInfo, Message, Node};

pub struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.as_mut().expect("components registered");
        components.add_security_scheme(
            "bearerAuth",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("API token (mb_…)")
                    .description(Some(
                        "Bearer token issued from the settings page. Obtain one via \
                         `POST /api/tokens` (admin UI) and pass it here.",
                    ))
                    .build(),
            ),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Meshboard Bot API",
        version = env!("CARGO_PKG_VERSION"),
        description = "Token-authenticated endpoints for external bots and integrations. \
                       The internal dashboard routes are intentionally omitted.",
    ),
    paths(
        crate::api::v1::send_message,
        crate::api::v1::get_messages,
        crate::api::v1::get_channels,
        crate::api::v1::get_nodes,
    ),
    components(schemas(
        Message,
        Node,
        ChannelInfo,
        SendRequest,
        SendResponse,
        MessagesEnvelope,
        NodesEnvelope,
        ChannelsEnvelope,
        SendEnvelope,
    )),
    tags(
        (name = "bot", description = "Endpoints for external bots and integrations.")
    ),
    modifiers(&SecurityAddon),
)]
pub struct ApiDoc;
