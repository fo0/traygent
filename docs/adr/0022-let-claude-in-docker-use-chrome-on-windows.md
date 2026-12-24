# ADR-0022: Let Claude in Docker Use Chrome on Windows

- **Status:** Accepted
- **Date:** 2026-12-24
- **Decider(s):** owner (feature and its risk), agent (the rest)
- **Tags:** docker, launch, security, updates
- **Supersedes:** in part [ADR-0020](0020-automatic-app-updates.md): a session connected to Chrome holds an automatic install back

## Context

A Claude Code session in Docker has no browser. The Playwright MCP server of the user's configuration starts in the container, finds no Chrome there, and one installed in the container would not have the user's sign-ins (#235). The Playwright extension lets a server on Windows control the user's own Chrome.

The container must not get more than that. It runs repository code, it can write the user's Claude configuration (ADR-0011, ADR-0021), and the Playwright server can run code, read and write files and choose its working folder through its tools.

Measured: Docker Desktop delivers a connection to `host.docker.internal:<port>` to a listener on the Windows loopback address; the peer shows as `127.0.0.1`. The server ends by itself once its input closes. A page cannot lead Chrome to `file://` or to a page of the extension: a redirect, a new window and a changed address were all refused.

## Decision

We will let the running app start the Playwright server on Windows for a Docker session of Claude Code and pass a filtered MCP connection through (`src-tauri/src/chrome_bridge.rs`), behind the switch `settings.docker.chrome`, off by default.

- **Listener and ticket.** One listener on `127.0.0.1` with a port the system picks, opened by the first start that needs it. Each such start gets a random 128-bit token from the system's generator. The app keeps its SHA-256 in memory until it exits, or until the token had no connection for a day. The first line of a connection must be that token, within 5 seconds. A ticket allows four connections at a time.
- **Entry in the container.** `--docker-claude-config` writes one more server into the temporary MCP file: a few lines of Node that connect and pipe stdio. It takes the name of the user's own server with the extension's token, else `playwright`. A server the folder or its project defines under that name wins.
- **Fixed command.** Windows always runs `npx -y @playwright/mcp@0.0.88 --extension …`. Nothing the container can write decides the command, a path or an argument. The only value taken from the user's configuration is the extension's token, after a check of its shape. Other `PLAYWRIGHT_MCP_*` variables are removed. The server works in a new folder in the temp directory that is deleted at the end and holds an empty `package.json`, so npm takes no project above it for its own.
- **Filter.** Every message is parsed and built anew from known fields. Only listed tools and parameters pass, pages open with `http`, `https` or as `about:blank`, and the client's `roots` are not passed on. Left out are the tools that run code in the server, read files or show sign-in cookies, and every file name. The upload tool stays without its paths: it closes a file chooser, which blocks the other tools until then.
- **Updates.** An open connection holds an automatic app update back. An install by click goes ahead.

## Consequences

### Positive

- Claude in Docker works with the pages the user is signed in to, without a browser in the image.
- The user's own Playwright entry stays as it is and keeps working on Windows.

### Negative / Trade-offs

- With the switch on, Claude in the container acts as the user in every page Chrome can open, addresses on this PC and in the local network included. A malicious repository or web page that steers Claude can do the same. The filter protects the PC's files and programs, not the user's accounts. A page can still start a download, as in any use of Chrome.
- Any process in the container can read the token of its session and use the connection.
- Traygent has to keep running. Closing it, or an install by click, cuts the connection; the session goes on without Chrome.
- The version of the server is pinned, because the filter knows the tools of that version. A new one needs a look at its tools.
- The first connection downloads the package from the npm registry, so it needs the network and can take longer than Claude Code waits.
- When the server does not end within 10 seconds its process tree is ended. If this server had to start Chrome, Chrome belongs to that tree.
- When Traygent exits during a connection, the server's folder stays in the temp directory until the first start with Chrome after that.

### Neutral

- Without Node.js on Windows the session starts without the entry and a warning.
- A web server in the container is reachable from Chrome only through a published port. The session is told to open it as `127.0.0.1`: cookies know no port, and local apps are mostly opened as `localhost`, so there it would get theirs too.
- Other agents and other MCP servers that need Windows are not covered: the filter is specific to Playwright.

## Alternatives Considered

- **The server's own HTTP mode** — rejected: it has no authentication and no filter, so every process on the PC and every container could run code through it.
- **Run the user's own Playwright entry on Windows** — rejected: the container can write that entry and the scripts it names, so it would choose what runs.
- **A browser in the container** — rejected: it needs system packages the session user cannot install, and it has none of the user's sign-ins.
- **A helper process per session** — rejected: a running `traygent.exe` blocks the installer.

## References

- #235, `src-tauri/src/chrome_bridge/`, `src-tauri/src/service/chrome.rs`
- `@playwright/mcp` 0.0.88: `browser_run_code_unsafe`, `browser_file_upload`, `browser_drop`, `browser_network_request`, `filename` parameters and `_meta` in a tool's arguments
