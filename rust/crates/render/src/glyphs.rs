/// Neutral icons, drawn for this project on a 24px grid. Sorted by name.
pub const GLYPHS: &[(&str, &str)] = &[
    (
        "badge",
        r##"<rect x="3" y="5" width="18" height="14" rx="1.5"/><circle cx="8.5" cy="11" r="2"/><path d="M5.5 16c.4-1.5 1.5-2.2 3-2.200s2.6.7 3 2.200M14.5 10h4M14.5 14h4"/>"##,
    ),
    ("chart", r##"<path d="M4 4v16h16"/><path d="M8.5 16v-4M13 16V7.500M17.5 16v-6"/>"##),
    ("check", r##"<rect x="4" y="3" width="16" height="18" rx="1.5"/><path d="M8 12.500l2.7 2.700L16 9.5"/>"##),
    ("cloud", r##"<path d="M7 19a4.5 4.5 0 0 1-.5-9A6 6 0 0 1 18 9.5 4.8 4.8 0 0 1 17.5 19z"/>"##),
    ("database", r##"<ellipse cx="12" cy="5.5" rx="8" ry="2.5"/><path d="M4 5.5v13c0 1.4 3.6 2.5 8 2.5s8-1.1 8-2.5v-13M4 12c0 1.4 3.6 2.5 8 2.5s8-1.1 8-2.5"/>"##),
    ("flag", r##"<path d="M5 21V4M5 4.5h13l-3 4.25 3 4.25H5"/>"##),
    ("folder", r##"<path d="M3 6.500A1.5 1.5 0 0 1 4.5 5H9l2.5 2.500h8A1.5 1.5 0 0 1 21 9v8.500a1.5 1.5 0 0 1-1.5 1.500h-15A1.5 1.5 0 0 1 3 17.500z"/>"##),
    ("gateway", r##"<path d="M12 3l9 9-9 9-9-9z"/><path d="M8 12h8M13 9l3 3-3 3"/>"##),
    ("key", r##"<circle cx="8" cy="15.5" r="4.5"/><path d="M11.2 12.300L20 3.500M16 7.500l3 3"/>"##),
    (
        "network",
        r##"<rect x="9" y="3" width="6" height="5" rx="1"/><rect x="2.5" y="16" width="6" height="5" rx="1"/><rect x="15.5" y="16" width="6" height="5" rx="1"/><path d="M12 8v4M5.5 16v-4h13v4"/>"##,
    ),
    ("person", r##"<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4.4 3.6-7 8-7s8 2.6 8 7"/>"##),
    (
        "pipeline",
        r##"<rect x="2.5" y="3.5" width="7" height="6" rx="1.5"/><rect x="14.5" y="14.5" width="7" height="6" rx="1.5"/><path d="M9.5 6.500H15a3 3 0 0 1 3 3v5M15.5 12l2.5 2.5 2.5-2.5"/>"##,
    ),
    ("pulse", r##"<path d="M2.5 12.500H7l3-8 4.5 15 3-7h4"/>"##),
    ("queue", r##"<rect x="2.5" y="7" width="5" height="10" rx="1"/><rect x="9.5" y="7" width="5" height="10" rx="1"/><rect x="16.5" y="7" width="5" height="10" rx="1"/>"##),
    ("server", r##"<rect x="3" y="4" width="18" height="7" rx="1.5"/><rect x="3" y="13" width="18" height="7" rx="1.5"/><path d="M7 7.5h.01M7 16.5h.01M11 7.5h6M11 16.5h6"/>"##),
    ("shield", r##"<path d="M12 3l8 3v5.500c0 4.7-3.2 8-8 9.5-4.8-1.5-8-4.8-8-9.500V6z"/><path d="M8.5 12l2.5 2.5 4.5-5"/>"##),
    ("source", r##"<path d="M13 4h5.5A1.5 1.5 0 0 1 20 5.500v13a1.5 1.5 0 0 1-1.5 1.500H13"/><path d="M3 12h12M11 8l4 4-4 4"/>"##),
    ("storage", r##"<path d="M4 8l8-4 8 4v8l-8 4-8-4z"/><path d="M4 8l8 4 8-4M12 12v8"/>"##),
    ("table", r##"<rect x="3" y="4" width="18" height="16" rx="1.5"/><path d="M3 9.500h18M3 14.750h18M10 9.500V20"/>"##),
    ("window", r##"<rect x="3" y="4" width="18" height="16" rx="1.5"/><path d="M3 9h18M6.5 6.5h.01M9.5 6.5h.01"/>"##),
];

pub fn glyph(name: &str) -> &'static str {
    GLYPHS.binary_search_by(|g| g.0.cmp(name)).map_or("", |i| GLYPHS[i].1)
}
