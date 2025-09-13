use iced::{
    widget::{
        container,
        scrollable::{self, Rail, Scroller, Status},
    }, Border, Theme
};

pub fn create_scrollabe_style(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let rail_color = match status {
        Status::Active => theme.extended_palette().background.weak.color,
        Status::Hovered {
            is_vertical_scrollbar_hovered,
            ..
        } => {
            if is_vertical_scrollbar_hovered {
                theme.extended_palette().background.strong.color
            } else {
                theme.extended_palette().background.weak.color
            }
        }
        Status::Dragged { .. } => theme.extended_palette().background.strong.color,
    };

    scrollable::Style {
        container: Default::default(),
        vertical_rail: Rail {
            background: Default::default(),
            border: Default::default(),
            scroller: Scroller {
                border: Default::default(),
                color: rail_color,
            },
        },
        horizontal_rail: Rail {
            background: Default::default(),
            border: Default::default(),
            scroller: Scroller {
                border: Default::default(),
                color: Default::default(),
            },
        },
        gap: Default::default(),
    }
}

pub fn create_container_style(theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(theme.extended_palette().primary.strong.text),
        background: Default::default(),
        border: Border {
            color: theme.extended_palette().background.weak.color,
            width: 1.0,
            radius: Default::default(),
        },
        shadow: Default::default(),
    }
}
