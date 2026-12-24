//! The dock's glyphs, drawn on a 16-point grid in the stroke of macOS's own.

use rune::Icon;

pub static PREVIOUS: Icon = Icon {
    name: "picha-previous",
    view: 16.0,
    body: r#"<path d="M10 3.5L5.5 8L10 12.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static NEXT: Icon = Icon {
    name: "picha-next",
    view: 16.0,
    body: r#"<path d="M6 3.5L10.5 8L6 12.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static ZOOM_OUT: Icon = Icon {
    name: "picha-zoom-out",
    view: 16.0,
    body: r#"<circle cx="6.75" cy="6.75" r="4.75" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M10.25 10.25L14 14M4.5 6.75h4.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};

pub static ZOOM_IN: Icon = Icon {
    name: "picha-zoom-in",
    view: 16.0,
    body: r#"<circle cx="6.75" cy="6.75" r="4.75" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M10.25 10.25L14 14M4.5 6.75h4.5M6.75 4.5v4.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};

pub static FIT: Icon = Icon {
    name: "picha-fit",
    view: 16.0,
    body: r#"<path d="M2.75 6V2.75H6M10 2.75h3.25V6M13.25 10v3.25H10M6 13.25H2.75V10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
