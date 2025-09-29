use alloc::vec::Vec;
use alloc::{format, vec};

use ironvnc_core::{Error, ErrorContext};
use ironvnc_graphics::RGB8;

const MVS_CACHE_MAX_SIZE: usize = 65000;

#[derive(Debug)]
pub(crate) struct MvsCache {
    cached: Vec<[RGB8; 64]>,
    // INVARIANT: next_cache_index < 65000 (MVS_CACHE_MAX_SIZE)
    next_cache_index: usize,
    last_accessed_index: usize,
}

impl MvsCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn set_next_cache_index(&mut self, new_next_index: usize) {
        self.next_cache_index = new_next_index;
    }

    pub(crate) fn next_cache_index(&mut self) -> usize {
        self.next_cache_index
    }

    pub(crate) fn shift_cache_entries(&mut self, dst_index: usize, from_index: usize) -> Result<(), Error> {
        if from_index < dst_index {
            return Err(Error::Other {
                context: ErrorContext::new("invalid index to shift cast entries")
                    .with_reason(format!("dst_index ({dst_index}) is past the from_index ({from_index})")),
            });
        }

        if from_index >= self.next_cache_index {
            return Err(Error::Other {
                context: ErrorContext::new("invalid index to shift cast entries").with_reason(format!(
                    "from_index ({from_index}) is higher that current cache end ({})",
                    self.next_cache_index
                )),
            });
        }

        let entries_count = self.next_cache_index - from_index;
        let max_available = self.cached.len() - dst_index;
        if entries_count > self.cached.len() - dst_index {
            return Err(Error::Other {
                context: ErrorContext::new("invalid index to shift cast entries").with_reason(format!(
                    "trying to shift {entries_count} where only possible to shift {max_available}"
                )),
            });
        }

        self.cached.copy_within(from_index..self.next_cache_index, dst_index);
        self.next_cache_index = dst_index + entries_count;

        Ok(())
    }

    pub(crate) fn push(&mut self, cache: [RGB8; 64]) {
        if let Some(entry) = self.cached.get_mut(self.next_cache_index) {
            *entry = cache;
        } else {
            self.next_cache_index = 1;
            self.cached[self.next_cache_index] = cache;
        }
        self.next_cache_index += 1;
    }

    pub(crate) fn get(&mut self, index: usize) -> Result<&[RGB8; 64], Error> {
        let cache = self.cached.get(index).ok_or_else(|| Error::Other {
            context: ErrorContext::new("Invalid MVS cache index").with_reason(format!(
                "MVS cache index is {index} which is more that the limit({MVS_CACHE_MAX_SIZE})"
            )),
        })?;

        self.last_accessed_index = index;

        Ok(cache)
    }

    pub(crate) fn last_accessed(&mut self) -> Result<&[RGB8; 64], Error> {
        // We want to get the next cached tile after the last accessed one
        // (see https://github.com/Devolutions/freevnc/blob/250d80173f3b7d01fa6c2ceb3f819983e8ef6741/libfreevnc/mvs.c#L2092)
        self.get(self.last_accessed_index + 1)
    }
}

impl Default for MvsCache {
    fn default() -> Self {
        MvsCache {
            cached: vec![[RGB8::default(); 64]; MVS_CACHE_MAX_SIZE],
            next_cache_index: 1,
            last_accessed_index: 0,
        }
    }
}
