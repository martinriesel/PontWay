# Phase 1 architecture

**Status:** approved design · **Revision:** 2 · **Date:** 2027-01-01

The dependency behavior described here was read in source code; the complete path has not been tested on real machines yet. The requirements are in [Phase 1 requirements](02-phase-1-requirements.md).

## Overview

```text
 Server                                            Windows PC
+------------------------------------+            +-----------------------------------+
| LibreChat ---HTTP---> Connector    |===Iroh===> | PontWay client (Rust)             |
|           private     (container)  | encrypted  |   |-- checks connector + token    |
|           network                  | relay only |   |-- checks allowed tools        |
+------------------------------------+            |   `-stdio-> mcp-for-blender       |
                                                  |                `--> Blender       |
                                                  +-----------------------------------+
```

## Choices

| Topic | Choice | Reason |
|---|---|---|
| Language | Rust for connector and client | One protocol implementation; native Iroh; a single Windows file |
| MCP library | `rmcp`, the official Rust SDK | Supports 2026-07-28 and earlier revisions, as client and server |
| Transport | `iroh`, same pinned version on both sides | Addresses machines by key; encrypted. IP transports and router port mapping are off, so the PC opens no port and does not reveal its address |
| Relays | Iroh public relays, for tests only | No infrastructure needed; they are rate-limited |
| Blender integration | `mcp-for-blender` as a separate process | It is GPL-3.0-or-later; its code must not be copied into this repository |

Versions seen on 2027-01-01: `rmcp` 3.17.1 (needs Rust 1.88), `iroh` 1.7.0 (needs Rust 1.91), `mcp-for-blender` 2.7.1. Check again before pinning.

## Identity and pairing

Each side has its own Iroh key pair. The public part is its endpoint ID.

1. The connector creates its key on first start, stores it in a volume and prints its **endpoint ID**, which is not secret.
2. On the PC, the owner runs a command such as `pontway pair <connector-endpoint-id>`.
3. The client creates a random 256-bit secret, stores **only its hash** together with the connector's endpoint ID, and prints a **link token** once: `pw1.<client-endpoint-id>.<secret>`.
4. The user pastes the token into LibreChat, in a field stored per user.

In the token, both parts are 64 lowercase hex digits. Pairing again invalidates the previous token.

On each call the connector reads the token, connects to the endpoint ID in it and forwards the secret. The client checks the connector's endpoint ID, which Iroh authenticates, and the secret.

**Advantages:** the connector stores no users or tokens, and the same design supports two users in phase 2. A stolen token is useless from another connector.

**Known limit:** a compromised connector can use any token that passes through it until the owner revokes the link.

## Protocol between connector and client

- Protocol identifier (ALPN): `pontway/0`.
- One connection and one stream per call. The connection is never reused and a call is never retried.
- JSON messages with version, secret and operation. Unknown fields are rejected. Limits: 16 KiB per request, 256 KiB per response.
- Structured errors with fixed texts, never content from the call.
- There is no "list tools" operation. In phase 1 the connector announces a fixed definition of `get_scene_info`, so the list works with the PC off. The client still decides every call.
- The client is a real MCP client of the Blender server. It does not forward raw bytes, so each side can speak a different MCP revision.

**Time limits:** 6 s to reach the PC and 3 s for it to report that Blender is closed, within the 10 s of AC-005. Once Blender answers, a call may take up to 20 s.

**What the client checks, in order:** connector identity, secret (read again on every call, so revocation is immediate), tool name, argument schema, and whether Blender's local port answers. The Blender server reports its own failures as ordinary text, so the client also recognizes those.

**Arguments allowed for `get_scene_info`:** `query`, `root`, `limit` and `fields`, with size limits. `settings` is not allowed because it returns the file's full path; `topology` and `weights` are not allowed because they can freeze Blender in large scenes.

**Blender process:** started with an absolute path, a minimal environment and an explicit local address. After a timeout the client restarts it, because a stuck call blocks the following ones for up to 180 s.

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
args = ["--exclude-newer", "2026-12-30", "mcp-for-blender==2.7.1"]
env = { DISABLE_TELEMETRY = "true", BLENDER_MCP_SAFE_MODE = "1" }
allow_tools = ["get_scene_info"]
```

Safe mode is an extra layer, not a sandbox. The barrier is `allow_tools`, checked by the client.

## Deployment

- **Connector:** image on GitHub Container Registry, one volume for its key, no public domain and no published port. It needs outbound internet access, so its network cannot be an internal-only one.
- **Network:** a dedicated private network shared only with LibreChat. A network common to every application on the server would let other containers reach the connector.
- **Windows client:** `.exe` attached to a GitHub Release. It is unsigned in phase 1, so Windows may show a warning.

## Layout

```text
crates/protocol/    messages and limits shared by both sides
crates/connector/   MCP server for the assistant
crates/agent/       Windows client
deploy/             Dockerfile and compose example
docs/
.github/workflows/  tests, image and release
```

## Answers from the detailed review

1. **`tools/list` with the PC off:** a fixed list in the connector.
2. **HTTP 401 and OAuth:** with `requiresOAuth: false`, LibreChat 0.9.0 treats it as an authentication failure and does not start a sign-in.
3. **`Host` check:** the MCP library accepts only loopback names by default. The connector allows only the configured name.
4. **First `uvx` start:** not measured yet. The client starts the Blender server in advance.
5. **Client key on Windows:** a file in the user's own application data folder. Programs running as the same user can read it.
6. **Dialing arbitrary endpoint IDs:** possible for any container on the connector's network. Accepted, with a dedicated network, a limit of simultaneous calls and short time limits.
7. **Text from the scene:** returned as data, limited in size and never logged. It can still try to influence the model.

## Known limits

- The Blender add-on accepts commands from any program on the PC, without a password. PontWay neither causes nor fixes this.
- A compromised connector or assistant can use a token that passes through it until the link is revoked.
- Iroh's public relays and lookup service see endpoint IDs, traffic volume and the IP addresses of both sides, but not the content.
