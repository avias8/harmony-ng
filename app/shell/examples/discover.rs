//! `cargo run --example discover`: lists the Hubs answering mDNS, as the connect screen does.
fn main() {
    match hng_app_lib::discover(3000) {
        Ok(hubs) => {
            for hub in &hubs {
                println!(
                    "{}\t{}\t{:?}\tauth={}",
                    hub.name, hub.origin, hub.version, hub.auth
                );
            }
            if hubs.is_empty() {
                println!("no Hub answered");
            }
        }
        Err(e) => eprintln!("error: {e}"),
    }
}
