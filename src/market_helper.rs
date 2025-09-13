use std::collections::HashMap;
use std::fmt::Display;
use std::mem::discriminant;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clipboard_rs::{Clipboard, ClipboardContext};
use iced::Alignment::Center;
use iced::Length::{Fill, FillPortion, Shrink};
use iced::alignment::Horizontal::Right;
use iced::task::Handle;
use iced::widget::{
    Button, Container, Row, Space, Stack, Svg, button, checkbox, column, container,
    horizontal_space, progress_bar, radio, row, scrollable, svg, text, tooltip,
};
use iced::{Color, Element, Padding, Subscription, Task, Theme, time};
use tokio_utils::RateLimiter;
use warframe_market::MarketClient;
use warframe_market::market_error::MarketError;

use crate::category::Category;
use crate::styles;
use crate::styles::*;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OrderType {
    #[default]
    Buy,
    Sell,
}

impl Display for OrderType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderType::Buy => write!(f, "buy"),
            OrderType::Sell => write!(f, "sell"),
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub enum SortBy {
    Name(bool),
    #[default]
    None,
    Plat(bool),
    Quantity(bool),
    Rank(bool),
    User(bool),
}

#[derive(Debug, Default, Clone)]
pub struct OrderPreview {
    name: String,
    platinum: i32,
    user: String,
    rank: Option<i8>,
    quantity: i32,
}

#[derive(Debug, Clone)]
pub enum Message {
    AdversaryClicked,
    CategoryClicked(Category),
    CheckboxClicked(bool),
    Copy(usize),
    ModSetsClicked,
    NameClicked,
    OrderTypeSelected(OrderType),
    PlatClicked,
    Progress,
    QuantityClicked,
    RankClicked,
    SyndicatesClicked,
    Tick(Instant),
    UpdateTopOrders(OrderPreview),
    UserClicked,
}

pub struct MarketHelper {
    auto_refresh: bool,
    category: Option<Category>,
    finished_time: Option<Instant>,
    order_type: Option<OrderType>,
    progress: f32,
    progress_max: f32,
    refresh_time: f32,
    show_adversary: bool,
    show_mod_sets: bool,
    show_syndicates: bool,
    sort_by: SortBy,
    task_handle: Option<Handle>,
    top_orders: Vec<OrderPreview>,
}

impl Default for MarketHelper {
    fn default() -> Self {
        Self {
            auto_refresh: Default::default(),
            category: Default::default(),
            finished_time: Default::default(),
            order_type: Some(OrderType::Buy),
            progress: Default::default(),
            progress_max: Default::default(),
            refresh_time: 20.0,
            show_adversary: Default::default(),
            show_mod_sets: Default::default(),
            show_syndicates: Default::default(),
            sort_by: Default::default(),
            task_handle: Default::default(),
            top_orders: Default::default(),
        }
    }
}

