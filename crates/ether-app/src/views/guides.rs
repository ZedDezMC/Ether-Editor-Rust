use iced::advanced::text::Highlight;
use iced::border;
use iced::widget::markdown::{self, Viewer};
use iced::widget::{
    button, column, container, image, mouse_area, opaque, row, scrollable, space, stack, text,
    text_input,
};
use iced::{Alignment, ContentFit, Element, Fill, Length, Padding};

use ether_core::guides::{ALL_GUIDES, GuideEntry, find_image};
use ether_core::strings::{self, guides as sg};

use crate::anim::ModalAnim;
use crate::icons::Icon;
use crate::motion_box::MotionBox;
use crate::palette::normalize_vn;
use crate::theme::{self, Palette};

#[derive(Debug, Clone)]
pub enum GuidesMsg {
    Back,
    SelectGuide(&'static str),
    SearchChanged(String),
    SelectCategory(String),
    LinkClicked(markdown::Uri),
    OpenImageLightbox(String, String),
    CloseImageLightbox,
}

pub struct GuidesViewProps<'a> {
    pub palette: Palette,
    pub selected_id: &'a str,
    pub search_query: &'a str,
    pub selected_category: &'a str,
    pub parsed_items: &'a [markdown::Item],
    pub lightbox: Option<&'a (String, String)>,
    pub lightbox_anim: ModalAnim,
    pub guide_enter: f32,
    pub reduced: bool,
}

pub fn filter_guides<'a>(query: &str, category: &str) -> Vec<&'a GuideEntry> {
    let norm_q = normalize_vn(query);
    let terms: Vec<&str> = norm_q.split_whitespace().collect();

    ALL_GUIDES
        .iter()
        .filter(|g| {
            if !category.is_empty() && category != sg::CAT_ALL && g.category != category {
                return false;
            }
            if terms.is_empty() {
                return true;
            }
            let haystack = normalize_vn(&format!(
                "{} {} {} {}",
                g.title, g.summary, g.category, g.keywords
            ));
            terms.iter().all(|t| haystack.contains(t))
        })
        .collect()
}

pub fn guide_categories() -> Vec<&'static str> {
    let mut cats = Vec::new();
    for g in ALL_GUIDES {
        if !cats.contains(&g.category) {
            cats.push(g.category);
        }
    }
    cats
}

pub fn view_guides<'a>(props: GuidesViewProps<'a>) -> Element<'a, GuidesMsg> {
    let p = props.palette;
    let filtered = filter_guides(props.search_query, props.selected_category);
    let active_guide = ALL_GUIDES
        .iter()
        .find(|g| g.id == props.selected_id)
        .or_else(|| filtered.first().copied())
        .or_else(|| ALL_GUIDES.first());

    let sidebar = view_sidebar(p, &filtered, active_guide.map(|g| g.id), props.search_query, props.selected_category);
    let reader = view_reader(
        p,
        active_guide,
        props.parsed_items,
        props.guide_enter,
        props.reduced,
    );

    let main_layout: Element<'a, GuidesMsg> = row![sidebar, reader]
        .width(Fill)
        .height(Fill)
        .into();

    if props.lightbox_anim.is_mounted() {
        if let Some((img_url, caption)) = props.lightbox {
            return stack![
                main_layout,
                view_lightbox(p, img_url, caption, props.lightbox_anim, props.reduced)
            ]
            .into();
        }
    }
    main_layout
}

