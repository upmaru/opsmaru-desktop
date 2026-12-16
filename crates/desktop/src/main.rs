use observation::Product;

fn main() {
    #[cfg(target_os = "macos")]
    let product = Product::Macus;
    #[cfg(target_os = "linux")]
    let product = Product::Omacus;
    workspace_ui::open_local(product);
}
