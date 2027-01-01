pub mod assertions;
pub mod test_helpers;

#[cfg(test)]
mod tests {
    mod access_list;
    mod max_supply;
    mod plugin_runtime;
    mod sudt;
    mod sudt_meta;
    mod xudt;
    mod xudt_meta;
}
