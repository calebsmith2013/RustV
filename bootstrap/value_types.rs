// SPDX-License-Identifier: GPL-3.0-only
// The runtime can derive Serde traits. An embedded module has no dependency
// on Serde or on the host declaring RustV's Cargo features.
macro_rules! rustv_value_types {
    (list $(#[$sequence:meta])*, map $(#[$map:meta])*) => {
        $(#[$sequence])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct RvList<T>(Arc<Vec<T>>);

        // A dedicated wrapper prevents implicit field access through
        // Arc's Deref implementation. A copy shares only immutable storage.
        $(#[$sequence])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct RvBox<T>(Arc<T>);

        // Both lists and ordered sets serialize as sequences.
        $(#[$sequence])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct RvSet<T: Ord>(Arc<std::collections::BTreeSet<T>>);

        $(#[$map])*
        #[derive(Clone, PartialEq, Eq, Hash)]
        pub struct RvMap<K: Ord, V>(Arc<std::collections::BTreeMap<K, V>>);
    };
}
