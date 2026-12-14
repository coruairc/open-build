fn main() {
    println!("cargo:rerun-if-env-changed=OPEN_BUILD_VERSION");
    println!("cargo:rerun-if-env-changed=GROK_VERSION"); // egress-allow: legacy-branding one-release release-stamp fallback
}
