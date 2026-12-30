// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `lane.*` commands: the rows of the Playlist, which are the arrangement lanes that belong to
//! no track, named by their number as `pattern.place` names them.

use super::*;

pub(super) static COMMANDS: &[CommandSpec] = &[CommandSpec {
    id: "lane.rename",
    label: "Rename a row of the Playlist; a row not used yet is made, with the rows before it",
    params: &[
        param("row", ParamType::Integer, "which free playlist row, from 0, as in pattern.place"),
        param("name", ParamType::Text, "its new name, not empty"),
    ],
    kind: CommandKind::EDIT,
    run: rename,
    policy: Policy::UNHEARD,
}];

fn rename(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let row = args.index("row", "a free row")?;
    let name = args.name("name")?;
    let p = &mut session.project;
    let index = pattern::free_row(p, row)?;
    let lane = p.arrangement.lanes.get_mut(index).ok_or("the row is missing")?;
    lane.name.clone_from(&name);
    Ok(json!({ "row": row, "lane": lane.id.0, "name": name }))
}
