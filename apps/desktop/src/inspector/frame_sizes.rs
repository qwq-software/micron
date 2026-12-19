type Preset = (&'static str, i32, i32);

pub(super) const CATEGORIES: &[(&str, &[Preset])] = &[
    (
        "Phone",
        &[
            ("iPhone Duo, Closed", 466, 678),
            ("iPhone Duo, Open", 951, 669),
            ("iPhone 18 Pro", 402, 874),
            ("iPhone 18 Pro Max", 440, 956),
            ("iPhone 17", 402, 874),
            ("iPhone 16 & 17 Pro", 402, 874),
            ("iPhone 16", 393, 852),
            ("iPhone 16 & 17 Pro Max", 440, 956),
            ("iPhone 16 Plus", 430, 932),
            ("iPhone Air", 420, 912),
            ("iPhone 14 & 15 Pro Max", 430, 932),
            ("iPhone 14 & 15 Pro", 393, 852),
            ("iPhone 13 & 14", 390, 844),
            ("iPhone 14 Plus", 428, 926),
            ("Android Compact", 412, 917),
            ("Android Medium", 700, 840),
        ],
    ),
    (
        "Tablet",
        &[
            ("iPad mini 8.3", 744, 1133),
            ("Surface Pro 8", 1440, 960),
            ("iPad Pro 11″", 834, 1194),
            ("iPad Pro 12.9″", 1024, 1366),
            ("Android Expanded", 1280, 800),
        ],
    ),
    (
        "Desktop",
        &[
            ("MacBook Air", 1280, 832),
            ("MacBook Pro 14″", 1512, 982),
            ("MacBook Pro 16″", 1728, 1117),
            ("Desktop", 1440, 1024),
            ("Wireframes", 1440, 1024),
            ("TV", 1280, 720),
        ],
    ),
    (
        "Presentation",
        &[("Slide 16:9", 1920, 1080), ("Slide 4:3", 1024, 768)],
    ),
    (
        "Watch",
        &[
            ("Apple Watch Series 10 42mm", 187, 223),
            ("Apple Watch Series 10 46mm", 208, 248),
            ("Apple Watch 41mm", 176, 215),
            ("Apple Watch 45mm", 198, 242),
            ("Apple Watch 44mm", 184, 224),
            ("Apple Watch 40mm", 162, 197),
        ],
    ),
    (
        "Paper",
        &[
            ("A4", 595, 842),
            ("A5", 420, 595),
            ("A6", 297, 420),
            ("Letter", 612, 792),
            ("Tabloid", 792, 1224),
        ],
    ),
    (
        "Social media",
        &[
            ("X (Twitter) post", 1200, 675),
            ("X (Twitter) header", 1500, 500),
            ("Facebook post", 1200, 630),
            ("Facebook cover", 820, 312),
            ("Instagram post", 1080, 1350),
            ("Instagram story", 1080, 1920),
            ("Dribbble shot", 400, 300),
            ("Dribbble shot HD", 800, 600),
            ("LinkedIn cover", 1584, 396),
        ],
    ),
    (
        "Community",
        &[
            ("Plugin icon", 128, 128),
            ("Profile banner", 1680, 240),
            ("Plugin / file cover", 1920, 1080),
        ],
    ),
];
