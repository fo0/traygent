use super::*;
use crate::detect::{RunError, RunOutput};

fn specs(list: &[&str]) -> Vec<String> {
    list.iter().map(|spec| spec.to_string()).collect()
}

/// The settled specs when `taken` TCP ports are in use.
fn settled(list: &[&str], taken: &[u16]) -> Vec<String> {
    let free = |wanted: &HostPort| wanted.udp || !taken.contains(&wanted.port);
    settle(&specs(list), free).unwrap().0
}

#[test]
fn free_ports_stay() {
    let (ports, moved) = settle(&specs(&["3000", "0.0.0.0:8080:80/udp"]), |_| true).unwrap();
    assert_eq!(ports, ["127.0.0.1:3000:3000", "0.0.0.0:8080:80/udp"]);
    assert!(moved.is_empty());
}

#[test]
fn a_taken_host_port_moves_up_and_the_container_port_stays() {
    let (ports, moved) = settle(&specs(&["0.0.0.0:3000:80"]), |wanted| {
        ![3000, 3001].contains(&wanted.port)
    })
    .unwrap();
    assert_eq!(ports, ["0.0.0.0:3002:80"]);
    let moved_from_to = Moved {
        from: "3000".into(),
        to: "3002".into(),
        container: "80".into(),
    };
    assert_eq!(moved, [moved_from_to]);
}

#[test]
fn a_moved_port_never_lands_on_another_entry() {
    // 3001 is asked for by the second entry, 3002 taken by the first one's move.
    assert_eq!(
        settled(&["3000", "3001"], &[3000]),
        ["127.0.0.1:3002:3000", "127.0.0.1:3001:3001"]
    );
    assert_eq!(
        settled(&["3000", "3001"], &[3000, 3001]),
        ["127.0.0.1:3002:3000", "127.0.0.1:3003:3001"]
    );
    // The protocols have ports of their own.
    assert_eq!(
        settled(&["3000", "3001/udp"], &[3000]),
        ["127.0.0.1:3001:3000", "127.0.0.1:3001:3001/udp"]
    );
}

#[test]
fn a_range_moves_as_a_whole() {
    assert_eq!(
        settled(&["3000-3002"], &[3001, 3004]),
        ["127.0.0.1:3006-3008:3000-3002"]
    );
}

#[test]
fn without_a_free_place_the_entry_stays() {
    let (ports, moved) = settle(&specs(&["65535", "3000"]), |_| false).unwrap();
    assert_eq!(ports, ["127.0.0.1:65535:65535", "127.0.0.1:3000:3000"]);
    assert!(moved.is_empty());
    assert_eq!(
        settled(&["65530-65533"], &[65530]),
        ["127.0.0.1:65530-65533:65530-65533"]
    );
}

#[test]
fn an_invalid_spec_is_refused() {
    assert!(settle(&specs(&["--privileged"]), |_| true).is_err());
}

struct Lists;

impl Runner for Lists {
    fn run(&self, program: &str, _: &[&str]) -> Result<RunOutput, RunError> {
        let (success, stdout) = match program {
            "docker" => (
                true,
                "127.0.0.1:3000->3000/tcp, [::]:5173-5174->80-81/tcp, 9000/tcp\n\n0.0.0.0:53->53/udp\n",
            ),
            "netstat" => (
                true,
                "\nAktive Verbindungen\n\n  Proto  Lokale Adresse  Remoteadresse  Status\n  \
                 TCP    0.0.0.0:8080    0.0.0.0:0      ABHÖREN\n  \
                 TCP    127.0.0.1:50123 127.0.0.1:443  HERGESTELLT\n  \
                 TCP    192.168.1.5:7000 0.0.0.0:0     ABHÖREN\n  \
                 TCP    [fe80::1%5]:7000 [::]:0        ABHÖREN\n  \
                 TCP    [::1]:4200      [::]:0         ABHÖREN\n  \
                 UDP    [::]:5353       *:*\n",
            ),
            "failing" => (false, "127.0.0.1:1->1/tcp"),
            _ => return Err(RunError::Missing),
        };
        Ok(RunOutput {
            success,
            stdout: stdout.into(),
        })
    }
}

#[test]
fn docker_and_windows_name_the_taken_ports() {
    let taken = taken(&Lists, "docker", "netstat");
    let blocked = |udp, ip: &str, port| {
        let ip = ip.parse().unwrap();
        taken.blocks(&HostPort { udp, ip, port })
    };
    for port in [3000, 4200, 5173, 5174, 8080] {
        assert!(blocked(false, "127.0.0.1", port), "{port}");
        assert!(!blocked(true, "127.0.0.1", port), "{port}");
    }
    for port in [53, 5353] {
        assert!(blocked(true, "127.0.0.1", port), "{port}");
        assert!(!blocked(false, "127.0.0.1", port), "{port}");
    }
    // Exposed only, a client's own port, nothing at all.
    for port in [9000, 50123, 3001] {
        assert!(!blocked(false, "127.0.0.1", port), "{port}");
    }
    // A listener on one other address leaves the port free, unless every address is wanted.
    assert!(!blocked(false, "127.0.0.1", 7000));
    assert!(!blocked(false, "192.168.1.5", 3000));
    assert!(blocked(false, "192.168.1.5", 7000));
    assert!(blocked(false, "0.0.0.0", 7000));
    assert!(blocked(false, "0.0.0.0", 3000));
}

#[test]
fn a_source_that_fails_reports_nothing() {
    assert_eq!(taken(&Lists, "failing", "missing"), Taken::default());
}

#[test]
fn a_bound_port_is_not_bindable() {
    let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    assert!(!bindable(false, tcp.local_addr().unwrap().port()));
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    assert!(!bindable(true, udp.local_addr().unwrap().port()));
}
