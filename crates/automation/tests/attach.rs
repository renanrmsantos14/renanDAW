// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's endpoints end to end (ADR 0028): one instance per build, and an agent that waits
//! for the person's answer and then works on the window's projects through its job queue.

#![allow(clippy::panic, clippy::unwrap_used)] // test helpers outside #[test] functions

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use renandaw_automation::endpoint::{self, Endpoint};
use renandaw_automation::{ActionAsk, AgentWork, AppEndpoints, AppEvent, StartError};
use renandaw_session::{Projects, Session};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// A folder of its own per test, so each test is a build of its own.
fn build_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("renandaw-attach-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn start(folder: &std::path::Path) -> AppEndpoints {
    match AppEndpoints::start(folder, Arc::new(|| {})) {
        Ok(endpoints) => endpoints,
        Err(e) => panic!("{e:?}"),
    }
}

/// Runs `step` as the window would, every few milliseconds, until it returns `Some`.
fn frames<T>(mut step: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(value) = step() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_second_start_of_the_build_hands_its_project_to_the_first() {
    let folder = build_folder("instance");
    let first = start(&folder);
    let Err(StartError::Running(running)) = AppEndpoints::start(&folder, Arc::new(|| {})) else {
        panic!("a second start of the same build must find the first");
    };
    let project = folder.join("song.renandaw");
    std::fs::write(&project, b"{}").unwrap();
    running.hand_over(std::slice::from_ref(&project)).unwrap();
    let files = frames(|| first.take_opens());
    assert_eq!(files.len(), 1);
    assert!(files[0].ends_with("song.renandaw"), "{files:?}");
    // A start with no project only brings the window forward.
    running.hand_over(&[]).unwrap();
    assert_eq!(frames(|| first.take_opens()), Vec::<PathBuf>::new());
    // Another build's folder is another build.
    let other = start(&build_folder("instance-other"));
    drop(other);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A client speaking MCP line by line over the build's MCP endpoint, on the endpoints' runtime.
/// `calls` are sent after the handshake; each answer (or `None` when the connection closed)
/// comes back on the returned channel.
fn agent(endpoints: &AppEndpoints, folder: &std::path::Path, calls: Vec<Value>) -> mpsc::Receiver<Option<Value>> {
    let (send, answers) = stepped_agent(endpoints, folder);
    for call in calls {
        send.send(call).unwrap();
    }
    answers
}

/// A connected client that sends one settled tool call per value sent on the returned channel.
fn stepped_agent(
    endpoints: &AppEndpoints,
    folder: &std::path::Path,
) -> (tokio::sync::mpsc::UnboundedSender<Value>, mpsc::Receiver<Option<Value>>) {
    let key = endpoint::build_key(folder);
    let (calls, mut incoming) = tokio::sync::mpsc::unbounded_channel();
    let (send, answers) = mpsc::channel();
    endpoints.runtime().spawn(async move {
        let stream = loop {
            match endpoint::connect(&key, Endpoint::Mcp).await {
                Ok(stream) => break stream,
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        };
        let (read, mut write) = tokio::io::split(stream);
        let mut lines = BufReader::new(read).lines();
        let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "Test agent", "version": "1"}}});
        send_line(&mut write, init).await;
        let _ = lines.next_line().await;
        send_line(&mut write, json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
        let mut id = 0;
        while let Some(call) = incoming.recv().await {
            id += 1;
            let request = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": call});
            if !send_line(&mut write, request).await {
                let _ = send.send(None);
                return;
            }
            let answer = loop {
                match lines.next_line().await {
                    Ok(Some(line)) => {
                        let value: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                        if value["id"] == json!(id) {
                            break Some(value);
                        }
                    }
                    _ => break None,
                }
            };
            let closed = answer.is_none();
            let _ = send.send(answer);
            if closed {
                return;
            }
        }
    });
    (calls, answers)
}

