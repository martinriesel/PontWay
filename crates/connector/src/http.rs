//! The MCP server the assistant talks to.

use std::sync::Arc;

use axum::{
    Router,
    extract::Request,
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use pontway_protocol::LinkToken;
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::tool::Extension,
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};

use crate::link::{Links, Path, PingReport};

const MAX_BODY_BYTES: usize = 64 * 1024;

/// Builds the HTTP service. Only requests addressed to `allowed_hosts` are accepted.
pub fn router(links: Arc<Links>, allowed_hosts: Vec<String>) -> Router {
    // Stateless: the credential is read again on every request.
    let config = StreamableHttpServerConfig::default()
        .with_allowed_hosts(allowed_hosts)
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(MAX_BODY_BYTES);
    let service = StreamableHttpService::new(
        move || Ok(Connector::new(Arc::clone(&links))),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    Router::new()
        .route_service("/mcp", service)
        .layer(middleware::from_fn(require_token))
}

/// Replaces the credential header with the parsed token, or refuses the request.
async fn require_token(mut request: Request, next: Next) -> Response {
    let token = request
        .headers_mut()
        .remove(AUTHORIZATION)
        .and_then(|value| {
            value
                .to_str()
                .ok()?
                .strip_prefix("Bearer ")?
                .trim()
                .parse::<LinkToken>()
                .ok()
        });
    let Some(token) = token else {
        return (
            StatusCode::UNAUTHORIZED,
            "Missing or malformed PontWay link token.",
        )
            .into_response();
    };
    request.extensions_mut().insert(token);
    next.run(request).await
}

#[derive(Clone)]
struct Connector {
    links: Arc<Links>,
}

#[tool_router]
impl Connector {
    fn new(links: Arc<Links>) -> Self {
        Self { links }
    }

    #[tool(
        description = "Checks whether the user's computer can be reached through PontWay. \
                       Takes no arguments and does not read or change anything on the computer.",
        annotations(read_only_hint = true)
    )]
    async fn pontway_check(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResult, ErrorData> {
        let Some(token) = parts.extensions.get::<LinkToken>() else {
            return Err(ErrorData::internal_error("missing link token", None));
        };
        Ok(match self.links.ping(token).await {
            Ok(report) => {
                println!("check: ok, path {:?}", report.path);
                CallToolResult::success(vec![ContentBlock::text(describe(&report))])
            }
            Err(error) => {
                println!("check: failed, {error:?}");
                CallToolResult::error(vec![ContentBlock::text(format!(
                    "Link token received: yes. Computer reached: no. {error}"
                ))])
            }
        })
    }
}

#[tool_handler]
impl ServerHandler for Connector {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("pontway-connector", env!("CARGO_PKG_VERSION")),
        )
    }
}

fn describe(report: &PingReport) -> String {
    let path = match report.path {
        Path::Direct => "direct",
        Path::Relay => "relay",
        Path::Unknown => "unknown",
    };
    format!(
        "Link token received: yes. Computer reached: yes. Path: {path}. \
         Connection time: {} ms. Total time: {} ms.",
        report.dial.as_millis(),
        report.total.as_millis()
    )
}
