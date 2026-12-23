use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Host {
    process: Child,
    dir: PathBuf,
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_file(self.dir.join("map.lua"));
        let _ = fs::remove_dir(&self.dir);
    }
}

fn connect(port: u16, name: &str) -> BufReader<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    writeln!(stream, "HELLO {name}").unwrap();
    BufReader::new(stream)
}

fn expect(peer: &mut BufReader<TcpStream>, message: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut line = String::new();
    while Instant::now() < deadline {
        line.clear();
        if peer.read_line(&mut line).unwrap() == 0 {
            break;
        }
        if line.trim_end() == message {
            return;
        }
    }
    panic!("Did not receive {message}, last line {line:?}");
}

#[test]
fn profile_changes_chat_and_released_colors_reach_other_players() {
    let dir = std::env::temp_dir().join(format!("voxst-host-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let process = Command::new(env!("CARGO_BIN_EXE_voxst"))
        .current_dir(&dir)
        .args([
            "--server-mode",
            "--listen",
            "127.0.0.1",
            "--port",
            "0",
            "--world",
            "map.lua",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut host = Host { process, dir };
    let port = BufReader::new(host.process.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    let mut first = connect(port, "Alex");
    expect(&mut first, "JOIN 1 Alex 1");
    let mut observer = connect(port, "Sam");
    expect(&mut observer, "JOIN 2 Sam 2");
    drop(first);
    expect(&mut observer, "LEAVE 1");
    let mut next = connect(port, "Kai");
    expect(&mut observer, "JOIN 3 Kai 1");
    writeln!(next.get_mut(), "PROFILE 夏天 4").unwrap();
    expect(&mut observer, "JOIN 3 夏天 4");
    writeln!(next.get_mut(), "CHAT 你好 Voxst").unwrap();
    expect(&mut observer, "CHAT 夏天 你好 Voxst");
    expect(&mut next, "CHAT 夏天 你好 Voxst");

    let mut invalid = TcpStream::connect(("127.0.0.1", port)).unwrap();
    invalid
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    writeln!(invalid, "NOPE").unwrap();
    assert_eq!(invalid.read(&mut [0; 16]).unwrap(), 0);

    let mut duplicate = connect(port, "Sam");
    expect(&mut observer, "JOIN 4 Sam%202 1");
    writeln!(duplicate.get_mut(), "CHAT Hello").unwrap();
    expect(&mut observer, "CHAT Sam%202 Hello");
    writeln!(duplicate.get_mut(), "PROFILE 夏天 1").unwrap();
    expect(&mut observer, "JOIN 4 夏天%202 1");
    assert_eq!(voxst::profile::display_name("夏天%202"), "夏天 2");
}
