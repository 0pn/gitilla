use crate::repository::git;
use serde::Serialize;
use std::path::Path;

/// Summary status of a repository in the group view: a single `git status` call.
#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GroupRepositoryStatus {
    pub path: String,
    pub branch: Option<String>,
    pub upstream: bool,
    pub ahead: u32,
    pub behind: u32,
    pub changes: u32,
    pub conflicts: u32,
    pub last_commit_at: Option<i64>,
    pub last_push_at: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoundRepository {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFolderRepository {
    pub name: String,
    pub path: String,
    pub relative_path: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFolderScan {
    pub name: String,
    pub path: String,
    pub is_repository: bool,
    pub repositories: Vec<ProjectFolderRepository>,
}

fn parse_status(path: &str, text: &str) -> GroupRepositoryStatus {
    let mut status = GroupRepositoryStatus {
        path: path.to_owned(),
        ..Default::default()
    };
    for line in text.split('\0') {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            status.branch = (head != "(detached)").then(|| head.to_owned());
        } else if line.starts_with("# branch.upstream ") {
            status.upstream = true;
        } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
            for count in counts.split_whitespace() {
                if let Some(value) = count.strip_prefix('+') {
                    status.ahead = value.parse().unwrap_or(0);
                } else if let Some(value) = count.strip_prefix('-') {
                    status.behind = value.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("u ") {
            status.conflicts += 1;
            status.changes += 1;
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("? ") {
            status.changes += 1;
        }
    }
    status
}

fn read_commit_timestamp(path: &Path, rev: &str) -> Option<i64> {
    let output = git(path, &["log", "-n", "1", "--format=%ct", rev]).ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse::<i64>().ok()
}

pub fn read_group_status(path: &str) -> GroupRepositoryStatus {
    let repo_path = Path::new(path);
    let result = git(
        repo_path,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=normal",
        ],
    );
    match result {
        Ok(output) if output.status.success() => {
            let mut status = parse_status(path, &String::from_utf8_lossy(&output.stdout));
            status.last_commit_at = read_commit_timestamp(repo_path, "HEAD");
            if status.upstream {
                status.last_push_at = read_commit_timestamp(repo_path, "@{upstream}");
            }
            status
        }
        Ok(output) => GroupRepositoryStatus {
            path: path.to_owned(),
            error: Some(String::from_utf8_lossy(&output.stderr).trim().to_owned()),
            ..Default::default()
        },
        Err(error) => GroupRepositoryStatus {
            path: path.to_owned(),
            error: Some(error),
            ..Default::default()
        },
    }
}

/// Repositories directly inside a folder (the folder itself included), sorted by name.
/// Does not descend past the first level, so a folder of microservices is read in no time.
pub fn find_repositories(folder: &Path) -> Result<Vec<FoundRepository>, String> {
    let folder = crate::repository::canonical(folder)
        .map_err(|error| app_error!("groups.error.folderInaccessible", path = folder.display(), error = error))?;
    let mut found = Vec::new();
    let mut add = |path: &Path| {
        if path.join(".git").exists() {
            found.push(FoundRepository {
                name: path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string_lossy().into_owned()),
                path: path.to_string_lossy().into_owned(),
            });
        }
    };
    add(&folder);
    let entries = std::fs::read_dir(&folder).map_err(|error| {
        app_error!("groups.error.folderReadFailed", path = folder.display(), error = error)
    })?;
    let mut children: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        })
        .collect();
    children.sort_by_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
    });
    for child in children {
        add(&child);
    }
    Ok(found)
}

const SKIP_SCAN_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    "__pycache__",
];

fn should_skip_scan_dir(name: &str) -> bool {
    name.starts_with('.') || SKIP_SCAN_DIRS.iter().any(|skip| skip.eq_ignore_ascii_case(name))
}

fn collect_project_repositories(
    root: &Path,
    dir: &Path,
    depth: usize,
    max_depth: usize,
    out: &mut Vec<ProjectFolderRepository>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|error| {
        app_error!(
            "groups.error.folderReadFailed",
            path = dir.display(),
            error = error
        )
    })?;
    let mut children: Vec<std::path::PathBuf> = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        if should_skip_scan_dir(&name.to_string_lossy()) {
            continue;
        }
        children.push(entry.path());
    }
    for child in children {
        if child.join(".git").exists() {
            let name = child
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| child.to_string_lossy().into_owned());
            let relative_path = child
                .strip_prefix(root)
                .map(|rel| {
                    rel.components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .unwrap_or_else(|_| name.clone());
            out.push(ProjectFolderRepository {
                name,
                path: child.to_string_lossy().into_owned(),
                relative_path,
            });
        } else if depth < max_depth {
            // Best-effort descent into nested folders: skip unreadable subdirectories instead of failing the whole scan.
            let _ = collect_project_repositories(root, &child, depth + 1, max_depth, out);
        }
    }
    Ok(())
}

