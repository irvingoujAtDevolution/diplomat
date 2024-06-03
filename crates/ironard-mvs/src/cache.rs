use alloc::vec::Vec;
use alloc::{format, vec};

use ironvnc_core::{Error, ErrorContext};
use ironvnc_graphics::RGB8;

const MVS_CACHE_MAX_SIZE: usize = 65000;

#[derive(Debug)]
pub struct MvsCache {
    cached: Vec<[RGB8; 64]>,
    // INVARIANT: next_cache_index < 65000 (MVS_CACHE_MAX_SIZE)
    next_cache_index: usize,
    last_accessed_index: usize,
    next_index_after_reset: usize,
}

impl MvsCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_next_index(&mut self) {
        self.next_cache_index = self.next_index_after_reset;
    }

    pub fn use_current_index_after_reset(&mut self) {
        self.next_index_after_reset = self.next_cache_index;
    }

    pub fn push(&mut self, cache: [RGB8; 64]) {
        if let Some(entry) = self.cached.get_mut(self.next_cache_index) {
            *entry = cache;
        } else {
            self.next_cache_index = 1;
            self.cached[self.next_cache_index] = cache;
        }
        self.next_cache_index += 1;
    }

    pub fn get(&mut self, index: usize) -> Result<&[RGB8; 64], Error> {
        let cache = self.cached.get(index).ok_or_else(|| Error::Other {
            context: ErrorContext::new("Invalid MVS cache index").with_reason(format!(
                "MVS cache index is {index} which is more that the limit({MVS_CACHE_MAX_SIZE})"
            )),
        })?;

        self.last_accessed_index = index;

        Ok(cache)
    }

    pub fn last_accessed(&mut self) -> Result<&[RGB8; 64], Error> {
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
            next_index_after_reset: 0,
        }
    }
}