fn view_sidebar<'a>(
    p: Palette,
    filtered: &[&'static GuideEntry],
    active_id: Option<&'static str>,
    search_query: &'a str,
    selected_category: &'a str,
) -> Element<'a, GuidesMsg> {
    let header = row![
        Icon::Book.view(17.0, p.accent),
        text(sg::PAGE_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
    ]
    .spacing(9)
    .align_y(Alignment::Center);

    let search = text_input(sg::SEARCH_PLACEHOLDER, search_query)
        .on_input(GuidesMsg::SearchChanged)
        .padding([8, 11])
        .size(theme::TEXT_CONTROL)
        .style(theme::input_style(p));

    let mut cat_pills = row![].spacing(6);
    let all_selected = selected_category.is_empty() || selected_category == sg::CAT_ALL;
    cat_pills = cat_pills.push(category_chip(p, sg::CAT_ALL, all_selected));
    for cat in guide_categories() {
        cat_pills = cat_pills.push(category_chip(p, cat, selected_category == cat));
    }

    let mut list_col = column![].spacing(6).width(Fill);
    if filtered.is_empty() {
        list_col = list_col.push(
            container(
                text(sg::EMPTY_MATCHES)
                    .size(theme::TEXT_META)
                    .color(p.text_muted),
            )
            .padding([16, 8]),
        );
    } else {
        for g in filtered {
            let is_active = active_id == Some(g.id);
            let item = button(
                column![
                    row![
                        text(g.title)
                            .font(if is_active {
                                theme::FONT_SEMIBOLD
                            } else {
                                theme::FONT_MEDIUM
                            })
                            .size(theme::TEXT_CONTROL)
                            .color(if is_active { p.accent } else { p.text_primary })
                            .width(Fill),
                    ],
                    text(g.summary)
                        .size(theme::TEXT_META)
                        .color(p.text_secondary),
                    container(
                        text(g.category)
                            .font(theme::FONT_MEDIUM)
                            .size(11.5)
                            .color(if is_active { p.accent } else { p.text_muted }),
                    )
                    .padding([2, 7])
                    .style(theme::pill_badge_style(
                        if is_active { p.accent_soft } else { p.bg_elevated },
                        if is_active { p.accent } else { p.border },
                        if is_active { p.accent } else { p.text_muted },
                    )),
                ]
                .spacing(6),
            )
            .width(Fill)
            .padding([11, 12])
            .on_press(GuidesMsg::SelectGuide(g.id))
            .style(move |_, status| {
                let bg = if is_active {
                    p.accent_soft
                } else {
                    match status {
                        button::Status::Hovered => p.bg_hover,
                        button::Status::Pressed => p.bg_active,
                        _ => iced::Color::TRANSPARENT,
                    }
                };
                button::Style {
                    background: Some(bg.into()),
                    text_color: p.text_primary,
                    border: iced::Border {
                        color: if is_active { p.accent } else { iced::Color::TRANSPARENT },
                        width: if is_active { 1.0 } else { 0.0 },
                        radius: 9.0.into(),
                    },
                    ..Default::default()
                }
            });
            list_col = list_col.push(item);
        }
    }

    container(
        column![
            header,
            search,
            cat_pills.wrap(),
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            scrollable(list_col)
                .height(Fill)
                .direction(theme::thin_v_scroll())
                .style(theme::thin_scrollable(p)),
        ]
        .spacing(12)
        .height(Fill),
    )
    .width(Length::Fixed(290.0))
    .height(Fill)
    .padding([16, 14])
    .style(theme::rail_style(p))
    .into()
}

