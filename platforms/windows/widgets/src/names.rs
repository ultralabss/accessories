//! Names of the icons a widget may use.
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod bar;
#[allow(dead_code)]
#[path = "more.rs"]
pub mod more;

pub const ICONS: &[(&str, &str)] = &[
    ("wifi", bar::WIFI),
    ("ethernet-port", bar::ETHERNET_PORT),
    ("volume-2", bar::VOLUME_2),
    ("bluetooth", bar::BLUETOOTH),
    ("search", bar::SEARCH),
    ("sliders-horizontal", bar::SLIDERS_HORIZONTAL),
    ("chevron-left", bar::CHEVRON_LEFT),
    ("chevron-right", bar::CHEVRON_RIGHT),
    ("sun-dim", bar::SUN_DIM),
    ("sun", bar::SUN),
    ("moon", bar::MOON),
    ("cloud", bar::CLOUD),
    ("cloud-sun", bar::CLOUD_SUN),
    ("cloud-moon", bar::CLOUD_MOON),
    ("cloud-rain", bar::CLOUD_RAIN),
    ("cloud-drizzle", bar::CLOUD_DRIZZLE),
    ("cloud-snow", bar::CLOUD_SNOW),
    ("cloud-lightning", bar::CLOUD_LIGHTNING),
    ("cloud-fog", bar::CLOUD_FOG),
    ("map-pin", bar::MAP_PIN),
    ("mic", bar::MIC),
    ("layout-grid", bar::LAYOUT_GRID),
    ("plane", bar::PLANE),
    ("shield", bar::SHIELD),
    ("shield-check", bar::SHIELD_CHECK),
    ("sunset", bar::SUNSET),
    ("person", bar::PERSON),
    ("share", bar::SHARE),
    ("lock", bar::LOCK),
    ("settings", bar::SETTINGS),
    ("check", bar::CHECK),
    ("speaker", bar::SPEAKER),
    ("camera", bar::CAMERA),
    ("plus", bar::PLUS),
    ("x", bar::X),
    ("pencil", bar::PENCIL),
    ("copy", bar::COPY),
    ("forward", bar::FORWARD),
    ("chevron-up", bar::CHEVRON_UP),
    ("chevron-down", bar::CHEVRON_DOWN),
    ("leaf", bar::LEAF),
    ("bell", bar::BELL),
    ("calendar", bar::CALENDAR),
    ("play", bar::PLAY),
    ("clock", more::CLOCK),
    ("cpu", more::CPU),
    ("gpu", more::GPU),
    ("memory-stick", more::MEMORY_STICK),
    ("hard-drive", more::HARD_DRIVE),
    ("activity", more::ACTIVITY),
    ("arrow-down", more::ARROW_DOWN),
    ("arrow-up", more::ARROW_UP),
    ("battery", more::BATTERY),
    ("battery-charging", more::BATTERY_CHARGING),
    ("thermometer", more::THERMOMETER),
    ("droplets", more::DROPLETS),
    ("wind", more::WIND),
    ("list-checks", more::LIST_CHECKS),
    ("gauge", more::GAUGE),
    ("network", more::NETWORK),
    ("info", more::INFO),
    ("calendar-days", more::CALENDAR_DAYS),
    ("umbrella", more::UMBRELLA),
    ("navigation", more::NAVIGATION),
    ("headphones", more::HEADPHONES),
    ("mouse", more::MOUSE),
    ("keyboard", more::KEYBOARD),
    ("gamepad", more::GAMEPAD),
    ("laptop", more::LAPTOP),
    ("globe", more::GLOBE),
    ("music", more::MUSIC),
    ("message-circle", more::MESSAGE_CIRCLE),
    ("code", more::CODE),
    ("phone-off", more::PHONE_OFF),
    ("headphones-off", more::HEADPHONES_OFF),
    ("mic-off", more::MIC_OFF),
    ("skip-back", more::SKIP_BACK),
    ("skip-forward", more::SKIP_FORWARD),
    ("pause", more::PAUSE),
    ("user", more::USER),
    ("trees", more::TREES),
    ("car", more::CAR),
    ("castle", more::CASTLE),
    ("server", more::SERVER),
    ("crosshair", more::CROSSHAIR),
    ("inbox", more::INBOX),
    ("users", more::USERS),
    ("triangle-alert", more::TRIANGLE_ALERT),
    ("hourglass", more::HOURGLASS),
    ("app-window", more::APP_WINDOW),
    ("check", more::CHECK),
];

pub fn find(name: &str) -> Option<&'static str> {
    ICONS.iter().find(|i| i.0 == name).map(|i| i.1)
}
/// The name of a picture from `bar/src/icons.rs`.
#[allow(dead_code)]
pub fn of(path: &str) -> &'static str {
    ICONS.iter().find(|i| i.1 == path).map_or("cloud", |i| i.0)
}
pub fn all() -> String {
    ICONS.iter().map(|i| i.0).collect::<Vec<_>>().join(", ")
}
