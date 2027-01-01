use iced::gradient;
use iced::overlay::menu;
use iced::widget::{button, container, pick_list, text_input, toggler};
use iced::{Background, Border, Color, Degrees, Shadow, Theme, Vector};

// ---------------------------------------------------------------------------
// Overwatch 1 Tactical Obsidian + Luminous Amber Color Palette
// ---------------------------------------------------------------------------

pub const BG_CANVAS: Color = Color::from_rgb(0.047, 0.059, 0.086);      // #0C0F16
pub const BG_SIDEBAR: Color = Color::from_rgb(0.063, 0.078, 0.118);     // #10141E
pub const BG_CARD: Color = Color::from_rgb(0.082, 0.106, 0.157);        // #151B28
pub const BG_CARD_ALT: Color = Color::from_rgb(0.102, 0.129, 0.192);    // #1A2131
pub const BG_CARD_SEL: Color = Color::from_rgb(0.137, 0.114, 0.082);    // #231D15
pub const BG_TERMINAL: Color = Color::from_rgb(0.031, 0.039, 0.059);    // #080A0F
pub const BG_INPUT: Color = Color::from_rgb(0.055, 0.071, 0.106);       // #0E121B

pub const BORDER_SUBTLE: Color = Color::from_rgb(0.137, 0.176, 0.259);  // #232D42
pub const BORDER_HOVER: Color = Color::from_rgb(0.220, 0.278, 0.392);   // #384764
pub const BORDER_DIVIDER: Color = Color::from_rgb(0.110, 0.141, 0.208); // #1C2435

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.973, 0.980, 0.988);   // #F8FAFC
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.580, 0.639, 0.722); // #94A3B8
pub const TEXT_MUTED: Color = Color::from_rgb(0.392, 0.455, 0.545);     // #64748B

pub const AMBER: Color = Color::from_rgb(0.976, 0.620, 0.102);          // #F99E1A (OW Signature Gold)
pub const AMBER_HI: Color = Color::from_rgb(0.984, 0.749, 0.141);       // #FBBF24
pub const AMBER_DEEP: Color = Color::from_rgb(0.918, 0.345, 0.047);     // #EA580C
pub const AMBER_BG: Color = Color::from_rgba(0.976, 0.620, 0.102, 0.13);

pub const CYAN: Color = Color::from_rgb(0.220, 0.741, 0.973);           // #38BDF8
pub const CYAN_BG: Color = Color::from_rgba(0.220, 0.741, 0.973, 0.12);

pub const GREEN: Color = Color::from_rgb(0.133, 0.773, 0.369);          // #22C55E
pub const GREEN_SOFT: Color = Color::from_rgb(0.290, 0.871, 0.502);     // #4ADE80
pub const GREEN_BG: Color = Color::from_rgba(0.133, 0.773, 0.369, 0.13);

pub const RED: Color = Color::from_rgb(0.957, 0.247, 0.369);            // #F43F5E
pub const RED_SOFT: Color = Color::from_rgb(0.992, 0.643, 0.686);       // #FDA4AF
pub const RED_BG: Color = Color::from_rgba(0.957, 0.247, 0.369, 0.14);
pub const RED_BORDER: Color = Color::from_rgba(0.957, 0.247, 0.369, 0.45);

pub fn app_theme() -> Theme {
    Theme::custom(
        "OpenWatch Tactical".to_string(),
        iced::theme::Palette {
            background: BG_CANVAS,
            text: TEXT_PRIMARY,
            primary: AMBER,
            success: GREEN,
            warning: AMBER_HI,
            danger: RED,
        },
    )
}

// ---------------------------------------------------------------------------
// Container Styles
// ---------------------------------------------------------------------------

pub fn canvas_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CANVAS)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.28),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        snap: true,
    }
}

