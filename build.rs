//! Puts Murmur's icon and version details in the Windows exe, for Explorer, shortcuts and the taskbar.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/icon.ico").set("ProductName", "Murmur").set("FileDescription", "Murmur");
        res.compile().expect("the exe's icon could not be embedded");
    }
}
