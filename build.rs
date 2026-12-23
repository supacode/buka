//! Compiles the catalogs in `locales/` into the program: each locale's messages become a blob
//! `src/i18n` embeds, and every key a `const` the code names, so a key missing from the source
//! locale fails the build rather than showing up blank.

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    rune_i18n::codegen::generate("locales".as_ref(), &out)
}