impl MarketHelper {
    pub fn new() -> (Self, Task<Message>) {
        (Default::default(), Task::none())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::AdversaryClicked => {
                self.show_adversary = !self.show_adversary;
            }
            // Batch searches for all items in the selected category.
            Message::CategoryClicked(category) => {
                self.reset();
                self.category = Some(category);

                let mut unsearched_names = Category::to_vec(category);

                let length = unsearched_names.len();
                self.progress_max = length as f32;
                let key: String = self.order_type.unwrap().to_string();
                let limiter = Arc::new(RateLimiter::new(Duration::from_secs_f32(0.34)));
                let client = Arc::new(MarketClient::new());

                let handle_tuple = Task::abortable(Task::batch((0..length).fold(
                    Vec::with_capacity(length),
                    |mut v, _i| {
                        v.push(Task::perform(
                            throttle_search(
                                unsearched_names.remove(0),
                                key.clone(),
                                limiter.clone(),
                                client.clone(),
                            ),
                            |output| {
                                if let Some(data) = output {
                                    return Message::UpdateTopOrders(data);
                                }

                                Message::Progress
                            },
                        ));
                        v
                    },
                )));

                self.task_handle = Some(handle_tuple.1);

                return handle_tuple.0;
            }
            Message::CheckboxClicked(checked) => {
                self.auto_refresh = checked;

                if checked {
                    if self.category.is_some() && self.progress == self.progress_max {
                        self.finished_time = Some(Instant::now());
                    }
                } else {
                    self.finished_time = None;
                }
            }
            // Copies the respective order to the clipboard.
            Message::Copy(i) => {
                let order = self.top_orders.get(i).unwrap();
                let item_name = &order.name;
                let amount = &order.platinum;
                let username = &order.user;
                let rank = &order.rank;

                // The user sells to a buyer or vice versa.
                let action = match self.order_type.unwrap() {
                    OrderType::Buy => "sell".to_string(),
                    OrderType::Sell => "buy".to_string(),
                };

                let text = if let Some(rank) = rank {
                    format!(
                        "/w {username} Hi! I want to {action} {item_name} (rank {rank}) \
                        for {amount} platinum (warframe.market)"
                    )
                } else {
                    format!(
                        "/w {username} Hi! I want to {action} {item_name} for {amount} \
                        platinum (warframe.market)"
                    )
                };

                match ClipboardContext::new() {
                    Ok(ctx) => {
                        match ctx.set_text(text) {
                            Ok(_) => (),
                            Err(e) => println!("{e}"),
                        }
                    },
                    Err(e) => println!("{e}"),
                }
            }
            Message::ModSetsClicked => {
                self.show_mod_sets = !self.show_mod_sets;
            }
            Message::OrderTypeSelected(selection) => {
                self.order_type = Some(selection);

                if let Some(category) = self.category {
                    return Task::done(Message::CategoryClicked(category));
                }
            }
            Message::Progress => {
                self.progress += 1.0;

                if self.progress == self.progress_max {
                    self.finished_time = Some(Instant::now());
                }
            }
            Message::SyndicatesClicked => self.show_syndicates = !self.show_syndicates,
            Message::UpdateTopOrders(order) => {
                self.top_orders.push(order);
                return Task::done(Message::Progress);
            }
            Message::Tick(time) => {
                if let Some(finished) = self.finished_time {
                    let elapsed = time.duration_since(finished);
                    if elapsed.as_secs_f32() >= self.refresh_time {
                        if let Some(category) = self.category {
                            return Task::done(Message::CategoryClicked(category));
                        }
                    }
                }
            }
            Message::NameClicked => {
                self.change_sort_by(SortBy::Name(false));
                self.sort_orders()
            }
            Message::PlatClicked => {
                self.change_sort_by(SortBy::Plat(true));
                self.sort_orders()
            }
            Message::UserClicked => {
                self.change_sort_by(SortBy::User(false));
                self.sort_orders()
            }
            Message::RankClicked => {
                self.change_sort_by(SortBy::Rank(true));
                self.sort_orders()
            }
            Message::QuantityClicked => {
                self.change_sort_by(SortBy::Quantity(true));
                self.sort_orders()
            }
        }

