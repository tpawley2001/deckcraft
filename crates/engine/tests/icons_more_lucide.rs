//! Insert › Icons: 43 more Lucide icons (port of storytold/deckcraft#1650).

use deckcraft_engine::icons;
use std::collections::HashSet;

const NEW: &[(&str, &str, &str)] = &[
    ("euro", "Euro", "Money"),
    ("coins", "Coins", "Money"),
    ("banknote", "Banknote", "Money"),
    ("wallet", "Wallet", "Money"),
    ("credit-card", "Credit card", "Money"),
    ("piggy-bank", "Piggy bank", "Money"),
    ("receipt", "Receipt", "Money"),
    ("landmark", "Bank", "Money"),
    ("scale", "Scale", "Money"),
    ("chart-line", "Line chart", "Charts"),
    ("gauge", "Gauge", "Charts"),
    ("shield", "Shield", "Safety"),
    ("shield-check", "Shield check", "Safety"),
    ("umbrella", "Umbrella", "Safety"),
    ("heart-pulse", "Health", "Safety"),
    ("stethoscope", "Stethoscope", "Safety"),
    ("leaf", "Leaf", "Nature"),
    ("recycle", "Recycle", "Nature"),
    ("droplet", "Droplet", "Nature"),
    ("flame", "Flame", "Nature"),
    ("plug", "Plug", "Energy"),
    ("battery-charging", "Battery charging", "Energy"),
    ("factory", "Factory", "Energy"),
    ("truck", "Truck", "Transport"),
    ("car", "Car", "Transport"),
    ("plane", "Plane", "Transport"),
    ("package", "Package", "Transport"),
    ("shopping-cart", "Cart", "Business"),
    ("store", "Store", "Business"),
    ("handshake", "Handshake", "Business"),
    ("rocket", "Rocket", "Business"),
    ("puzzle", "Puzzle", "Business"),
    ("layers", "Layers", "Business"),
    ("graduation-cap", "Graduation", "Learning"),
    ("book-open", "Book", "Learning"),
    ("laptop", "Laptop", "Devices"),
    ("smartphone", "Smartphone", "Devices"),
    ("server", "Server", "Devices"),
    ("database", "Database", "Devices"),
    ("wifi", "Wi-Fi", "Devices"),
    ("cpu", "Chip", "Devices"),
    ("utensils", "Utensils", "Food"),
    ("coffee", "Coffee", "Food"),
];

#[test]
fn gallery_has_113_icons_with_the_new_ones_last() {
    let all = icons::icons();
    assert_eq!(NEW.len(), 43);
    assert_eq!(all.len(), 113);
    assert_eq!(all[0].name, "arrow-up", "existing icons keep their order");
    for (icon, (name, label, category)) in all[70..].iter().zip(NEW) {
        assert_eq!((icon.name, icon.label, icon.category), (*name, *label, *category));
        assert_eq!(icon.stroke, 2.0, "{name}");
    }
}

#[test]
fn every_new_icon_is_found_and_parses() {
    for (name, label, _) in NEW {
        assert_eq!(icons::find(name).map(|i| i.name), Some(*name));
        assert_eq!(icons::find(label).map(|i| i.name), Some(*name), "label {label}");
        assert!(icons::outline(name).is_some(), "{name} outline");
        assert!(icons::path_data(name).is_some_and(|d| !d.is_empty()), "{name} path data");
    }
    assert_eq!(icons::find("credit_card").map(|i| i.name), Some("credit-card"));
}

#[test]
fn icon_names_and_labels_are_unique() {
    let all = icons::icons();
    let names: HashSet<_> = all.iter().map(|i| i.name).collect();
    let labels: HashSet<_> = all.iter().map(|i| i.label.to_ascii_lowercase()).collect();
    assert_eq!(names.len(), all.len());
    assert_eq!(labels.len(), all.len());
}
