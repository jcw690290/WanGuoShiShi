#![no_std]
extern crate alloc;
pub use alloc::string::ToString;
use alloc::{
    alloc::{GlobalAlloc, Layout},
    vec::Vec,
};
use core::{cell::Cell, ptr};
pub use serde_json::{Value, json};

// ABI 1 discards the entire single-threaded instance after one response.
struct Arena(Cell<usize>);
unsafe impl Sync for Arena {}
#[global_allocator]
static ARENA: Arena = Arena(Cell::new(0));
unsafe extern "C" {
    static __heap_base: u8;
}
unsafe impl GlobalAlloc for Arena {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let base = self.0.get().max((&raw const __heap_base) as usize);
        let start = (base + l.align() - 1) & !(l.align() - 1);
        let Some(end) = start.checked_add(l.size()) else {
            return ptr::null_mut();
        };
        if end > core::arch::wasm32::memory_size(0) * 65536 {
            return ptr::null_mut();
        }
        self.0.set(end);
        start as *mut u8
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
#[link(wasm_import_module = "wgss_host_v1")]
unsafe extern "C" {
    fn random_u64() -> u64;
}
pub fn random() -> u64 {
    unsafe { random_u64() }
}
static mut REPLY: (usize, usize) = (0, 0);
#[unsafe(no_mangle)]
pub extern "C" fn wgss_alloc(n: usize) -> usize {
    let Ok(l) = Layout::array::<u8>(n) else {
        return 0;
    };
    unsafe { ARENA.alloc(l) as usize }
}
#[unsafe(no_mangle)]
pub extern "C" fn wgss_response_ptr() -> usize {
    unsafe { REPLY.0 }
}
#[unsafe(no_mangle)]
pub extern "C" fn wgss_response_len() -> usize {
    unsafe { REPLY.1 }
}
/// # Safety
/// Caller provides the initialized range returned by wgss_alloc in this instance.
pub unsafe fn call(p: usize, n: usize, handle: fn(&Value) -> Value) -> i32 {
    let input = unsafe { core::slice::from_raw_parts(p as *const u8, n) };
    let Ok(request) = serde_json::from_slice(input) else {
        return 1;
    };
    let bytes = Vec::leak(serde_json::to_vec(&handle(&request)).unwrap());
    unsafe { REPLY = (bytes.as_ptr() as usize, bytes.len()) };
    0
}
#[macro_export]
macro_rules! plugin {
    ($handler:path) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn wgss_call(p: usize, n: usize) -> i32 {
            unsafe { $crate::call(p, n, $handler) }
        }
    };
}
pub fn applied(state: Value, result: Value, events: Value) -> Value {
    json!({"status":"applied","next_state":state,"result":result,"events":events,"notes":[]})
}
pub fn read(result: Value) -> Value {
    json!({"status":"applied","result":result})
}
pub fn reject(reason: &str) -> Value {
    json!({"status":"rejected","reason":reason})
}
pub fn fault(reason: &str) -> Value {
    json!({"status":"fault","reason":reason})
}
