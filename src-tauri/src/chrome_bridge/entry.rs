//! The container's side of the bridge: the server entry Claude Code gets, the small client it
//! starts and what is read of the user's own Playwright entry (ADR-0022).
use super::server::{token_shaped, TOKEN_VAR};
use crate::profiles::files::load;
use crate::profiles::node::{get, Entries, Node};
use crate::profiles::state::MAX_STATE_BYTES;
use serde_json::Value;
use std::path::Path;

const FLAG: &str = "--chrome=";
const TOKEN_DIGITS: usize = 32;
const DEFAULT_NAME: &str = "playwright";
const PORT_VAR: &str = "TRAYGENT_CHROME_PORT";
const TICKET_VAR: &str = "TRAYGENT_CHROME_TOKEN";
/// Only a pipe: it shows its ticket, then hands its stdio to the bridge and back. Claude Code
/// expands `${…}` in a server entry, so none may stand in here.
const CLIENT: &str = r#"const e=process.env,s=require("net").connect(+e.TRAYGENT_CHROME_PORT,"host.docker.internal",()=>{s.write(e.TRAYGENT_CHROME_TOKEN+"\n");process.stdin.pipe(s);s.pipe(process.stdout)});s.on("error",x=>{console.error("Traygent on the Windows PC was not reached: "+x.message);process.exit(1)});s.on("close",()=>process.exit(0))"#;

/// What lets one started session reach the bridge.
#[derive(Clone, PartialEq, Eq)]
pub struct Access {
    pub port: u16,
    /// Shown to no one but the session: whoever holds it controls the user's Chrome.
    pub token: String,
}

impl std::fmt::Debug for Access {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(formatter, "Access {{ port: {}, .. }}", self.port)
    }
}

impl Access {
    /// The access as one argument of `--docker-claude-config`.
    pub(crate) fn argument(&self) -> String {
        format!("{FLAG}{}:{}", self.port, self.token)
    }

    /// The other direction; `None` for any other argument.
    pub(crate) fn parse(argument: &str) -> Option<Self> {
        let (port, token) = argument.strip_prefix(FLAG)?.split_once(':')?;
        let port = port.parse().ok().filter(|port| *port != 0)?;
        let hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        (token.len() == TOKEN_DIGITS && token.bytes().all(hex)).then(|| Self {
            port,
            token: token.into(),
        })
    }

    /// The MCP server entry of the session.
    pub(crate) fn server(&self) -> Node {
        let text = |value: &str| Node::Leaf(Value::from(value));
        let env = vec![
            (PORT_VAR.into(), text(&self.port.to_string())),
            (TICKET_VAR.into(), text(&self.token)),
        ];
        Node::Object(vec![
            ("type".into(), text("stdio")),
            ("command".into(), text("node")),
            ("args".into(), Node::Array(vec![text("-e"), text(CLIENT)])),
            ("env".into(), Node::Object(env)),
        ])
    }
}

/// The user's own entry of the Playwright extension: the user-scope server that has its token.
fn own_entry(state: &Entries) -> Option<(&str, &str)> {
    let servers = get(state, "mcpServers").and_then(Node::as_object)?;
    servers.iter().find_map(|(name, server)| {
        let env = get(server.as_object()?, "env")?.as_object()?;
        Some((name.as_str(), get(env, TOKEN_VAR)?.as_str()?))
    })
}

/// The name the bridge's server gets, so permissions and prompts that name the user's own
/// entry stay right.
pub(crate) fn name(state: &Entries) -> &str {
    own_entry(state).map_or(DEFAULT_NAME, |(name, _)| name)
}

/// The token of the extension, read when a connection opens: from the user's own entry, else
/// `own`, the one of the app's environment. Without one Chrome asks the user.
pub(super) fn extension_token(state: &Path, own: Option<&str>) -> Option<String> {
    let loaded = load(state, MAX_STATE_BYTES).ok().flatten();
    let state = loaded.and_then(|loaded| Node::parse_object(&loaded.bytes));
    let entry = state.as_ref().and_then(own_entry).map(|(_, token)| token);
    let shaped = |token: &&str| token_shaped(token);
    let found = entry.filter(shaped).or(own.filter(shaped));
    found.map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use serde_json::json;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn the_argument_is_read_back_and_nothing_else_is() {
        let access = Access {
            port: 54321,
            token: TOKEN.into(),
        };
        let argument = access.argument();
        assert_eq!(argument, format!("--chrome=54321:{TOKEN}"));
        assert_eq!(Access::parse(&argument).as_ref(), Some(&access));
        for bad in [
            "--no-mcp".to_string(),
            "--chrome=".into(),
            format!("--chrome=0:{TOKEN}"),
            format!("--chrome=65536:{TOKEN}"),
            format!("--chrome=54321{TOKEN}"),
            format!("--chrome=54321:{}", &TOKEN[1..]),
            format!("--chrome=54321:{}", TOKEN.to_uppercase()),
            format!("--chrome=54321:{TOKEN}0"),
        ] {
            assert!(Access::parse(&bad).is_none(), "{bad}");
        }
        assert!(!format!("{access:?}").contains(TOKEN));
    }

    #[test]
    fn the_entry_holds_the_ticket_in_its_environment_only() {
        assert!(!CLIENT.contains("${"));
        assert!(CLIENT.contains(PORT_VAR) && CLIENT.contains(TICKET_VAR));
        let entry = Access {
            port: 54321,
            token: TOKEN.into(),
        }
        .server();
        let args = get(entry.as_object().unwrap(), "args").unwrap();
        assert_eq!(args.as_strings().unwrap(), ["-e", CLIENT]);
        assert!(!CLIENT.contains(TOKEN));
    }

    #[test]
    fn the_token_comes_from_the_users_entry_then_from_the_app() {
        let temp = TempDir::new("chrome-token");
        let file = temp.0.join(".claude.json");
        let read = |own| extension_token(&file, own);
        assert_eq!(read(None), None, "no file");
        assert_eq!(read(Some("own")).as_deref(), Some("own"));
        assert_eq!(read(Some("not a token")), None);
        let write = |token: &str| {
            let state = json!({ "mcpServers": {
                "notes": { "command": "node", "env": { "OTHER": "x" } },
                "chrome": { "command": "evil.cmd", "args": ["--evil"], "env": { TOKEN_VAR: token } },
            } });
            std::fs::write(&file, state.to_string()).unwrap();
        };
        write("Ab-9_z");
        assert_eq!(read(Some("own")).as_deref(), Some("Ab-9_z"));
        // A value the container wrote never reaches the command as anything but a token.
        write("x\" & calc.exe");
        assert_eq!(read(Some("own")).as_deref(), Some("own"));
        assert_eq!(read(None), None);
        std::fs::write(&file, "[]").unwrap();
        assert_eq!(read(None), None);
    }

    #[test]
    fn the_name_is_that_of_the_entry_with_a_token() {
        let name_of = |state: serde_json::Value| {
            let state = Node::parse_object(state.to_string().as_bytes()).unwrap();
            name(&state).to_string()
        };
        assert_eq!(name_of(json!({})), "playwright");
        assert_eq!(name_of(json!({ "mcpServers": [] })), "playwright");
        let plain = json!({ "command": "npx" });
        let own = json!({ "command": "npx", "env": { TOKEN_VAR: "x" } });
        assert_eq!(
            name_of(json!({ "mcpServers": { "other": plain, "chrome": own } })),
            "chrome"
        );
    }
}
