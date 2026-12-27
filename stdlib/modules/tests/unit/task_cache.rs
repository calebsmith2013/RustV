// SPDX-License-Identifier: GPL-3.0-only
use super::*;

// If a forwarding expression snapshots the entire cache, the first
// mutation of a shared link list copies every key. A full index can
// relink, replace and reuse entries in the existing allocation.
#[test]
fn a_full_cache_keeps_its_link_storage() {
    fn links(cache: &Cache<u64>) -> *const state::rv__Link {
        let entries = cache.0.lock().unwrap();
        entries.index.as_ref().unwrap().p_entries.as_slice().as_ptr()
    }

    rustv_std::block_on(async {
        let cache = rv_cache(128).await;
        for id in 0..128 {
            rv_cache_put(cache.clone(), id.to_string(), id).await;
        }
        let initial = links(&cache);
        assert_eq!(rv_cache_get(cache.clone(), "0".into()).await, Some(0));
        assert_eq!(links(&cache), initial);
        rv_cache_put(cache.clone(), "new".into(), 128).await;
        assert_eq!(links(&cache), initial);
        assert_eq!(rv_cache_peek(cache.clone(), "1".into()).await, None);
        rv_cache_remove(cache.clone(), "0".into()).await;
        assert_eq!(links(&cache), initial);
        rv_cache_put(cache.clone(), "again".into(), 129).await;
        assert_eq!(links(&cache), initial);
        assert_eq!(rv_cache_get(cache, "again".into()).await, Some(129));
    });
}
