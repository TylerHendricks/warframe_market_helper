#![cfg_attr(
    all(
        target_os = "windows",
        not(feature = "console"),
    ), 
    windows_subsystem = "windows"
)]

use iced::Theme;
use warframe_market_helper::market_helper::MarketHelper;

pub fn main() -> iced::Result {
    iced::application(
        "Warframe Market Helper",
        MarketHelper::update,
        MarketHelper::view,
    )
    .subscription(MarketHelper::subscription)
    .theme(|_| Theme::Dark)
    .centered()
    .run_with(MarketHelper::new)
}
