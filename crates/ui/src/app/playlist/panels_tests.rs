// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn what_does_not_fit_leaves_room_for_the_overflow_button() {
    let widths = [30.0; 4];
    assert_eq!(shown(&widths, 120.0), 4, "all fit, with no button");
    assert_eq!(shown(&widths, 119.0), 2, "one gives its place to the button");
    assert_eq!(shown(&widths, 30.0), 0, "the button alone");
    assert_eq!(shown(&widths, 0.0), 0);
    assert_eq!(shown(&[], 0.0), 0);
}
