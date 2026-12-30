// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an agent may do through the MCP server (#764 › 12): the commands it may not run, the
//! file a save without a path writes, and the folders a call may read and write.

use super::*;

/// The file `project.save` without a path would write, and whose folder `project.autosave` and
/// `project.collect` without a folder write into, and `clip.reverse` beside: the source of the
/// project it runs in. `None` for every other command.
pub(super) fn save_source(projects: &mut Projects, target: Option<ProjectId>, id: &str) -> Option<PathBuf> {
    if !matches!(id, "project.save" | "project.autosave" | "project.collect" | "clip.reverse") {
        return None;
    }
    projects.session_mut(target).ok()?.source().map(Path::to_path_buf)
}

/// Why an agent may never run command `id`, if it may not.
pub(super) fn refused(id: &str) -> Option<String> {
    match renandaw_session::policy(id).map(|p| p.agents) {
        Some(Agents::Denied(why)) => Some(format!("{id} is not available to agents: {why}")),
        _ => None,
    }
}

/// Whether the person decides about command `id` with `params` each time an agent attached to
/// the app runs it: it closes a tab or changes the app's own settings.
pub(super) fn needs_approval(id: &str, params: Option<&Value>) -> bool {
    if matches!(renandaw_session::policy(id).map(|p| p.agents), Some(Agents::AsksWhenAttached)) {
        return true;
    }
    let sets_backups = params.is_some_and(|p| p.get("interval").is_some() || p.get("cleanUp").is_some());
    id == "project.autosave" && sets_backups
}

/// The most of a value the question shows; the rest is counted, never left out unsaid.
const SHOWN: usize = 160;

/// Characters that draw nothing or turn the reading direction: a value could pass for another.
fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

pub(super) fn shown(value: &Value) -> String {
    let text = value.as_str().map_or_else(|| value.to_string(), str::to_string);
    // A line break would let a value pass for another line.
    let chars: Vec<char> = text.chars().map(|c| if hides(c) { ' ' } else { c }).collect();
    if chars.len() <= SHOWN {
        return chars.into_iter().collect();
    }
    // Both ends: a path says at its end which file it is.
    let (start, end) = (&chars[..SHOWN / 2], &chars[chars.len() - SHOWN / 2..]);
    format!(
        "{}… ({} more characters) …{}",
        start.iter().collect::<String>(),
        chars.len() - SHOWN,
        end.iter().collect::<String>()
    )
}

/// The project `project.close` closes.
fn closes(id: &str, params: &Value) -> Option<ProjectId> {
    if id != "project.close" {
        return None;
    }
    params.get("project").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).map(ProjectId)
}

/// Runs `f` in the window. Before a close it first reads what the person changed in the
/// project's plug-in windows, as the person's own Close does, so [`question`] counts it.
pub(super) async fn with_edits_read<T: Send + 'static>(
    app: &AppHost,
    id: &str,
    params: &Value,
    f: impl FnOnce(&mut Projects) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let closing = closes(id, params);
    let mut f = Some(f);
    app.poll(move |projects, cancelled| {
        if cancelled {
            return Some(Err("the request was cancelled".into()));
        }
        if let Some(session) = closing.and_then(|project| projects.get_mut(project))
            && !session.rack_mut().poll_edits()
        {
            return None;
        }
        f.take().map(|f| f(projects))
    })
    .await
}

/// What the person is asked about command `id` with `params`: what the command does, and every
/// parameter as given.
pub(super) fn question(projects: &Projects, id: &str, params: &Value) -> Result<ActionAsk, String> {
    if id == "project.close" {
        let project = closes(id, params).ok_or("give project, an id from project.list")?;
        let name = projects.name(project).ok_or("no open project has that id; project.list shows them")?;
        let unsaved = projects.get(project).is_some_and(Session::has_unsaved_changes);
        let lost = if unsaved {
            "It has changes that are not saved: they are lost, with its undo history."
        } else {
            "Its undo history is lost."
        };
        return Ok(ActionAsk {
            title: format!("Close the project {}", shown(&json!(name))),
            details: vec![lost.into()],
        });
    }
    let label = renandaw_session::command_label(id).unwrap_or(id);
    // The label's first part says what it does; the rest explains the parameters.
    let title = label.split([':', ';', '(']).next().unwrap_or(label).trim();
    let mut details = vec![format!("Command: {id}")];
    if let Some(params) = params.as_object() {
        details.extend(params.iter().map(|(name, value)| format!("{name}: {}", shown(value))));
    }
    Ok(ActionAsk { title: title.into(), details })
}

/// The file rules a call follows.
#[derive(Clone)]
pub(super) enum Files {
    /// The roots `renandaw-cli mcp` was given at launch.
    Fixed(Arc<Workspace>),
    /// Attached to the app: the folder of the project the call acts on, and the library to read.
    PerProject,
}

impl Files {
    pub(super) fn workspace(&self, projects: &mut Projects, target: Option<ProjectId>) -> Workspace {
        match self {
            Files::Fixed(workspace) => Workspace::clone(workspace),
            Files::PerProject => {
                let folder = projects
                    .session_mut(target)
                    .ok()
                    .and_then(|s| s.source().and_then(Path::parent).map(Path::to_path_buf))
                    .filter(|f| !f.as_os_str().is_empty());
                let library: Vec<PathBuf> = projects.file_library_mut().folders().into_iter().map(|f| f.path).collect();
                let (include_project, folders) = projects.mcp_write_folders();
                Workspace::attached(folder.as_deref(), &library).with_write_folders(include_project, folders)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_value_shows_both_ends_and_counts_the_rest() {
        let path = format!("/music/{}/other.renandaw", "a".repeat(300));
        let text = shown(&json!(path));
        assert!(text.starts_with("/music/a") && text.ends_with("/other.renandaw"), "{text}");
        assert!(text.contains(&format!("({} more characters)", path.len() - SHOWN)), "{text}");
        assert_eq!(shown(&json!("a".repeat(SHOWN))), "a".repeat(SHOWN));
    }

    #[test]
    fn characters_that_hide_or_reorder_text_are_blanked() {
        assert_eq!(shown(&json!("a\nb\u{202E}c\u{200B}d\u{FEFF}e")), "a b c d e");
        assert_eq!(shown(&json!("Canção")), "Canção");
    }
}
