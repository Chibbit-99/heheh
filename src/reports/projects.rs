use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    chat_extras::Turn,
    report::{prefix, replies_reports},
};
use crate::files::{FileTurn, conversation_files};

pub const MAX_PROJECTS: usize = 50;
pub const MAX_PROJECT_NAME: usize = 80;
pub const MAX_PROJECT_DESCRIPTION: usize = 300;
pub const MAX_PROJECT_INSTRUCTIONS: usize = 8000;
pub const MAX_PROJECT_FILES: usize = 20;
pub const MAX_PROJECT_FILE_CHARS: usize = 100_000;
pub const MAX_PROJECT_KNOWLEDGE_CHARS: usize = 300_000;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
    pub name: String,
    pub content: String,
    #[serde(default)]
    pub added_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub files: Vec<ProjectFile>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub updated_at: i64,
    pub files: usize,
}
impl Project {
    pub fn summary(&self) -> ProjectSummary {
        ProjectSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            updated_at: self.updated_at,
            files: self.files.len(),
        }
    }
    pub fn knowledge_chars(&self) -> usize {
        self.files
            .iter()
            .map(|file| file.content.encode_utf16().count())
            .sum()
    }
    pub fn prompt(&self) -> String {
        let mut parts = vec![format!(
            "This chat is part of the person's project \"{}\".",
            self.name
        )];
        let instructions = self.instructions.trim();
        if !instructions.is_empty() {
            parts.push(format!("Their instructions for the project, to follow in every reply:\n<instructions>\n{instructions}\n</instructions>"));
        }
        if !self.files.is_empty() {
            let files = self
                .files
                .iter()
                .map(|file| {
                    format!(
                        "<file name=\"{}\">\n{}\n</file>",
                        file.name.replace('"', "'"),
                        file.content
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            parts.push(format!("Files in the project, the person's own documents, to draw on when they help. Name the file when you use one.\n{files}"));
        }
        parts.join("\n\n")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtifactKind {
    Report,
    File,
    App,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactSummary {
    pub id: String,
    pub kind: ArtifactKind,
    pub title: String,
    pub preview: String,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}
fn flat(text: &str, limit: usize) -> String {
    prefix(
        &text.split_whitespace().collect::<Vec<_>>().join(" "),
        limit,
    )
    .to_owned()
}

pub fn chat_artifacts(
    id: &str,
    title: &str,
    updated_at: i64,
    turns: &[Turn],
    project: Option<&str>,
) -> Vec<ArtifactSummary> {
    let artifact = |kind: ArtifactKind, name: String, preview: String| {
        let label = match kind {
            ArtifactKind::Report => "report",
            ArtifactKind::File => "file",
            ArtifactKind::App => "app",
        };
        ArtifactSummary {
            id: format!("{id}:{label}:{name}"),
            kind,
            title: name,
            preview,
            updated_at,
            chat_id: Some(id.to_owned()),
            chat_title: Some(title.to_owned()),
            project: project.filter(|name| !name.is_empty()).map(str::to_owned),
        }
    };
    let mut reports = Vec::<ArtifactSummary>::new();
    for report in turns
        .iter()
        .filter(|turn| turn.role == "assistant")
        .flat_map(|turn| replies_reports(&turn.content))
    {
        let preview = flat(
            &report
                .summary
                .replace(['#', '*', '_', '`', '>', '|', '-'], " "),
            180,
        );
        let next = artifact(ArtifactKind::Report, report.title, preview);
        if let Some(current) = reports.iter_mut().find(|item| item.title == next.title) {
            *current = next;
        } else {
            reports.push(next);
        }
    }
    let file_turns: Vec<_> = turns
        .iter()
        .map(|turn| FileTurn {
            role: &turn.role,
            content: &turn.content,
        })
        .collect();
    reports.extend(
        conversation_files(&file_turns)
            .files
            .into_iter()
            .filter_map(|(name, versions)| {
                let latest = versions.last()?;
                Some(artifact(
                    ArtifactKind::File,
                    name,
                    flat(&latest.content, 180),
                ))
            }),
    );
    reports
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProjectPatch {
    pub name: Value,
    pub description: Value,
    pub instructions: Value,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AddedProjectFiles {
    pub project: Project,
    pub skipped: Vec<String>,
}

pub struct ProjectsStore {
    path: PathBuf,
    projects: Vec<Project>,
}
impl ProjectsStore {
    pub fn open(path: impl Into<PathBuf>, now: i64) -> io::Result<Self> {
        let path = path.into();
        let loaded = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Vec<Value>>(&bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        let projects = loaded
            .iter()
            .filter_map(|data| {
                Some(Project {
                    id: data["id"].as_str()?.to_owned(),
                    name: data["name"].as_str()?.to_owned(),
                    description: data["description"].as_str().unwrap_or_default().to_owned(),
                    instructions: data["instructions"].as_str().unwrap_or_default().to_owned(),
                    files: data["files"]
                        .as_array()?
                        .iter()
                        .filter_map(|file| serde_json::from_value(file.clone()).ok())
                        .collect(),
                    created_at: data["createdAt"].as_i64().unwrap_or(now),
                    updated_at: data["updatedAt"].as_i64().unwrap_or(now),
                })
            })
            .collect();
        Ok(Self { path, projects })
    }
    fn save(&mut self, next: Vec<Project>) -> io::Result<()> {
        let parent = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(&mut temporary, &next)?;
        temporary.as_file().sync_all()?;
        temporary.persist(&self.path)?;
        self.projects = next;
        Ok(())
    }
    pub fn list(&self) -> Vec<ProjectSummary> {
        let mut sorted: Vec<_> = self.projects.iter().map(Project::summary).collect();
        sorted.sort_by_key(|project| std::cmp::Reverse(project.updated_at));
        sorted
    }
    pub fn get(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|project| project.id == id)
    }
    pub fn create(&mut self, name: &str, now: i64) -> io::Result<Project> {
        if self.projects.len() >= MAX_PROJECTS {
            return Err(io::Error::other(format!(
                "There can be up to {MAX_PROJECTS} projects"
            )));
        }
        let mut bytes = [0; 16];
        rand::rng().fill_bytes(&mut bytes);
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let id = bytes
            .iter()
            .enumerate()
            .map(|(index, byte)| {
                if [4, 6, 8, 10].contains(&index) {
                    format!("-{byte:02x}")
                } else {
                    format!("{byte:02x}")
                }
            })
            .collect::<String>();
        let name = flat(name, MAX_PROJECT_NAME);
        let project = Project {
            id,
            name: if name.is_empty() {
                "Untitled project".to_owned()
            } else {
                name
            },
            description: String::new(),
            instructions: String::new(),
            files: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        let mut next = self.projects.clone();
        next.push(project.clone());
        self.save(next)?;
        Ok(project)
    }
    fn change(
        &mut self,
        id: &str,
        now: i64,
        change: impl FnOnce(&mut Project),
    ) -> io::Result<Project> {
        let mut next = self.projects.clone();
        let entry = next
            .iter_mut()
            .find(|project| project.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No such project"))?;
        change(entry);
        entry.updated_at = now;
        let saved = entry.clone();
        self.save(next)?;
        Ok(saved)
    }
    pub fn update(&mut self, id: &str, patch: &ProjectPatch, now: i64) -> io::Result<Project> {
        self.change(id, now, |project| {
            if let Some(name) = patch.name.as_str() {
                let name = flat(name, MAX_PROJECT_NAME);
                if !name.is_empty() {
                    project.name = name;
                }
            }
            if let Some(description) = patch.description.as_str() {
                project.description = flat(description, MAX_PROJECT_DESCRIPTION);
            }
            if let Some(instructions) = patch.instructions.as_str() {
                project.instructions = prefix(instructions, MAX_PROJECT_INSTRUCTIONS).to_owned();
            }
        })
    }
    pub fn delete(&mut self, id: &str) -> io::Result<()> {
        self.save(
            self.projects
                .iter()
                .filter(|project| project.id != id)
                .cloned()
                .collect(),
        )
    }
    pub fn add_files(
        &mut self,
        id: &str,
        paths: &[PathBuf],
        now: i64,
    ) -> io::Result<AddedProjectFiles> {
        let mut skipped = Vec::new();
        let mut read = Vec::new();
        for path in paths.iter().take(MAX_PROJECT_FILES) {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let read_text = || -> io::Result<String> {
                let file = File::open(path)?;
                let metadata = file.metadata()?;
                let bound = (MAX_PROJECT_FILE_CHARS * 4) as u64;
                if !metadata.is_file() || metadata.len() > bound {
                    return Err(io::Error::other("File exceeds size limits"));
                }
                let mut buffer = Vec::new();
                file.take(bound + 1).read_to_end(&mut buffer)?;
                if buffer.len() as u64 > bound {
                    return Err(io::Error::other("File exceeds size limits"));
                }
                Ok(String::from_utf8_lossy(&buffer).into_owned())
            };
            match read_text() {
                Ok(content) => read.push((name, content)),
                Err(_) => skipped.push(name),
            }
        }
        let added = self.add_text(id, read, now)?;
        skipped.extend(added.skipped);
        Ok(AddedProjectFiles {
            project: added.project,
            skipped,
        })
    }
    pub fn add_text(
        &mut self,
        id: &str,
        files: Vec<(String, String)>,
        now: i64,
    ) -> io::Result<AddedProjectFiles> {
        let mut skipped = Vec::new();
        let mut read = Vec::new();
        for (name, content) in files.into_iter().take(MAX_PROJECT_FILES) {
            let name = Path::new(&name)
                .file_name()
                .and_then(|name| name.to_str())
                .map_or("file.txt", |name| prefix(name, 200))
                .to_owned();
            if content.contains('\0')
                || content.matches('\u{fffd}').take(21).count() > 20
                || content.encode_utf16().count() > MAX_PROJECT_FILE_CHARS
            {
                skipped.push(name);
            } else {
                read.push(ProjectFile {
                    name,
                    content,
                    added_at: now,
                });
            }
        }
        let project = self.change(id, now, |project| {
            project
                .files
                .retain(|file| !read.iter().any(|added| file.name == added.name));
            project.files.extend(read);
            while project.files.len() > MAX_PROJECT_FILES
                || project.knowledge_chars() > MAX_PROJECT_KNOWLEDGE_CHARS
            {
                if let Some(dropped) = project.files.pop() {
                    skipped.push(dropped.name);
                }
            }
            project
                .files
                .sort_by_cached_key(|file| file.name.to_lowercase());
        })?;
        Ok(AddedProjectFiles { project, skipped })
    }
    pub fn remove_file(&mut self, id: &str, name: &str, now: i64) -> io::Result<Project> {
        self.change(id, now, |project| {
            project.files.retain(|file| file.name != name)
        })
    }
}
