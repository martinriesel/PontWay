# Phase 1 requirements: reading a Blender scene

**Status:** approved for development · **Revision:** 2 · **Date:** 2027-01-01

## Goal

A LibreChat user on a server asks what is in the Blender scene open on a Windows PC and gets the right answer, without any port of that PC being exposed to the internet.

## Scope

**In scope**

- A connector container that LibreChat uses as a single MCP server.
- A Windows client (the agent), downloaded as a file from GitHub and run by the logged-in user.
- One link between one LibreChat user and one PC, created by exchanging values by hand.
- One Blender tool: `get_scene_info`.
- Installation instructions for both parts.

**Out of scope**

- Direct connections: phase 1 uses a relay only.
- The PontWay Server, pairing codes and several computers per user.
- Changing the scene, running code, importing or downloading assets.
- Installer, automatic updates, code signing and graphical interface.
- Real or confidential scenes.

Two users at once belongs to phase 2, but the phase 1 design must not prevent it.

## Requirements

**Connector**

- R1. Serves MCP over Streamable HTTP, on the internal container network only.
- R2. Works with LibreChat's default protocol mode (`legacy`) and supports the 2026-07-28 revision.
- R3. Reads the user's credential from the request header on every request. Without one, it refuses.
- R4. Keeps its own identity across restarts and container updates.
- R5. Never writes credentials, tool arguments or results to logs.
- R6. Stays usable when the PC is off: LibreChat starts normally and the user gets a clear message.

**Windows client**

- R7. Makes outbound connections only. Opens no port reachable from other machines, does not ask the router to open one, and uses a relay only.
- R8. Accepts calls only from the paired connector **and** with a valid user credential.
- R9. Allows only the tools listed in its local configuration, and only the arguments defined for them. New tools and unknown arguments are blocked.
- R10. Runs as the logged-in user, not as a Windows service.
- R11. Starts a pinned version of the Blender MCP server, with its dependencies frozen, telemetry disabled and its safe mode on. Its log output is discarded, because it contains arguments.
- R12. Records each call locally: time, link, tool and outcome. No arguments or results.
- R13. Lets the owner revoke the link on the PC itself, with immediate effect even while the client is running.

**Distribution**

- R14. The container image and the Windows file are built by GitHub Actions from a tagged version.
- R15. The Windows download has a published SHA-256 checksum.

## Acceptance criteria

Priority is Required unless noted.

| ID | Situation and action | Expected result | Must not happen | Verification |
|---|---|---|---|---|
| AC-001 | An object with a random name is created in Blender; the user asks LibreChat to describe the scene | The answer contains that name | A Windows port reachable from the internet | Manual test in LibreChat; authorized port check |
| AC-005 | The PC is off, or Blender is closed; the user asks about the scene | A message saying which one is unavailable, within 10 seconds | LibreChat hanging or failing to start | Manual test of both cases |
| AC-007 | The connector sends `execute_blender_code` by its exact name | The **agent** refuses and records it | Any change in the scene | Automated test directly against the agent |
| AC-008 | A call arrives with a missing, wrong or revoked credential | The **agent** refuses | Any contact with the Blender MCP server | Automated test directly against the agent |
| AC-009 | A different connector uses a valid credential | The **agent** refuses | Any contact with the Blender MCP server | Automated test with two connector identities |
| AC-010 | The connector container is recreated | The link still works without pairing again | A new identity being generated | Redeploy and repeat AC-001 |
| AC-011 | The connection uses a relay | AC-001 passes; the path used is recorded as relay | A direct path being used | Automated test with a local relay; real relay in AC-001 |
| AC-013 | The connector sends an unknown, oversized or disallowed argument | The **agent** refuses and records it | Any contact with the Blender MCP server | Automated test directly against the agent |
| AC-012 | The logs of both parts are inspected after the tests | No credential, argument or result is present | — | Automated search for known test values |

## Assumptions to check first

1. LibreChat sends the value of a `customUserVars` field as a header, separately for each user.
2. `get_scene_info` works with the chosen Blender and Blender MCP server versions, used locally without PontWay.
3. The server and the PC can reach a relay over HTTPS.
4. The connector and LibreChat can share a private network on the hosting platform.