        Task::none()
    }

    pub fn view(&self) -> Element<Message> {
        let top_row = self.create_top_row();
        let categories_container = self.create_categories();
        let content_container = self.create_content();
        let status_bar_container = self.create_status_bar();

        let complete = column![
            top_row,
            row![categories_container, content_container],
            status_bar_container,
        ];

        complete.into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        if self.auto_refresh {
            time::every(Duration::from_secs(1)).map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    /// Creates the toggler to view either buy or sell orders.
    fn create_top_row(&self) -> Element<Message> {
        let buy = radio("Buy", OrderType::Buy, self.order_type, |value| {
            Message::OrderTypeSelected(value)
        });

        let sell = radio("Sell", OrderType::Sell, self.order_type, |value| {
            Message::OrderTypeSelected(value)
        });

        let row = row![
            horizontal_space(),
            row![text("Order Type:"), buy, sell,]
                .spacing(10)
                .align_y(Center),
            row![
                horizontal_space(),
                checkbox("Auto Refresh", self.auto_refresh).on_toggle(Message::CheckboxClicked)
            ],
        ];

        Container::new(row)
            .style(|theme: &Theme| create_container_style(theme))
            .width(Fill)
            .height(30)
            .padding([0, 10])
            .align_x(Center)
            .align_y(Center)
            .into()
    }

    /// Creates the buttons that pair with each available item category.
    fn create_categories(&self) -> Element<Message> {
        let category_width = 200;

        let adversary_msgs = [
            Message::CategoryClicked(Category::Antivirus),
            Message::CategoryClicked(Category::Potency),
            Message::CategoryClicked(Category::Requiem),
        ];

        let adversary_column = create_expandable_column(
            "Adversary",
            Message::AdversaryClicked,
            &adversary_msgs,
            self.show_adversary,
        );

        let mod_set_msgs = [
            Message::CategoryClicked(Category::Aero),
            Message::CategoryClicked(Category::Augur),
            Message::CategoryClicked(Category::Boreal),
            Message::CategoryClicked(Category::Carnis),
            Message::CategoryClicked(Category::Gladiator),
            Message::CategoryClicked(Category::Hunter),
            Message::CategoryClicked(Category::Jugulus),
            Message::CategoryClicked(Category::Mecha),
            Message::CategoryClicked(Category::Motus),
            Message::CategoryClicked(Category::Nira),
            Message::CategoryClicked(Category::Proton),
            Message::CategoryClicked(Category::Saxum),
            Message::CategoryClicked(Category::Strain),
            Message::CategoryClicked(Category::Synth),
            Message::CategoryClicked(Category::Tek),
            Message::CategoryClicked(Category::Vigilante),
        ];

        let mod_set_column = create_expandable_column(
            "Mod Sets",
            Message::ModSetsClicked,
            &mod_set_msgs,
            self.show_mod_sets,
        );

        let syndicate_msgs = [
            Message::CategoryClicked(Category::ArbitersOfHexis),
            Message::CategoryClicked(Category::CephalonSuda),
            Message::CategoryClicked(Category::NewLoka),
            Message::CategoryClicked(Category::RedVeil),
            Message::CategoryClicked(Category::SteelMeridian),
            Message::CategoryClicked(Category::ThePerrinSequence),
        ];

        let syndicate_column = create_expandable_column(
            "Syndicates",
            Message::SyndicatesClicked,
            &syndicate_msgs,
            self.show_syndicates,
        );

        let category_msgs = [
            Message::CategoryClicked(Category::Archon),
            Message::CategoryClicked(Category::Bond),
            Message::CategoryClicked(Category::Conditional),
            Message::CategoryClicked(Category::Corrupted),
            Message::CategoryClicked(Category::Drift),
            Message::CategoryClicked(Category::Elementalist),
            Message::CategoryClicked(Category::Galvanized),
            Message::CategoryClicked(Category::Nightmare),
            Message::CategoryClicked(Category::Parazon),
            Message::CategoryClicked(Category::Plexus),
            Message::CategoryClicked(Category::Primed),
            Message::CategoryClicked(Category::Tome),
        ];

        let mut categories = column![].width(category_width).padding(10).spacing(10);
        categories = categories.push(adversary_column);
        categories = categories.push(mod_set_column);
        categories = categories.push(syndicate_column);

        for entry in category_msgs {
            if let Message::CategoryClicked(category) = entry {
                let text = text!("{}", category);
                categories = categories.push(button(text).width(Fill).on_press(entry));
            }
        }

        let scrollable = scrollable(categories)
            .style(styles::create_scrollabe_style)
            .spacing(1);

        Container::new(scrollable)
            .style(create_container_style)
            .height(Fill)
            .padding(Padding {
                top: 1.0,
                left: 0.0,
                bottom: 1.0,
                right: 1.0,
            })
            .into()
    }

    /// Creates the table that shows the relevant item data for the selected category.
    fn create_content(&self) -> Element<Message> {
        // Table headers
        let name_button = create_sort_button(
            "Name",
            &self.sort_by,
            SortBy::Name,
            ("assets/ascending.svg", "assets/descending.svg"),
            Message::NameClicked,
        );

        let plat_button = create_sort_button(
            "Platinum",
            &self.sort_by,
            SortBy::Plat,
            ("assets/ascending_num.svg", "assets/descending_num.svg"),
            Message::PlatClicked,
        );

        let user_button = create_sort_button(
            "User",
            &self.sort_by,
            SortBy::User,
            ("assets/ascending.svg", "assets/descending.svg"),
            Message::UserClicked,
        );

        let rank_button = create_sort_button(
            "Rank",
            &self.sort_by,
            SortBy::Rank,
            ("assets/ascending_num.svg", "assets/descending_num.svg"),
            Message::RankClicked,
        );

        let quantity_button = create_sort_button(
            "Quantity",
            &self.sort_by,
            SortBy::Quantity,
            ("assets/ascending_num.svg", "assets/descending_num.svg"),
            Message::QuantityClicked,
        );

        // Table body
        let height = 30;

        let mut name_col = column![].width(FillPortion(2)).spacing(5);
        name_col = name_col.push(name_button.width(Fill).height(height));

        let mut plat_col = column![].width(FillPortion(1)).spacing(5);
        plat_col = plat_col.push(plat_button.width(Fill).height(height));

        let mut user_col = column![].width(FillPortion(2)).spacing(5);
        user_col = user_col.push(user_button.width(Fill).height(height));

        let mut rank_col = column![].width(FillPortion(1)).spacing(5);
        rank_col = rank_col.push(rank_button.width(Fill).height(height));

        let mut quantity_col = column![].width(FillPortion(1)).spacing(5);
        quantity_col = quantity_col.push(quantity_button.width(Fill).height(height));

        let mut clipboard_col = column![].width(30).spacing(5);
        clipboard_col = clipboard_col.push(Space::new(30, height));

        for i in 0..self.top_orders.len() {
            let order = self.top_orders.get(i).unwrap();
            let name = &order.name;
            let plat = &order.platinum;
            let user = &order.user;
            let quantity = &order.quantity;
            let clipboard_svg = svg("assets/clipboard.svg").width(Fill).height(Fill);

            let create_container = |text| -> Container<Message> {
                container(text)
                    .width(Fill)
                    .height(height)
                    .align_y(Center)
                    .padding([0, 10])
                    .style(move |theme: &Theme| {
                        let weak_shift = 0.05;
                        let strong_shift = 0.15;
                        let bg_color = theme.extended_palette().background.base.color;
                        let color = if i % 2 == 0 {
                            Color::from_rgb(
                                bg_color.r + weak_shift,
                                bg_color.g + weak_shift,
                                bg_color.b + weak_shift,
                            )
                        } else {
                            Color::from_rgb(
                                bg_color.r + strong_shift,
                                bg_color.g + strong_shift,
                                bg_color.b + strong_shift,
                            )
                        };

                        container::Style {
                            background: Some(color.into()),
                            ..Default::default()
                        }
                    })
            };

            let name_container = create_container(text(name));
            let plat_container = create_container(text(plat));
            let user_container = create_container(text(user));

            let rank_text = if let Some(rank) = order.rank {
                rank.to_string()
            } else {
                "".to_string()
            };
            let rank_container = create_container(text(rank_text));

            let quantity_container = create_container(text(quantity));

            let clipboard_button = button(clipboard_svg)
                .padding([5, 5])
                .width(Fill)
                .height(height)
                .on_press(Message::Copy(i));

            let tooltip = tooltip(clipboard_button, "Copy", tooltip::Position::Left);

            name_col = name_col.push(name_container);
            plat_col = plat_col.push(plat_container);
            user_col = user_col.push(user_container);
            rank_col = rank_col.push(rank_container);
            quantity_col = quantity_col.push(quantity_container);
            clipboard_col = clipboard_col.push(tooltip);
        }

        let orders_row = row![
            name_col,
            plat_col,
            rank_col,
            user_col,
            quantity_col,
            clipboard_col
        ]
        .spacing(10)
        .padding(10);

        let scroll = scrollable(orders_row)
            .style(create_scrollabe_style)
            .spacing(1);

        Container::new(scroll)
            .style(create_container_style)
            .padding(Padding {
                top: 1.0,
                left: 0.0,
                bottom: 1.0,
                right: 1.0,
            })
            .width(Fill)
            .height(Fill)
            .into()
    }

    /// Creates the status bar for the bottom of the layout
    fn create_status_bar(&self) -> Element<Message> {
        let progress_bar =
            progress_bar(0.0..=self.progress_max, self.progress).style(|theme: &Theme| {
                progress_bar::Style {
                    background: theme.palette().background.into(),
                    bar: theme.extended_palette().primary.strong.color.into(),
                    border: Default::default(),
                }
            });

        let mut status: Row<Message> = if self.progress < self.progress_max {
            let label = format!("Loading...{}/{}", self.progress, self.progress_max);
            row![horizontal_space(), text(label)]
        } else if self.category.is_some() && self.auto_refresh {
            if let Some(time) = self.finished_time {
                let remaining = Duration::from_secs_f32(self.refresh_time)
                    .saturating_sub(time.elapsed())
                    .as_secs();
                row![
                    horizontal_space(),
                    text(format!("Refreshing in {remaining} seconds"))
                ]
            } else {
                row![]
            }
        } else if self.category.is_some() {
            row![horizontal_space(), text("Finished")]
        } else {
            row![]
        };

        status = status.padding([0, 10]).align_y(Center);

        let mut stack = Stack::new();
        stack = stack.push(progress_bar);
        stack = stack.push(status);

        Container::new(stack)
            .style(create_container_style)
            .padding(1)
            .height(25)
            .width(Fill)
            .into()
    }

    /// Sorts the state's top_orders by the state's sort_by value
    fn sort_orders(&mut self) {
        let is_reversed = match self.sort_by {
            SortBy::Name(reversed) => {
                self.top_orders.sort_by_key(|o| o.name.clone());
                Some(reversed)
            },
            SortBy::None => None,
            SortBy::Plat(reversed) => {
                self.top_orders.sort_by_key(|o| o.platinum);
                Some(reversed)
            },
            SortBy::Quantity(reversed) => {
                self.top_orders.sort_by_key(|o| o.quantity);
                Some(reversed)
            },
            SortBy::Rank(reversed) => {
                self.top_orders.sort_by_key(|o| o.rank);
                Some(reversed)
            },
            SortBy::User(reversed) => {
                self.top_orders.sort_by_key(|o| o.user.clone());
                Some(reversed)
            },
        };

        if let Some(reversed) = is_reversed {
            if reversed {
                self.top_orders.reverse();
            }
        }
    }

    /// Flips the SortBy value or defaults to the given value
    fn change_sort_by(&mut self, default: SortBy) {
        if discriminant(&self.sort_by) == discriminant(&default) {
            match self.sort_by {
                SortBy::None => self.sort_by = SortBy::None,
                SortBy::Name(reversed) => self.sort_by = SortBy::Name(!reversed),
                SortBy::Plat(reversed) => self.sort_by = SortBy::Plat(!reversed),
                SortBy::User(reversed) => self.sort_by = SortBy::User(!reversed),
                SortBy::Rank(reversed) => self.sort_by = SortBy::Rank(!reversed),
                SortBy::Quantity(reversed) => self.sort_by = SortBy::Quantity(!reversed),
            }
        } else {
            self.sort_by = default;
        }
    }

    /// Resets the state a partially default state
    fn reset(&mut self) {
        self.finished_time = None;
        if let Some(handle) = &self.task_handle {
            handle.abort();
        }
        self.progress = Default::default();
        self.progress_max = Default::default();
        self.sort_by = Default::default();
        self.top_orders = Default::default();
    }
}

fn create_expandable_column<'a>(
    title: &'a str,
    expand_message: Message,
    messages: &[Message],
    expand: bool,
) -> Element<'a, Message> {
    let header_row = row![
        title,
        Space::new(Fill, Shrink),
        if expand { "(-)" } else { "(+)" },
    ];
    let header = button(header_row).on_press(expand_message);

    let mut col = column![].spacing(10).align_x(Right);
    col = col.push(header);

    if expand {
        for msg in messages {
            if let Message::CategoryClicked(category) = msg {
                let text = text!("{}", category);
                let child = button(text).on_press(msg.clone());
                col = col.push(row![Space::new(15, Shrink), child.width(Fill),]);
            }
        }
    }

    col.into()
}

