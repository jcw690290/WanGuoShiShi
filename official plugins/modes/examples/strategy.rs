#![no_std]
use wgss_guest::*;
plugin!(handle);
fn handle(request: &Value) -> Value {
    official_modes::handle(request, false)
}