pub fn banner_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Degrees(90.0))
        .add_stop(0.0, Color::from_rgb(0.075, 0.114, 0.173))
        .add_stop(1.0, Color::from_rgb(0.082, 0.106, 0.157));
    container::Style {
        background: Some(Background::Gradient(grad.into())),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: Color::from_rgba(0.220, 0.741, 0.973, 0.32),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn terminal_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_TERMINAL)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn badge_style(bg: Color, border_col: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn dot_style(col: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(col)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: Color { a: 0.55, ..col },
            offset: Vector::ZERO,
            blur_radius: 6.0,
        },
        ..Default::default()
    }
}

pub fn modal_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.015, 0.022, 0.04, 0.86))),
        ..Default::default()
    }
}

pub fn modal_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD_ALT)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: AMBER,
            width: 1.5,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.72),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 36.0,
        },
        snap: true,
    }
}

pub fn notice_banner_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Degrees(90.0))
        .add_stop(0.0, Color::from_rgba(0.976, 0.620, 0.102, 0.16))
        .add_stop(0.55, Color::from_rgba(0.976, 0.620, 0.102, 0.08))
        .add_stop(1.0, Color::from_rgba(0.220, 0.741, 0.973, 0.11));
    container::Style {
        background: Some(Background::Gradient(grad.into())),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: Color::from_rgba(0.976, 0.620, 0.102, 0.42),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn disclaimer_body_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_TERMINAL)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: Color::from_rgba(0.976, 0.620, 0.102, 0.35),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn disclaimer_accent_bar_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Degrees(90.0))
        .add_stop(0.0, AMBER_HI)
        .add_stop(1.0, AMBER_DEEP);
    container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn alert_banner_style(is_error: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(if is_error {
            Color::from_rgba(0.957, 0.247, 0.369, 0.13)
        } else {
            Color::from_rgba(0.976, 0.620, 0.102, 0.13)
        })),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: if is_error {
                Color::from_rgba(0.957, 0.247, 0.369, 0.55)
            } else {
                Color::from_rgba(0.976, 0.620, 0.102, 0.55)
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn diag_card_style(border_col: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: border_col,
            width: 1.1,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.28),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 12.0,
        },
        snap: true,
    }
}

