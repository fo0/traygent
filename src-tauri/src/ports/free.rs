//! Moves published host ports that are taken to the next free ones (#247): two workspaces
//! often want the same dev-server port, and Docker refuses the second container.
//!
//! No single source knows every taken port, so three are asked: `docker ps` (what the engine
//! has allocated), `netstat` (every listener of the PC) and a
//! bind on `127.0.0.1` (ports Windows has reserved, which no list shows). The container's
//! port never changes. The answer is a snapshot: a port taken between it and `docker run`
//! still fails there.
use super::{parse, Spec};
use crate::detect::Runner;
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, UdpSocket};

/// One host port, as a listener holds it or an entry asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HostPort {
    pub udp: bool,
    pub ip: IpAddr,
    pub port: u16,
}

impl HostPort {
    /// Whether `self` cannot be published beside `other`: one port on the same address, or on
    /// every address for either. `[::1]` counts for `127.0.0.1`, because a browser takes
    /// `localhost` there first.
    fn clashes(&self, other: &HostPort) -> bool {
        let localhost =
            self.ip == Ipv4Addr::LOCALHOST && other.ip == IpAddr::V6(Ipv6Addr::LOCALHOST);
        let everywhere = self.ip.is_unspecified() || other.ip.is_unspecified();
        self.udp == other.udp
            && self.port == other.port
            && (self.ip == other.ip || everywhere || localhost)
    }
}

/// The host ports in use.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken(BTreeSet<HostPort>);

impl Taken {
    pub fn blocks(&self, wanted: &HostPort) -> bool {
        self.0.iter().any(|listener| wanted.clashes(listener))
    }
}

/// `127.0.0.1:3000`, `[::]:80`, `[fe80::1%5]:80` or `:::80` as the address and the text of its
/// port. An address that cannot be read counts as every address.
fn split_address(text: &str) -> Option<(IpAddr, &str)> {
    let (ip, port) = text.rsplit_once(':')?;
    let ip = ip.trim_matches(['[', ']']).split('%').next()?;
    let ip = ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    Some((ip, port))
}

/// One entry whose host port changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub from: String,
    pub to: String,
    pub container: String,
}

/// `docker ps --format {{.Ports}}`: `127.0.0.1:3000->3000/tcp, [::]:80-81->80-81/tcp, 9000/tcp`.
/// An entry without `->` is exposed, not published.
fn read_docker(output: &str, taken: &mut Taken) {
    for entry in output.lines().flat_map(|line| line.split(',')) {
        let Some((host, container)) = entry.trim().split_once("->") else {
            continue;
        };
        let Some((ip, ports)) = split_address(host) else {
            continue;
        };
        if let Ok((first, last)) = super::range(ports) {
            let udp = container.ends_with("/udp");
            let ports = (first..=last).map(|port| HostPort { udp, ip, port });
            taken.0.extend(ports);
        }
    }
}

/// Windows' `netstat -an`: `TCP 0.0.0.0:3000 0.0.0.0:0 <state>`, `UDP [::]:53 *:*`. The state
/// is translated, so a TCP listener is known by the port 0 of its remote address.
fn read_netstat(output: &str, taken: &mut Taken) {
    for line in output.lines() {
        let mut fields = line.split_whitespace();
        let (Some(protocol), Some(local), Some(remote)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let udp = match protocol {
            "TCP" if remote.ends_with(":0") => false,
            "UDP" => true,
            _ => continue,
        };
        let Some((ip, port)) = split_address(local) else {
            continue;
        };
        if let Ok(port) = super::port(port) {
            taken.0.insert(HostPort { udp, ip, port });
        }
    }
}

/// What Docker and Windows report as taken. A source that fails counts as empty: the start
/// goes on, and Docker still refuses a port that is taken.
pub fn taken(runner: &dyn Runner, docker: &str, netstat: &str) -> Taken {
    let mut taken = Taken::default();
    let run = |program: &str, args: &[&str]| {
        let output = runner.run(program, args).ok();
        output.filter(|output| output.success).map(|o| o.stdout)
    };
    if let Some(output) = run(docker, &["ps", "--format", "{{.Ports}}"]) {
        read_docker(&output, &mut taken);
    }
    if let Some(output) = run(netstat, &["-an"]) {
        read_netstat(&output, &mut taken);
    }
    taken
}

/// Whether `127.0.0.1:<port>` can be bound right now. Loopback only: listening on any other
/// address would raise the Windows firewall prompt.
pub fn bindable(udp: bool, port: u16) -> bool {
    let address = (Ipv4Addr::LOCALHOST, port);
    match udp {
        true => UdpSocket::bind(address).is_ok(),
        false => TcpListener::bind(address).is_ok(),
    }
}

/// The specs with every taken host port moved up to the next free one, canonical and in the
/// given order. A range moves as a whole, by its own length. No entry moves onto a port
/// another one asked for; one without a free place stays as it is.
pub fn settle(
    specs: &[String],
    free: impl Fn(&HostPort) -> bool,
) -> Result<(Vec<String>, Vec<Moved>), String> {
    let mut specs: Vec<Spec> = specs
        .iter()
        .map(|spec| parse(spec))
        .collect::<Result<_, _>>()?;
    let mut reserved = specs.clone();
    let mut moved = Vec::new();
    for spec in &mut specs {
        let usable = |spec: &Spec| {
            let (udp, ip) = (spec.udp, IpAddr::V4(spec.ip));
            (spec.host.0..=spec.host.1).all(|port| free(&HostPort { udp, ip, port }))
        };
        if usable(spec) {
            continue;
        }
        let step = spec.host.1 - spec.host.0 + 1;
        let next = |last: &Spec| {
            let host = (last.host.1.checked_add(1)?, last.host.1.checked_add(step)?);
            Some(Spec { host, ..*last })
        };
        let place = std::iter::successors(next(spec), next).find(|place| {
            reserved.iter().all(|other| other.overlap(place).is_none()) && usable(place)
        });
        if let Some(place) = place {
            moved.push(Moved {
                from: super::shown_range(spec.host),
                to: super::shown_range(place.host),
                container: super::shown_range(spec.container),
            });
            reserved.push(place);
            *spec = place;
        }
    }
    Ok((specs.iter().map(Spec::canonical).collect(), moved))
}

#[cfg(test)]
mod tests;
