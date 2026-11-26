//! Build-baseline executable; the native UI is gated on phase 00.2.
fn main() {
    println!(
        "Xgit {} — Windows feasibility baseline",
        env!("CARGO_PKG_VERSION")
    );
    println!("Native UI is not implemented. See docs/STATUS.md for progress.");
}
