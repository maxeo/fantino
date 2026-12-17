//! Allocatore che conta i byte vivi e il picco: misura la memoria dell'indice senza strumenti esterni.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static VIVI: AtomicUsize = AtomicUsize::new(0);
static PICCO: AtomicUsize = AtomicUsize::new(0);

pub struct Contatore;

unsafe impl GlobalAlloc for Contatore {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            let v = VIVI.fetch_add(l.size(), Ordering::Relaxed) + l.size();
            PICCO.fetch_max(v, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        VIVI.fetch_sub(l.size(), Ordering::Relaxed);
    }
}

pub fn vivi() -> usize {
    VIVI.load(Ordering::Relaxed)
}

pub fn picco() -> usize {
    PICCO.load(Ordering::Relaxed)
}
