fn main() {
    // WebKitGTK 4.0 links against libsoup-2.4. SameSite support needs 2.70.
    pkg_config::Config::new()
        .atleast_version("2.70")
        .probe("libsoup-2.4")
        .expect("libsoup-2.4 (>= 2.70) not found; install libsoup2.4-dev");
}
