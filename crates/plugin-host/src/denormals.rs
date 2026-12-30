// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Subnormal flushing for the host's audio threads. The processor-specific implementation and
//! its tests live in `renandaw_ipc::denormals`, which both the host and native audio devices use.

pub(crate) use renandaw_ipc::denormals::Flush;
#[cfg(test)]
pub(crate) use renandaw_ipc::denormals::clear;
