//! The client must never switch accessibility on (plan, Safety). It only
//! reads `org.a11y.Bus.GetAddress`, never auto-starting that bus; nothing in the module may name the
//! Status properties or the GSettings key outside comments, or call a
//! property setter.

const SOURCES: &[(&str, &str)] = &[
    ("actions.rs", include_str!("../actions.rs")),
    ("bus.rs", include_str!("../bus.rs")),
    ("cache.rs", include_str!("../cache.rs")),
    ("client.rs", include_str!("../client.rs")),
    ("deadline.rs", include_str!("../deadline.rs")),
    ("ensure.rs", include_str!("../ensure.rs")),
    ("focus.rs", include_str!("../focus.rs")),
    ("map.rs", include_str!("../map.rs")),
    ("mod.rs", include_str!("../mod.rs")),
    ("tree.rs", include_str!("../tree.rs")),
    ("walk.rs", include_str!("../walk.rs")),
    ("gtk3/cache.rs", include_str!("../gtk3/cache.rs")),
    ("gtk3/click.rs", include_str!("../gtk3/click.rs")),
    ("gtk3/client.rs", include_str!("../gtk3/client.rs")),
    ("gtk3/mod.rs", include_str!("../gtk3/mod.rs")),
    ("gtk3/page.rs", include_str!("../gtk3/page.rs")),
    ("gtk3/read.rs", include_str!("../gtk3/read.rs")),
    ("gtk3/scope.rs", include_str!("../gtk3/scope.rs")),
    ("gtk3/submenu.rs", include_str!("../gtk3/submenu.rs")),
    ("gtk3/timed.rs", include_str!("../gtk3/timed.rs")),
    ("gtk3/types.rs", include_str!("../gtk3/types.rs")),
    ("gtk3/zbus_tree.rs", include_str!("../gtk3/zbus_tree.rs")),
];

#[test]
fn no_code_can_switch_accessibility_on() {
    let forbidden = [
        "IsEnabled",
        "ScreenReaderEnabled",
        "toolkit-accessibility",
        "org.a11y.Status",
        "\"Set\"",
        "set_property",
    ];
    for (file, src) in SOURCES {
        for (n, line) in src.lines().enumerate() {
            let code = line.split("//").next().unwrap();
            for word in forbidden {
                assert!(
                    !code.contains(word),
                    "src/atspi/{file}:{}: {word} in code: {line}",
                    n + 1
                );
            }
        }
    }
}

#[test]
fn the_only_a11y_bus_method_called_is_get_address_without_auto_start() {
    let bus = SOURCES.iter().find(|(f, _)| *f == "bus.rs").unwrap().1;
    let code: String = bus.lines().map(|l| l.split("//").next().unwrap()).collect();
    let bus: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    // One proxy on org.a11y.Bus, and no other call addressed to it.
    assert_eq!(bus.matches(".destination(A11Y_BUS)").count(), 1);
    assert_eq!(bus.matches(".interface(A11Y_BUS)").count(), 1);
    assert_eq!(bus.matches("A11Y_BUS)").count(), 2, "org.a11y.Bus named only by that proxy");
    // Its one call is GetAddress, sent with NO_AUTO_START (review FX-1):
    // asking must never start the accessibility bus.
    assert_eq!(bus.matches("call_with_flags(").count(), 1);
    assert!(bus.contains(".call_with_flags(\"GetAddress\",zbus::proxy::MethodFlags::NoAutoStart.into(),&())"));
}
