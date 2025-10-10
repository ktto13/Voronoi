fn main() {
    // Ask `sdl2-config` where SDL2 is installed
    let sdl2_cflags = std::process::Command::new("sdl2-config")
        .arg("--cflags")
        .output()
        .expect("Failed to run sdl2-config --cflags");

    let sdl2_libs = std::process::Command::new("sdl2-config")
        .arg("--libs")
        .output()
        .expect("Failed to run sdl2-config --libs");

    // Convert command outputs to Strings
    let cflags = String::from_utf8_lossy(&sdl2_cflags.stdout);
    let libs = String::from_utf8_lossy(&sdl2_libs.stdout);

    // Extract -I (include) and -L (library) paths, and -l (libs)
    for token in cflags.split_whitespace() {
        if token.starts_with("-I") {
            println!("cargo:include={}", &token[2..]);
        }
    }

    for token in libs.split_whitespace() {
        if token.starts_with("-L") {
            println!("cargo:rustc-link-search=native={}", &token[2..]);
        } else if token.starts_with("-l") {
            println!("cargo:rustc-link-lib={}", &token[2..]);
        }
    }
}