fn category_chip<'a>(p: Palette, label: &'static str, selected: bool) -> Element<'a, GuidesMsg> {
    button(
        text(label)
            .font(if selected {
                theme::FONT_SEMIBOLD
            } else {
                theme::FONT_MEDIUM
            })
            .size(12.5)
            .color(if selected { p.accent } else { p.text_secondary }),
    )
    .padding([4, 10])
    .on_press(GuidesMsg::SelectCategory(label.to_string()))
    .style(move |_, status| {
        let bg = if selected {
            p.accent_soft
        } else {
            match status {
                button::Status::Hovered => p.bg_hover,
                _ => p.bg_elevated,
            }
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if selected { p.accent } else { p.text_secondary },
            border: iced::Border {
                color: if selected { p.accent } else { p.border },
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn view_reader<'a>(
    p: Palette,
    guide: Option<&'static GuideEntry>,
    parsed_items: &'a [markdown::Item],
    guide_enter: f32,
    reduced: bool,
) -> Element<'a, GuidesMsg> {
    let mut top_bar = row![
        button(
            row![
                Icon::ChevronLeft.view(15.0, p.text_primary),
                text(sg::BTN_BACK)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 13])
        .on_press(GuidesMsg::Back)
        .style(theme::subtle_btn(p)),
        space::horizontal(),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if let Some(g) = guide {
        top_bar = top_bar.push(
            container(
                text(g.category)
                    .font(theme::FONT_MEDIUM)
                    .size(12.5)
                    .color(p.accent),
            )
            .padding([3, 10])
            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
        );
        if !g.updated.is_empty() {
            top_bar = top_bar.push(
                text(strings::fmt(sg::UPDATED_LABEL, &[("date", g.updated)]))
                    .size(theme::TEXT_META)
                    .color(p.text_muted),
            );
        }
    }

    let gt = guide_enter.clamp(0.0, 1.0);
    let pg = p.with_alpha(gt);

    let body: Element<'a, GuidesMsg> = if let Some(g) = guide {
        let md_style = markdown::Style {
            font: theme::FONT_UI,
            inline_code_highlight: Highlight {
                background: pg.bg_elevated.into(),
                border: border::rounded(4).color(pg.border).width(1),
            },
            inline_code_padding: Padding::from([1, 5]),
            inline_code_color: pg.accent,
            inline_code_font: theme::FONT_CODE,
            code_block_font: theme::FONT_CODE,
            link_color: pg.accent,
        };
        let md_settings = markdown::Settings {
            text_size: iced::Pixels(theme::TEXT_BODY),
            h1_size: iced::Pixels(23.0),
            h2_size: iced::Pixels(18.5),
            h3_size: iced::Pixels(16.0),
            h4_size: iced::Pixels(15.0),
            h5_size: iced::Pixels(14.5),
            h6_size: iced::Pixels(14.5),
            code_size: iced::Pixels(13.0),
            spacing: iced::Pixels(12.0),
            style: md_style,
        };

        let viewer = GuideMarkdownViewer { p: pg };
        let rendered = markdown::view_with(parsed_items, md_settings, &viewer);

        let article = column![
            text(g.title)
                .font(theme::FONT_BOLD)
                .size(theme::TEXT_PAGE_TITLE)
                .color(pg.text_primary),
            text(g.summary)
                .size(theme::TEXT_BODY)
                .color(pg.text_secondary),
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(pg)),
            rendered,
        ]
        .spacing(12)
        .width(Fill)
        .max_width(760);

        let oy = if !reduced && gt < 0.998 {
            (1.0 - gt) * 10.0
        } else {
            0.0
        };
        let animated_article: Element<'a, GuidesMsg> = MotionBox::new(article)
            .offset(0.0, oy)
            .into();

        scrollable(
            container(
                column![
                    animated_article,
                    space::vertical().height(Length::Fixed(32.0)),
                ]
                .width(Fill)
                .align_x(Alignment::Center),
            )
            .width(Fill)
            .padding([24, 36]),
        )
        .width(Fill)
        .height(Fill)
        .direction(theme::thin_v_scroll())
        .style(theme::thin_scrollable(p))
        .into()
    } else {
        container(
            text(sg::EMPTY_MATCHES)
                .size(theme::TEXT_BODY)
                .color(p.text_muted),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    };

    column![
        container(top_bar)
            .width(Fill)
            .padding([12, 24])
            .style(theme::chrome_bar_style(p)),
        body,
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

struct GuideMarkdownViewer {
    p: Palette,
}

impl<'a> Viewer<'a, GuidesMsg> for GuideMarkdownViewer {
    fn on_link_click(url: markdown::Uri) -> GuidesMsg {
        GuidesMsg::LinkClicked(url)
    }

    fn image(
        &self,
        settings: markdown::Settings,
        url: &'a markdown::Uri,
        title: &'a str,
        alt: &markdown::Text,
    ) -> Element<'a, GuidesMsg> {
        let p = self.p;
        let caption = if !title.trim().is_empty() {
            title.trim().to_string()
        } else {
            alt.spans(settings.style)
                .iter()
                .map(|s| s.text.as_ref())
                .collect::<String>()
        };

        if let Some(bytes) = find_image(url) {
            let handle = image::Handle::from_bytes(bytes);
            let caption_text = if caption.is_empty() {
                sg::IMAGE_ZOOM_HINT.to_string()
            } else {
                format!("{caption}  ·  {}", sg::IMAGE_ZOOM_HINT)
            };
            button(
                column![
                    container(
                        image(handle)
                            .width(Fill)
                            .content_fit(ContentFit::Contain),
                    )
                    .max_height(420)
                    .width(Fill)
                    .align_x(Alignment::Center)
                    .padding(6)
                    .style(theme::subpanel_style(p)),
                    text(caption_text)
                        .size(theme::TEXT_META)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .width(Fill)
            .padding(0)
            .on_press(GuidesMsg::OpenImageLightbox(url.clone(), caption))
            .style(theme::ghost_btn(p, false))
            .into()
        } else {
            container(
                row![
                    Icon::File.view(15.0, p.text_muted),
                    text(strings::fmt(sg::IMAGE_MISSING, &[("path", url.as_str())]))
                        .size(theme::TEXT_META)
                        .color(p.text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Fill)
            .style(theme::subpanel_style(p))
            .into()
        }
    }
}

fn view_lightbox<'a>(
    p: Palette,
    img_url: &'a str,
    caption: &'a str,
    anim: ModalAnim,
    reduced: bool,
) -> Element<'a, GuidesMsg> {
    let pf = p.with_alpha(anim.alpha());
    let content: Element<'a, GuidesMsg> = if let Some(bytes) = find_image(img_url) {
        let handle = image::Handle::from_bytes(bytes);
        let header = row![
            text(if caption.is_empty() {
                sg::PAGE_TITLE
            } else {
                caption
            })
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_BODY)
            .color(pf.text_primary)
            .width(Fill),
            text(sg::LIGHTBOX_CLOSE_HINT)
                .size(theme::TEXT_META)
                .color(pf.text_muted),
            button(Icon::Close.view(16.0, pf.text_secondary))
                .padding(6)
                .on_press(GuidesMsg::CloseImageLightbox)
                .style(theme::ghost_btn(pf, false)),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let dialog = container(
            column![
                header,
                container(
                    image(handle)
                        .width(Fill)
                        .height(Fill)
                        .opacity(anim.alpha())
                        .content_fit(ContentFit::Contain),
                )
                .width(Fill)
                .height(Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
            ]
            .spacing(12)
            .width(Fill)
            .height(Fill),
        )
        .max_width(1100)
        .max_height(780)
        .padding([16, 20])
        .style(theme::modal_style(pf));

        MotionBox::new(dialog)
            .scale(anim.scale(reduced))
            .offset(0.0, anim.offset_y(12.0, reduced))
            .into()
    } else {
        container(space::horizontal()).into()
    };

    let backdrop = mouse_area(
        container(space::horizontal())
            .width(Fill)
            .height(Fill)
            .style(theme::backdrop_style(pf)),
    )
    .on_press(GuidesMsg::CloseImageLightbox);

    let centered = container(opaque(content))
        .width(Fill)
        .height(Fill)
        .padding(32)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    opaque(stack![backdrop, centered].width(Fill).height(Fill)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_guides_matches_diacritic_free_vietnamese_and_category() {
        let bot = filter_guides("xuat ban", "");
        assert!(bot.iter().any(|g| g.id == "botpassword"));

        let wv2 = filter_guides("webview2", "Xử lý lỗi");
        assert_eq!(wv2.len(), 1);
        assert_eq!(wv2[0].id, "troubleshooting");

        let wrong_cat = filter_guides("webview2", "Thiết lập");
        assert!(wrong_cat.is_empty());
    }
}
