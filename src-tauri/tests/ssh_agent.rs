//! The connections Git makes through Gitilla for accounts on the SSH agents, with a fake `ssh`
//! that accepts the agents marked with a `.ok` file next to their socket.
#![cfg(unix)]

#[path = "../src/test_agent.rs"]
mod test_agent;

use std::{
    fs,
    io::Write,
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use test_agent::{KEYS, fake_agent};

const SSH: &str = r#"#!/bin/sh
for last; do host=$previous; previous=$last; done
if [ "$1" = -G ]; then cat "$LAB/$host" 2>/dev/null; exit 0; fi
agent=$SSH_AUTH_SOCK
[ -f "$LAB/$host" ] && agent=$(sed -n 's/^identityagent //p' "$LAB/$host")
for argument; do case $argument in IdentityAgent=*) agent=$(printf %s "${argument#*=}" | tr -d '"');; esac; done
echo "$(basename "$agent") $*" >> "$LAB/log"
if [ ! -e "$agent.ok" ]; then echo 'me@host: Permission denied (publickey).' >&2; exit 255; fi
echo progress >&2
echo advertisement
cat
"#;

struct Lab(tempfile::TempDir);

impl Lab {
    fn new() -> Self {
        let lab = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(lab.path("home/.gnupg")).unwrap();
        fs::write(lab.path("ssh"), SSH).unwrap();
        fs::set_permissions(lab.path("ssh"), fs::Permissions::from_mode(0o755)).unwrap();
        lab.git(&["init", "-q"]);
        lab
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// Agent in one of the places where Gitilla looks for them.
    fn other(&self) -> PathBuf {
        self.path("home/.bitwarden-ssh-agent.sock")
    }

    fn mark(&self, socket: &PathBuf, mark: &str) {
        fs::write(format!("{}.{mark}", socket.display()), "").unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git").arg("-C").arg(self.0.path()).args(args).output().unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// The file Gitilla makes for the first of `KEYS`.
    fn key_file(&self) -> PathBuf {
        self.path("ssh-agent-keys/1b09c446168c967cf155dad635a1c250.pub")
    }

    fn connect(&self, key: &str, socket: &str, host: &str) -> Output {
        self.connect_with(&self.key_file(), key, socket, host)
    }

    fn connect_with(&self, key_file: &Path, key: &str, socket: &str, host: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_gitilla"))
            .arg("--ssh-agent-connect")
            .args([self.0.path(), key.as_ref(), key_file, socket.as_ref(), &self.path("ssh")])
            .args([host, "git-upload-pack 'repository'"])
            .env("HOME", self.path("home"))
            .env("TMPDIR", self.path("home"))
            .env("SSH_AUTH_SOCK", self.path("own"))
            .env("LAB", self.0.path())
            .env_remove("XDG_RUNTIME_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(b"request");
        child.wait_with_output().unwrap()
    }

    /// The agents used, in order.
    fn log(&self) -> Vec<String> {
        let log = fs::read_to_string(self.path("log")).unwrap_or_default();
        let _ = fs::remove_file(self.path("log"));
        log.lines().map(|line| line.split(' ').next().unwrap().to_owned()).collect()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn any_key_leaves_everything_to_ssh() {
    let lab = Lab::new();
    // Slower than the other agent, which has keys the server would accept.
    fake_agent(&lab.path("own"), &KEYS[..1], Duration::from_millis(1500));
    fake_agent(&lab.other(), &KEYS[1..], Duration::ZERO);
    lab.mark(&lab.other(), "ok");
    let refused = lab.connect("", "", "host");
    assert_eq!((refused.status.code(), text(&refused.stderr)), (Some(255), "me@host: Permission denied (publickey).\n".into()));
    lab.mark(&lab.path("own"), "ok");
    let output = lab.connect("", "", "host");
    assert_eq!((output.status.code(), text(&output.stdout), text(&output.stderr)), (Some(0), "advertisement\nrequest".into(), "progress\n".into()));
    // Agents turned off for this host: `ssh` uses its key files.
    fs::write(lab.path("files-host"), "identityagent none\n").unwrap();
    assert_eq!(lab.connect("", "", "files-host").status.code(), Some(255));
    let log = fs::read_to_string(lab.path("log")).unwrap();
    assert!(!log.contains("IdentityAgent"), "{log}");
    assert_eq!(lab.log(), ["own", "own", "none"]);
    assert_eq!(lab.git(&["config", "--local", "--get-regexp", "ssh"]), "");
}

#[test]
fn a_stuck_agent_of_ssh_stops_the_connection_with_a_reason() {
    let lab = Lab::new();
    let _stuck = UnixListener::bind(lab.path("own")).unwrap();
    let output = lab.connect("", "", "host");
    assert!(text(&output.stderr).contains("identity.error.agentTimeout"));
    assert!(lab.log().is_empty());
}

#[test]
fn a_chosen_key_is_looked_for_where_it_was_and_then_in_all_agents() {
    let lab = Lab::new();
    fake_agent(&lab.path("own"), &KEYS[1..], Duration::ZERO);
    let missing = lab.connect(KEYS[0], "", "host");
    assert_eq!(missing.status.code(), Some(255));
    assert!(text(&missing.stderr).contains("identity.error.agentKeyMissing"));
    assert!(lab.log().is_empty(), "ssh could use another account");

    fake_agent(&lab.other(), &KEYS[..1], Duration::ZERO);
    lab.mark(&lab.other(), "ok");
    fs::write(lab.path("host"), "proxyjump me@hop\n").unwrap();
    for (name, value) in [("accountSshAgent", "true"), ("accountSshAgentKey", KEYS[0]), ("accountSshKey", lab.key_file().to_str().unwrap())] {
        lab.git(&["config", &format!("gitilla.{name}"), value]);
    }
    let output = lab.connect(KEYS[0], "/gone", "host");
    assert_eq!((output.status.code(), text(&output.stdout)), (Some(0), "advertisement\nrequest".into()));
    // The jump host keeps the agent of the environment.
    assert!(fs::read_to_string(lab.path("log")).unwrap().contains(r#"ProxyCommand=env SSH_AUTH_SOCK="$GITILLA_JUMP_AGENT" ssh -W '[%h]:%p' ssh://me@hop"#));
    assert_eq!(fs::read_to_string(lab.key_file()).unwrap().trim(), KEYS[0]);
    let found = lab.git(&["config", "gitilla.accountSshAgentSocket"]);
    assert_eq!(found, lab.other().to_str().unwrap());

    // Known now: the public key deleted meanwhile is back and a stuck agent is not even asked.
    fs::remove_file(lab.key_file()).unwrap();
    let _stuck = UnixListener::bind(lab.path("home/.gnupg/S.gpg-agent.ssh")).unwrap();
    let started = Instant::now();
    assert!(lab.connect(KEYS[0], &found, "host").status.success());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(lab.key_file().exists());
}

#[test]
fn a_private_key_file_is_never_replaced() {
    let lab = Lab::new();
    fake_agent(&lab.path("own"), &KEYS[..1], Duration::ZERO);
    lab.mark(&lab.path("own"), "ok");
    for name in ["id_test", "id_test.pub"] {
        let private = lab.path(name);
        fs::write(&private, "private test key").unwrap();
        let output = lab.connect_with(&private, KEYS[0], "", "host");
        assert_eq!(output.status.code(), Some(255));
        assert!(text(&output.stderr).contains("identity.error.agentKeySaveFailed"));
        assert_eq!(fs::read_to_string(&private).unwrap(), "private test key");
    }
    assert!(lab.log().is_empty());
}
