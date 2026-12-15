use mistapi::Site;

fn main() {
    let site = Site::new(
        "00000000-0000-4000-8000-000000000001".to_owned(),
        "Paris".to_owned(),
    );
    let selected = &site;
    println!("{} ({})", site.name(), site.id());
    println!("selected site: {} ({})", selected.name(), selected.id());
}
