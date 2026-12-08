use std::{
    collections::HashSet,
    ops::RangeInclusive,
    sync::{Arc, Mutex},
};

/// TCP 端口分配器，可在多个 WebSocket 会话间共享
#[derive(Clone)]
pub struct PortAllocator {
    inner: Arc<Inner>,
}

struct Inner {
    range: RangeInclusive<u16>,
    used: Mutex<HashSet<u16>>,
}

impl PortAllocator {
    pub fn new(range: RangeInclusive<u16>) -> Self {
        assert!(*range.start() <= *range.end(), "端口范围起点不能大于终点");
        Self {
            inner: Arc::new(Inner {
                range,
                used: Mutex::new(HashSet::new()),
            }),
        }
    }

    /// 从随机位置开始扫描可用端口，全部占用时返回 None
    pub fn allocate(&self) -> Option<PortLease> {
        let mut used = self
            .inner
            .used
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let start = *self.inner.range.start() as usize;
        let end = *self.inner.range.end() as usize;
        let span = end - start + 1;
        let offset = fastrand::usize(..span);

        for step in 0..span {
            let port = (start + (offset + step) % span) as u16;
            if used.insert(port) {
                return Some(PortLease {
                    allocator: self.clone(),
                    port,
                });
            }
        }
        None
    }
}

/// 端口租约，Drop 时自动归还端口，避免异常路径泄漏
pub struct PortLease {
    allocator: PortAllocator,
    port: u16,
}

impl PortLease {
    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for PortLease {
    fn drop(&mut self) {
        let mut used = self
            .allocator
            .inner
            .used
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        used.remove(&self.port);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leases_are_unique_and_returned() {
        let allocator = PortAllocator::new(50000..=50002);
        let first = allocator.allocate().expect("first port");
        let second = allocator.allocate().expect("second port");
        let _third = allocator.allocate().expect("third port");
        assert!(allocator.allocate().is_none());

        let released = first.port();
        drop(first);
        let reused = allocator
            .allocate()
            .expect("released port should be reusable");
        assert_eq!(reused.port(), released);
        assert_ne!(second.port(), released);
    }
}
