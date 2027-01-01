//! The whole path: HTTP request, connector, local test relay, client.

// The setting in clippy.toml covers test functions, but not the helpers in this file.
#![allow(clippy::unwrap_used)]

use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, Response},
};
use iroh::{
    Endpoint, RelayMap, RelayMode, SecretKey, address_lookup::memory::MemoryLookup,
    endpoint::presets, test_utils::run_relay_server, tls::CaTlsConfig,
};
use pontway_connector::{
    http,
    link::{LinkError, Links},
};
use pontway_protocol::{ALPN, LinkToken, Operation, Request as LinkRequest, Secret};
use serde_json::{Value, json};
use tower::ServiceExt;

const HOST: &str = "pontway-connector";

async fn endpoint(relays: &RelayMap, lookup: &MemoryLookup) -> Endpoint {
    Endpoint::builder(presets::Minimal)
        .clear_ip_transports()
        .relay_mode(RelayMode::Custom(relays.clone()))
        .ca_tls_config(CaTlsConfig::insecure_skip_verify())
        .address_lookup(lookup.clone())
        .transport_config(pontway_agent::transport_config())
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .unwrap()
}

async fn start_connector(relays: &RelayMap, lookup: &MemoryLookup) -> Router {
    let links = Arc::new(Links::new(endpoint(relays, lookup).await));
    http::router(links, vec![HOST.to_owned()])
}

async fn start_client(relays: &RelayMap, lookup: &MemoryLookup) -> LinkToken {
    let endpoint = endpoint(relays, lookup).await;
    tokio::time::timeout(Duration::from_secs(10), endpoint.online())
        .await
        .unwrap();
    lookup.add_endpoint_info(endpoint.addr());
    let secret = Secret::generate();
    let token = LinkToken {
        endpoint_id: endpoint.id(),
        secret: secret.clone(),
    };
    tokio::spawn(async move {
        pontway_agent::serve(&endpoint, secret.hash(), |_| {}, std::future::pending()).await;
    });
    token
}

