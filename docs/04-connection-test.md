# Connection test

This build answers two questions before the real client exists:

1. Does LibreChat send each user's token to the connector?
2. Can the server reach the Windows PC through a relay?

It does not access Blender, files or any other program. It does not yet check which connector is calling; that comes with the real client.

## 1. Connector

1. Create a private network named `pontway`. It needs internet access, so do not make it internal-only. Attach only LibreChat and the connector to it.
2. Deploy [`deploy/compose.example.yml`](../deploy/compose.example.yml). Do not add a domain or publish a port.
3. Attach LibreChat to the `pontway` network, keeping its existing networks.

The connector's log should show an `Endpoint ID` line.

## 2. LibreChat

Add this to `librechat.yaml`, merging with existing sections, and restart LibreChat:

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
        description: "Token shown by PontWay on your computer."
```

If `mcpSettings.allowedDomains` is already in use, add `http://pontway-connector:8080` to it as well.

## 3. Windows

1. Download `pontway.exe` and `SHA256SUMS` from the release.
2. In PowerShell, run `Get-FileHash .\pontway.exe` and compare the result with `SHA256SUMS`, ignoring upper and lower case. If they differ, do not open the file.
3. Open the file. It is unsigned, so Windows may show a warning.
4. Copy the token it shows and leave the window open. The token changes each time the program starts.

## 4. Test

1. In LibreChat, open the settings of the `pontway` MCP server, paste the token and connect. Paste it only in that field, never in a chat message.
2. Ask: "Use pontway_check to test the connection to my computer."
3. Close the PontWay window and ask again.

| Situation | Expected answer |
|---|---|
| Window open | `Link token received: yes. Computer reached: yes. Path: relay.` and the times |
| Window closed | `Computer reached: no`, within 10 seconds |

Do not share the token. It stops working when the window is closed.
