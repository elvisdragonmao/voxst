use std::{fs, io, net::SocketAddrV4};

const FILE: &str = "world/saves/.servers";
const LIMIT: usize = 5;

fn parse(text: &str) -> Vec<SocketAddrV4> {
    let mut list = Vec::new();
    for addr in text.lines().filter_map(crate::ui::address) {
        if !list.contains(&addr) {
            list.push(addr);
        }
    }
    list.truncate(LIMIT);
    list
}

fn promote(list: &mut Vec<SocketAddrV4>, addr: SocketAddrV4) {
    list.retain(|a| *a != addr);
    list.insert(0, addr);
    list.truncate(LIMIT);
}

pub fn load() -> Vec<SocketAddrV4> {
    parse(&fs::read_to_string(FILE).unwrap_or_default())
}

pub fn remember(addr: SocketAddrV4) -> io::Result<()> {
    let mut list = load();
    promote(&mut list, addr);
    fs::create_dir_all(crate::world::SAVES)?;
    let text: String = list.iter().map(|a| format!("{a}\n")).collect();
    fs::write(FILE, text)
}

#[test]
fn recent_servers_are_unique_ordered_and_bounded() {
    let mut list = parse("10.0.0.1:5000\nbroken\n10.0.0.2\n10.0.0.1:5000\n");
    let text = |l: &[SocketAddrV4]| l.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    assert_eq!(text(&list), ["10.0.0.1:5000", "10.0.0.2:46000"]);
    promote(&mut list, "10.0.0.2:46000".parse().unwrap());
    assert_eq!(text(&list), ["10.0.0.2:46000", "10.0.0.1:5000"]);
    for port in 1..=9 {
        promote(&mut list, SocketAddrV4::new([10, 0, 0, 3].into(), port));
    }
    assert_eq!(list.len(), LIMIT);
    assert_eq!(list[0].port(), 9);
}
