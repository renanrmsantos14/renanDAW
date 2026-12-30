// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("usage: validate <device.sd>")?;
    let graph = renandaw_device_sdk::DeviceGraph::read_file(std::path::Path::new(&path))?;
    match graph.role {
        renandaw_device_sdk::DeviceRole::Effect => {
            let _prepared = graph.compile()?;
        }
        renandaw_device_sdk::DeviceRole::MidiEffect => {
            let _prepared = graph.compile_midi()?;
        }
        renandaw_device_sdk::DeviceRole::Instrument => {
            let _prepared = graph.compile_instrument_at(48_000.0)?;
        }
    }
    println!(
        "Valid {:?}: {} ({} nodes, {} parameters)",
        graph.role,
        graph.name,
        graph.nodes.len(),
        graph.parameters.len()
    );
    Ok(())
}
