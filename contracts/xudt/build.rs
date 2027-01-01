#[path = "../build_support.rs"]
mod build_support;

fn main() {
    build_support::generate_hashes(&["ACCESS_LIST_CODE_HASH"]);
}
