# What PontWay is

**Status:** draft for approval · **Revision:** 4 · **Date:** 2027-01-01

Markers: **[C]** confirmed by the project owner · **[P]** proposal, not approved yet.

## 1. In one sentence

PontWay lets an AI assistant running anywhere use tools on your computers, limited to what you authorized for that assistant.

## 2. The problem

Assistants such as LibreChat usually run on a server. The useful programs and files live on an office PC, a laptop or a NAS. Three obstacles remain:

1. **Reach:** the server cannot access a computer behind a router or firewall.
2. **Repeated work:** every program has to be configured in every assistant.
3. **Permission:** connecting machines does not define who may use what.

Existing products already solve the first one. PontWay is justified by the other two.

## 3. Who it is for

Anyone who wants a remote assistant to use the MCP servers running on their computer. **[C]** The general public is the destination; the first tests will involve a few invited people. **[P]**

- **Individuals** with their own assistant who want to use the programs on their PC.
- **Companies** with several users on the same assistant, each limited to their own resources.

## 4. How a person uses it

This is the target experience. Phase 1 covers only part of it, with manual setup.

1. Install PontWay on the computer.
2. Choose what to share: a program, some tools, a folder.
3. Connect the computer to the assistant, creating a **link**.
4. Register **a single MCP server** in the assistant. Adding another computer does not require another one.
5. Chat as usual. The assistant sees only what was shared.
6. Revoke a link without affecting the others.

**Example:** from a phone, Ana asks LibreChat what is in the Blender scene open on her office PC. Bruno uses the same LibreChat but does not see Ana's computer. If a call on Bruno's behalf uses the exact name of one of Ana's tools, her PC refuses it.

## 5. How it works

```text
 Assistant             Connector              Agent                 Resource
 (e.g. LibreChat) ---> (next to the    ===>   (on the user's  --->  local MCP server,
                        assistant)             computer)            program or folder
                            \                   /
                             \                 /
                           PontWay Server (phase 3)
                      (introduces the machines to each other)

 --->  MCP call        ===>  encrypted channel, direct or through a relay
```

| Part | What it does | What it does not do |
|---|---|---|
| **Agent** | Runs on the user's computer, publishes what was shared and **decides every call** | Does not trust a call just because it came from the network |
| **Connector** | Presents a single MCP server to the assistant and carries the call to the right machine | Is not the final security barrier |
| **Server** (phase 3) | Registers machines, helps them find each other and announces revocations | Does not know, in readable form, which programs you have |
| **Relay** | Forwards encrypted data when there is no direct path | Cannot read the content |

**Path of a call:**

1. The assistant calls a tool on the connector, with the user's credential.
2. The connector identifies the link from that credential, never from something the model wrote.
3. The call travels through the encrypted channel to the agent.
4. The agent checks the credential and the permission. Without permission, it refuses.
5. The agent runs the call and returns the result. If the machine is off, the assistant gets a clear message.

## 6. Principles

1. **The destination machine decides.** Hiding a tool from the list is not enough. **[C]**
2. **Nothing is shared by default.** **[P]**
3. **Without a valid identity, the call is refused.** There is no default account. **[C]**
4. **Neutral:** works with assistants from different vendors. **[P]**
5. **Open source and self-hostable,** without depending on an official service. **[C]** The client and the connector are GPL-3.0-only. The server's license is decided in phase 3.
6. **The server knows as little as possible.** **[C]**
7. **No generic terminal:** there is no tool to run arbitrary commands. **[C]** Some local MCP servers, including the Blender one, offer a tool that runs code. It stays blocked until an explicit rule is approved (see open decisions).

## 7. What PontWay is not

- It is not a general-purpose VPN.
- It is not an assistant or an AI model.
- It is not remote access to the computer's screen.
- It does not protect against a malicious administrator of the machine itself.
- It does not prevent abuse if the connector is compromised: the connector sees the credentials and data passing through it. The design must limit that damage.

## 8. Roadmap

| Phase | Question it answers | Delivery |
|---|---|---|
| 0. Reference **[P]** | What is missing if I use only existing tools, such as Tailscale? | List of what PontWay must add |
| 1. Blender, read-only **[C]** | Can LibreChat on a server read the scene open in Blender on a PC? | Connector container and a simple Windows client |
| 2. Isolation **[P]** | Are two users on the same MCP server really separated? | One link per user, checked on the computer |
| 3. PontWay Server **[C]** | Can a person connect a computer with a code, without exchanging keys by hand? | Server container, pairing and revocation |
| 4. Blender, creation **[P]** | Can objects be created and changed with controlled risk? | Approved rule for running code |
| 5. Local folders **[P]** | Can the assistant use a shared folder, and only that one? | Reading first; reversible writing later |

**Out of the first version:** programs other than Blender, assistants other than LibreChat, macOS and Linux clients, an integration store, social login, paid plans and a full graphical interface.

## 9. How to know it worked

Phase 1 criteria are in [Phase 1 requirements](02-phase-1-requirements.md). Later phases:

| ID | Phase | Situation | Expected result | Verification |
|---|---|---|---|---|
| AC-002 | 2 | Ana and Bruno use the same MCP server | Each one lists only their own tools | Test with two users |
| AC-003 | 2 | A call from Bruno uses the exact name of one of Ana's tools | The **agent** refuses and records the refusal | Automated test directly against the agent |
| AC-004 | 2 | Ana's link is revoked on the agent | Ana's next call is refused; Bruno's works | Automated test |
| AC-006 | 5 | A file outside the shared folder is requested | The agent refuses and does not reveal the content | Automated test on Windows |

## 10. Assumptions to confirm

- People accept installing an agent on each computer.
- Per-user isolation is worth the effort compared with existing tools. Phase 0 helps answer this.
- LibreChat keeps a separate credential per user. Its documentation says so; it still has to be tested.

## 11. Decisions

**Made on 2027-01-01:**

- Audience: anyone.
- Main goal: use local MCP servers from remote assistants.
- First test: LibreChat on a server with the Blender MCP server on Windows.
- One repository for the connector, client, protocol and server.
- The PontWay Server comes in phase 3.
- The Windows client is written in Rust.
- Containers and the Windows client are published through GitHub.
- The connector is also written in Rust.
- The client and the connector are licensed under GPL-3.0-only.
- Phase 1 connects through a relay only. Direct connections come later.

**Open:**

1. **Running code in Blender:** create an exception to principle 7? Proposal: only by the owner's choice, on the computer itself, with a warning, a short time limit and a log. Does not block phase 1.
2. **Server license:** the GPL cannot forbid reselling a hosted service under another name. Choose in phase 3 between an open license with a paid trademark and a source-available license.
3. **Contributions:** define contributor terms before accepting outside code, so that the choice above stays possible.