pub fn bar_track_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.15, 0.19, 0.28))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn bar_fill_style(col: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(col)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Button Styles
// ---------------------------------------------------------------------------

pub fn nav_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            AMBER_BG
        } else if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
        } else {
            Color::TRANSPARENT
        };
        let border_col = if active {
            Color::from_rgba(0.976, 0.620, 0.102, 0.45)
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active {
                AMBER_HI
            } else if hovered {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn mode_card_button_style(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if selected {
            BG_CARD_SEL
        } else if hovered {
            BG_CARD_ALT
        } else {
            BG_CARD
        };
        let border_col = if selected {
            AMBER
        } else if hovered {
            BORDER_HOVER
        } else {
            BORDER_SUBTLE
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border_col,
                width: if selected { 1.6 } else { 1.0 },
                radius: 12.0.into(),
            },
            shadow: if selected {
                Shadow {
                    color: Color::from_rgba(0.976, 0.620, 0.102, 0.18),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 16.0,
                }
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

pub fn hero_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let disabled = matches!(status, button::Status::Disabled);
    if disabled {
        return button::Style {
            background: Some(Background::Color(BG_CARD_ALT)),
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        };
    }
    let (c1, c2) = match status {
        button::Status::Hovered => (AMBER_HI, AMBER),
        button::Status::Pressed => (AMBER, AMBER_DEEP),
        _ => (AMBER_HI, AMBER_DEEP),
    };
    let grad = gradient::Linear::new(Degrees(135.0))
        .add_stop(0.0, c1)
        .add_stop(1.0, c2);
    button::Style {
        background: Some(Background::Gradient(grad.into())),
        text_color: BG_CANVAS,
        border: Border {
            color: AMBER_HI,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.976, 0.620, 0.102, 0.30),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        snap: true,
    }
}

pub fn amber_outline_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let disabled = matches!(status, button::Status::Disabled);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if disabled {
            BG_CARD
        } else if hovered {
            Color::from_rgba(0.976, 0.620, 0.102, 0.22)
        } else {
            AMBER_BG
        })),
        text_color: if disabled { TEXT_MUTED } else { AMBER_HI },
        border: Border {
            color: if disabled { BORDER_SUBTLE } else { AMBER },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn danger_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let disabled = matches!(status, button::Status::Disabled);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if disabled {
            BG_CARD
        } else if hovered {
            Color::from_rgba(0.957, 0.247, 0.369, 0.26)
        } else {
            RED_BG
        })),
        text_color: if disabled { TEXT_MUTED } else { RED_SOFT },
        border: Border {
            color: if disabled { BORDER_SUBTLE } else { RED_BORDER },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn green_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let disabled = matches!(status, button::Status::Disabled);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if disabled {
            BG_CARD
        } else if hovered {
            Color::from_rgba(0.133, 0.773, 0.369, 0.24)
        } else {
            GREEN_BG
        })),
        text_color: if disabled { TEXT_MUTED } else { GREEN_SOFT },
        border: Border {
            color: if disabled {
                BORDER_SUBTLE
            } else {
                Color::from_rgba(0.133, 0.773, 0.369, 0.55)
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let disabled = matches!(status, button::Status::Disabled);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if disabled {
            BG_CARD
        } else if hovered {
            BG_CARD_ALT
        } else {
            Color::from_rgb(0.114, 0.145, 0.212)
        })),
        text_color: if disabled { TEXT_MUTED } else { TEXT_PRIMARY },
        border: Border {
            color: if disabled {
                BORDER_DIVIDER
            } else if hovered {
                BORDER_HOVER
            } else {
                BORDER_SUBTLE
            },
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn subtle_chip_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.08)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.03)
        })),
        text_color: if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY },
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// PickList, TextInput & Toggler Styles
// ---------------------------------------------------------------------------

pub fn pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let active = matches!(
        status,
        pick_list::Status::Hovered | pick_list::Status::Opened { .. }
    );
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_MUTED,
        handle_color: if active { AMBER_HI } else { TEXT_SECONDARY },
        background: Background::Color(BG_INPUT),
        border: Border {
            color: if active { AMBER } else { BORDER_SUBTLE },
            width: 1.0,
            radius: 8.0.into(),
        },
    }
}

pub fn pick_list_menu_style(_theme: &Theme) -> menu::Style {
    menu::Style {
        text_color: TEXT_PRIMARY,
        background: Background::Color(BG_CARD_ALT),
        border: Border {
            color: BORDER_HOVER,
            width: 1.0,
            radius: 8.0.into(),
        },
        selected_text_color: BG_CANVAS,
        selected_background: Background::Color(AMBER),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
    }
}

pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    let hovered = matches!(status, text_input::Status::Hovered);
    text_input::Style {
        background: Background::Color(BG_INPUT),
        border: Border {
            color: if focused {
                AMBER
            } else if hovered {
                BORDER_HOVER
            } else {
                BORDER_SUBTLE
            },
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(0.976, 0.620, 0.102, 0.35),
    }
}

pub fn toggler_style(accent: Color) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_theme: &Theme, status: toggler::Status| {
        let is_toggled = match status {
            toggler::Status::Active { is_toggled }
            | toggler::Status::Hovered { is_toggled }
            | toggler::Status::Disabled { is_toggled } => is_toggled,
        };
        toggler::Style {
            background: Background::Color(if is_toggled {
                accent
            } else {
                Color::from_rgb(0.18, 0.22, 0.30)
            }),
            background_border_width: 1.0,
            background_border_color: if is_toggled { accent } else { BORDER_HOVER },
            foreground: Background::Color(TEXT_PRIMARY),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(if is_toggled { TEXT_PRIMARY } else { TEXT_SECONDARY }),
            border_radius: Some(999.0.into()),
            padding_ratio: 0.14,
        }
    }
}
