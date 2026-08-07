use core::ops::{Deref, DerefMut};

use objc2_core_foundation::{CFRetained, Type};
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{CVPixelBuffer, CVPixelBufferPool};
use objc2_video_toolbox::{VTDecompressionSession, VTPixelTransferSession};

pub(crate) struct ThreadSafeRetained<T: Type>(CFRetained<T>);

impl<T: Type> ThreadSafeRetained<T> {
    pub(crate) fn new(value: CFRetained<T>) -> Self {
        Self(value)
    }

    pub(crate) fn retain(&self) -> Self {
        Self(self.0.retain())
    }
}

// Safety: VTDecompressionSession has no thread affinity and can be safely
// shared across and transferred between threads.
unsafe impl Sync for ThreadSafeRetained<VTDecompressionSession> {}
// Safety: VTDecompressionSession has no thread affinity. Transferring
// ownership to another thread is safe.
unsafe impl Send for ThreadSafeRetained<VTDecompressionSession> {}

// Safety: VTPixelTransferSession has no thread affinity and can be safely
// shared across and transferred between threads.
unsafe impl Sync for ThreadSafeRetained<VTPixelTransferSession> {}
// Safety: VTPixelTransferSession has no thread affinity. Transferring
// ownership to another thread is safe.
unsafe impl Send for ThreadSafeRetained<VTPixelTransferSession> {}

// Safety: CVPixelBufferPool has no thread affinity and can be safely
// shared across and transferred between threads.
unsafe impl Sync for ThreadSafeRetained<CVPixelBufferPool> {}
// Safety: CVPixelBufferPool has no thread affinity. Transferring
// ownership to another thread is safe.
unsafe impl Send for ThreadSafeRetained<CVPixelBufferPool> {}

// Safety: CVPixelBuffer has no thread affinity. Transferring
// ownership to another thread is safe.
unsafe impl Send for ThreadSafeRetained<CVPixelBuffer> {}

// Safety: CMSampleBuffer has no thread affinity. Transferring
// ownership to another thread is safe.
unsafe impl Send for ThreadSafeRetained<CMSampleBuffer> {}

impl<T: Type> Deref for ThreadSafeRetained<T> {
    type Target = CFRetained<T>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Type> DerefMut for ThreadSafeRetained<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
