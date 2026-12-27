// SPDX-License-Identifier: GPL-3.0-only
pub type Iter<T> = rv_Iter<T>;
pub type Mapper<T, U> = rv_Mapper<T, U>;
pub type Reducer<A, T> = rv_Reducer<A, T>;

// In a file that imports std iter, for loops may advance a lazy stream or
// any of the ordinary collection iterators. The latter never suspend.
#[allow(async_fn_in_trait)]
pub trait Advance {
    type Item;
    // Advance the sequence and return none when exhausted.
    async fn rustv_next(&mut self) -> Option<Self::Item>;
}

impl<I: Iterator> Advance for I {
    type Item = I::Item;
    // Adapt a synchronous host iterator to the asynchronous cursor interface.
    #[inline]
    async fn rustv_next(&mut self) -> Option<Self::Item> {
        self.next()
    }
}

pub struct Cursor<T: Clone + Send + Sync + 'static> {
    rest: Option<Iter<T>>,
}

pub struct Indexed<T: Clone + Send + Sync + 'static> {
    values: Cursor<T>,
    index: u64,
}

impl<T: Clone + Send + Sync + 'static> Iter<T> {
    // Create an independent traversal rooted at the current iterator.
    pub fn elements(&self) -> Cursor<T> {
        Cursor {
            rest: Some(self.clone()),
        }
    }

    // Start a fresh indexed traversal with a zero-based counter.
    pub fn pairs(&self) -> Indexed<T> {
        Indexed {
            values: self.elements(),
            index: 0,
        }
    }
}

impl<T: Clone + Send + Sync + 'static> Advance for Cursor<T> {
    type Item = T;

    // Yield the head and retain the remaining tail for the next request.
    async fn rustv_next(&mut self) -> Option<Self::Item> {
        let source = self.rest.take()?;
        let (value, tail) = rv_next(source).await?;
        self.rest = Some(tail);
        Some(value)
    }
}

impl<T: Clone + Send + Sync + 'static> Advance for Indexed<T> {
    type Item = (u64, T);

    // Pair each successful read with its index and advance the counter.
    async fn rustv_next(&mut self) -> Option<Self::Item> {
        let value = self.values.rustv_next().await?;
        let index = self.index;
        self.index = self.index.wrapping_add(1);
        Some((index, value))
    }
}