/// Scans a linked project folder up to two levels deep for Git repositories, skipping hidden and build directories.
/// Never descends inside a detected repository and returns whether the root folder itself is a Git repository.
pub fn scan_project_folder(folder: &Path) -> Result<ProjectFolderScan, String> {
    let canonical = crate::repository::canonical(folder).map_err(|error| {
        app_error!(
            "groups.error.folderInaccessible",
            path = folder.display(),
            error = error
        )
    })?;
    if !canonical.is_dir() {
        return Err(app_error!(
            "groups.error.folderInaccessible",
            path = folder.display(),
            error = "not a directory"
        ));
    }
    let name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| canonical.to_string_lossy().into_owned());
    let is_repository = canonical.join(".git").exists();
    let mut repositories = Vec::new();
    collect_project_repositories(&canonical, &canonical, 1, 2, &mut repositories)?;
    repositories.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.relative_path.to_lowercase().cmp(&b.relative_path.to_lowercase()))
    });
    Ok(ProjectFolderScan {
        name,
        path: canonical.to_string_lossy().into_owned(),
        is_repository,
        repositories,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::Fixture;

    #[test]
    fn parses_branch_counts_and_changes() {
        let text = "# branch.oid abc\0# branch.head feat/x\0# branch.upstream origin/feat/x\0# branch.ab +2 -3\01 .M N... 100644 100644 100644 a b src/a.ts\0? nuovo.txt\0u UU N... 1 2 3 4 a b c conflitto.txt\0";
        let status = parse_status("/r", text);
        assert_eq!(status.branch.as_deref(), Some("feat/x"));
        assert!(status.upstream);
        assert_eq!((status.ahead, status.behind), (2, 3));
        assert_eq!((status.changes, status.conflicts), (3, 1));
        let detached = parse_status("/r", "# branch.oid abc\0# branch.head (detached)\0");
        assert_eq!(detached.branch, None);
        assert!(!detached.upstream);
    }

    #[test]
    fn reads_status_and_finds_child_repositories() {
        let parent = Fixture::new("groups");
        let child = parent.0.join("servizio-b");
        std::fs::create_dir(&child).unwrap();
        crate::repository::git(&child, &["init", "--initial-branch=main"]).unwrap();
        std::fs::create_dir(parent.0.join("non-repo")).unwrap();
        std::fs::create_dir(parent.0.join(".nascosta")).unwrap();
        std::fs::write(parent.0.join("file.txt"), "x").unwrap();
        let found = find_repositories(&parent.0).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|repo| repo.name.as_str())
                .collect::<Vec<_>>()[1..],
            ["servizio-b"]
        );
        let status = read_group_status(&parent.0.to_string_lossy());
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.error, None);
        assert_eq!(status.last_commit_at, None);
        assert_eq!(status.last_push_at, None);
        assert!(status.changes >= 1);

        // Once a commit exists, last_commit_at is populated.
        crate::repository::git(&parent.0, &["add", "file.txt"]).unwrap();
        crate::repository::git(
            &parent.0,
            &["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-m", "init"],
        )
        .unwrap();
        let committed = read_group_status(&parent.0.to_string_lossy());
        assert!(committed.last_commit_at.is_some());
        assert_eq!(committed.last_push_at, None);
        assert!(read_group_status("/percorso/inesistente").error.is_some());
    }

    #[test]
    fn scans_project_folder_up_to_two_levels_and_skips_hidden_and_build_dirs() {
        let root = std::env::temp_dir().join(format!(
            "gitilla-project-scan-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let alpha = root.join("alpha");
        let nested_group = root.join("services");
        let nested_api = nested_group.join("beta-api");
        let deep_ignored = root.join("a").join("b").join("too-deep");
        let inside_alpha = alpha.join("nested-submodule-dir");
        let hidden = root.join(".hidden-repo");
        let node_mods = root.join("node_modules").join("pkg-repo");

        for dir in [&alpha, &nested_api, &deep_ignored, &inside_alpha, &hidden, &node_mods] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::create_dir(dir.join(".git")).unwrap();
        }
        std::fs::create_dir_all(root.join("plain-folder")).unwrap();

        let scan = scan_project_folder(&root).unwrap();
        assert!(!scan.is_repository);
        assert_eq!(
            scan.repositories
                .iter()
                .map(|r| (r.name.as_str(), r.relative_path.as_str()))
                .collect::<Vec<_>>(),
            vec![("alpha", "alpha"), ("beta-api", "services/beta-api")]
        );

        // If root itself is also a Git repo, is_repository is true while child repos are still listed.
        std::fs::create_dir(root.join(".git")).unwrap();
        let both = scan_project_folder(&root).unwrap();
        assert!(both.is_repository);
        assert_eq!(both.repositories.len(), 2);

        let _ = std::fs::remove_dir_all(&root);
        assert!(scan_project_folder(&root).is_err());
    }
}
