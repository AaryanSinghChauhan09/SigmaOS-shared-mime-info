//! SigmaOS-shared-mime-info — thin CLI entry point.
//!
//! The library lives in `src/lib.rs`; this binary only wires argv/stdout.

use sigmaos_shared_mime_info_lib::{Component, ComponentLifecycle};

fn main() {
    let mut component = Component::new();
    if let Err(e) = component.init().and_then(|_| component.run()) {
        eprintln!("SigmaOS-shared-mime-info: {e}");
        std::process::exit(1);
    }
    println!("SigmaOS-shared-mime-info: ok");
}
