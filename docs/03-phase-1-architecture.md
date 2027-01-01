# Phase 1 architecture

**Status:** proposal for detailed review · **Revision:** 1 · **Date:** 2027-01-01

Nothing here has been tested. The requirements are in [Phase 1 requirements](02-phase-1-requirements.md).

## Overview

```text
 Server                                            Windows PC
+------------------------------------+            +-----------------------------------+
| LibreChat ---HTTP---> Connector    |===Iroh===> | PontWay client (Rust)             |
|           private     (container)  | encrypted  |   |-- checks connector + token    |
|           network                  | direct or  |   |-- checks allowed tools        |
+------------------------------------+ relay      |   `-stdio-> mcp-for-blender       |
                                                  |                `--> Blender       |
                                                  +-----------------------------------+
```

## Proposed choices

| Topic | Proposal | Reason |
|---|---|---|
| Language | Rust for connector and client | One protocol implementation; native Iroh; a single Windows file |
| MCP library | `rmcp`, the official Rust SDK | Supports 2026-07-28 and earlier revisions, as client and server |
| Transport | `iroh`, same pinned version on both sides | Addresses machines by key; encrypted; direct path with relay fallback |
| Relays | Iroh public relays, for tests only | No infrastructure needed; they are rate-limited |
| Blender integration | `mcp-for-blender` as a separate process | It is GPL-3.0-or-later; its code must not be copied into this repository |

Versions seen on 2027-01-01: `rmcp` 3.17.1 (needs Rust 1.88), `iroh` 1.7.0 (needs Rust 1.91), `mcp-for-blender` 2.7.1. Check again before pinning.

## Identity and pairing

Each side has its own Iroh key pair. The public part is its endpoint ID.

1. The connector creates its key on first start, stores it in a volume and prints its **endpoint ID**, which is not secret.
2. On the PC, the owner runs a command such as `pontway pair <connector-endpoint-id>`.
3. The client creates a random 256-bit secret, stores **only its hash** together with the connector's endpoint ID, and prints a **link token** once: `pw1.<client-endpoint-id>.<secret>`.
4. The user pastes the token into LibreChat, in a field stored per user.

On each call the connector reads the token, connects to the endpoint ID in it and forwards the secret. The client checks the connector's endpoint ID, which Iroh authenticates, and the secret.

**Advantages:** the connector stores no users or tokens, and the same design supports two users in phase 2. A stolen token is useless from another connector.

**Known limit:** a compromised connector can use any token that passes through it until the owner revokes the link.

## Protocol between connector and client

- Own protocol identifier (ALPN), for example `pontway/0`.
- One stream per operation: list tools or call a tool.
- Length-limited JSON messages with version, secret, operation, arguments and deadline.
- Structured errors: `unauthorized`, `tool_not_allowed`, `app_unavailable`, `timeout`, `internal`.
- The client is a real MCP client of the Blender server. It does not forward raw bytes, so each side can speak a different MCP revision.

Size limits, retries and concurrency are to be defined in the detailed review. A call must not be retried automatically once it may have started.

## LibreChat configuration

Illustrative; check it against the current LibreChat documentation.

```yaml
mcpSettings:
  allowedAddresses:
    - "pontway-connector:8080"
mcpServers:
  pontway:
    type: streamable-http
    url: "http://pontway-connector:8080/mcp"
    startup: false
    requiresOAuth: false
    headers:
      Authorization: "Bearer {{PONTWAY_TOKEN}}"
    customUserVars:
      PONTWAY_TOKEN:
        title: "PontWay link token"
        description: "Token shown by the PontWay client on your computer."
```

`allowedAddresses` is required because the connector has a private address. `protocol: auto` enables the 2026-07-28 revision and needs LibreChat 0.9.0 or newer.

## Client configuration

```toml
[blender]
command = "uvx"
args = ["mcp-for-blender==2.7.1"]
env = { DISABLE_TELEMETRY = "true", BLENDER_MCP_SAFE_MODE = "1" }
allow_tools = ["get_scene_info"]
```

Safe mode is an extra layer, not a sandbox. The barrier is `allow_tools`, checked by the client.

## Deployment

- **Connector:** image on GitHub Container Registry, one volume for its key, no public domain and no published port. It needs outbound internet access, so its network cannot be an internal-only one.
- **Network:** a dedicated private network shared only with LibreChat. A network common to every application on the server would let other containers reach the connector.
- **Windows client:** `.exe` attached to a GitHub Release. It is unsigned in phase 1, so Windows may show a warning.

## Proposed layout

```text
crates/protocol/    messages and limits shared by both sides
crates/connector/   MCP server for the assistant
crates/agent/       Windows client
deploy/             Dockerfile and compose example
docs/
.github/workflows/  tests, image and release
```

## Questions for the detailed review

1. What does `tools/list` return when the PC is off: a cached catalog, or only a status tool? LibreChat may drop a server that lists nothing.
2. Does LibreChat treat an HTTP 401 as a request for OAuth sign-in even with `requiresOAuth: false`?
3. Does the MCP library reject requests whose `Host` is the container name? If so, allow that name only.
4. How long does the first `uvx` start take, and should the client start the Blender server in advance?
5. Where does the client keep its key on Windows: a user-only file, or the Windows credential store?
6. Can any container on the network make the connector dial arbitrary endpoint IDs, and is that acceptable?
7. Is text from the scene, such as object names, treated as data? It reaches the model and may contain instructions.
