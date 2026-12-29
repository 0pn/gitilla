//! SSH agent for the tests, also those in `tests/`: it lists keys and refuses anything else.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    os::unix::net::UnixListener,
    path::Path,
    time::Duration,
};

pub const KEYS: [&str; 2] = [
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB",
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgIC",
];

/// Lists `keys`, given as `type base64`, after `delay`.
pub fn fake_agent(socket: &Path, keys: &[&str], delay: Duration) {
    let field = |bytes: &[u8]| [&(bytes.len() as u32).to_be_bytes(), bytes].concat();
    let mut answer = [&[12u8][..], &(keys.len() as u32).to_be_bytes()].concat();
    for key in keys {
        let data = STANDARD.decode(key.split_once(' ').unwrap().1).unwrap();
        answer.extend([field(&data), field(b"test key")].concat());
    }
    let answer = field(&answer);
    let listener = UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            let answer = answer.clone();
            std::thread::spawn(move || {
                let mut size = [0; 4];
                while stream.read_exact(&mut size).is_ok() {
                    let mut request = vec![0; u32::from_be_bytes(size) as usize];
                    if stream.read_exact(&mut request).is_err() {
                        break;
                    }
                    // 11 asks for the keys.
                    let reply = if request[0] == 11 { std::thread::sleep(delay); &answer[..] } else { &[0, 0, 0, 1, 5] };
                    if stream.write_all(reply).is_err() {
                        break;
                    }
                }
            });
        }
    });
}
