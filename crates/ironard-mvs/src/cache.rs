use alloc::collections::BTreeMap;
use alloc::format;

use ironvnc_pdu::{Error, ErrorContext};

use crate::constants::MVS_JPEG_TRANSPOSE_ORDER;
use crate::ycbcr::YCbCr;

const MVS_CACHE_MAX_SIZE: usize = 65000;

#[derive(Debug, Clone)]
pub struct MvsCacheEntry {
    pub y: [i8; 64],
    pub cb: [i8; 32],
    pub cr: [i8; 16],
}

impl Default for MvsCacheEntry {
    fn default() -> Self {
        Self {
            y: [0; 64],
            cb: [0; 32],
            cr: [0; 16],
        }
    }
}

#[derive(Debug)]
pub struct MvsCache {
    cached: BTreeMap<usize, MvsCacheEntry>,
    next_cache_index: usize,
    last_accessed_index: usize,
}

impl MvsCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, cache: MvsCacheEntry) {
        self.next_cache_index = if self.next_cache_index != MVS_CACHE_MAX_SIZE {
            self.next_cache_index
        } else {
            1
        };
        let _ = self.cached.insert(self.next_cache_index, cache);
        self.next_cache_index += 1;
    }

    pub fn get(&mut self, index: usize) -> Result<YCbCr, Error> {
        if index >= MVS_CACHE_MAX_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("Invalid MVS cache index").with_reason(format!(
                    "MVS cache index is {index} which is more that the limit({MVS_CACHE_MAX_SIZE})"
                )),
            });
        }

        // indexing starts from 1
        if index > self.cached.len() {
            return Err(Error::Other {
                context: ErrorContext::new("Invalid MVS cache index").with_reason(format!(
                    "MVS cache index is {index} which is more the the current cache items count({})",
                    self.cached.len()
                )),
            });
        }

        let cache = self.cached.get(&index).ok_or(Error::Other {
            context: ErrorContext::new("Failed to get a cached tile")
                .with_reason(format!("There is not tile at {index} index")),
        })?;

        let mut coeffs = YCbCr::default();
        for (i, y) in cache.y.iter().enumerate() {
            coeffs.y[MVS_JPEG_TRANSPOSE_ORDER[i]] = i16::from(*y);
        }

        for (i, cb) in cache.cb.iter().enumerate() {
            coeffs.cb[MVS_JPEG_TRANSPOSE_ORDER[i]] = i16::from(*cb);
        }

        for (i, cr) in cache.cr.iter().enumerate() {
            coeffs.cr[MVS_JPEG_TRANSPOSE_ORDER[i]] = i16::from(*cr);
        }

        self.last_accessed_index = index;

        Ok(coeffs)
    }

    pub fn last_accessed(&mut self) -> Result<YCbCr, Error> {
        // We want to get the next cached tile after the last accessed one
        // (see https://github.com/Devolutions/freevnc/blob/master/libfreevnc/mvs.c#L2092)
        self.get(self.last_accessed_index + 1)
    }
}

impl Default for MvsCache {
    fn default() -> Self {
        Self {
            cached: BTreeMap::new(),
            next_cache_index: 1,
            last_accessed_index: 0,
        }
    }
}
