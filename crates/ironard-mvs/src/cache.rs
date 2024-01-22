use alloc::vec::Vec;
use alloc::{format, vec};

use ironvnc_core::{Error, ErrorContext};

use crate::constants::MVS_JPEG_TRANSPOSE_ORDER;
use crate::ycbcr::YCbCr;

const MVS_CACHE_MAX_SIZE: usize = 65000;

#[derive(Debug, Clone)]
pub struct MvsCacheEntry {
    pub y: [i8; 64],
    // We need to store only 20 `cb` and 15 `cr` values as these are that actually counts of items needed
    // (see https://github.com/Devolutions/freevnc/blob/250d80173f3b7d01fa6c2ceb3f819983e8ef6741/libfreevnc/mvs.c#L1319)
    pub cb: [i8; 20],
    pub cr: [i8; 15],
}

impl Default for MvsCacheEntry {
    fn default() -> Self {
        Self {
            y: [0; 64],
            cb: [0; 20],
            cr: [0; 15],
        }
    }
}

#[derive(Debug)]
pub struct MvsCache {
    cached: Vec<MvsCacheEntry>,
    // INVARIANT: next_cache_index < 65000 (MVS_CACHE_MAX_SIZE)
    next_cache_index: usize,
    last_accessed_index: usize,
}

impl MvsCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, cache: MvsCacheEntry) {
        self.next_cache_index = if self.next_cache_index < MVS_CACHE_MAX_SIZE {
            self.next_cache_index
        } else {
            1
        };

        if let Some(entry) = self.cached.get_mut(self.next_cache_index) {
            *entry = cache;
        } else {
            self.cached[1] = cache;
        }

        self.next_cache_index += 1;
    }

    pub fn get(&mut self, index: usize) -> Result<YCbCr, Error> {
        let cache = self.cached.get(index).ok_or_else(|| Error::Other {
            context: ErrorContext::new("Invalid MVS cache index").with_reason(format!(
                "MVS cache index is {index} which is more that the limit({MVS_CACHE_MAX_SIZE})"
            )),
        })?;

        let mut coeffs = YCbCr::default();
        for (jpeg_index, y) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(cache.y.into_iter().map(i16::from))
        {
            coeffs.y[jpeg_index] = y;
        }

        for (jpeg_index, cb) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(cache.cb.into_iter().map(i16::from))
        {
            coeffs.cb[jpeg_index] = cb;
        }

        for (jpeg_index, cr) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(cache.cr.into_iter().map(i16::from))
        {
            coeffs.cr[jpeg_index] = cr;
        }

        self.last_accessed_index = index;

        Ok(coeffs)
    }

    pub fn last_accessed(&mut self) -> Result<YCbCr, Error> {
        // We want to get the next cached tile after the last accessed one
        // (see https://github.com/Devolutions/freevnc/blob/250d80173f3b7d01fa6c2ceb3f819983e8ef6741/libfreevnc/mvs.c#L2092)
        self.get(self.last_accessed_index + 1)
    }
}

impl Default for MvsCache {
    fn default() -> Self {
        MvsCache {
            cached: vec![MvsCacheEntry::default(); MVS_CACHE_MAX_SIZE],
            next_cache_index: 1,
            last_accessed_index: 0,
        }
    }
}
