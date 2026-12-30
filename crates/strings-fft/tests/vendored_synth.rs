// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the vendored Viola Ex Machina synth tests from the workspace test suite.

#![allow(clippy::all)]

#[rustfmt::skip]
#[path = "../../../third_party/viola-ex-machina-synth/tests/test_filter.rs"]
mod test_filter;

#[rustfmt::skip]
#[path = "../../../third_party/viola-ex-machina-synth/tests/test_random.rs"]
mod test_random;

#[rustfmt::skip]
#[path = "../../../third_party/viola-ex-machina-synth/tests/test_resampler.rs"]
mod test_resampler;

#[rustfmt::skip]
#[path = "../../../third_party/viola-ex-machina-synth/tests/test_reverb.rs"]
mod test_reverb;

// The synth crate is outside the workspace, so its own unit tests do not run here; this file needs
// nothing else from the crate, so its tests run from this binary.
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../third_party/viola-ex-machina-synth/src/spectral.rs"]
mod spectral;
