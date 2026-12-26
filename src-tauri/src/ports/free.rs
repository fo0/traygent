//! Moves published host ports that are taken to the next free ones (#247): two workspaces
//! often want the same dev-server port, and Docker refuses the second container.
//!
//! No single source knows every taken port, so three are asked: `docker ps` (what the engine
//! has allocated), `netstat` (every listener of the PC, whatever address it is bound to) and a
//! bind on `127.0.0.1` (ports Windows has reserved, which no list shows). The container's
//! port never changes. The answer is a snapshot: a port taken between it and `docker run`
//! still fails there.
use super::{parse, Spec};
use crate::detect::Runner;
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, TcpListener, UdpSocket};

/// Taken host ports as `(udp, port)`.
type Taken = BTreeSet<(bool, u16)>;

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
        let ports = host.rsplit_once(':').map_or(host, |(_, ports)| ports);
        if let Ok((first, last)) = super::range(ports) {
            let udp = container.ends_with("/udp");
            taken.extend((first..=last).map(|port| (udp, port)));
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
        let port = local.rsplit_once(':').map(|(_, port)| super::port(port));
        if let Some(Ok(port)) = port {
            taken.insert((udp, port));
        }
    }
}

/// What Docker and Windows report as taken. A source that fails counts as empty: the start
/// goes on, and Docker still refuses a port that is taken.
pub fn taken(runner: &dyn Runner, docker: &str, netstat: &str) -> Taken {
    let mut taken = Taken::new();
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
    free: impl Fn(bool, u16) -> bool,
) -> Result<(Vec<String>, Vec<Moved>), String> {
    let mut specs: Vec<Spec> = specs
        .iter()
        .map(|spec| parse(spec))
        .collect::<Result<_, _>>()?;
    let mut reserved = specs.clone();
    let mut moved = Vec::new();
    for spec in &mut specs {
        let usable = |spec: &Spec| (spec.host.0..=spec.host.1).all(|port| free(spec.udp, port));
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