/// Sends one JSON-RPC message as a line; false when the connection is gone.
async fn send_line(write: &mut (impl tokio::io::AsyncWrite + Unpin), message: Value) -> bool {
    let mut text = message.to_string();
    text.push('\n');
    write.write_all(text.as_bytes()).await.is_ok() && write.flush().await.is_ok()
}

fn text(answer: &Value) -> String {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

fn is_error(answer: &Value) -> bool {
    answer["result"]["isError"] == json!(true)
}

#[test]
fn an_allowed_agent_works_on_the_windows_projects() {
    let folder = build_folder("allow");
    let endpoints = start(&folder);
    endpoints.set_enabled(true);
    let mut projects = Projects::new();
    let calls = vec![json!({"name": "command_run", "arguments": {"id": "project.list"}})];
    let answers = agent(&endpoints, &folder, calls);
    // The agent connects and the window is asked about it; nothing runs before the answer.
    let (connection, client) = frames(|| {
        endpoints.take_events().into_iter().find_map(|e| match e {
            AppEvent::Ask { connection, client } => Some((connection, client)),
            _ => None,
        })
    });
    assert_eq!(client, "Test agent");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(endpoints.run_jobs(&mut projects), 0, "a call waits for the person's answer");
    assert!(answers.try_recv().is_err());
    assert!(endpoints.connected().is_empty());
    endpoints.answer(connection, true);
    assert_eq!(endpoints.connected(), vec![(connection, "Test agent".to_string())]);
    // The window runs the agent's work between frames.
    let listed = frames(|| {
        endpoints.run_jobs(&mut projects);
        answers.try_recv().ok()
    })
    .unwrap();
    assert!(!is_error(&listed), "{listed}");
    // The person disconnects it.
    endpoints.disconnect(connection);
    frames(|| endpoints.take_events().into_iter().any(|e| e == AppEvent::Gone { connection }).then_some(()));
    assert!(endpoints.connected().is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The window with two tabs open, so closing one leaves a project.
fn two_projects() -> Projects {
    let mut projects = Projects::new();
    for _ in 0..2 {
        projects.add(Session::new(renandaw_model::Project::default()), None).unwrap();
    }
    projects
}

/// Runs the window until the agent asks for the person's permission for one action.
fn asked(endpoints: &AppEndpoints, projects: &mut Projects) -> (u64, ActionAsk) {
    frames(|| {
        endpoints.run_jobs(projects);
        endpoints.take_events().into_iter().find_map(|e| match e {
            AppEvent::AskAction { request, client, what, .. } => {
                assert_eq!(client, "Test agent");
                Some((request, what))
            }
            _ => None,
        })
    })
}

/// Runs the window until the agent has its answer.
fn answered(endpoints: &AppEndpoints, projects: &mut Projects, answers: &mpsc::Receiver<Option<Value>>) -> Value {
    frames(|| {
        endpoints.run_jobs(projects);
        answers.try_recv().ok()
    })
    .unwrap()
}

/// A connected agent the person already let in.
fn allowed(
    endpoints: &AppEndpoints,
    folder: &std::path::Path,
) -> (u64, tokio::sync::mpsc::UnboundedSender<Value>, mpsc::Receiver<Option<Value>>) {
    endpoints.set_enabled(true);
    let (calls, answers) = stepped_agent(endpoints, folder);
    let connection = frames(|| {
        endpoints.take_events().into_iter().find_map(|e| match e {
            AppEvent::Ask { connection, .. } => Some(connection),
            _ => None,
        })
    });
    endpoints.answer(connection, true);
    (connection, calls, answers)
}

#[test]
fn closing_a_project_runs_only_after_the_person_allows_that_action() {
    let folder = build_folder("close");
    let endpoints = start(&folder);
    let mut projects = two_projects();
    let (_, calls, answers) = allowed(&endpoints, &folder);
    let first = projects.active().unwrap().0;
    let close = json!({"name": "command_run", "arguments": {"id": "project.close", "params": {"project": first}}});

    // Denied: the project stays, and the agent reads why.
    calls.send(close.clone()).unwrap();
    let (request, what) = asked(&endpoints, &mut projects);
    assert!(!what.title.is_empty());
    std::thread::sleep(Duration::from_millis(100));
    endpoints.run_jobs(&mut projects);
    assert!(answers.try_recv().is_err(), "nothing runs before the person's answer");
    endpoints.answer_action(request, false);
    let denied = answered(&endpoints, &mut projects, &answers);
    assert!(is_error(&denied) && text(&denied).contains("did not allow this action"), "{denied}");
    assert_eq!(projects.active().unwrap().0, first);

    // Allowed once: this close runs, and the next one asks again.
    calls.send(close).unwrap();
    let (again, _) = asked(&endpoints, &mut projects);
    assert_ne!(again, request);
    endpoints.answer_action(again, true);
    let closed = answered(&endpoints, &mut projects, &answers);
    assert!(!is_error(&closed), "{closed}");
    assert_ne!(projects.active().unwrap().0, first);
    let next = projects.active().unwrap().0;
    calls
        .send(json!({"name": "command_run", "arguments": {"id": "project.close", "params": {"project": next}}}))
        .unwrap();
    let (third, _) = asked(&endpoints, &mut projects);
    endpoints.answer_action(third, false);
    assert!(is_error(&answered(&endpoints, &mut projects, &answers)));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_close_allowed_before_the_project_changed_asks_again() {
    let folder = build_folder("changed");
    let endpoints = start(&folder);
    let mut projects = two_projects();
    let (_, calls, answers) = allowed(&endpoints, &folder);
    let first = projects.active().unwrap();
    let close = json!({"name": "command_run", "arguments": {"id": "project.close", "params": {"project": first.0}}});
    calls.send(close.clone()).unwrap();
    let (request, before) = asked(&endpoints, &mut projects);
    assert!(!before.details[0].contains("not saved"), "{before:?}");
    // The person works on while the question waits, then allows what they read.
    projects.execute("transport.setTempo", &json!({"bpm": 97.0})).unwrap();
    endpoints.answer_action(request, true);
    let refused = answered(&endpoints, &mut projects, &answers);
    assert!(is_error(&refused) && text(&refused).contains("changed while the question waited"), "{refused}");
    assert_eq!(projects.active(), Some(first));

    calls.send(close).unwrap();
    let (request, after) = asked(&endpoints, &mut projects);
    assert!(after.details[0].contains("not saved"), "{after:?}");
    endpoints.answer_action(request, true);
    assert!(!is_error(&answered(&endpoints, &mut projects, &answers)));
    assert_ne!(projects.active(), Some(first));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_question_ends_when_its_agent_is_disconnected() {
    let folder = build_folder("gone");
    let endpoints = start(&folder);
    let mut projects = two_projects();
    let (connection, calls, _answers) = allowed(&endpoints, &folder);
    let first = projects.active().unwrap().0;
    calls
        .send(json!({"name": "command_run", "arguments": {"id": "project.close", "params": {"project": first}}}))
        .unwrap();
    let (request, _) = asked(&endpoints, &mut projects);
    endpoints.disconnect(connection);
    let mut seen = Vec::new();
    frames(|| {
        endpoints.run_jobs(&mut projects);
        seen.extend(endpoints.take_events());
        seen.contains(&AppEvent::Gone { connection }).then_some(())
    });
    // A late Allow does nothing.
    endpoints.answer_action(request, true);
    std::thread::sleep(Duration::from_millis(100));
    endpoints.run_jobs(&mut projects);
    assert_eq!(projects.active().unwrap().0, first);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn opening_a_project_is_the_windows_work_once_allowed_and_folders_stay_the_persons() {
    let folder = build_folder("open");
    let endpoints = start(&folder);
    let mut projects = Projects::new();
    let (_, calls, answers) = allowed(&endpoints, &folder);
    let song = folder.join("song.renandaw");
    std::fs::write(&song, b"").unwrap();
    calls.send(json!({"name": "project_open", "arguments": {"path": song}})).unwrap();
    let (request, what) = asked(&endpoints, &mut projects);
    assert!(what.details.iter().any(|d| d.contains("song.renandaw")), "{what:?}");
    assert!(endpoints.take_agent_tasks().is_empty(), "the window opens nothing before the answer");
    endpoints.answer_action(request, true);
    let task = frames(|| endpoints.take_agent_tasks().pop());
    assert!(matches!(&task.work, AgentWork::Open(path) if path.ends_with("song.renandaw")), "{:?}", task.work);
    task.answer(Err("not a project".into()));
    let failed = answered(&endpoints, &mut projects, &answers);
    assert!(is_error(&failed) && text(&failed).contains("not a project"), "{failed}");

    // Which folders the app reads is never an agent's choice: refused without a question.
    calls
        .send(json!({"name": "command_run", "arguments": {"id": "plugin.addFolder", "params": {"path": folder}}}))
        .unwrap();
    let refused = answered(&endpoints, &mut projects, &answers);
    assert!(is_error(&refused), "{refused}");
    assert!(endpoints.take_events().is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn reasking_allowed_agents_asks_again_and_lets_them_work_after_allow() {
    let folder = build_folder("reask");
    let endpoints = start(&folder);
    endpoints.set_enabled(true);
    let mut projects = Projects::new();
    let (calls, answers) = stepped_agent(&endpoints, &folder);
    let connection = frames(|| {
        endpoints.take_events().into_iter().find_map(|e| match e {
            AppEvent::Ask { connection, .. } => Some(connection),
            _ => None,
        })
    });
    endpoints.answer(connection, true);
    let call = json!({"name": "command_run", "arguments": {"id": "project.list"}});
    calls.send(call.clone()).unwrap();
    let first = frames(|| {
        endpoints.run_jobs(&mut projects);
        answers.try_recv().ok()
    })
    .unwrap();
    assert!(!is_error(&first), "{first}");
    assert_eq!(endpoints.connected(), vec![(connection, "Test agent".to_string())]);

    // Closing or replacing the last project with a remembered decision made calls wait again.
    endpoints.reask_allowed();
    assert!(endpoints.connected().is_empty());
    let (again, client) = frames(|| {
        endpoints.take_events().into_iter().find_map(|e| match e {
            AppEvent::Ask { connection, client } => Some((connection, client)),
            _ => None,
        })
    });
    assert_eq!(again, connection);
    assert_eq!(client, "Test agent");
    endpoints.answer(connection, true);
    assert_eq!(endpoints.connected(), vec![(connection, "Test agent".to_string())]);
    calls.send(call).unwrap();
    let second = frames(|| {
        endpoints.run_jobs(&mut projects);
        answers.try_recv().ok()
    })
    .unwrap();
    assert!(!is_error(&second), "{second}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_denied_agent_is_disconnected_and_nothing_listens_while_agents_are_off() {
    let folder = build_folder("deny");
    let endpoints = start(&folder);
    let key = endpoint::build_key(&folder);
    // Off by default: nothing listens.
    let absent = endpoints.runtime().block_on(endpoint::connect(&key, Endpoint::Mcp));
    assert!(absent.is_err_and(|e| endpoint::is_absent(&e)));
    endpoints.set_enabled(true);
    let mut projects = Projects::new();
    let answers = agent(&endpoints, &folder, vec![json!({"name": "command_run", "arguments": {"id": "project.list"}})]);
    let connection = frames(|| {
        endpoints.take_events().into_iter().find_map(|e| match e {
            AppEvent::Ask { connection, .. } => Some(connection),
            _ => None,
        })
    });
    endpoints.answer(connection, false);
    let answer = frames(|| {
        endpoints.run_jobs(&mut projects);
        answers.try_recv().ok()
    });
    if let Some(answer) = answer {
        assert!(is_error(&answer) && text(&answer).contains("did not allow"), "{answer}");
    }
    assert!(endpoints.connected().is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}