async fn post(app: &Router, host: &str, token: Option<&str>, body: Value) -> Response<Body> {
    let request = Request::post("/mcp")
        .header("host", host)
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json");
    let request = match token {
        Some(token) => request.header("authorization", format!("Bearer {token}")),
        None => request,
    };
    let request = request.body(Body::from(body.to_string())).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

async fn read_json(response: Response<Body>) -> Value {
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn rpc(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
}

async fn check(app: &Router, token: &LinkToken) -> (bool, String) {
    let body = rpc(
        "tools/call",
        json!({"name": "pontway_check", "arguments": {}}),
    );
    let answer: Value = read_json(post(app, HOST, Some(&token.expose()), body).await).await;
    let result = &answer["result"];
    (
        result["isError"].as_bool().unwrap_or(false),
        result["content"][0]["text"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn a_check_reaches_the_client_through_the_relay() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let app = start_connector(&relays, &lookup).await;
    let token = start_client(&relays, &lookup).await;

    let (is_error, text) = check(&app, &token).await;

    assert!(!is_error, "{text}");
    assert!(text.contains("Path: relay"), "{text}");
}

#[tokio::test]
async fn a_wrong_secret_is_refused_by_the_client() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let app = start_connector(&relays, &lookup).await;
    let token = LinkToken {
        secret: Secret::generate(),
        ..start_client(&relays, &lookup).await
    };

    let (is_error, text) = check(&app, &token).await;

    assert!(is_error);
    assert!(text.contains("refused this link token"), "{text}");
}

#[tokio::test]
async fn an_absent_computer_is_reported_within_ten_seconds() {
    let (relays, relay_url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let app = start_connector(&relays, &lookup).await;
    let absent = SecretKey::generate().public();
    lookup.add_endpoint_info(iroh::EndpointAddr::new(absent).with_relay_url(relay_url));
    let token = LinkToken {
        endpoint_id: absent,
        secret: Secret::generate(),
    };

    let (is_error, text) = tokio::time::timeout(Duration::from_secs(10), check(&app, &token))
        .await
        .unwrap();

    assert!(is_error);
    assert!(text.contains("computer is unavailable"), "{text}");
}

#[tokio::test]
async fn requests_without_a_usable_token_are_refused() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let app = start_connector(&relays, &MemoryLookup::new()).await;

    for token in [None, Some("{{PONTWAY_TOKEN}}"), Some("")] {
        let response = post(&app, HOST, token, rpc("tools/list", json!({}))).await;
        assert_eq!(response.status(), 401, "{token:?}");
        // This header would make some clients start an OAuth sign-in.
        assert!(!response.headers().contains_key("www-authenticate"));
    }
}

#[tokio::test]
async fn only_the_configured_host_is_served() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let app = start_connector(&relays, &lookup).await;
    let token = LinkToken {
        endpoint_id: SecretKey::generate().public(),
        secret: Secret::generate(),
    }
    .expose();
    let list = || rpc("tools/list", json!({}));

    let accepted = post(&app, &format!("{HOST}:8080"), Some(&token), list()).await;
    let refused = post(&app, "evil.example", Some(&token), list()).await;

    assert_eq!(accepted.status(), 200);
    assert_eq!(refused.status(), 403);
}

#[tokio::test]
async fn a_legacy_client_can_initialize_and_list_with_the_computer_off() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let app = start_connector(&relays, &MemoryLookup::new()).await;
    let token = LinkToken {
        endpoint_id: SecretKey::generate().public(),
        secret: Secret::generate(),
    }
    .expose();
    let hello = json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}
    });

    let initialized: Value =
        read_json(post(&app, HOST, Some(&token), rpc("initialize", hello)).await).await;
    let listed: Value =
        read_json(post(&app, HOST, Some(&token), rpc("tools/list", json!({}))).await).await;

    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "pontway-connector"
    );
    assert_eq!(listed["result"]["tools"][0]["name"], "pontway_check");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_computer_that_never_answers_is_reported_as_unavailable() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let links = Links::new(endpoint(&relays, &lookup).await);
    let silent = endpoint(&relays, &lookup).await;
    silent.online().await;
    lookup.add_endpoint_info(silent.addr());
    let token = LinkToken {
        endpoint_id: silent.id(),
        secret: Secret::generate(),
    };
    tokio::spawn(async move {
        let _connection = silent.accept().await.unwrap().await.unwrap();
        std::future::pending::<()>().await;
    });
    let started = Instant::now();

    let error = links.ping(&token).await.unwrap_err();

    assert_eq!(error, LinkError::Unavailable);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn calls_beyond_the_limit_are_refused_and_slots_are_released() {
    let (relays, relay_url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let links = Arc::new(Links::new(endpoint(&relays, &lookup).await));
    let absent = SecretKey::generate().public();
    lookup.add_endpoint_info(iroh::EndpointAddr::new(absent).with_relay_url(relay_url));
    let token = LinkToken {
        endpoint_id: absent,
        secret: Secret::generate(),
    };
    let waiting: Vec<_> = (0..16)
        .map(|_| {
            let (links, token) = (Arc::clone(&links), token.clone());
            tokio::spawn(async move { links.ping(&token).await.unwrap_err() })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(200)).await;

    assert_eq!(links.ping(&token).await.unwrap_err(), LinkError::Busy);
    for call in waiting {
        assert_eq!(call.await.unwrap(), LinkError::Unavailable);
    }

    let present = start_client(&relays, &lookup).await;
    assert!(links.ping(&present).await.is_ok());
}

#[tokio::test]
async fn a_refusal_is_reported_even_if_the_caller_never_closes() {
    let (relays, _url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let client = endpoint(&relays, &lookup).await;
    client.online().await;
    lookup.add_endpoint_info(client.addr());
    let client_id = client.id();
    let (report, outcomes) = mpsc::channel();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(async move {
        let report = move |outcome| report.send(outcome).unwrap();
        pontway_agent::serve(&client, Secret::generate().hash(), report, async {
            let _ = stopped.await;
        })
        .await;
    });

    let caller = endpoint(&relays, &lookup).await;
    let connection = caller.connect(client_id, ALPN).await.unwrap();
    let (mut send, _recv) = connection.open_bi().await.unwrap();
    let request = LinkRequest::new(Secret::generate(), Operation::Ping);
    send.write_all(&request.encode().unwrap()).await.unwrap();
    send.finish().unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;

    assert_eq!(outcomes.try_recv().unwrap(), "refused: wrong token");
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(1), serving)
        .await
        .expect("serve must stop on shutdown")
        .unwrap();
}