/// Create the ascending and descending svgs for a sort button
fn create_sort_svgs<'a>(path_asc: &'a str, path_desc: &'a str) -> (Svg<'a, Theme>, Svg<'a, Theme>) {
    let ascending = svg(path_asc)
        .style(|theme: &Theme, _| svg::Style {
            color: Some(theme.extended_palette().primary.strong.text),
        })
        .width(25)
        .height(25);

    let descending = svg(path_desc)
        .style(|theme: &Theme, _| svg::Style {
            color: Some(theme.extended_palette().primary.strong.text),
        })
        .width(25)
        .height(25);

    (ascending, descending)
}

/// Creates a sort button to be used as a table header
fn create_sort_button<'a>(
    label: &'a str,
    sort_by: &SortBy,
    variant: fn(bool) -> SortBy,
    svg_paths: (&'a str, &'a str),
    message: Message,
) -> Button<'a, Message> {
    let svgs = create_sort_svgs(svg_paths.0, svg_paths.1);
    let button = match sort_by {
        s if std::mem::discriminant(s) == std::mem::discriminant(&variant(false)) => {
            let reversed = match s {
                SortBy::Name(r)
                | SortBy::Plat(r)
                | SortBy::User(r)
                | SortBy::Rank(r)
                | SortBy::Quantity(r) => *r,
                SortBy::None => false,
            };
            if reversed {
                button(row![text(label).width(Fill), svgs.1])
            } else {
                button(row![text(label).width(Fill), svgs.0])
            }
        }
        _ => button(label),
    };

    button.on_press(message)
}

