// SPDX-License-Identifier: GPL-3.0-only
pub type Partition<T> = rv_Partition<T>;

mod host {
    use super::RvList;
    use std::convert::TryFrom as _;

    // Even a zero-sized element must respect the target's index limit.
    pub(super) async fn rv_reserve<T>(count: u64) -> Option<RvList<T>> {
        let n = usize::try_from(count).ok()?;
        if n > isize::MAX as usize { return None; }
        let mut items = Vec::new();
        items.try_reserve_exact(n).ok()?;
        Some(RvList::from_vec(items))
    }
}