/// Throttles the api.warframe.market call so it doesn't exceed the 3/sec rate limit
async fn throttle_search(
    name: &str,
    key: String,
    limiter: Arc<RateLimiter>,
    client: Arc<MarketClient>,
) -> Option<OrderPreview> {
    limiter.throttle(|| search_name(name, key, client)).await
}

/// Makes a call to api.warframe.market for the top orders for the given item name
async fn search_name(name: &str, key: String, client: Arc<MarketClient>) -> Option<OrderPreview> {
    // Formats the item name to match the form of a WFM API slug
    let formatted_name = &name
        .to_lowercase()
        .replace("'", "")
        .replace(" ", "_")
        .replace("-", "_");
    let query: HashMap<String, String> = HashMap::new();

    match client.get_orders_item_top(formatted_name, &query).await {
        Ok(orders_map) => {
            if let Some(orders) = orders_map.get(&key) {
                if let Some(first_order) = orders.first() {
                    return Some(OrderPreview {
                        name: name.to_string(),
                        platinum: first_order.order.platinum,
                        user: first_order.user.ingame_name.clone(),
                        rank: first_order.order.rank,
                        quantity: first_order.order.quantity,
                    });
                }
            }
        }
        Err(e) => match e {
            MarketError::NoData(hash_map) => println!("{hash_map:?}: {formatted_name}"),
            MarketError::Reqwest(error) => println!("{error}"),
            MarketError::SerdeJson(error) => println!("{error}"),
            MarketError::TooManyRequests => println!("{e}"),
        },
    }

    None
}
